//! Writes made-up monthly reports, each company in a layout of its own, together with what is really in them. So the
//! reader can be measured, and everybody can try it without a single real report.

use std::collections::BTreeMap;

use anyhow::Result;
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook, Worksheet};

use crate::metrics::Metric;
use crate::month::Month;
use crate::table::Column;
use crate::words::Scenario;

/// Numbers that look random and are the same every time.
pub struct Dice(pub u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// From 0 to 1.
    pub fn part(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1_u64 << 53) as f64
    }

    pub fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.part()
    }

    pub fn one<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        &of[(self.next() % of.len() as u64) as usize]
    }

    pub fn chance(&mut self, of: f64) -> bool {
        self.part() < of
    }
}

/// The yearly size of a company in 2024, in its currency.
#[derive(Clone)]
pub struct Plan {
    pub sales: f64,
    pub growth: f64,
    /// What each month from January has of an even month.
    pub season: [f64; 12],
    pub gross_margin: f64,
    pub personnel: f64,
    pub other_costs: f64,
    pub depreciation: f64,
    pub capex: f64,
    pub cash: f64,
    pub debt: f64,
    pub payback: f64,
    pub people: f64,
}

/// What happened in a month and was not in the plan.
#[derive(Clone, Copy)]
pub struct Twist {
    pub from: Month,
    pub sales: f64,
    pub gross_margin: f64,
    pub personnel: f64,
    pub other_costs: f64,
    /// A year, spread over the months.
    pub one_off: f64,
}

/// The real numbers of a company. Only the simple ones are kept, and the others are calculated from them.
pub struct Truth {
    first: Month,
    numbers: BTreeMap<(Metric, Scenario), Vec<f64>>,
    /// Costs that were found later: known from a month on, about an earlier month.
    pub late: Vec<(Month, Metric, Month, f64)>,
}

/// Net debt is not in every balance sheet, and these months before the first report are needed for last year.
const FIRST: Month = Month(2024 * 12);
const MONTHS: usize = 36;

impl Truth {
    pub fn new(plan: &Plan, twists: &[Twist], dice: &mut Dice) -> Self {
        let of = Metric::of;
        let mut numbers: BTreeMap<(Metric, Scenario), Vec<f64>> = BTreeMap::new();
        for scenario in [Scenario::Actual, Scenario::Budget] {
            let (mut cash, mut debt) = (plan.cash, plan.debt);
            let mut before = 0.0;
            let mut backlog = plan.sales / 5.0;
            for at in 0..MONTHS {
                let month = FIRST.plus(at as i32);
                let years = at as f64 / 12.0;
                let mut noise =
                    |size: f64| if scenario == Scenario::Actual { dice.between(-size, size) } else { 0.0 };
                let on = twists.iter().filter(|t| scenario == Scenario::Actual && month >= t.from);
                let twist = on.fold([0.0; 5], |sum, t| {
                    let new = [t.sales, t.gross_margin, t.personnel, t.other_costs, t.one_off];
                    std::array::from_fn(|i| sum[i] + new[i])
                });
                let season = plan.season[month.number() as usize - 1];
                let growth = (1.0 + plan.growth).powf(years);
                let costs = (1.0_f64 + plan.growth * 0.8).powf(years);
                let sales = plan.sales / 12.0 * season * growth * (1.0 + noise(0.025) + twist[0]);
                let direct = sales * (1.0 - plan.gross_margin - noise(0.004) - twist[1]);
                let one_off = twist[4] / 12.0 * (1.0 + noise(0.6));
                let personnel = plan.personnel / 12.0 * costs * (1.0 + noise(0.012) + twist[2]);
                let other = plan.other_costs / 12.0 * costs * (1.0 + noise(0.03) + twist[3]) + one_off;
                let income = plan.sales / 1500.0 * (1.0 + noise(0.5));
                let depreciation = plan.depreciation / 12.0 * costs;
                let interest = debt * 0.062 / 12.0;
                let tax =
                    0.206 * (sales - direct + income - personnel - other - depreciation - interest).max(0.0);
                let capex = plan.capex / 12.0 * (1.0 + noise(0.4));
                let (receivables, payables) = (sales * 1.4, direct * 1.1);
                let inventory = direct * 1.6;
                let working = receivables + inventory - payables;
                let change = if at == 0 { 0.0 } else { before - working };
                before = working;
                let flow = sales - direct + income - personnel - other - tax + change;
                debt -= plan.payback / 12.0;
                cash += flow - capex - interest - plan.payback / 12.0;
                let orders = sales * (1.02 + noise(0.12));
                backlog += orders - sales;
                let people = (plan.people * costs * (1.0 + twist[2] * 0.6)).round();
                let values = [
                    ("sales", sales),
                    ("direct_costs", direct),
                    ("personnel", personnel),
                    ("other_costs", other),
                    ("other_income", income),
                    ("one_off", one_off),
                    ("depreciation", depreciation),
                    ("interest", interest),
                    ("capex", capex),
                    ("working_capital_change", change),
                    ("operating_cash_flow", flow),
                    ("inventory", inventory),
                    ("receivables", receivables),
                    ("payables", payables),
                    ("cash", cash),
                    ("debt", debt),
                    ("orders", orders),
                    ("order_book", backlog),
                    ("employees", people),
                    ("energy", (sales / 60_000.0 * (1.0 + noise(0.05))).round()),
                    ("emissions", (sales / 900_000.0 * (1.0 + noise(0.08))).round()),
                    ("injuries", (people / 420.0 * 2.0 * (0.5 + noise(0.5))).round()),
                ];
                for (key, value) in values {
                    numbers.entry((of(key), scenario)).or_default().push(value);
                }
            }
        }
        Self { first: FIRST, numbers, late: vec![] }
    }

