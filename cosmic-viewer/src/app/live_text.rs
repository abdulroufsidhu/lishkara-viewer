// SPDX-License-Identifier: GPL-3.0-only

//! Live Text: select and copy the text in the image, on this computer.
//!
//! The words come from Lishkara's on-device text recognition through its
//! `lishkaractl words` command, so the viewer gains no new dependencies and
//! none of this happens where Lishkara isn't installed.
//!
//! Every image is read on its own, shortly after it is shown (and again after
//! an edit). Its text is lightly tinted and can be selected straight away by
//! dragging across it; Ctrl+C copies. The Live Text button opens the focused
//! mode, with Select all and Copy. The overlay is `viewer_tools::live_text`.

use super::CosmicViewer;
use crate::{
    fl,
    message::{AiFeature, AiMessage, LiveTextMessage, ViewerMessage},
};
use cosmic::{
    Action, Element, Task,
    iced::{
        Point, Rectangle, Size, clipboard,
        keyboard::{
            Modifiers,
            key::{Key, Named},
        },
    },
    task::future,
    widget::{button, icon, text, toaster},
};
use image::DynamicImage;
use std::{
    io::Write as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};
use viewer_canvas::ToolKind;
use viewer_toolbar::{ItemPriority, ToolbarItem, ToolbarMode, responsive_toolbar};
use viewer_tools::live_text::{LiveText, Word};

/// Images are read at most this many pixels on their long side; bigger ones
/// are scaled down first (faster, and text that small isn't readable anyway).
const MAX_SIDE: u32 = 2800;

/// Wait this long after an image is shown before reading it, so flipping
/// through pictures doesn't read every one on the way.
const SETTLE: Duration = Duration::from_millis(350);

/// Which image the words belong to: its file, how many edits it has, and
/// its size (a crop or rotation moves every word).
type ImageKey = (PathBuf, usize, u32, u32);

#[derive(Debug, Default)]
pub struct LiveTextState {
    /// `lishkaractl`, if Lishkara is installed.
    program: Option<PathBuf>,
    /// Counts requests, so an answer for an image no longer shown is dropped.
    request: u64,
    status: Status,
    /// The image being read or read last, and its words once read.
    key: Option<ImageKey>,
    words: Option<Vec<Word>>,
}

#[derive(Debug, Default)]
enum Status {
    #[default]
    Reading,
    Ready(usize),
    Failed(String),
}

impl LiveTextState {
    pub fn new() -> Self {
        Self {
            program: find_program(),
            ..Self::default()
        }
    }
}

/// `lishkaractl` in PATH or in ~/.local/bin (where Lishkara installs for one
/// user; apps started from the desktop may not have it in PATH).
pub(super) fn find_program() -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> =
        std::env::var_os("PATH").map_or_else(Vec::new, |p| std::env::split_paths(&p).collect());
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join(".local/bin"));
    }
    dirs.into_iter()
        .map(|d| d.join("lishkaractl"))
        .find(|p| p.is_file())
}

/// Ask Lishkara for the words in `image`, in `image`'s pixels.
fn read_words(program: &Path, image: &DynamicImage) -> Result<Vec<Word>, String> {
    let long = image.width().max(image.height());
    let (scaled, factor) = if long > MAX_SIDE {
        let f = f64::from(MAX_SIDE) / f64::from(long);
        // reason: the scaled size is smaller than the original, which fits in u32.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (w, h) = (
            (f64::from(image.width()) * f).round() as u32,
            (f64::from(image.height()) * f).round() as u32,
        );
        (
            image.resize_exact(w, h, image::imageops::FilterType::Triangle),
            f,
        )
    } else {
        (image.clone(), 1.0)
    };
    let mut png = Vec::new();
    scaled
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;

    let mut child = Command::new(program)
        .args(["words", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(&png).map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let last = err.lines().last().unwrap_or("").trim();
        return Err(last
            .strip_prefix("lishkaractl: ")
            .unwrap_or(last)
            .to_string());
    }
    // reason: pixel coordinates; f32 precision is ample.
    #[allow(clippy::cast_possible_truncation)]
    let back = (1.0 / factor) as f32;
    Ok(LiveText::parse(&String::from_utf8_lossy(&out.stdout))
        .into_iter()
        .map(|mut w| {
            w.rect = Rectangle::new(
                Point::new(w.rect.x * back, w.rect.y * back),
                Size::new(w.rect.width * back, w.rect.height * back),
            );
            w
        })
        .collect())
}

