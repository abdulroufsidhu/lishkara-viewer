// SPDX-License-Identifier: GPL-3.0-only

//! Live Text: select and copy the text in an image.
//!
//! The words and where they are come from Lishkara's on-device text
//! recognition (`lishkaractl words`); this tool only shows them over the
//! image and lets you drag across them, like selecting text in a document.
//! It never changes the pixels.
//!
//! It works two ways: quietly, over every image (the text is lightly tinted
//! and a drag that starts on a word selects; any other drag still pans), and
//! as the focused Live Text mode, which dims the picture so the text stands
//! out.

use crate::ToolOperation;
use cosmic::{
    Renderer,
    iced::{
        Color, Point, Rectangle, Size, mouse,
        widget::canvas::{Fill, Frame, Path},
    },
};
use image::DynamicImage;
use std::any::Any;

/// One recognized word, in image pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub rect: Rectangle,
    /// Index of its line, in reading order.
    pub line: u32,
    pub text: String,
}

/// The Live Text selection shown over the image.
#[derive(Debug, Clone, Default)]
pub struct LiveText {
    words: Vec<Word>,
    /// Where the selection started and where it ends now (word indices).
    anchor: Option<usize>,
    focus: Option<usize>,
    /// The focused mode: the picture is dimmed.
    focused: bool,
}

impl LiveText {
    #[must_use]
    pub const fn new(words: Vec<Word>) -> Self {
        Self {
            words,
            anchor: None,
            focus: None,
            focused: false,
        }
    }

    /// The focused Live Text mode: dim the picture so the text stands out.
    #[must_use]
    pub const fn focused(mut self) -> Self {
        self.focused = true;
        self
    }

    pub const fn clear_selection(&mut self) {
        self.anchor = None;
        self.focus = None;
    }

    /// Read `lishkaractl words` output: one word per line,
    /// `x  y  width  height  line  text`, separated by tabs.
    #[must_use]
    pub fn parse(output: &str) -> Vec<Word> {
        output
            .lines()
            .filter_map(|row| {
                let mut fields = row.splitn(6, '\t');
                let mut num = || fields.next()?.trim().parse::<f32>().ok();
                let (x, y, width, height, line) = (num()?, num()?, num()?, num()?, num()?);
                let text = fields.next()?.trim().to_string();
                (!text.is_empty() && width > 0.0 && height > 0.0).then(|| Word {
                    rect: Rectangle::new(Point::new(x, y), Size::new(width, height)),
                    // reason: line numbers are small non-negative integers.
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    line: line as u32,
                    text,
                })
            })
            .collect()
    }

    #[must_use]
    pub const fn word_count(&self) -> usize {
        self.words.len()
    }

    #[must_use]
    pub const fn has_selection(&self) -> bool {
        self.anchor.is_some()
    }

    pub const fn select_all(&mut self) {
        if !self.words.is_empty() {
            self.anchor = Some(0);
            self.focus = Some(self.words.len() - 1);
        }
    }

    /// The selected words, as text: spaces between words, a new line
    /// between lines.
    #[must_use]
    pub fn selected_text(&self) -> String {
        let Some((first, last)) = self.range() else {
            return String::new();
        };
        let mut out = String::new();
        let mut line = None;
        for word in &self.words[first..=last] {
            match line {
                Some(l) if l == word.line => out.push(' '),
                Some(_) => out.push('\n'),
                None => {}
            }
            out.push_str(&word.text);
            line = Some(word.line);
        }
        out
    }

    fn range(&self) -> Option<(usize, usize)> {
        let (a, f) = (self.anchor?, self.focus?);
        Some((a.min(f), a.max(f)))
    }

    /// The word under `point`.
    fn word_at(&self, point: Point) -> Option<usize> {
        self.words.iter().position(|w| grow(w.rect, 2.0).contains(point))
    }

