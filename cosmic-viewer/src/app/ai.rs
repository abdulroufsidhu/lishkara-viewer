// SPDX-License-Identifier: GPL-3.0-only
//! Lishkara: which of Lishkara's AI features are turned on, and Lishkara AI
//! Settings, opened from the viewer.
//!
//! The switches are read from Lishkara's settings file
//! (`~/.config/lishkara/lishkara.toml`), so the viewer gains no dependency on
//! Lishkara. A feature that's off keeps its button, dimmed: pressing it says
//! the feature is off and offers the settings.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::SystemTime;

use cosmic::Action;
use cosmic::Task;
use cosmic::widget::toaster;

use super::CosmicViewer;
use crate::fl;
use crate::message::{AiFeature, AiMessage, LiveTextMessage, ViewerMessage};
use viewer_canvas::ToolKind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiSwitches {
    /// Live Text (Lishkara's `ocr` feature).
    pub ocr: bool,
    /// Enhance's AI edits (Lishkara's `enhance` feature).
    pub enhance: bool,
    /// When the settings file was read: it's read again when it changes.
    stamp: Option<SystemTime>,
}

impl AiSwitches {
    pub fn load() -> Self {
        let path = config_path();
        let stamp = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let (ai, ocr, enhance) = parse(&text);
        Self {
            ocr: ai && ocr,
            enhance: ai && enhance,
            stamp,
        }
    }

    /// Read the file again if it changed; whether a switch changed.
    fn refresh(&mut self) -> bool {
        let stamp = std::fs::metadata(config_path())
            .and_then(|m| m.modified())
            .ok();
        if stamp == self.stamp {
            return false;
        }
        let new = Self::load();
        let changed = new.ocr != self.ocr || new.enhance != self.enhance;
        *self = new;
        changed
    }
}

/// `$LISHKARA_CONFIG`, or `lishkara/lishkara.toml` in the config folder.
fn config_path() -> PathBuf {
    if let Some(path) = std::env::var_os("LISHKARA_CONFIG") {
        return path.into();
    }
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_default()
        .join("lishkara/lishkara.toml")
}

/// `[intelligence] enabled`, `[features] ocr` and `[features] enhance`; each
/// is on unless the file says otherwise (Lishkara's defaults).
fn parse(text: &str) -> (bool, bool, bool) {
    let (mut ai, mut ocr, mut enhance) = (true, true, true);
    let mut section = String::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name.trim().to_string();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = match value.trim() {
            "true" => true,
            "false" => false,
            _ => continue,
        };
        match (section.as_str(), key.trim()) {
            ("intelligence", "enabled") => ai = value,
            ("features", "ocr") => ocr = value,
            ("features", "enhance") => enhance = value,
            _ => {}
        }
    }
    (ai, ocr, enhance)
}

/// `lishkara-settings`, next to `lishkaractl` or in PATH.
fn settings_program() -> Option<PathBuf> {
    let next_to = super::live_text::find_program()
        .and_then(|p| p.parent().map(|d| d.join("lishkara-settings")));
    next_to.filter(|p| p.is_file()).or_else(|| {
        std::env::var_os("PATH").and_then(|path| {
            std::env::split_paths(&path)
                .map(|d| d.join("lishkara-settings"))
                .find(|p| p.is_file())
        })
    })
}

/// Whether Lishkara AI Settings can be opened.
pub fn has_settings() -> bool {
    settings_program().is_some()
}

impl CosmicViewer {
    pub(super) fn update_ai(&mut self, msg: AiMessage) -> Task<Action<ViewerMessage>> {
        match msg {
            AiMessage::Check => {
                if !self.ai.refresh() {
                    return Task::none();
                }
                if !self.ai.ocr {
                    // Live Text off: put away what it showed. Its words are
                    // read again when it's turned back on.
                    let task = if self.viewport.active_tool() == Some(ToolKind::LiveText) {
                        self.update_live_text(LiveTextMessage::Done)
                    } else {
                        Task::none()
                    };
                    if self.live_text_tool().is_some() {
                        self.viewport.set_preview(None);
                    }
                    self.forget_live_text();
                    return task;
                }
            }
            AiMessage::Off(feature) => {
                self.enhance.popup = false;
                let text = match feature {
                    AiFeature::LiveText => fl!("ai-off-live-text"),
                    AiFeature::Enhance => fl!("ai-off-enhance"),
                };
                let mut toast = toaster::Toast::new(text).duration(toaster::Duration::Long);
                if has_settings() {
                    toast = toast.action(fl!("ai-settings"), |_| {
                        ViewerMessage::Ai(AiMessage::OpenSettings)
                    });
                }
                return self.toasts.push(toast).map(Action::App);
            }
            AiMessage::OpenSettings => {
                self.enhance.popup = false;
                if let Some(program) = settings_program()
                    && let Ok(mut child) = Command::new(program)
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                {
                    std::thread::spawn(move || child.wait());
                }
            }
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn reads_the_switches() {
        assert_eq!(parse(""), (true, true, true));
        let text = "[intelligence]\nenabled = true # on\n\n[features]\nocr = false\nenhance = true\n[clipboard]\nocr = true\n";
        assert_eq!(parse(text), (true, false, true));
        assert_eq!(
            parse("[intelligence]\nenabled=false\n"),
            (false, true, true)
        );
    }
}