    /// A number as the company knew it in a month.
    pub fn get(&self, metric: Metric, column: Column, known: Month) -> f64 {
        if column.start < self.first || column.end >= self.first.plus(MONTHS as i32) {
            return f64::NAN;
        }
        if let Some(months) = self.numbers.get(&(metric, column.scenario)) {
            let at = |month: Month| (month.0 - self.first.0) as usize;
            if !metric.adds_up() {
                return months[at(column.end)];
            }
            let late = self.late.iter().filter(|(from, late, month, _)| {
                let inside = *month >= column.start && *month <= column.end;
                *late == metric && *from <= known && inside && column.scenario == Scenario::Actual
            });
            return months[at(column.start)..=at(column.end)].iter().sum::<f64>()
                + late.map(|l| l.3).sum::<f64>();
        }
        metric.parts().map(|(part, sign)| sign * self.get(part, column, known)).sum()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Swedish,
    English,
    Norwegian,
}

/// How the months stand in the sheets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// The month and the year to date, each with budget and last year.
    Compared,
    /// Only the year to date, with budget and last year.
    ToDate,
    /// All months of the year next to each other, and the budget on a sheet of its own.
    Across,
    /// One row for each month, and one column for each number.
    Down,
}

/// Where the unit is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitAt {
    Top,
    FirstSheet,
    /// The cells have whole kronor, and their format shows thousands.
    Format,
}

/// One line of a report.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub label: String,
    pub metric: Option<Metric>,
    /// The part of the metric that is in this line, if it is split over several.
    pub share: f64,
    /// Of the budget, the same part unless somebody planned it in another way.
    pub budget_share: f64,
    pub what: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Part,
    Sum,
    /// The metric divided by sales.
    Percent,
    /// A line of text without numbers.
    Heading,
    /// Added back, so written with a plus.
    AddedBack,
}

#[derive(Debug, Clone)]
pub struct Layout {
    pub language: Language,
    pub shape: Shape,
    pub unit: UnitAt,
    pub currency: &'static str,
    pub scale: f64,
    pub decimals: usize,
    /// Costs are written with a minus.
    pub minus: bool,
    /// Numbers are typed as text, such as "1 234" and "(56)".
    pub typed: bool,
    /// Two rows of headings, the upper one merged over its columns.
    pub merged: bool,
    /// The number of an account before each line.
    pub accounts: bool,
    /// A column with the difference to the budget.
    pub differences: bool,
    /// An old hidden sheet with other numbers.
    pub hidden: bool,
    pub year_starts: i32,
    pub sheets: Vec<(String, Vec<Item>)>,
}

