//! Finds the tables in a file: which numbers stand under which months, and which words stand before them. What the
//! words mean is not decided here.

use serde::{Deserialize, Serialize};

use crate::grid::{Cell, Row, Sheet, has_letters};
use crate::month::Month;
use crate::words::{Heading, Measure, Scenario, Span, Unit};

/// What a number is about: budget or actual, and from which month to which.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Column {
    pub scenario: Scenario,
    pub start: Month,
    pub end: Month,
}

/// One number as it is shown, without its unit.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Amount {
    pub column: Column,
    pub shown: f64,
    /// The row of a sheet, or the height on a page.
    pub row: f32,
    /// The left edge of its cell.
    pub left: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub sheet: usize,
    /// Lines with the same number stand under the same headings.
    pub table: usize,
    pub label: String,
    /// The heading above a group of lines, such as "Costs".
    pub section: String,
    pub unit: Unit,
    pub amounts: Vec<Amount>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub month: Month,
    pub lines: Vec<Line>,
}

/// The first month of the financial year, and the month of the report if the person knows it.
#[derive(Debug, Clone, Copy)]
pub struct Setting {
    pub month: Option<Month>,
    pub first: i32,
}

/// `None` if no month can be found in the file or in its name.
pub fn read(file: &str, sheets: &[Sheet], setting: Setting) -> Option<Reading> {
    let month = setting.month.or_else(|| Heading::read(file).named_month()).or_else(|| month_of(sheets))?;
    let mut lines = Vec::new();
    let mut tables = 0;
    // The unit is often written once, on the first sheet or at the top of each.
    let unit = sheets.iter().filter(|s| !s.hidden).map(top_unit).fold(Unit::default(), Unit::or);
    for (at, sheet) in sheets.iter().enumerate().filter(|(_, sheet)| !sheet.hidden) {
        if sheet.paper.is_some() {
            lines.append(
                &mut Page { sheet: at, rows: &sheet.rows, months: Months::of(month, setting.first) }
                    .lines(&mut tables),
            );
            continue;
        }
        let turned = if months_go_down(sheet) { Some(turn(sheet)) } else { None };
        let rows = turned.as_ref().unwrap_or(&sheet.rows);
        let title = Heading::read(&sheet.name);
        let months = Months::of(month, setting.first);
        let walk = Walk { sheet: at, rows, months, unit: top_unit(sheet).or(unit), title, heads: vec![] };
        let mut found = walk.lines(&mut tables);
        if turned.is_some() {
            for amount in found.iter_mut().flat_map(|line: &mut Line| &mut line.amounts) {
                (amount.row, amount.left) = (amount.left + 1.0, amount.row - 1.0);
            }
        }
        lines.append(&mut found);
    }
    Some(Reading { month, lines })
}

/// The month in the title. If there is none, the last one with an actual number under it is taken by `read`.
fn month_of(sheets: &[Sheet]) -> Option<Month> {
    let shown = || sheets.iter().filter(|s| !s.hidden);
    let titles = shown().flat_map(|s| s.rows.iter().take(6)).filter(|row| !row.cells.iter().any(ordinary));
    let titled = titles.filter(|row| row.cells.len() <= 2).flat_map(|row| &row.cells);
    titled
        .filter(|cell| !Heading::read(&cell.text).ignored)
        .find_map(|cell| Heading::read(&cell.text).named_month())
        .or_else(|| {
            // A row of months, of which only those until the report have numbers under them.
            shown()
                .flat_map(|sheet| {
                    sheet.rows.iter().enumerate().flat_map(move |(at, row)| {
                        row.cells.iter().filter_map(move |head| {
                            let heading = Heading::read(&head.text);
                            let below = sheet.rows[at + 1..].iter().take(3);
                            let filled =
                                below.flat_map(|r| &r.cells).any(|c| ordinary(c) && overlap(c, head));
                            let actual = matches!(heading.scenario, None | Some(Scenario::Actual));
                            (filled && actual && !heading.ignored).then(|| heading.named_month())?
                        })
                    })
                })
                .max()
        })
}

/// A number that is no year and no month in a heading.
fn ordinary(cell: &Cell) -> bool {
    cell.number.is_some()
        && !(cell.text.len() >= 4
            && cell.text.bytes().all(|b| b.is_ascii_digit())
            && Heading::read(&cell.text).says_when())
}

fn overlap(one: &Cell, other: &Cell) -> bool {
    one.left < other.right && other.left < one.right
}

