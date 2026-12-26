//! Workbooks and PDF files as rows of cells that know their place. Nothing here knows what a cell means.

use std::io::Cursor;

use anyhow::{Context, Result, bail, ensure};
use calamine::{Data, Reader, SheetVisible, Xls, Xlsb, Xlsx};
use serde::{Deserialize, Serialize};

use crate::month::Month;
use crate::pdf;
use crate::words::{Comma, number};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cell {
    /// The columns that the cell covers, counted from 0, or its place in points on a page.
    pub left: f32,
    pub right: f32,
    pub text: String,
    /// The number as the cell shows it.
    #[serde(skip)]
    pub number: Option<f64>,
    #[serde(skip)]
    pub percent: bool,
    /// 1000 if the format of the cell shows thousands.
    #[serde(skip)]
    pub scale: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Row {
    /// The row of the sheet, from 1, or the height on a page in points from the top.
    pub place: f32,
    pub cells: Vec<Cell>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sheet {
    /// The name of a sheet, or the number of a page.
    pub name: String,
    pub hidden: bool,
    /// Width and height of a page in points. A sheet has none.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub paper: Option<(f32, f32)>,
    pub rows: Vec<Row>,
}

/// Reads a workbook or a PDF file. The first bytes tell which one it is.
pub fn read(data: &[u8]) -> Result<Vec<Sheet>> {
    let sheets = match data {
        [b'%', b'P', b'D', b'F', ..] => pdf::read(data)?,
        // The options of a workbook in the newer format are in a file of their own inside of it.
        [b'P', b'K', ..] => match Xlsx::new(Cursor::new(data)) {
            Ok(book) => workbook(book)?,
            Err(_) => sheets(Xlsb::new(Cursor::new(data)).context("this workbook can't be read")?)?,
        },
        [0xd0, 0xcf, ..] => sheets(Xls::new(Cursor::new(data)).context("this workbook can't be read")?)?,
        _ => bail!("this is no workbook and no PDF file"),
    };
    ensure!(sheets.iter().any(|s| !s.rows.is_empty()), "the file has no text. A scan can't be read");
    Ok(sheets)
}

type File<'a> = Cursor<&'a [u8]>;

fn workbook(mut book: Xlsx<File>) -> Result<Vec<Sheet>> {
    let mut formats = std::collections::HashMap::new();
    let mut merged = std::collections::HashMap::new();
    for name in book.sheet_names() {
        if let Ok(styles) = book.worksheet_style(&name) {
            for (row, column, style) in
                styles.start().map(|s| (s, &styles)).into_iter().flat_map(|((r, c), s)| {
                    s.cells().map(move |(row, column, style)| (row + r, column + c, style))
                })
            {
                if let Some(format) = &style.number_format {
                    formats.insert((name.clone(), row, column), Shown::by(&format.format_code));
                }
            }
        }
        if let Ok(areas) = book.merge_cells_by_sheet_name(&name) {
            for area in areas {
                merged.insert((name.clone(), area.start.0, area.start.1), area.end.1);
            }
        }
    }
    let mut sheets = sheets(book)?;
    for sheet in &mut sheets {
        for row in &mut sheet.rows {
            for cell in &mut row.cells {
                let key = (sheet.name.clone(), row.place as u32 - 1, cell.left as u32);
                if let Some(last) = merged.get(&key) {
                    cell.right = *last as f32 + 1.0;
                }
                if let (Some(shown), Some(number)) = (formats.get(&key), cell.number) {
                    cell.percent = shown.percent;
                    cell.number = Some(number * if shown.percent { 100.0 } else { 1.0 } / shown.thousands);
                    cell.scale = shown.thousands;
                    cell.text = write(cell.number.unwrap_or_default(), cell.percent);
                }
            }
        }
    }
    Ok(sheets)
}

/// What the format of a cell does with its number.
struct Shown {
    percent: bool,
    /// "#,##0," shows thousands, and "#,##0,," millions, while the cell has the whole number.
    thousands: f64,
}

impl Shown {
    fn by(format: &str) -> Self {
        let first = format.split(';').next().unwrap_or_default();
        let digits = first.trim_end_matches(|c: char| !matches!(c, '0' | '#' | '?' | ','));
        let commas = digits.chars().rev().take_while(|&c| c == ',').count();
        Self { percent: first.contains('%'), thousands: 1000_f64.powi(commas as i32) }
    }
}

fn sheets<R: Reader<Cursor<T>>, T: AsRef<[u8]>>(mut book: R) -> Result<Vec<Sheet>>
where
    R::Error: std::error::Error + Send + Sync + 'static,
{
    let mut sheets = Vec::new();
    for info in book.sheets_metadata().to_vec() {
        let Ok(range) = book.worksheet_range(&info.name) else { continue }; // a chart
        let (top, left) = range.start().unwrap_or_default();
        let mut rows: Vec<Row> = range
            .rows()
            .enumerate()
            .map(|(at, row)| Row {
                place: (top as usize + at + 1) as f32,
                cells: row.iter().zip(left..).filter_map(|(data, column)| cell(data, column)).collect(),
            })
            .filter(|row| !row.cells.is_empty())
            .collect();
        numbers(&mut rows);
        sheets.push(Sheet {
            name: info.name,
            hidden: info.visible != SheetVisible::Visible,
            paper: None,
            rows,
        });
    }
    Ok(sheets)
}

fn cell(data: &Data, column: u32) -> Option<Cell> {
    let (text, number) = match data {
        Data::Empty | Data::Error(_) | Data::Bool(_) => return None,
        Data::Int(n) => (write(*n as f64, false), Some(*n as f64)),
        Data::Float(n) => (write(*n, false), Some(*n)),
        Data::DateTime(day) => {
            let (year, month, day, ..) = day.to_ymd_hms_milli();
            (format!("{}-{day:02}", Month::new(i32::from(year), i32::from(month))), None)
        }
        Data::String(text) | Data::DateTimeIso(text) | Data::DurationIso(text) => {
            (text.split_whitespace().collect::<Vec<_>>().join(" "), None)
        }
    };
    let left = column as f32;
    (!text.is_empty()).then_some(Cell { left, right: left + 1.0, text, number, percent: false, scale: 1.0 })
}

/// A number as the page shows it, with at most two decimals.
fn write(number: f64, percent: bool) -> String {
    let rounded = (number.abs() * 100.0).round() / 100.0;
    let whole = rounded.trunc() as u64;
    let mut text = whole.to_string();
    for at in (1..text.len()).rev().filter(|at| (text.len() - at).is_multiple_of(3)).collect::<Vec<_>>() {
        // Years and other small numbers stay as they are.
        if whole >= 10_000 {
            text.insert(at, '\u{a0}');
        }
    }
    let cents = ((rounded - rounded.trunc()) * 100.0).round() as u64;
    if cents > 0 {
        text += format!(".{cents:02}").trim_end_matches('0');
    }
    let sign = if number < 0.0 && rounded > 0.0 { "-" } else { "" };
    format!("{sign}{text}{}", if percent { " %" } else { "" })
}

/// "EBITA1)" has a note at the foot of the page.
fn without_note(text: &str) -> &str {
    let cut = text.strip_suffix(')').map(|t| t.trim_end_matches(|c: char| c.is_ascii_digit()));
    cut.filter(|cut| cut.len() + 1 < text.len() && has_letters(cut) && !text.contains('('))
        .map_or(text, str::trim_end)
}

pub fn has_letters(text: &str) -> bool {
    text.chars().filter(|c| c.is_alphabetic()).count() >= 2
}

/// Finds the numbers that are typed as text, and takes the notes off the words. If a comma always stands before three digits, it separates thousands.
pub fn numbers(rows: &mut [Row]) {
    let texts =
        || rows.iter().flat_map(|row| &row.cells).filter(|c| c.number.is_none()).map(|c| c.text.as_str());
    let with_comma: Vec<&str> =
        texts().filter(|t| t.contains(',') && number(t, Comma::Decimal).is_some()).collect();
    let group = |text: &&str| {
        text.trim_end_matches([')', '-', '%', ' ']).rsplit(',').next().is_some_and(|t| t.len() == 3)
    };
    let points = texts().any(|t| t.contains('.') && t.contains(',') && t.rfind('.') > t.rfind(','));
    let comma = if points || !with_comma.is_empty() && with_comma.iter().all(group) {
        Comma::Group
    } else {
        Comma::Decimal
    };
    for cell in rows.iter_mut().flat_map(|row| &mut row.cells) {
        if cell.number.is_none() {
            cell.text = without_note(&cell.text).to_owned();
            cell.number = number(&cell.text, comma);
            cell.percent = cell.number.is_some() && cell.text.contains('%');
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_for_people() {
        assert_eq!(write(1234567.891, false), "1\u{a0}234\u{a0}567.89");
        assert_eq!([write(2026.0, false), write(-0.5, false), write(24.3, true)], ["2026", "-0.5", "24.3 %"]);
        assert_eq!(write(-0.001, false), "0");
    }

    #[test]
    fn notes_are_no_part_of_a_word() {
        assert_eq!(
            ["EBITA1)", "Other 2)", "Sales (tkr)", "(12)", "USD m2)"].map(without_note),
            ["EBITA", "Other", "Sales (tkr)", "(12)", "USD m"]
        );
    }

    #[test]
    fn a_format_can_show_thousands() {
        assert_eq!(Shown::by("#,##0,").thousands, 1000.0);
        assert_eq!(Shown::by("#,##0.0,,\" m\"").thousands, 1e6);
        assert_eq!(Shown::by("#,##0;-#,##0").thousands, 1.0);
        assert!(Shown::by("0.0%").percent);
    }

    #[test]
    fn a_comma_before_three_digits() {
        let row = |texts: &[&str]| Row {
            place: 1.0,
            cells: texts
                .iter()
                .map(|t| Cell {
                    left: 0.0,
                    right: 1.0,
                    text: t.to_string(),
                    number: None,
                    percent: false,
                    scale: 1.0,
                })
                .collect(),
        };
        let mut english = [row(&["1,234", "12,500", "17"])];
        numbers(&mut english);
        assert_eq!(english[0].cells[0].number, Some(1234.0));
        let mut swedish = [row(&["1,234", "12,5"])];
        numbers(&mut swedish);
        assert_eq!(swedish[0].cells[0].number, Some(1.234));
    }
}