impl Item {
    pub fn part(label: &str, key: &str) -> Self {
        Self {
            label: label.into(),
            metric: Some(Metric::of(key)),
            share: 1.0,
            budget_share: 1.0,
            what: Kind::Part,
        }
    }

    pub fn split(label: &str, key: &str, share: f64) -> Self {
        Self { share, budget_share: share, ..Self::part(label, key) }
    }

    pub fn sum(label: &str, key: &str) -> Self {
        Self { what: Kind::Sum, ..Self::part(label, key) }
    }

    pub fn percent(label: &str, key: &str) -> Self {
        Self { what: Kind::Percent, ..Self::part(label, key) }
    }

    pub fn added_back(label: &str, key: &str) -> Self {
        Self { what: Kind::AddedBack, ..Self::part(label, key) }
    }

    pub fn heading(label: &str) -> Self {
        Self { label: label.into(), metric: None, share: 1.0, budget_share: 1.0, what: Kind::Heading }
    }
}

const SHORT: [[&str; 12]; 3] = [
    ["jan", "feb", "mar", "apr", "maj", "jun", "jul", "aug", "sep", "okt", "nov", "dec"],
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"],
    ["jan", "feb", "mar", "apr", "mai", "jun", "jul", "aug", "sep", "okt", "nov", "des"],
];
const LONG: [&str; 12] = [
    "januari",
    "februari",
    "mars",
    "april",
    "maj",
    "juni",
    "juli",
    "augusti",
    "september",
    "oktober",
    "november",
    "december",
];

impl Layout {
    /// The columns of a report: what is above them, and what they are.
    fn columns(&self, month: Month) -> Vec<(String, String, Option<Column>)> {
        let start = month.year_start(self.year_starts);
        let short = |m: Month| {
            let name = SHORT[self.language as usize][m.number() as usize - 1];
            format!("{name}-{:02}", m.year() % 100)
        };
        let [actual, budget, last_year, to_date, difference] = match self.language {
            Language::Swedish => ["Utfall", "Budget", "Föreg. år", "Ack.", "Avvikelse"],
            Language::English => ["Actual", "Budget", "Last year", "YTD", "Variance"],
            Language::Norwegian => ["Faktisk", "Budsjett", "I fjor", "Hittil i år", "Avvik"],
        };
        let of = |scenario, start: Month, end: Month| Some(Column { scenario, start, end });
        let compared = |over: String, start: Month| {
            let mut columns = vec![
                (over.clone(), actual.to_owned(), of(Scenario::Actual, start, month)),
                (over.clone(), budget.to_owned(), of(Scenario::Budget, start, month)),
                (over.clone(), last_year.to_owned(), of(Scenario::Actual, start.plus(-12), month.plus(-12))),
            ];
            if self.differences {
                columns.insert(2, (over, difference.to_owned(), None));
            }
            columns
        };
        match self.shape {
            Shape::Compared => {
                [compared(short(month), month), compared(format!("{to_date} {}", short(month)), start)]
                    .concat()
            }
            Shape::ToDate => compared(format!("{to_date} {}", short(month)), start),
            Shape::Across | Shape::Down => (0..=month.0 - start.0)
                .map(|at| start.plus(at))
                .map(|m| (String::new(), short(m), of(Scenario::Actual, m, m)))
                .collect(),
        }
    }

    /// All columns with numbers that a report has.
    pub fn written(&self, month: Month) -> Vec<Column> {
        let columns = self.columns(month).into_iter().filter_map(|(_, _, column)| column);
        if self.shape != Shape::Across {
            return columns.collect();
        }
        let start = month.year_start(self.year_starts);
        let budget = |at| Column { scenario: Scenario::Budget, start: start.plus(at), end: start.plus(at) };
        columns.chain((0..12).map(budget)).collect()
    }