/// The unit in the first rows of a sheet, such as "Belopp i tkr".
fn top_unit(sheet: &Sheet) -> Unit {
    let cells = sheet
        .rows
        .iter()
        .take(8)
        .flat_map(|row| &row.cells)
        .filter(|c| c.number.is_none() && c.text.len() < 80);
    cells.map(|c| money(&c.text)).fold(money(&sheet.name), Unit::or)
}

fn money(text: &str) -> Unit {
    Some(Unit::of(text)).filter(|u| u.measure == Some(Measure::Money)).unwrap_or_default()
}

/// Some reports have a row for each month, and a column for each number.
fn months_go_down(sheet: &Sheet) -> bool {
    let rows = sheet.rows.iter().filter(|row| row.cells.iter().any(ordinary));
    let (months, others): (Vec<&Row>, Vec<&Row>) =
        rows.partition(|row| Heading::read(&row.cells[0].text).month.is_some());
    sheet.paper.is_none() && months.len() > others.len()
}

fn turn(sheet: &Sheet) -> Vec<Row> {
    let mut rows = std::collections::BTreeMap::<i32, Vec<Cell>>::new();
    for row in &sheet.rows {
        for cell in &row.cells {
            let turned = Cell { left: row.place - 1.0, right: row.place, ..cell.clone() };
            rows.entry(cell.left as i32).or_default().push(turned);
        }
    }
    rows.into_iter().map(|(left, cells)| Row { place: left as f32 + 1.0, cells }).collect()
}

/// The label and the unit of a line, and its numbers.
type Part<'a> = (String, Unit, Vec<&'a Cell>);

/// "SEK 2.2bn distribution" is a sentence, and "Sales, SEK m" has a unit.
fn unit_in(label: &str) -> Unit {
    let unit = Unit::of(label);
    if label.contains(['(', ',', '%']) || unit.measure != Some(Measure::Money) {
        unit
    } else {
        Unit::default()
    }
}

/// Goes through the rows of a sheet from the top, and remembers the headings.
struct Walk<'a> {
    sheet: usize,
    rows: &'a [Row],
    months: Months,
    unit: Unit,
    /// What the name of the sheet and the titles say about all of its columns.
    title: Heading,
    heads: Vec<&'a Row>,
}

impl<'a> Walk<'a> {
    fn lines(mut self, tables: &mut usize) -> Vec<Line> {
        let mut lines: Vec<Line> = Vec::new();
        let mut section = String::new();
        let mut fresh = false; // no numbers yet under the newest headings
        for (at, row) in self.rows.iter().enumerate() {
            if row.cells.iter().any(ordinary) || self.years_as_numbers(row, fresh) {
                if fresh {
                    *tables += 1;
                    fresh = false;
                }
                for (label, unit, cells) in parts(row) {
                    let amounts = self.amounts(row, &cells);
                    if !amounts.is_empty() {
                        let shown = Unit {
                            scale: cells.iter().map(|c| c.scale).find(|s| *s > 1.0),
                            ..Unit::default()
                        };
                        let unit = unit.or(money(&section)).or(self.unit).or(shown);
                        let section = section.clone();
                        lines.push(Line { sheet: self.sheet, table: *tables, label, section, unit, amounts });
                    }
                }
                continue;
            }
            let label_end = self.first_number_after(at);
            let heading = |c: &Cell| {
                c.right > label_end && (Heading::read(&c.text).says_when() || Unit::alone(&c.text))
            };
            if row.cells.iter().any(heading) {
                if !fresh {
                    self.heads.clear();
                    fresh = true;
                }
                self.heads.push(row);
            } else if let Some(text) = row.cells.iter().find(|c| has_letters(&c.text)) {
                if lines.is_empty() {
                    let title = Heading::read(&text.text);
                    self.title.span = self.title.span.or(title.span);
                    self.title.from = self.title.from.or(title.from);
                }
                section = text.text.clone();
            }
        }
        lines
    }

    /// "Employees 2030 2025" has numbers that look like years, but it stands in the middle of a table, or under
    /// headings that already say which month it is.
    fn years_as_numbers(&self, row: &Row, fresh: bool) -> bool {
        let label = row.cells.first().is_some_and(|c| {
            has_letters(&c.text)
                && c.number.is_none()
                && !Heading::read(&c.text).says_when()
                && !Unit::alone(&c.text)
        });
        let known = |cell: &Cell| {
            let above = Heading::read(&self.heads_above(cell));
            !fresh || above.month.is_some() && above.year.is_some()
        };
        !self.heads.is_empty() && label && row.cells.iter().any(|c| c.number.is_some() && known(c))
    }