impl CosmicViewer {
    /// The Live Text button for the main toolbar (none without Lishkara).
    pub(super) fn live_text_item(&self) -> Option<ToolbarItem<'_, ViewerMessage>> {
        self.live_text.program.as_ref()?;
        if !self.ai.ocr {
            // Off: dimmed (no action of its own); pressing it says so.
            let button = button::icon(icon::from_name("lishkara-live-text-symbolic").handle())
                .tooltip(fl!("ai-off-live-text"));
            return Some(
                ToolbarItem::new(
                    cosmic::widget::mouse_area(button)
                        .interaction(cosmic::iced::mouse::Interaction::Pointer)
                        .on_press(ViewerMessage::Ai(AiMessage::Off(AiFeature::LiveText))),
                )
                .priority(ItemPriority::Essential),
            );
        }
        Some(
            ToolbarItem::new(
                button::icon(icon::from_name("lishkara-live-text-symbolic").handle())
                    .tooltip(fl!("toolbar-live-text"))
                    .on_press(ViewerMessage::LiveText(LiveTextMessage::Start)),
            )
            .priority(ItemPriority::Essential),
        )
    }

    pub(super) fn build_live_text_toolbar(&self) -> Element<'_, ViewerMessage> {
        let mode = if self.core.is_condensed() {
            ToolbarMode::Compact
        } else {
            ToolbarMode::Full
        };
        let status = match &self.live_text.status {
            Status::Reading => fl!("live-text-reading"),
            Status::Ready(0) => fl!("live-text-none"),
            Status::Ready(_) => fl!("live-text-hint"),
            Status::Failed(error) => fl!("live-text-failed", error = error.clone()),
        };
        let found = matches!(self.live_text.status, Status::Ready(n) if n > 0);
        let icon_btn = |name: &'static str, tooltip: String, msg: LiveTextMessage| {
            button::icon(icon::from_name(name).handle())
                .tooltip(tooltip)
                .on_press_maybe(found.then_some(ViewerMessage::LiveText(msg)))
        };
        responsive_toolbar(mode)
            .start(ToolbarItem::new(icon_btn(
                "edit-select-all-symbolic",
                fl!("live-text-select-all"),
                LiveTextMessage::SelectAll,
            )))
            .start(ToolbarItem::new(icon_btn(
                "edit-copy-symbolic",
                fl!("live-text-copy"),
                LiveTextMessage::Copy,
            )))
            .center(ToolbarItem::new(text::body(status)).priority(ItemPriority::Essential))
            .end(
                ToolbarItem::new(
                    button::suggested(fl!("live-text-done"))
                        .on_press(ViewerMessage::LiveText(LiveTextMessage::Done)),
                )
                .priority(ItemPriority::Essential),
            )
            .view()
    }

    pub(super) fn update_live_text(&mut self, msg: LiveTextMessage) -> Task<Action<ViewerMessage>> {
        let active = self.viewport.active_tool() == Some(ToolKind::LiveText);
        match msg {
            LiveTextMessage::Start => {
                if active {
                    return self.update_live_text(LiveTextMessage::Done);
                }
                if self.live_text.program.is_none() || self.viewport.active_tool().is_some() {
                    return Task::none();
                }
                self.viewport.set_active_tool(Some(ToolKind::LiveText));
                let words = self.live_text.words.clone().unwrap_or_default();
                self.viewport
                    .set_preview(Some(Box::new(LiveText::new(words).focused())));
                // Not read yet (or a different image): read it now.
                return self.sync_live_text();
            }
            LiveTextMessage::Begin(request) => {
                let (Some(program), Some(image)) = (
                    self.live_text.program.clone(),
                    self.viewport.working_image().cloned(),
                ) else {
                    return Task::none();
                };
                if request != self.live_text.request {
                    return Task::none();
                }
                return future(async move {
                    let result = tokio::task::spawn_blocking(move || read_words(&program, &image))
                        .await
                        .unwrap_or_else(|e| Err(e.to_string()));
                    Action::App(ViewerMessage::LiveText(LiveTextMessage::Words(
                        request, result,
                    )))
                });
            }
            LiveTextMessage::Words(request, result) => {
                if request != self.live_text.request {
                    return Task::none();
                }
                let words = match result {
                    Ok(words) => {
                        self.live_text.status = Status::Ready(words.len());
                        words
                    }
                    Err(error) => {
                        tracing::warn!("Live Text: {error}");
                        self.live_text.status = Status::Failed(error);
                        Vec::new()
                    }
                };
                self.live_text.words = Some(words.clone());
                match self.viewport.active_tool() {
                    Some(ToolKind::LiveText) => self
                        .viewport
                        .set_preview(Some(Box::new(LiveText::new(words).focused()))),
                    None if !words.is_empty() => {
                        self.viewport
                            .set_preview(Some(Box::new(LiveText::new(words))));
                    }
                    _ => {}
                }
            }
            LiveTextMessage::SelectAll => {
                if let Some(lt) = self.live_text_tool() {
                    lt.select_all();
                }
            }
            LiveTextMessage::Copy => {
                let text = self.live_text_tool().map(|lt| {
                    if !lt.has_selection() {
                        lt.select_all();
                    }
                    lt.selected_text()
                });
                if let Some(text) = text.filter(|t| !t.is_empty()) {
                    let toast = toaster::Toast::new(fl!("live-text-copied"))
                        .duration(toaster::Duration::Short);
                    return Task::batch([
                        clipboard::write(text),
                        self.toasts.push(toast).map(Action::App),
                    ]);
                }
            }
            LiveTextMessage::Done => {
                if active {
                    // Back to the quiet overlay (put back by `sync_live_text`).
                    self.viewport.set_preview(None);
                    self.viewport.set_active_tool(None);
                }
            }
            LiveTextMessage::Missed => {
                if let Some(lt) = self.live_text_tool() {
                    lt.clear_selection();
                }
            }
        }
        Task::none()
    }

    /// Run after every update: read the image shown if it hasn't been read,
    /// and show its words when no other tool is in use.
    pub(super) fn sync_live_text(&mut self) -> Task<Action<ViewerMessage>> {
        if self.live_text.program.is_none()
            || !self.ai.ocr
            || self.comparing()
            || !matches!(self.viewport.active_tool(), None | Some(ToolKind::LiveText))
        {
            return Task::none();
        }
        let key = self
            .nav
            .current()
            .cloned()
            .zip(self.viewport.working_image())
            .map(|(path, image)| {
                (
                    path,
                    self.viewport.operations().len(),
                    image.width(),
                    image.height(),
                )
            });
        let Some(key) = key else {
            return Task::none();
        };
        if self.live_text.key.as_ref() == Some(&key) {
            if self.viewport.active_tool().is_none()
                && self.viewport.preview_ref().is_none()
                && let Some(words) = self.live_text.words.as_ref().filter(|w| !w.is_empty())
            {
                let layer = LiveText::new(words.clone());
                self.viewport.set_preview(Some(Box::new(layer)));
            }
            return Task::none();
        }
        // A different image, or an edited one: its words are not known yet.
        self.live_text.key = Some(key);
        self.live_text.words = None;
        self.live_text.status = Status::Reading;
        self.live_text.request += 1;
        if self.viewport.active_tool().is_none() && self.live_text_tool().is_some() {
            self.viewport.set_preview(None);
        }
        let request = self.live_text.request;
        future(async move {
            let _ = tokio::task::spawn_blocking(|| std::thread::sleep(SETTLE)).await;
            Action::App(ViewerMessage::LiveText(LiveTextMessage::Begin(request)))
        })
    }

    /// Forget the words read, so they're read again when needed.
    pub(super) fn forget_live_text(&mut self) {
        self.live_text.key = None;
        self.live_text.words = None;
        self.live_text.request += 1;
    }

    pub(super) fn live_text_tool(&mut self) -> Option<&mut LiveText> {
        self.viewport
            .preview_mut()
            .and_then(|p| p.as_any_mut().downcast_mut::<LiveText>())
    }

    /// In the focused mode: Esc leaves it, Ctrl+C copies, Ctrl+A selects
    /// everything. Otherwise, with text selected: Ctrl+C copies it, Esc
    /// clears the selection.
    pub(super) fn live_text_key(
        &mut self,
        key: &Key,
        modifiers: Modifiers,
    ) -> Option<Task<Action<ViewerMessage>>> {
        if self.viewport.active_tool().is_none() {
            let selected = self.live_text_tool().is_some_and(|lt| lt.has_selection());
            let msg = match key {
                Key::Character(c) if selected && modifiers.control() && c.as_str() == "c" => {
                    LiveTextMessage::Copy
                }
                Key::Named(Named::Escape) if selected => LiveTextMessage::Missed,
                _ => return None,
            };
            return Some(self.update_live_text(msg));
        }
        if self.viewport.active_tool() != Some(ToolKind::LiveText) {
            return None;
        }
        let msg = match key {
            Key::Named(Named::Escape) => LiveTextMessage::Done,
            Key::Character(c) if modifiers.control() && c.as_str() == "c" => LiveTextMessage::Copy,
            Key::Character(c) if modifiers.control() && c.as_str() == "a" => {
                LiveTextMessage::SelectAll
            }
            _ => return None,
        };
        Some(self.update_live_text(msg))
    }
}