    /// The file of one month.
    pub fn write(&self, company: &str, truth: &Truth, month: Month) -> Result<Vec<u8>> {
        let mut book = Workbook::new();
        for (at, (name, items)) in self.sheets.iter().enumerate() {
            let sheet = book.add_worksheet();
            sheet.set_name(name)?;
            self.sheet(sheet, at == 0, company, items, truth, month, Scenario::Actual)?;
            if self.shape == Shape::Across && at == 0 {
                let sheet = book.add_worksheet();
                sheet.set_name(match self.language {
                    Language::Norwegian => "Budsjett",
                    _ => "Budget",
                })?;
                let end = month.year_start(self.year_starts).plus(11);
                self.sheet(sheet, false, company, items, truth, end, Scenario::Budget)?;
            }
        }
        if self.hidden {
            let sheet = book.add_worksheet();
            sheet.set_name("old")?;
            let before = month.plus(-1);
            self.sheet(sheet, false, company, &self.sheets[0].1, truth, before, Scenario::Actual)?;
            sheet.set_hidden(true);
        }
        Ok(book.save_to_buffer()?)
    }

    #[expect(clippy::too_many_arguments)]
    fn sheet(
        &self,
        sheet: &mut Worksheet,
        first: bool,
        company: &str,
        items: &[Item],
        truth: &Truth,
        month: Month,
        scenario: Scenario,
    ) -> Result<()> {
        let (plain, bold) = (Format::new(), Format::new().set_bold());
        let head = Format::new()
            .set_bold()
            .set_align(FormatAlign::Center)
            .set_background_color(Color::RGB(0xE7ECEF));
        let title = match self.language {
            Language::Swedish => {
                format!("Månadsrapport {} {}", LONG[month.number() as usize - 1], month.year())
            }
            Language::English => format!("Monthly report {}", month.name()),
            Language::Norwegian => {
                format!("Månedsrapport {}", SHORT[2][month.number() as usize - 1])
                    + &format!(" {}", month.year())
            }
        };
        sheet.write_with_format(0, 0, company, &Format::new().set_bold().set_font_size(14))?;
        // A budget is for the whole year, so its month would mislead.
        sheet.write(
            1,
            0,
            if scenario == Scenario::Budget { format!("Budget {}", month.year()) } else { title },
        )?;
        let unit = match (self.scale as i64, self.currency, self.language) {
            (1_000, "SEK", Language::Swedish) => "Belopp i tkr".to_owned(),
            (1_000_000, "SEK", Language::Swedish) => "Belopp i mkr".to_owned(),
            (1_000, currency, Language::Norwegian) => format!("Beløp i T{currency}"),
            (1_000, currency, _) => format!("{currency} '000"),
            (1_000_000, currency, _) => format!("{currency} m"),
            (_, currency, _) => currency.to_owned(),
        };
        if self.unit == UnitAt::Top || self.unit == UnitAt::FirstSheet && first {
            sheet.write(2, 0, unit)?;
        }
        let columns: Vec<_> = self
            .columns(month)
            .into_iter()
            .map(|(over, name, column)| {
                (
                    over,
                    name,
                    column.map(|c| if self.shape == Shape::Across { Column { scenario, ..c } } else { c }),
                )
            })
            .collect();
        let lead = u16::from(self.accounts);
        if self.shape == Shape::Down {
            for (at, (_, name, column)) in columns.iter().enumerate() {
                let row = 5 + at as u32;
                sheet.write(row, 0, name)?;
                for (place, item) in items.iter().filter(|i| i.what != Kind::Heading).enumerate() {
                    let place = place as u16 + 1;
                    sheet.write_with_format(4, place, &item.label, &head)?;
                    self.number(sheet, row, place, item, truth, column.expect("months have numbers"), month)?;
                }
            }
            sheet.set_column_width(0, 12)?;
            return Ok(());
        }
        let from = lead + 1;
        for (at, (over, name, _)) in columns.iter().enumerate() {
            let place = from + at as u16;
            if self.merged && !over.is_empty() {
                let width = columns.iter().filter(|(o, ..)| o == over).count() as u16;
                if at == 0 || columns[at - 1].0 != *over {
                    sheet.merge_range(3, place, 3, place + width - 1, over, &head)?;
                }
                sheet.write_with_format(4, place, name, &head)?;
            } else {
                sheet.write_with_format(4, place, format!("{over} {name}").trim(), &head)?;
            }
            sheet.set_column_width(place, 13)?;
        }
        sheet.set_column_width(lead, 44)?;
        let mut row = 5;
        for item in items {
            row += 1;
            let strong = matches!(item.what, Kind::Sum | Kind::Heading);
            sheet.write_with_format(row, lead, &item.label, if strong { &bold } else { &plain })?;
            if self.accounts && item.what == Kind::Part {
                sheet.write(row, 0, 3000 + 10 * row)?;
            }
            for (at, (_, _, column)) in columns.iter().enumerate() {
                let place = from + at as u16;
                match column {
                    Some(column) if item.what != Kind::Heading => {
                        self.number(sheet, row, place, item, truth, *column, month)?;
                    }
                    None if item.what != Kind::Heading => {
                        let actual = truth.get(
                            item.metric.expect("a metric"),
                            columns[at - 2].2.expect("actual"),
                            month,
                        );
                        let budget = truth.get(
                            item.metric.expect("a metric"),
                            columns[at - 1].2.expect("budget"),
                            month,
                        );
                        sheet.write((row, place).0, place, ((actual - budget) / self.scale).round())?;
                    }
                    _ => {}
                }
            }
        }
        sheet.set_freeze_panes(5, from)?;
        Ok(())
    }