    /// Where the first number stands in the next row with numbers. Everything left of it are labels.
    fn first_number_after(&self, at: usize) -> f32 {
        let rows = self.rows[at + 1..].iter().take(12);
        rows.filter_map(|row| row.cells.iter().find(|c| ordinary(c)))
            .map(|c| c.left)
            .next()
            .unwrap_or(f32::MAX)
    }

    /// The text of the headings above a number, from the top.
    fn heads_above(&self, cell: &Cell) -> String {
        let mut texts = Vec::new();
        for (at, row) in self.heads.iter().enumerate() {
            // The heading of a block stands above its first column.
            let block = || {
                let row_at = self.rows.iter().position(|r| std::ptr::eq(r, *row))?;
                let label_end = self.first_number_after(row_at);
                row.cells.iter().rfind(|c| c.right <= cell.left && c.left >= label_end)
            };
            let last = at + 1 == self.heads.len();
            let found = row.cells.iter().find(|c| overlap(c, cell));
            texts.extend(found.or_else(|| if last { None } else { block() }).map(|c| c.text.as_str()));
        }
        texts.join(" ")
    }

    fn amounts(&self, row: &Row, cells: &[&Cell]) -> Vec<Amount> {
        let amount = |cell: &&Cell| {
            let heading = Heading::read(&self.heads_above(cell));
            // A list with one number in each row often has a title and no headings.
            let listed = cells.len() == 1 && !heading.says_when() && self.title.says_when();
            let heading = if listed { self.title } else { heading };
            let column = self.months.column(heading, self.title)?;
            Some(Amount { column, shown: cell.number?, row: row.place, left: cell.left })
        };
        cells.iter().filter(|c| !c.percent).filter_map(amount).collect()
    }
}

/// The parts of a row of a sheet, each with a label and the numbers after it. Two tables can stand side by side.
fn parts(row: &Row) -> Vec<Part<'_>> {
    let mut parts: Vec<(Vec<&Cell>, Vec<&Cell>)> = Vec::new();
    for cell in &row.cells {
        let first = parts.len() == 1;
        match (cell.number.is_some(), parts.last_mut()) {
            (true, Some((_, numbers))) => numbers.push(cell),
            (true, None) => parts.push((vec![], vec![cell])),
            (false, Some((labels, numbers))) if numbers.is_empty() => labels.push(cell),
            // The number of an account stands before the label.
            (false, Some((labels, numbers))) if first && labels.is_empty() && numbers.len() == 1 => {
                parts[0] = (vec![cell], vec![]);
            }
            (false, _) => parts.push((vec![cell], vec![])),
        }
    }
    let part = |(labels, numbers): (Vec<&Cell>, _)| {
        let label = labels.iter().filter(|c| has_letters(&c.text)).max_by_key(|c| c.text.len())?;
        Some((label.text.clone(), unit_in(&label.text), numbers))
    };
    parts.into_iter().filter(|(_, numbers)| !numbers.is_empty()).filter_map(part).collect()
}

/// A page has no columns, only places. Tables, text and charts can stand next to each other, so each number looks for
/// its own headings above it.
struct Page<'a> {
    sheet: usize,
    rows: &'a [Row],
    months: Months,
}

impl<'a> Page<'a> {
    fn lines(&self, tables: &mut usize) -> Vec<Line> {
        let mut lines = Vec::new();
        // "Belopp i tkr" at the top of the page is about all of its tables. A sentence with "SEK 5m" is not.
        let top = self.rows.iter().take(8).flat_map(|row| &row.cells).filter(|c| Unit::alone(&c.text));
        let page = top.map(|c| money(&c.text)).fold(Unit::default(), Unit::or);
        // The tables of the page, by the row of their headings and the left edge of their labels.
        let mut known: Vec<(usize, f32, usize)> = Vec::new();
        for (at, row) in self.rows.iter().enumerate() {
            for (label, left, numbers) in self.parts(at) {
                let mut amounts = Vec::new();
                let mut heads = None;
                for cell in numbers.iter().filter(|c| !c.percent) {
                    let Some((head, text)) = self.heads_above(at, cell) else { continue };
                    if let (Some(column), Some(shown)) =
                        (self.months.column(Heading::read(&text), Heading::default()), cell.number)
                    {
                        amounts.push(Amount { column, shown, row: row.place, left: cell.left });
                        heads.get_or_insert(head);
                    }
                }
                let Some(head) = heads else { continue };
                let table = match known.iter().find(|(h, l, _)| *h == head && (l - left).abs() < 30.0) {
                    Some(known) => known.2,
                    None => {
                        *tables += 1;
                        known.push((head, left, *tables));
                        *tables
                    }
                };
                let section = self.caption(head, left);
                let unit = unit_in(&label).or(money(&section)).or(page);
                lines.push(Line { sheet: self.sheet, table, label, section, unit, amounts });
            }
        }
        // Lines of two tables side by side come mixed.
        lines.sort_by_key(|line| line.table);
        lines
    }

