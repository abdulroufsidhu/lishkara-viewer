// SPDX-License-Identifier: GPL-3.0-only

//! Enhance: improve the picture on this computer, like phones do.
//!
//! - Auto fix: brightens dark photos and balances flat or washed-out ones
//!   (instant, no model).
//! - Clean up: the same size, with noise and JPEG blocks removed.
//! - Upscale 2× / 4×: bigger and sharper, with noise and JPEG blocks removed.
//!
//! - Copy subject: the main person or thing without its background, to paste
//!   anywhere (like lifting the subject on a phone).
//! - Blur background: the portrait look.
//!
//! Clean up and Upscale use Real-ESRGAN, a small AI model, on pictures up to
//! full HD, and show their progress in the toolbar; the subject ones use
//! U²-Netp (under a second). After an enhance, hold Compare to see the
//! picture as it was.
//!
//! The work is done by Lishkara's `lishkaractl enhance`, so the viewer gains
//! no dependencies and the button only appears where Lishkara is installed.
//! The result is an ordinary edit: undo, redo and Save work as for crop.

use super::{CosmicViewer, live_text};
use crate::{
    fl,
    message::EnhanceMessage as Msg,
    message::{AiFeature, AiMessage, EditMessage, EnhanceKind, EnhanceMessage, ViewerMessage},
};
use cosmic::{
    Action, Task,
    iced::{Alignment, Background, Border, Length, clipboard, futures::channel::mpsc},
    widget::{Column, Row, button, container, icon, mouse_area, popover, text, toaster},
};
use image::DynamicImage;
use std::{
    io::{BufRead as _, BufReader, Read as _, Write as _},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use viewer_core::ClipboardImage;
use viewer_toolbar::{ItemPriority, ToolbarItem};
use viewer_tools::enhance::EnhanceOperation;

/// Upscaling works up to this many pixels (full HD and a little more); see
/// `lishkara_enhance::MAX_UPSCALE_PIXELS`.
const MAX_UPSCALE_PIXELS: u64 = 2_100_000;
/// About how many pixels a second the upscaler reads on a laptop CPU, for
/// the "about N s" estimate.
const UPSCALE_PIXELS_PER_SECOND: u64 = 55_000;

#[derive(Debug)]
pub struct EnhanceState {
    /// `lishkaractl`, if Lishkara is installed.
    program: Option<PathBuf>,
    pub(super) popup: bool,
    /// The edit in progress: its number, and the picture it is for.
    pub(super) running: Option<(u64, PathBuf, usize)>,
    /// Its progress, 0–1, for the AI ones.
    progress: Option<f32>,
    request: u64,
    /// Compare is held: the picture before is shown.
    comparing: bool,
    /// Object eraser: the brush size (a share of the long side), and the
    /// painted area handed from the brush to the run.
    pub(super) brush: f32,
    pub(super) erase_mask: Option<image::GrayImage>,
}

impl EnhanceState {
    pub fn new() -> Self {
        Self {
            program: live_text::find_program(),
            popup: false,
            running: None,
            progress: None,
            request: 0,
            comparing: false,
            brush: super::eraser::DEFAULT_BRUSH,
            erase_mask: None,
        }
    }
}

/// Run an enhance on a worker thread: progress and the result arrive as
/// messages.
fn work(
    program: PathBuf,
    image: DynamicImage,
    kind: EnhanceKind,
    mask: Option<image::GrayImage>,
    request: u64,
) -> Task<Action<ViewerMessage>> {
    let (tx, rx) = mpsc::unbounded();
    std::thread::spawn(move || {
        let report = |done| {
            let _ = tx.unbounded_send(EnhanceMessage::Progress(request, done));
        };
        let mask_file = mask.map(|mask| {
            let file = std::env::temp_dir().join(format!(
                "lishkara-erase-{}-{request}.png",
                std::process::id()
            ));
            mask.save(&file).map(|()| file).map_err(|e| e.to_string())
        });
        let result = match &mask_file {
            Some(Err(e)) => Err(e.clone()),
            Some(Ok(file)) => run(&program, &image, kind, Some(file), report),
            None => run(&program, &image, kind, None, report),
        };
        if let Some(Ok(file)) = mask_file {
            let _ = std::fs::remove_file(file);
        }
        let msg = if matches!(kind, EnhanceKind::Cutout) {
            Msg::Copied(request, result)
        } else {
            let picture = result.and_then(|png| {
                image::load_from_memory(&png).map_err(|e| e.to_string())
            });
            Msg::Done(request, picture)
        };
        let _ = tx.unbounded_send(msg);
    });
    Task::run(rx, |msg| Action::App(ViewerMessage::Enhance(msg)))
}

/// Run `lishkaractl enhance` on `image`; `progress` gets 0–1 as it works.
/// Returns the result as PNG.
fn run(
    program: &Path,
    image: &DynamicImage,
    kind: EnhanceKind,
    mask: Option<&Path>,
    mut progress: impl FnMut(f32),
) -> Result<Vec<u8>, String> {
    let mut png = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    let mut cmd = Command::new(program);
    cmd.arg("enhance");
    match kind {
        EnhanceKind::Auto => cmd.arg("auto"),
        EnhanceKind::Clean => cmd.arg("clean"),
        EnhanceKind::Blur => cmd.arg("blur"),
        EnhanceKind::Cutout => cmd.arg("cutout"),
        EnhanceKind::Erase => cmd.arg("erase"),
        EnhanceKind::Upscale(scale) => cmd.args(["upscale", "--scale", &scale.to_string()]),
    };
    if let Some(mask) = mask {
        cmd.arg("--mask").arg(mask);
    }
    let mut child = cmd
        .args(["--progress", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(&png).map_err(|e| e.to_string())?;
    }
    // The picture comes on stdout and progress on stderr: read the picture
    // on its own thread so neither pipe can fill up and stall the other.
    let mut stdout = child.stdout.take().ok_or("no output")?;
    let picture = std::thread::spawn(move || {
        let mut buf = Vec::new();
        stdout.read_to_end(&mut buf).map(|_| buf)
    });
    let mut last_line = String::new();
    if let Some(stderr) = child.stderr.take() {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            match line
                .strip_prefix("progress ")
                .and_then(|p| p.trim().parse().ok())
            {
                Some(done) => progress(done),
                None => last_line = line,
            }
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let out = picture
        .join()
        .map_err(|_| "reading the result failed".to_string())?
        .map_err(|e| e.to_string())?;
    if !status.success() {
        let last = last_line.trim();
        return Err(last
            .strip_prefix("lishkaractl: ")
            .unwrap_or(last)
            .to_string());
    }
    Ok(out)
}

impl CosmicViewer {
    /// The picture an Enhance result belongs to: file and number of edits.
    fn enhance_key(&self) -> Option<(PathBuf, usize)> {
        Some((
            self.nav.current()?.clone(),
            self.viewport.operations().len(),
        ))
    }

    /// The last edit, if it is an enhance (for Compare).
    fn last_enhance(&self) -> Option<&EnhanceOperation> {
        self.viewport
            .operations()
            .last()
            .and_then(|op| op.as_any().downcast_ref::<EnhanceOperation>())
    }

    /// The Enhance button and its menu (none without Lishkara), with the
    /// progress while it works and Compare after.
    pub(super) fn enhance_item(&self) -> Option<ToolbarItem<'_, ViewerMessage>> {
        self.enhance.program.as_ref()?;
        let busy = self.enhance.running.is_some();
        let trigger = button::icon(icon::from_name("lishkara-enhance-symbolic").handle())
            .tooltip(if busy {
                fl!("enhance-working")
            } else {
                fl!("toolbar-enhance")
            })
            .on_press_maybe(
                (!busy && self.viewport.active_tool().is_none())
                    .then_some(ViewerMessage::Enhance(EnhanceMessage::Popup)),
            );
        let mut pop = popover(trigger);
        if self.enhance.popup {
            pop = pop
                .popup(self.enhance_menu())
                .position(popover::Position::Top)
                .on_close(ViewerMessage::Enhance(EnhanceMessage::Popup));
        }
        let mut row = Row::new().push(pop).align_y(Alignment::Center).spacing(4);
        if let Some(done) = self.enhance.progress {
            // reason: 0–100.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let percent = (done.clamp(0.0, 1.0) * 100.0).round() as u32;
            row = row.push(text::caption(fl!("enhance-progress", percent = percent)));
        } else if !busy && self.last_enhance().is_some() && self.viewport.active_tool().is_none() {
            // Held, not clicked: shows the picture before while pressed. A
            // plain icon, since a button would take the press for itself.
            let compare = mouse_area(cosmic::widget::tooltip(
                container(icon::from_name("lishkara-compare-symbolic").size(16).icon()).padding(8),
                text::body(fl!("enhance-compare")),
                cosmic::widget::tooltip::Position::Top,
            ))
            .interaction(cosmic::iced::mouse::Interaction::Pointer)
            .on_press(ViewerMessage::Enhance(EnhanceMessage::Compare(true)))
            .on_release(ViewerMessage::Enhance(EnhanceMessage::Compare(false)))
            .on_exit(ViewerMessage::Enhance(EnhanceMessage::Compare(false)));
            row = row.push(compare);
        }
        Some(ToolbarItem::new(row).priority(ItemPriority::Essential))
    }

    /// The Enhance menu: Auto fix, Clean up, Upscale 2× / 4×.
    // reason: one list of items, built in the order they're shown.
    #[allow(clippy::too_many_lines)]
    fn enhance_menu(&self) -> cosmic::Element<'_, ViewerMessage> {
        // Upscaling: pictures up to full HD, and not over markup (it
        // would no longer line up with the bigger picture).
        let pixels = self
            .viewport
            .working_image()
            .map_or(0, |i| u64::from(i.width()) * u64::from(i.height()));
        let has_markup = self.viewport.operations().iter().any(|op| op.movable());
        let upscale_note = if has_markup {
            Some(fl!("enhance-upscale-markup"))
        } else if pixels > MAX_UPSCALE_PIXELS {
            Some(fl!("enhance-upscale-large"))
        } else {
            None
        };
        let run = |kind| ViewerMessage::Enhance(EnhanceMessage::Run(kind));
        let item = |title: String, detail: String, msg: Option<ViewerMessage>| {
            button::custom(
                Column::new()
                    .push(text::body(title))
                    .push(text::caption(detail))
                    .width(Length::Fixed(220.0)),
            )
            .class(cosmic::theme::Button::MenuItem)
            .padding([6, 10])
            .on_press_maybe(msg)
        };
        // About how long the AI ones take, rounded up to 5 s.
        let seconds = (pixels / UPSCALE_PIXELS_PER_SECOND).max(1).next_multiple_of(5);
        let upscale_detail = upscale_note
            .clone()
            .unwrap_or_else(|| fl!("enhance-upscale-detail", seconds = seconds));
        let ok = upscale_note.is_none();
        // Clean up keeps the size, so markup still lines up.
        let clean_ok = pixels <= MAX_UPSCALE_PIXELS;
        let clean_detail = if clean_ok {
            fl!("enhance-clean-detail", seconds = seconds)
        } else {
            fl!("enhance-upscale-large")
        };
        // AI turned off in Lishkara AI Settings: the AI edits say so when
        // pressed (Auto fix needs no AI).
        let ai = self.ai.enhance;
        let off = || Some(ViewerMessage::Ai(AiMessage::Off(AiFeature::Enhance)));
        let ai_item = |title: String, detail: String, msg: Option<ViewerMessage>| {
            if ai {
                item(title, detail, msg)
            } else {
                item(title, fl!("ai-off-detail"), off())
            }
        };
        let mut list = Column::new()
            .push(item(
                fl!("enhance-auto"),
                fl!("enhance-auto-detail"),
                Some(run(EnhanceKind::Auto)),
            ))
            .push(ai_item(
                fl!("enhance-clean"),
                clean_detail,
                clean_ok.then(|| run(EnhanceKind::Clean)),
            ))
            .push(ai_item(
                fl!("enhance-upscale-2"),
                upscale_detail.clone(),
                ok.then(|| run(EnhanceKind::Upscale(2))),
            ))
            .push(ai_item(
                fl!("enhance-upscale-4"),
                upscale_detail,
                ok.then(|| run(EnhanceKind::Upscale(4))),
            ))
            // As wide as the items (220 + padding): a bare divider fills
            // the window and the menu with it.
            .push(
                container(cosmic::widget::divider::horizontal::light())
                    .width(Length::Fixed(240.0))
                    .padding([4, 0]),
            )
            .push(ai_item(
                fl!("enhance-cutout"),
                fl!("enhance-cutout-detail"),
                Some(run(EnhanceKind::Cutout)),
            ))
            .push(ai_item(
                fl!("enhance-blur"),
                fl!("enhance-blur-detail"),
                Some(run(EnhanceKind::Blur)),
            ))
            .push(ai_item(
                fl!("enhance-erase"),
                fl!("enhance-erase-detail"),
                Some(ViewerMessage::Erase(crate::message::EraseMessage::Start)),
            ))
            .spacing(2)
            .align_x(Alignment::Start);
        if super::ai::has_settings() {
            list = list
                .push(
                    container(cosmic::widget::divider::horizontal::light())
                        .width(Length::Fixed(240.0))
                        .padding([4, 0]),
                )
                .push(
                    button::custom(text::body(fl!("menu-ai-settings")).width(Length::Fixed(220.0)))
                        .class(cosmic::theme::Button::MenuItem)
                        .padding([6, 10])
                        .on_press(ViewerMessage::Ai(AiMessage::OpenSettings)),
                );
        }
        let popup = container(list).padding(6).style(|theme| {
            let cosmic = theme.cosmic();
            let component = &cosmic.background(false).component;
            container::Style {
                icon_color: None,
                text_color: None,
                background: Some(Background::Color(component.base.into())),
                border: Border {
                    radius: cosmic.radius_s().map(|x| x + 1.0).into(),
                    width: 1.0,
                    color: component.divider.into(),
                },
                ..Default::default()
            }
        });
        popup.into()
    }

    /// The subject was cut out: put it on the clipboard.
    fn copied(
        &mut self,
        request: u64,
        result: Result<Vec<u8>, String>,
    ) -> Task<Action<ViewerMessage>> {
        if self.enhance.running.as_ref().is_none_or(|r| r.0 != request) {
            return Task::none();
        }
        self.enhance.running = None;
        self.enhance.progress = None;
        let toast = match result {
            Ok(data) => {
                let copy = clipboard::write_data(ClipboardImage {
                    data,
                    mime: "image/png".into(),
                });
                let toast = toaster::Toast::new(fl!("enhance-cutout-copied"))
                    .duration(toaster::Duration::Short);
                return Task::batch([copy, self.toasts.push(toast).map(Action::App)]);
            }
            Err(error) => {
                tracing::warn!("Copy subject: {error}");
                toaster::Toast::new(fl!("enhance-failed", error = error))
                    .duration(toaster::Duration::Long)
            }
        };
        self.toasts.push(toast).map(Action::App)
    }

    /// Compare is held (or let go): swap in the picture before, at the same
    /// size so the view doesn't jump.
    fn compare(&mut self, held: bool) {
        if held == self.enhance.comparing {
            return;
        }
        let Some(op) = self.last_enhance() else {
            self.enhance.comparing = false;
            return;
        };
        let shown = if held {
            let (before, result) = (op.before(), op.result());
            if (before.width(), before.height()) == (result.width(), result.height()) {
                before.clone()
            } else {
                before.resize_exact(
                    result.width(),
                    result.height(),
                    image::imageops::FilterType::Triangle,
                )
            }
        } else {
            op.result().clone()
        };
        self.enhance.comparing = held;
        if let Some(img) = self.viewport.working_image_mut() {
            *img = shown;
        }
        self.viewport.rebuild_display();
    }

    /// Compare is showing the picture before (Live Text leaves it alone).
    pub(super) const fn comparing(&self) -> bool {
        self.enhance.comparing
    }

    pub(super) fn update_enhance(&mut self, msg: EnhanceMessage) -> Task<Action<ViewerMessage>> {
        match msg {
            EnhanceMessage::Popup => self.enhance.popup = !self.enhance.popup,
            EnhanceMessage::Compare(held) => self.compare(held),
            EnhanceMessage::Progress(request, done) => {
                if self
                    .enhance
                    .running
                    .as_ref()
                    .is_some_and(|r| r.0 == request)
                {
                    self.enhance.progress = Some(done);
                }
            }
            EnhanceMessage::Run(kind) => {
                self.enhance.popup = false;
                let (Some(program), Some(image), Some((path, edits))) = (
                    self.enhance.program.clone(),
                    self.viewport.working_image().cloned(),
                    self.enhance_key(),
                ) else {
                    return Task::none();
                };
                if self.enhance.running.is_some() || self.viewport.active_tool().is_some() {
                    return Task::none();
                }
                // The eraser's painted area (none means nothing to erase).
                let mask = self.enhance.erase_mask.take();
                if matches!(kind, EnhanceKind::Erase) && mask.is_none() {
                    return Task::none();
                }
                self.compare(false);
                self.enhance.request += 1;
                let request = self.enhance.request;
                self.enhance.running = Some((request, path, edits));
                self.enhance.progress =
                    matches!(kind, EnhanceKind::Clean | EnhanceKind::Upscale(_)).then_some(0.0);
                return work(program, image, kind, mask, request);
            }
            EnhanceMessage::Copied(request, result) => return self.copied(request, result),
            EnhanceMessage::Done(request, result) => {
                if self.enhance.running.as_ref().is_none_or(|r| r.0 != request) {
                    return Task::none();
                }
                let Some((running, path, edits)) = self.enhance.running.take() else {
                    return Task::none();
                };
                self.enhance.progress = None;
                // Dropped if the picture changed meanwhile (another image,
                // or another edit).
                if running != request || self.enhance_key() != Some((path, edits)) {
                    return Task::none();
                }
                let toast = match result {
                    Ok(image) => {
                        let before = self.viewport.working_image().cloned().unwrap_or_default();
                        self.viewport
                            .commit(Box::new(EnhanceOperation::new(before, image.clone())));
                        if let Some(img) = self.viewport.working_image_mut() {
                            *img = image;
                        }
                        self.viewport.rebuild_display();
                        toaster::Toast::new(fl!("enhance-done"))
                            .action(fl!("toast-undo"), |_| {
                                ViewerMessage::Edit(EditMessage::Undo)
                            })
                            .duration(toaster::Duration::Long)
                    }
                    Err(error) => {
                        tracing::warn!("Enhance: {error}");
                        toaster::Toast::new(fl!("enhance-failed", error = error))
                            .duration(toaster::Duration::Long)
                    }
                };
                return self.toasts.push(toast).map(Action::App);
            }
        }
        Task::none()
    }
}

/// The picture with an Enhance result in its edits: the latest result
/// replaces everything before it (used when rebuilding the working image).
pub(super) fn enhanced(op: &dyn viewer_tools::ToolOperation) -> Option<DynamicImage> {
    op.as_any()
        .downcast_ref::<EnhanceOperation>()
        .map(|e| e.result().clone())
}
