// SPDX-License-Identifier: GPL-3.0-only
//! Object eraser (Lishkara): Enhance → Erase objects. Paint over what to
//! remove (it shows in translucent red), then Erase: it is filled in with
//! what would plausibly be behind it, by MI-GAN through
//! `lishkaractl enhance erase`. The result is an ordinary edit, like the
//! other enhances (Compare, undo, Save).

use super::CosmicViewer;
use crate::{
    fl,
    message::{EnhanceKind, EnhanceMessage, EraseMessage, ViewerMessage},
};
use cosmic::{
    Action, Element, Task,
    iced::Alignment,
    widget::{Row, button, icon, slider, text},
};
use viewer_canvas::ToolKind;
use viewer_toolbar::{ItemPriority, ToolbarItem, ToolbarMode, responsive_toolbar};
use viewer_tools::erase_brush::EraseBrush;

/// Brush sizes, as a share of the picture's long side.
const MIN_BRUSH: f32 = 0.008;
const MAX_BRUSH: f32 = 0.12;
pub(super) const DEFAULT_BRUSH: f32 = 0.035;

impl CosmicViewer {
    fn erase_brush(&self) -> Option<&EraseBrush> {
        self.viewport
            .preview_ref()?
            .as_any()
            .downcast_ref::<EraseBrush>()
    }

    fn erase_brush_mut(&mut self) -> Option<&mut EraseBrush> {
        self.viewport
            .preview_mut()?
            .as_any_mut()
            .downcast_mut::<EraseBrush>()
    }

    /// The picture's long side, in pixels.
    fn long_side(&self) -> f32 {
        self.viewport
            .image_size()
            .map_or(1000.0, |s| s.width.max(s.height))
    }

    /// Ctrl+Z while painting takes back the last stroke, not the last edit.
    pub(super) fn erase_undo_stroke(&mut self) -> bool {
        if self.viewport.active_tool() != Some(ToolKind::Erase) {
            return false;
        }
        if let Some(brush) = self.erase_brush_mut() {
            brush.undo_stroke();
        }
        true
    }

    pub(super) fn build_erase_toolbar(&self) -> Element<'_, ViewerMessage> {
        let mode = if self.core.is_condensed() {
            ToolbarMode::Compact
        } else {
            ToolbarMode::Full
        };
        let painted = self.erase_brush().is_some_and(|b| !b.is_empty());
        let size = Row::new()
            .push(icon::from_name("lishkara-brush-symbolic").size(16).icon())
            .push(
                slider(MIN_BRUSH..=MAX_BRUSH, self.enhance.brush, |v| {
                    ViewerMessage::Erase(EraseMessage::Size(v))
                })
                .step(0.002_f32)
                .width(120.0),
            )
            .spacing(8)
            .align_y(Alignment::Center);
        responsive_toolbar(mode)
            .start(ToolbarItem::new(
                button::icon(icon::from_name("edit-undo-symbolic").handle())
                    .tooltip(fl!("erase-undo-stroke"))
                    .on_press_maybe(
                        painted.then_some(ViewerMessage::Erase(EraseMessage::UndoStroke)),
                    ),
            ))
            .start(ToolbarItem::new(size))
            .center(ToolbarItem::new(text::body(fl!("erase-hint"))))
            .end(ToolbarItem::new(
                button::standard(fl!("erase-cancel"))
                    .on_press(ViewerMessage::Erase(EraseMessage::Cancel)),
            ))
            .end(
                ToolbarItem::new(
                    button::suggested(fl!("erase-go"))
                        .on_press_maybe(painted.then_some(ViewerMessage::Erase(EraseMessage::Go))),
                )
                .priority(ItemPriority::Essential),
            )
            .view()
    }

    pub(super) fn update_erase(&mut self, msg: EraseMessage) -> Task<Action<ViewerMessage>> {
        let active = self.viewport.active_tool() == Some(ToolKind::Erase);
        match msg {
            EraseMessage::Start => {
                self.enhance.popup = false;
                if self.viewport.active_tool().is_some() || self.enhance.running.is_some() {
                    return Task::none();
                }
                self.viewport.set_active_tool(Some(ToolKind::Erase));
                let width = self.enhance.brush * self.long_side();
                self.viewport
                    .set_preview(Some(Box::new(EraseBrush::new(width))));
            }
            EraseMessage::Size(share) => {
                self.enhance.brush = share;
                let width = share * self.long_side();
                if let Some(brush) = self.erase_brush_mut() {
                    brush.set_width(width);
                }
            }
            EraseMessage::UndoStroke => {
                if let Some(brush) = self.erase_brush_mut() {
                    brush.undo_stroke();
                }
            }
            EraseMessage::Cancel => {
                if active {
                    self.viewport.set_preview(None);
                    self.viewport.set_active_tool(None);
                }
            }
            EraseMessage::Go => {
                let Some(size) = self.viewport.image_size() else {
                    return Task::none();
                };
                // reason: image sizes are whole numbers.
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let (w, h) = (size.width as u32, size.height as u32);
                let Some(mask) = self
                    .erase_brush()
                    .filter(|b| !b.is_empty())
                    .map(|b| b.mask(w, h))
                else {
                    return Task::none();
                };
                self.viewport.set_preview(None);
                self.viewport.set_active_tool(None);
                self.enhance.erase_mask = Some(mask);
                return self.update_enhance(EnhanceMessage::Run(EnhanceKind::Erase));
            }
        }
        Task::none()
    }
}