    /// The word under `point`, or else the closest one (so a drag that
    /// slips between words or past the end of a line keeps selecting).
    fn nearest(&self, point: Point) -> Option<usize> {
        self.word_at(point).or_else(|| {
            self.words
                .iter()
                .enumerate()
                .map(|(i, w)| (i, distance(w.rect, point)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i)
        })
    }
}

fn grow(r: Rectangle, by: f32) -> Rectangle {
    Rectangle::new(
        Point::new(r.x - by, r.y - by),
        Size::new(by.mul_add(2.0, r.width), by.mul_add(2.0, r.height)),
    )
}

/// Distance from `p` to the rectangle; vertical distance counts more, so the
/// closest word is on the line you're pointing at.
fn distance(r: Rectangle, p: Point) -> f32 {
    let dx = (r.x - p.x).max(p.x - (r.x + r.width)).max(0.0);
    let dy = (r.y - p.y).max(p.y - (r.y + r.height)).max(0.0);
    dx.hypot(dy * 3.0)
}

impl ToolOperation for LiveText {
    fn draw(&self, frame: &mut Frame<Renderer>, image_size: Size, scale: f32, _selected: bool) {
        if self.focused {
            // Dim the picture a little so the words stand out, as phones do.
            frame.fill_rectangle(
                Point::ORIGIN,
                image_size,
                Fill::from(Color::from_rgba(0.0, 0.0, 0.0, 0.25)),
            );
        }
        let accent: Color = cosmic::theme::active().cosmic().accent_color().into();
        let selected = self.range();
        let radius = 3.0 / scale.max(0.01);
        for (i, word) in self.words.iter().enumerate() {
            let is_selected = selected.is_some_and(|(a, b)| (a..=b).contains(&i));
            let color = if is_selected {
                Color { a: 0.45, ..accent }
            } else if self.focused {
                Color::from_rgba(1.0, 1.0, 1.0, 0.22)
            } else {
                Color { a: 0.14, ..accent }
            };
            let r = grow(word.rect, 1.5);
            frame.fill(
                &Path::rounded_rectangle(r.position(), r.size(), radius.into()),
                Fill::from(color),
            );
        }
    }

    fn apply(&self, _image: &mut DynamicImage) {}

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
        // A press away from every word clears the selection.
        let hit = self.word_at(point);
        self.anchor = hit;
        self.focus = hit;
        mouse::Interaction::Text
    }

    fn on_drag(&mut self, point: Point, _image_size: Size) {
        if self.anchor.is_none() {
            self.anchor = self.nearest(point);
        }
        self.focus = self.nearest(point);
    }

    /// Only the words take presses; everywhere else the image pans as usual.
    fn hit_test(&self, point: Point, _selected: bool) -> bool {
        self.word_at(point).is_some()
    }

    fn cursor_at(&self, point: Point) -> mouse::Interaction {
        if self.word_at(point).is_some() {
            mouse::Interaction::Text
        } else {
            mouse::Interaction::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUTPUT: &str = "10\t10\t40\t12\t0\tHello\n\
                          55\t10\t50\t12\t0\tworld\n\
                          10\t30\t30\t12\t1\tSecond\n\
                          bad line\n\
                          50\t30\t30\t12\t1\tline\twith tab";

    #[test]
    fn reads_words() {
        let words = LiveText::parse(OUTPUT);
        assert_eq!(words.len(), 4);
        assert_eq!(words[0].text, "Hello");
        assert_eq!(words[2].line, 1);
        assert_eq!(words[3].text, "line\twith tab");
    }

    #[test]
    fn selects_across_lines() {
        let mut lt = LiveText::new(LiveText::parse(OUTPUT));
        assert!(!lt.has_selection());
        lt.on_press(Point::new(60.0, 15.0), Size::new(200.0, 50.0));
        lt.on_drag(Point::new(15.0, 35.0), Size::new(200.0, 50.0));
        assert_eq!(lt.selected_text(), "world\nSecond");
        lt.select_all();
        assert_eq!(lt.selected_text(), "Hello world\nSecond line\twith tab");
        // A press on nothing clears it.
        lt.on_press(Point::new(190.0, 48.0), Size::new(200.0, 50.0));
        assert!(!lt.has_selection());
        assert_eq!(lt.selected_text(), "");
    }

    #[test]
    fn drag_past_the_end_keeps_the_last_word() {
        let mut lt = LiveText::new(LiveText::parse(OUTPUT));
        lt.on_press(Point::new(12.0, 12.0), Size::new(200.0, 50.0));
        lt.on_drag(Point::new(150.0, 14.0), Size::new(200.0, 50.0));
        assert_eq!(lt.selected_text(), "Hello world");
    }
}