    fn is_heading(cell: &Cell) -> bool {
        !ordinary(cell) && cell.text.len() <= 24 && Heading::read(&cell.text).says_when()
    }

    fn parts(&self, at: usize) -> Vec<(String, f32, Vec<&'a Cell>)> {
        let mut parts: Vec<(Option<&Cell>, Vec<&Cell>)> = Vec::new();
        for cell in &self.rows[at].cells {
            match parts.last_mut() {
                _ if Self::is_heading(cell) => parts.push((Some(cell), vec![])),
                Some((_, numbers)) if cell.number.is_some() => numbers.push(cell),
                None if cell.number.is_some() => parts.push((None, vec![cell])),
                _ => parts.push((Some(cell), vec![])),
            }
        }
        let part = |(label, numbers): (Option<&Cell>, Vec<&'a Cell>)| {
            let first = numbers.first()?;
            match label.filter(|c| has_letters(&c.text)) {
                Some(cell) if Self::is_heading(cell) => None,
                Some(cell) => Some((self.label_above(at, cell) + &cell.text, cell.left, numbers)),
                None => self.label_around(at, first).map(|(text, left)| (text, left, numbers)),
            }
        };
        parts.into_iter().filter_map(part).collect()
    }

    /// The first rows of a long label with its numbers on the last one, which starts with a small letter.
    fn label_above(&self, at: usize, cell: &Cell) -> String {
        let small = |cell: &Cell| cell.text.starts_with(char::is_lowercase);
        let above = self.rows[..at].last().filter(|row| self.rows[at].place - row.place < 14.0);
        let alone = above.filter(|row| !row.cells.iter().any(|c| c.number.is_some()));
        let start = alone.and_then(|row| row.cells.iter().find(|c| (c.left - cell.left).abs() < 12.0));
        match start.filter(|start| small(cell) && has_letters(&start.text)) {
            Some(start) => format!("{}{} ", self.label_above(at - 1, start), start.text),
            None => String::new(),
        }
    }

