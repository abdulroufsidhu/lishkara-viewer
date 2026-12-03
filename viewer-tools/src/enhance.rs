// SPDX-License-Identifier: GPL-3.0-only

//! Enhance (Lishkara): the picture improved on this computer, by
//! `lishkaractl enhance` (auto-fix, or AI upscaling).
//!
//! Like rotate and crop, it changes the pixels, so the viewer bakes it into
//! the working image; this operation keeps the result so undo, redo and
//! rebuilding the image work as for the other edits.

use crate::ToolOperation;
use cosmic::{Renderer, iced::Size, iced::widget::canvas::Frame};
use image::DynamicImage;
use std::{any::Any, fmt, sync::Arc};

#[derive(Clone)]
pub struct EnhanceOperation {
    before: Arc<DynamicImage>,
    result: Arc<DynamicImage>,
}

impl EnhanceOperation {
    #[must_use]
    pub fn new(before: DynamicImage, result: DynamicImage) -> Self {
        Self {
            before: Arc::new(before),
            result: Arc::new(result),
        }
    }

    /// The picture as it was before (for Compare).
    #[must_use]
    pub fn before(&self) -> &DynamicImage {
        &self.before
    }

    /// The enhanced picture (it replaces whatever came before it).
    #[must_use]
    pub fn result(&self) -> &DynamicImage {
        &self.result
    }
}

impl fmt::Debug for EnhanceOperation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The pictures themselves are too big to print: their sizes.
        let size = |i: &DynamicImage| (i.width(), i.height());
        f.debug_struct("EnhanceOperation")
            .field("before", &size(&self.before))
            .field("result", &size(&self.result))
            .finish()
    }
}

impl ToolOperation for EnhanceOperation {
    fn draw(&self, _frame: &mut Frame<Renderer>, _image_size: Size, _scale: f32, _: bool) {}

    fn apply(&self, image: &mut DynamicImage) {
        image.clone_from(&self.result);
    }

    fn commit(&self) -> Option<Box<dyn ToolOperation>> {
        None
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
