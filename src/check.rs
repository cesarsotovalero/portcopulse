//! Measures the reader. First on made-up reports, where every number is known, with one kind of mess at a time. Then on
//! the lines of real reports, whose meaning is written down in `data/reports.toml`.

use std::collections::BTreeMap;
use std::fmt::Write;

use anyhow::Result;
use serde::Deserialize;

use crate::books::{Books, Pack};
use crate::generate::{Dice, Item, Kind, Language, Layout, Plan, Shape, Truth, UnitAt};
use crate::map::{How, Memory};
use crate::metrics::Metric;
use crate::month::Month;
use crate::names::clean;
use crate::table::{Column, Setting};
use crate::words::{Scenario, Unit};

/// Reports of listed companies, from `data/reports.toml`.
#[derive(Debug, Deserialize)]
pub struct Reports {
    pub report: Vec<Report>,
}

#[derive(Debug, Deserialize)]
pub struct Report {
    pub company: String,
    pub url: String,
    pub language: String,
    /// The rules were written without looking at it.
    pub kept_aside: bool,
    /// The metric of each line that has one. Nothing if it is not clear, or if it depends on the table.
    pub lines: BTreeMap<String, String>,
}

pub fn reports() -> Vec<Report> {
    toml::from_str::<Reports>(include_str!("../data/reports.toml"))
        .expect("the list of reports is valid")
        .report
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Score {
    pub right: usize,
    /// The program asks a person.
    pub asked: usize,
    pub missed: usize,
    pub wrong: usize,
}

impl Score {
    fn add(&mut self, other: Self) {
        self.right += other.right;
        self.asked += other.asked;
        self.missed += other.missed;
        self.wrong += other.wrong;
    }

    pub fn all(self) -> usize {
        self.right + self.asked + self.missed + self.wrong
    }
}

pub const MESSES: [(&str, &str); 17] = [
    ("clean", "Costs with a minus, a unit at the top, one row of headings"),
    ("plain costs", "Costs without a minus"),
    ("typed", "Numbers typed as text, such as 1 234 and (56)"),
    ("two rows of headings", "The upper one merged, with a column of differences"),
    ("accounts", "The number of an account before each line"),
    ("no sums", "No gross profit and no EBIT, only EBITDA"),
    ("split", "Sales and costs split over several lines, without their sum"),
    ("unit in the format", "Whole kronor in the cell, shown as thousands"),
    ("unit once", "The unit only on the first of three sheets"),
    ("millions", "Millions with one decimal, so sums prove less"),
    ("to date", "Only the year to date"),
    ("months across", "All months next to each other, the budget on its own sheet"),
    ("months down", "One row for each month"),
    ("broken year", "A financial year from September"),
    ("hidden sheet", "An old hidden sheet with other numbers"),
    ("typos", "A letter missing or swapped in every third label"),
    ("odd words", "One cost with a name that nobody has seen before"),
];

fn typo(label: &str, dice: &mut Dice) -> String {
    let mut letters: Vec<char> = label.chars().collect();
    let places: Vec<usize> = (1..letters.len().saturating_sub(2))
        .filter(|&i| letters[i - 1..i + 3].iter().all(|c| c.is_lowercase()))
        .collect();
    if places.is_empty() || !dice.chance(0.33) {
        return label.into();
    }
    let place = *dice.one(&places);
    if dice.chance(0.5) {
        letters.swap(place, place + 1);
    } else {
        letters.remove(place);
    }
    letters.into_iter().collect()
}

/// A company with a report full of one kind of mess, and with the words of real reports.
fn random(mess: &str, kept_aside: bool, dice: &mut Dice) -> (Layout, Truth) {
    let swedish = dice.chance(0.5);
    let language = if swedish { Language::Swedish } else { Language::English };
    let wanted = if swedish { "sv" } else { "en" };
    let reports = reports();
    let labels: Vec<(&String, &String)> = reports
        .iter()
        .filter(|r| r.language == wanted && r.kept_aside == kept_aside)
        .flat_map(|r| &r.lines)
        .filter(|(_, key)| !key.is_empty())
        .collect();
    let sales = dice.between(80e6, 1500e6);
    let gross_margin = dice.between(0.25, 0.7);
    let personnel = sales * gross_margin * dice.between(0.4, 0.6);
    let plan = Plan {
        sales,
        growth: dice.between(-0.05, 0.2),
        season: std::array::from_fn(|_| dice.between(0.85, 1.15)),
        gross_margin,
        personnel,
        other_costs: sales * gross_margin * dice.between(0.12, 0.25),
        depreciation: sales * 0.03,
        capex: sales * 0.025,
        cash: sales * 0.1,
        debt: sales * 0.3,
        payback: sales * 0.02,
        people: personnel / 700e3,
    };
    let truth = Truth::new(&plan, &[], dice);

    let mut items = |keys: &[(&str, Kind)]| -> Vec<Item> {
        let mut items = Vec::new();
        for (key, what) in keys {
            let names: Vec<&str> =
                labels.iter().filter(|(_, m)| m == key).map(|(label, _)| label.as_str()).collect();
            // A part of a metric, such as the depreciation of one kind of asset, would not be the whole of it.
            let names: Vec<&str> =
                names.into_iter().filter(|n| whole(n) && Unit::of(n) == Unit::default()).collect();
            if !names.is_empty() {
                items.push(Item { what: *what, ..Item::part(dice.one(&names), key) });
            }
        }
        items
    };
    let (part, sum) = (Kind::Part, Kind::Sum);
    let mut income = items(&[
        ("sales", part),
        ("direct_costs", part),
        ("gross_profit", sum),
        ("other_income", part),
        ("personnel", part),
        ("other_costs", part),
        ("ebitda", sum),
        ("depreciation", part),
        ("ebit", sum),
        ("interest", part),
        ("profit_before_tax", sum),
    ]);
    let margin = if swedish { "EBITDA-marginal" } else { "EBITDA margin" };
    income.push(Item::percent(margin, "ebitda"));
    let mut balance = items(&[
        ("inventory", part),
        ("receivables", part),
        ("cash", part),
        ("payables", part),
        ("debt", part),
        ("net_debt", sum),
    ]);
    let mut others = items(&[
        ("operating_cash_flow", part),
        ("capex", part),
        ("orders", part),
        ("order_book", part),
        ("employees", part),
    ]);
    match mess {
        "no sums" => income.retain(|i| i.what != sum || i.metric == Some(Metric::of("ebitda"))),
        "split" => {
            let kinds: [(&str, [&str; 2], [&str; 2]); 3] = [
                (
                    "sales",
                    ["Försäljning varor", "Försäljning tjänster"],
                    ["Sales of goods", "Sales of services"],
                ),
                ("personnel", ["Löner", "Sociala avgifter"], ["Salaries", "Social security costs"]),
                ("other_costs", ["Lokalkostnader", "Övriga kostnader"], ["Premises", "Other costs"]),
            ];
            for (key, sv, en) in kinds {
                if let Some(at) = income.iter().position(|i| i.metric == Some(Metric::of(key))) {
                    let names = if swedish { sv } else { en };
                    let share = dice.between(0.55, 0.85);
                    let two = [Item::split(names[0], key, share), Item::split(names[1], key, 1.0 - share)];
                    income.splice(at..=at, two);
                }
            }
        }
        "typos" => {
            for item in income.iter_mut().chain(&mut balance).chain(&mut others) {
                item.label = typo(&item.label, dice);
            }
        }
        "odd words" => {
            let names = if swedish {
                ["Verktyg och slit", "Truckhyra", "Bonuspott", "Kontraktsodlare", "Fältservice"]
            } else {
                ["Pallet pool", "Tooling and wear", "Field crews", "Bonus pot", "Growers"]
            };
            let costs = ["direct_costs", "personnel", "other_costs"].map(Metric::of);
            let places: Vec<usize> =
                (0..income.len()).filter(|&i| costs.contains(&income[i].metric.unwrap())).collect();
            if !places.is_empty() {
                let place = *dice.one(&places);
                income[place].label = (*dice.one(&names)).into();
            }
        }
        _ => {}
    }
    let shape = match mess {
        "to date" => Shape::ToDate,
        "months across" => Shape::Across,
        "months down" => Shape::Down,
        _ => Shape::Compared,
    };
    let names = if swedish { ["Resultat", "Balans", "Övrigt"] } else { ["P&L", "Balance sheet", "Other"] };
    let sheets = names.into_iter().map(String::from).zip([income, balance, others]).collect();
    let layout = Layout {
        language,
        shape,
        unit: match mess {
            "unit in the format" => UnitAt::Format,
            "unit once" => UnitAt::FirstSheet,
            _ => UnitAt::Top,
        },
        currency: "SEK",
        scale: if mess == "millions" { 1e6 } else { 1e3 },
        decimals: usize::from(mess == "millions"),
        minus: mess != "plain costs",
        typed: mess == "typed",
        merged: mess == "two rows of headings",
        accounts: mess == "accounts",
        differences: mess == "two rows of headings",
        hidden: mess == "hidden sheet",
        year_starts: if mess == "broken year" { 9 } else { 1 },
        sheets,
    };
    (layout, truth)
}

/// Some lines have only a part of their metric in the real report.
fn whole(label: &str) -> bool {
    let label = label.to_lowercase();
    ![
        "change",
        "ökning",
        "varulager,",
        "short",
        "long",
        "kortfrist",
        "långfrist",
        "other interest",
        "övriga ränte",
    ]
    .iter()
    .any(|part| label.contains(part))
        && !(label.contains("ränteintäkter") || label.contains("interest income"))
}

/// Compares what was read from one report with what is in it.
fn score(layout: &Layout, truth: &Truth, month: Month) -> Result<(Score, Vec<String>)> {
    let data = layout.write("Company", truth, month)?;
    let pack = Pack::read("report.xlsx", &data, Setting { month: None, first: layout.year_starts })?;
    let books = Books::new(vec![pack], &Memory::new());
    let pack = &books.packs[0];
    let mut score = Score::default();
    let mut notes = Vec::new();
    let mut expected: BTreeMap<(Metric, Column), f64> = BTreeMap::new();
    for (sheet, (_, items)) in layout.sheets.iter().enumerate() {
        for (item, column) in
            items.iter().flat_map(|item| layout.written(month).into_iter().map(move |c| (item, c)))
        {
            // Only the first sheet has a budget of its own.
            let budget = layout.shape == Shape::Across && sheet > 0 && column.scenario == Scenario::Budget;
            if budget || !matches!(item.what, Kind::Part | Kind::Sum) {
                continue;
            }
            let metric = item.metric.expect("a line with numbers has a metric");
            expected.insert((metric, column), truth.get(metric, column, month));
        }
    }
    let same = |fact: f64, real: f64, rounding: f64| (fact - real).abs() <= rounding + 1e-6 * real.abs();
    for (&(metric, column), &real) in &expected {
        let fits = |c: Column| {
            c == column || !metric.adds_up() && (c.scenario, c.end) == (column.scenario, column.end)
        };
        let fact = books.facts.iter().find(|f| f.metric == metric && fits(f.column));
        let open = || pack.found.iter().any(|m| m.how == How::Open && m.guess == Some(metric));
        let any_open = || pack.found.iter().any(|m| m.how == How::Open);
        match fact {
            Some(f) if same(f.amount, real, f.rounding) => score.right += 1,
            // Two of three lines are found, and a person is asked about the third.
            Some(_) | None if open() || fact.is_none() && any_open() => score.asked += 1,
            Some(f) => {
                score.wrong += 1;
                notes.push(format!("{} {column:?}: {} is not {real}", metric.get().key, f.amount));
            }
            None => {
                score.missed += 1;
                notes.push(format!("{} {column:?} was not found", metric.get().key));
            }
        }
    }
    for fact in books.facts.iter().filter(|f| !expected.contains_key(&(f.metric, f.column))) {
        if fact.metric.adds_up()
            && !same(fact.amount, truth.get(fact.metric, fact.column, month), fact.rounding)
        {
            score.wrong += 1;
            notes.push(format!("{} {:?}: {} is in no line", fact.metric.get().key, fact.column, fact.amount));
        }
    }
    if !notes.is_empty() {
        let lines = pack.lines.iter().zip(&pack.found);
        notes.extend(
            lines.map(|(l, m)| format!("    {} → {:?} {:?}", l.label, m.metric.map(|m| &m.get().key), m.how)),
        );
    }
    Ok((score, notes))
}

/// The score for each kind of mess, over so many made-up companies.
pub fn packs(companies: u64, kept_aside: bool, details: bool) -> Result<BTreeMap<&'static str, Score>> {
    let mut scores = BTreeMap::new();
    for (mess, _) in MESSES {
        let mut total = Score::default();
        for seed in 0..companies {
            let mut dice = Dice(seed * 7919 + 13);
            let (layout, truth) = random(mess, kept_aside, &mut dice);
            let month = Month::new(2026, 1).plus((seed % 12) as i32);
            let (score, notes) = score(&layout, &truth, month)?;
            if details && !notes.is_empty() {
                println!("{mess}, company {seed}, {month}\n  {}", notes.join("\n  "));
            }
            total.add(score);
        }
        scores.insert(mess, total);
    }
    Ok(scores)
}

