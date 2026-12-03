// SPDX-License-Identifier: GPL-3.0-only
//! Object eraser brush (Lishkara): paint over what to remove. The strokes
//! are only an overlay; [`EraseBrush::mask`] turns them into the mask the
//! eraser fills in.

use std::any::Any;

use crate::{
    ToolOperation,
    renderer::{build_path, stroke_on_image},
};
use cosmic::{
    Renderer,
    iced::{
        Color, Point, Size, mouse,
        widget::canvas::{Fill, Frame, LineCap, LineJoin, Path, Stroke},
    },
};
use image::{DynamicImage, GrayImage};
use tiny_skia::LineCap as SkiaLineCap;

/// Translucent red, as phones show what will be erased.
const PAINT: Color = Color::from_rgba(1.0, 0.18, 0.25, 0.5);

#[derive(Debug, Clone, Default)]
pub struct EraseBrush {
    /// Each stroke's points, in image pixels.
    strokes: Vec<Vec<Point>>,
    /// Brush width in image pixels.
    width: f32,
}

impl EraseBrush {
    #[must_use]
    pub const fn new(width: f32) -> Self {
        Self {
            strokes: Vec::new(),
            width,
        }
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.strokes.is_empty()
    }

    #[must_use]
    pub const fn width(&self) -> f32 {
        self.width
    }

    /// The width of strokes painted from now on.
    pub const fn set_width(&mut self, width: f32) {
        self.width = width;
    }

    /// Take back the last stroke.
    pub fn undo_stroke(&mut self) {
        self.strokes.pop();
    }

    pub fn clear(&mut self) {
        self.strokes.clear();
    }

    /// The painted area, `size` big: white where painted, black elsewhere.
    #[must_use]
    pub fn mask(&self, width: u32, height: u32) -> GrayImage {
        let mut canvas = DynamicImage::new_rgba8(width, height);
        for stroke in &self.strokes {
            let Some(first) = stroke.first() else {
                continue;
            };
            let Some(path) = build_path(|b| {
                b.move_to(first.x, first.y);
                // A dab (a click without dragging) still needs a segment.
                b.line_to(first.x + 0.01, first.y);
                for p in &stroke[1..] {
                    b.line_to(p.x, p.y);
                }
            }) else {
                continue;
            };
            stroke_on_image(
                &mut canvas,
                &path,
                Color::WHITE,
                self.width,
                SkiaLineCap::Round,
            );
        }
        // Transparent black where unpainted, white where painted.
        canvas.into_luma8()
    }
}

impl ToolOperation for EraseBrush {
    fn draw(&self, frame: &mut Frame<Renderer>, _image_size: Size, scale: f32, _: bool) {
        for stroke in &self.strokes {
            match stroke.as_slice() {
                [] => {}
                [only] => frame.fill(&Path::circle(*only, self.width / 2.0), Fill::from(PAINT)),
                [first, rest @ ..] => {
                    let path = Path::new(|b| {
                        b.move_to(*first);
                        for p in rest {
                            b.line_to(*p);
                        }
                    });
                    frame.stroke(
                        &path,
                        Stroke::default()
                            .with_color(PAINT)
                            .with_width(self.width * scale)
                            .with_line_cap(LineCap::Round)
                            .with_line_join(LineJoin::Round),
                    );
                }
            }
        }
    }

    fn apply(&self, _image: &mut DynamicImage) {
        // Only shows what will be erased.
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

    fn on_press(&mut self, point: Point, _image_size: Size) -> mouse::Interaction {
        self.strokes.push(vec![point]);
        mouse::Interaction::Crosshair
    }

    fn on_drag(&mut self, point: Point, _image_size: Size) {
        if let Some(stroke) = self.strokes.last_mut() {
            stroke.push(point);
        }
    }

    fn on_release(&mut self, _point: Point, _image_size: Size) {}

    fn cursor_at(&self, _point: Point) -> mouse::Interaction {
        mouse::Interaction::Crosshair
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mask_covers_the_strokes() {
        let mut brush = EraseBrush::new(10.0);
        brush.on_press(Point::new(10.0, 20.0), Size::new(100.0, 50.0));
        brush.on_drag(Point::new(60.0, 20.0), Size::new(100.0, 50.0));
        brush.on_press(Point::new(90.0, 40.0), Size::new(100.0, 50.0));
        let mask = brush.mask(100, 50);
        assert_eq!(mask.get_pixel(35, 20).0[0], 255, "along the stroke");
        assert_eq!(mask.get_pixel(90, 40).0[0], 255, "a dab");
        assert_eq!(mask.get_pixel(35, 40).0[0], 0, "away from it");
        brush.undo_stroke();
        assert_eq!(brush.mask(100, 50).get_pixel(90, 40).0[0], 0);
    }
}