    /// A long label takes two rows, and its numbers can stand between them.
    fn label_around(&self, at: usize, number: &Cell) -> Option<(String, f32)> {
        let place = self.rows[at].place;
        let label = |row: &'a Row| {
            let label = row.cells.iter().rev().find(|c| c.right < number.left && has_letters(&c.text))?;
            let own_numbers =
                row.cells.iter().any(|c| ordinary(c) && c.left > label.left && c.left < number.right);
            (!own_numbers && number.left - label.right < 180.0).then_some(label)
        };
        let near = |row: &&Row| (row.place - place).abs() < 12.0;
        let above = self.rows[..at].iter().rev().take_while(near).find_map(label);
        let below = self.rows[at + 1..].iter().take_while(near).find_map(label);
        let below = below.filter(|b| above.is_none_or(|a| (a.left - b.left).abs() < 12.0));
        let text =
            [above, below].into_iter().flatten().map(|c| c.text.as_str()).collect::<Vec<_>>().join(" ");
        Some((text, above.or(below)?.left))
    }

    /// The text of the headings above a number, and the row of the lowest one.
    fn heads_above(&self, at: usize, cell: &Cell) -> Option<(usize, String)> {
        // "433" can end right of its heading. The longest number that ends at the same place shows the whole column.
        let near = &self.rows[at.saturating_sub(40)..self.rows.len().min(at + 40)];
        let same = near.iter().flat_map(|r| &r.cells).filter(|c| c.number.is_some());
        let left = same
            .filter(|c| (c.right - cell.right).abs() < 1.0 && ordinary(c))
            .fold(cell.left, |left, c| left.min(c.left));
        let over = |c: &&Cell| c.left < cell.right + 4.0 && left < c.right + 4.0;
        let middle = |c: &Cell| (c.left + c.right) / 2.0;
        let away = |c: &&Cell| (middle(c) - middle(cell)).abs();
        let headings = |row: usize| self.rows[row].cells.iter().filter(|c| Self::is_heading(c));
        let lowest = (0..at).rev().find(|&row| headings(row).any(|c| over(&c)))?;
        let own = headings(lowest).filter(over).min_by(|a, b| away(a).total_cmp(&away(b)))?;
        let mut texts = vec![own.text.as_str()];
        let mut place = self.rows[lowest].place;
        for row in (0..lowest).rev() {
            let near = place - self.rows[row].place < 18.0;
            // A year stands in the middle above its columns. In long tables, only the first headings have it.
            let whole = Heading::read(&texts.join(" "));
            let year = whole.year.is_some() || whole.year_before || whole.span == Some(Span::Months(12));
            let enough = year && (whole.month.is_some() || whole.span.is_some());
            if !near && year {
                break;
            }
            let nearest =
                || headings(row).min_by(|a, b| away(a).total_cmp(&away(b))).filter(|c| away(c) < 90.0);
            let Some(found) = headings(row).find(over).or_else(|| if enough { None } else { nearest() })
            else {
                continue;
            };
            if near {
                place = self.rows[row].place;
                texts.insert(0, &found.text);
            } else if Heading::read(&found.text).year.is_some() {
                texts.insert(0, &found.text);
                break;
            }
        }
        Some((lowest, texts.join(" ")))
    }

    /// The words before the headings, such as "Balance sheet items, EUR m".
    fn caption(&self, head: usize, left: f32) -> String {
        let from = (0..head)
            .rev()
            .take_while(|&row| self.rows[head].place - self.rows[row].place < 14.0)
            .last()
            .unwrap_or(head);
        let cells = (from..=head)
            .filter_map(|row| self.rows[row].cells.iter().find(|c| (c.left - left).abs() < 12.0));
        cells.map(|c| c.text.as_str()).collect::<Vec<_>>().join(" ")
    }
}

/// Turns headings into months. They seldom say everything, so the month of the report fills the gaps.
#[derive(Clone, Copy)]
struct Months {
    report: Month,
    first: i32,
}

impl Months {
    fn of(report: Month, first: i32) -> Self {
        Self { report, first }
    }

    fn column(&self, heading: Heading, title: Heading) -> Option<Column> {
        if heading.ignored || !heading.says_when() || heading.unit.measure == Some(Measure::Percent) {
            return None;
        }
        let scenario = heading.scenario.or(title.scenario).unwrap_or(Scenario::Actual);
        let start_of = |month: Month| month.year_start(self.first);
        let this_year = start_of(self.report);
        // The year in the name of a financial year is the one in which it ends.
        let year_end = this_year.plus(11).year();
        let mut base = self.report;
        if let Some(number) = heading.month {
            base = match heading.year {
                Some(year) => Month::new(year, number),
                // The month of that name in this financial year.
                None => this_year.plus((number - self.first).rem_euclid(12)),
            };
        } else if let Some(year) = heading.year {
            base = base.plus(12 * (year - year_end));
        }
        if heading.year_before {
            base = base.plus(-12);
        }
        let part = |from: i32, months: i32| {
            let start = start_of(base).plus(from);
            (start, start.plus(months - 1))
        };
        let from = heading.from.or(if heading.month.is_none() { title.from } else { None });
        let span = heading.span.or(if heading.month.is_none() { title.span } else { None });
        let (start, end) = match (span, from) {
            (_, Some(from)) if heading.span.is_none() || heading.from.is_some() => {
                (base.plus(-(heading.month.unwrap_or(base.number()) - from).rem_euclid(12)), base)
            }
            (Some(Span::Months(months)), _) => (base.plus(1 - months), base),
            (Some(Span::Quarter(quarter)), _) => part(3 * (quarter - 1), 3),
            (Some(Span::Half(half)), _) => part(6 * (half - 1), 6),
            (Some(Span::ToDate), _) => (start_of(base), base),
            (Some(Span::Year), _) => part(0, 12),
            // "2025" next to "2026" is a whole year if it is over.
            (None, _) if heading.month.is_none() && heading.year.is_some() => {
                let whole = scenario != Scenario::Actual || start_of(base) < this_year;
                if whole { part(0, 12) } else { (start_of(base), base) }
            }
            (None, _) => (base, base),
        };
        Some(Column { scenario, start, end })
    }
}