/// Compares the lines of a real report with `data/reports.toml`.
pub fn lines(report: &Report, data: &[u8]) -> Result<(Score, Vec<String>)> {
    let pack = Pack::read("", data, Setting { month: None, first: 1 })?;
    let books = Books::new(vec![pack], &Memory::new());
    let pack = &books.packs[0];
    let known: BTreeMap<String, Option<Metric>> =
        report.lines.iter().map(|(label, key)| (clean(label), Metric::find(key))).collect();
    let mut score = Score::default();
    let mut notes = Vec::new();
    for (line, found) in pack.lines.iter().zip(&pack.found) {
        let real = match known.get(&found.label) {
            Some(None) => continue,
            real => real.copied().flatten(),
        };
        match (real, found.metric) {
            (None, None) => {}                      // nothing to find and nothing found
            (None, Some(_)) if !found.counted => {} // sales of one country, which are in the sum of all sales
            (Some(real), Some(metric)) if real == metric => score.right += 1,
            (Some(real), None) if found.how == How::Open => {
                score.asked += 1;
                notes.push(format!("asks: {} is {}", line.label, real.get().key));
            }
            (Some(real), None) => {
                score.missed += 1;
                notes.push(format!("missed: {} is {}", line.label, real.get().key));
            }
            (real, Some(metric)) => {
                score.wrong += 1;
                let real = real.map_or("nothing", |m| &m.get().key);
                notes.push(format!("wrong: {} is {real} and not {}", line.label, metric.get().key));
            }
        }
    }
    notes.sort();
    notes.dedup();
    Ok((score, notes))
}

/// As a table for `docs/test.md`.
pub fn table(scores: &BTreeMap<&'static str, Score>) -> String {
    let mut text =
        String::from("| Mess | Numbers | Right | Asked | Missed | Wrong |\n|---|---:|---:|---:|---:|---:|\n");
    let mut row = |name: &str, s: Score| {
        let part = |n: usize| format!("{:.1}%", 100.0 * n as f64 / s.all().max(1) as f64);
        let cells = [part(s.right), part(s.asked), part(s.missed), part(s.wrong)].join(" | ");
        writeln!(text, "| {name} | {} | {cells} |", s.all()).expect("writing to a string");
    };
    let mut total = Score::default();
    for (mess, what) in MESSES {
        total.add(scores[mess]);
        row(what, scores[mess]);
    }
    row("**All**", total);
    text
}
