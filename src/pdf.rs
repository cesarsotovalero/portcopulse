//! The text of a PDF file as rows of cells. A wide gap between two letters ends a cell.

use anyhow::{Result, anyhow, ensure};
use hayro_interpret::font::{Glyph, GlyphRun};
use hayro_interpret::hayro_cmap::BfString;
use hayro_interpret::hayro_syntax::Pdf;
use hayro_interpret::kurbo::{BezPath, Point, Rect};
use hayro_interpret::util::TransformExt;
use hayro_interpret::{
    BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps, InterpreterCache,
    InterpreterSettings, SoftMask, interpret_page,
};

use crate::grid::{Cell, Row, Sheet, numbers};

struct Letter {
    text: String,
    left: f32,
    right: f32,
    y: f32,
    size: f32,
}

#[derive(Default)]
struct Letters(Vec<Letter>);

impl Device<'_> for Letters {
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, '_>, props: DrawProps<'_>, _: &DrawMode) {
        for glyph in run.glyphs() {
            let place = props.transform * glyph.transform();
            let [a, b, _, d, ..] = place.as_coeffs();
            if b.abs() > a.abs() {
                continue; // text along the edge of the page
            }
            let width = match &**glyph {
                Glyph::Outline(g) => g.advance_width(),
                Glyph::Type3(g) => g.advance_width(),
            };
            let start = place * Point::ZERO;
            let end = place * Point::new(f64::from(width.unwrap_or(500.0)), 0.0);
            let text = match glyph.as_unicode() {
                Some(BfString::Char(c)) => c.to_string(),
                Some(BfString::String(text)) => text,
                // Many fonts without a table of letters keep the usual order, where the space is number 3.
                None => match glyph.char_code() {
                    code @ 3..=97 => char::from(code as u8 + 29).to_string(),
                    _ => char::REPLACEMENT_CHARACTER.to_string(),
                },
            };
            self.0.push(Letter {
                text,
                left: start.x as f32,
                right: end.x as f32,
                y: start.y as f32,
                size: (d.abs() * 1000.0) as f32,
            });
        }
    }
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'_>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'_>>, _: BlendMode, _: bool, _: bool) {}
    fn draw_image(&mut self, _: Image<'_, '_>, _: ImageDrawProps<'_>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

pub fn read(data: &[u8]) -> Result<Vec<Sheet>> {
    let pdf = Pdf::new(data.to_vec()).map_err(|e| anyhow!("this PDF file can't be read: {e:?}"))?;
    ensure!(!pdf.pages().is_empty(), "the PDF file has no pages");
    let cache = InterpreterCache::new();
    let mut sheets = Vec::new();
    for (number, page) in pdf.pages().iter().enumerate() {
        let (width, height) = page.render_dimensions();
        let area = Rect::new(0.0, 0.0, f64::from(width), f64::from(height));
        let start = page.initial_transform(true).to_kurbo();
        let mut context = Context::new(start, area, &cache, pdf.xref(), InterpreterSettings::default());
        let mut letters = Letters::default();
        interpret_page(page, &mut context, &mut letters);
        let mut rows = rows(letters.0);
        numbers(&mut rows);
        sheets.push(Sheet {
            name: (number + 1).to_string(),
            hidden: false,
            paper: Some((width, height)),
            rows,
        });
    }
    Ok(sheets)
}

/// Letters on about the same height belong to one row.
fn rows(mut letters: Vec<Letter>) -> Vec<Row> {
    letters.sort_by(|a, b| a.y.total_cmp(&b.y));
    let mut lines: Vec<Vec<Letter>> = Vec::new();
    for letter in letters {
        match lines.last_mut() {
            Some(line) if letter.y - line[line.len() - 1].y < 0.35 * letter.size.max(4.0) => {
                line.push(letter)
            }
            _ => lines.push(vec![letter]),
        }
    }
    lines.into_iter().map(row).filter(|row| !row.cells.is_empty()).collect()
}

fn row(mut line: Vec<Letter>) -> Row {
    line.sort_by(|a, b| a.left.total_cmp(&b.left));
    let place = line.iter().max_by(|a, b| a.size.total_cmp(&b.size)).map_or(0.0, |l| l.y);
    // Some programs write a letter twice in nearly the same place to make it bold.
    line.dedup_by(|b, a| a.text == b.text && (a.left - b.left).abs() < 0.12 * a.size);
    let mut cells: Vec<Cell> = Vec::new();
    let mut gap = true;
    for letter in &line {
        let text: String = letter.text.chars().filter(|c| !c.is_control() && *c != '\u{ad}').collect();
        let text = text.replace('ﬁ', "fi").replace('ﬂ', "fl").replace('ﬀ', "ff");
        if text.trim().is_empty() {
            gap = true;
            continue;
        }
        match cells.last_mut() {
            Some(cell) if letter.left - cell.right < 0.6 * letter.size => {
                // Files often leave out the space itself.
                if gap && letter.left - cell.right > 0.05 * letter.size
                    || letter.left - cell.right > 0.18 * letter.size
                {
                    cell.text.push(' ');
                }
                cell.text += &text;
                cell.right = letter.right;
            }
            _ => cells.push(Cell {
                left: letter.left,
                right: letter.right,
                text,
                number: None,
                percent: false,
                scale: 1.0,
            }),
        }
        gap = false;
    }
    Row { place, cells }
}