    /// The number as it stands in the cell, in the unit of the report.
    pub fn shown(&self, item: &Item, truth: &Truth, column: Column, month: Month) -> f64 {
        let metric = item.metric.expect("a line with numbers has a metric");
        let share = if column.scenario == Scenario::Budget { item.budget_share } else { item.share };
        let amount = truth.get(metric, column, month) * share;
        if item.what == Kind::Percent {
            return amount / truth.get(Metric::of("sales"), column, month);
        }
        let cost = metric.get().cost && self.minus && item.what != Kind::AddedBack;
        let scale = if metric.is_money() { self.scale } else { 1.0 };
        let round = 10_f64.powi(if metric.is_money() { self.decimals as i32 } else { 0 });
        let shown = (amount / scale * round).round() / round;
        if cost { -shown } else { shown }
    }

    #[expect(clippy::too_many_arguments)]
    fn number(
        &self,
        sheet: &mut Worksheet,
        row: u32,
        place: u16,
        item: &Item,
        truth: &Truth,
        column: Column,
        month: Month,
    ) -> Result<()> {
        let shown = self.shown(item, truth, column, month);
        let mut format = Format::new();
        if item.what == Kind::Sum {
            format = format.set_bold().set_border_top(FormatBorder::Thin);
        }
        if item.what == Kind::Percent {
            sheet.write_with_format(row, place, shown, &format.set_num_format("0.0%"))?;
            return Ok(());
        }
        let money = item.metric.is_some_and(Metric::is_money);
        let decimals = if money { self.decimals } else { 0 };
        if self.typed {
            let plain = format!("{:.decimals$}", shown.abs());
            let (whole, rest) = plain.split_once('.').map_or((plain.as_str(), None), |(w, r)| (w, Some(r)));
            let mut text = String::new();
            for (at, digit) in whole.chars().enumerate() {
                if at > 0 && (whole.len() - at) % 3 == 0 {
                    text.push('\u{a0}');
                }
                text.push(digit);
            }
            if let Some(rest) = rest {
                text += if self.language == Language::English { "." } else { "," };
                text += rest;
            }
            let text = if shown < 0.0 { format!("({text})") } else { text };
            sheet.write_with_format(row, place, text, &format.set_align(FormatAlign::Right))?;
        } else if self.unit == UnitAt::Format && money {
            sheet.write_with_format(row, place, shown * self.scale, &format.set_num_format("#,##0,"))?;
        } else {
            let code = if decimals == 0 { "#,##0" } else { "#,##0.0" };
            sheet.write_with_format(row, place, shown, &format.set_num_format(code))?;
        }
        Ok(())
    }
}
