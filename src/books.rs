//! All reports of one company together. A number can be in many reports: as a month, inside a year to date, or as last
//! year in the next year's report. Here every number is found again with the cells that it comes from.

use std::collections::{BTreeMap, HashMap, VecDeque};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::grid::{self, Sheet};
use crate::map::{Match, Memory, facts, matches};
use crate::metrics::Metric;
use crate::month::Month;
use crate::table::{self, Column, Line, Setting};
use crate::words::Scenario;

/// One report as it came.
#[derive(Debug, Clone)]
pub struct Pack {
    pub file: String,
    pub month: Month,
    /// Empty if only the numbers were kept and not the file.
    pub sheets: Vec<Sheet>,
    pub lines: Vec<Line>,
    pub found: Vec<Match>,
    /// Where a public report can be opened.
    pub link: Option<String>,
}

/// The lines of a report without the report, for those that can't be passed on.
#[derive(Serialize, Deserialize)]
pub struct Kept {
    pub month: Month,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    pub lines: Vec<Line>,
}

impl Pack {
    pub fn read(file: &str, data: &[u8], setting: Setting) -> Result<Self> {
        if file.ends_with(".json") {
            let kept: Kept = serde_json::from_slice(data).with_context(|| format!("{file} can't be read"))?;
            let Kept { month, link, lines } = kept;
            return Ok(Self { file: file.into(), month, sheets: vec![], lines, found: vec![], link });
        }
        let sheets = grid::read(data).with_context(|| format!("{file} can't be read"))?;
        let reading = table::read(file, &sheets, setting)
            .with_context(|| format!("{file} has no month in its name or its titles"))?;
        ensure!(
            !reading.lines.is_empty(),
            "{file} has no table with a month, a year or a budget above its numbers"
        );
        Ok(Self {
            file: file.into(),
            month: reading.month,
            sheets,
            lines: reading.lines,
            found: vec![],
            link: None,
        })
    }
}

/// One number of one report, in whole units of its currency.
#[derive(Debug, Clone)]
pub struct Fact {
    pub pack: usize,
    pub metric: Metric,
    pub column: Column,
    pub amount: f64,
    /// The amount can be this much away from the real one, because the report shows rounded numbers.
    pub rounding: f64,
    /// The lines that were added up, and which of their numbers.
    pub cells: Vec<(usize, usize)>,
}

/// A number and the facts that were added or taken away to get it.
#[derive(Debug, Clone, Default)]
pub struct Value {
    pub amount: f64,
    pub from: Vec<(f64, usize)>,
}

impl Value {
    fn add(&mut self, sign: f64, other: Self) {
        self.amount += sign * other.amount;
        self.from.extend(other.from.into_iter().map(|(s, fact)| (s * sign, fact)));
    }
}

#[derive(Debug, Default)]
pub struct Books {
    /// Sorted by month.
    pub packs: Vec<Pack>,
    pub facts: Vec<Fact>,
}

/// The same number in two reports, with another amount.
#[derive(Debug, Clone, PartialEq)]
pub struct Restated {
    pub before: usize,
    pub after: usize,
}

impl Books {
    pub fn new(mut packs: Vec<Pack>, memory: &Memory) -> Self {
        packs.sort_by(|a, b| a.month.cmp(&b.month).then_with(|| a.file.cmp(&b.file)));
        let mut books = Self { packs, facts: vec![] };
        books.decide(memory);
        books
    }

    /// Matches all lines again after a person decided something.
    pub fn decide(&mut self, memory: &Memory) {
        self.facts.clear();
        for (at, pack) in self.packs.iter_mut().enumerate() {
            pack.found = matches(&pack.lines, memory);
            for ((metric, column), cells) in facts(&pack.lines, &pack.found) {
                let shown = |&(line, place): &(usize, usize)| {
                    pack.lines[line].amounts[place].shown * pack.found[line].factor
                };
                let amount = cells.iter().map(shown).sum();
                let rounding = cells.iter().map(|(line, _)| 0.51 * pack.found[*line].factor.abs()).sum();
                self.facts.push(Fact { pack: at, metric, column, amount, rounding, cells });
            }
        }
    }

    /// The reports that existed at the end of a month.
    fn known(&self, metric: Metric, until: Month) -> impl Iterator<Item = (usize, &Fact)> {
        let known = move |(_, f): &(usize, &Fact)| f.metric == metric && self.packs[f.pack].month <= until;
        // The newest first.
        self.facts.iter().enumerate().rev().filter(known)
    }

    /// A number for the months from `start` to `end`, or on the last day of `end`, as it was known in `until`.
    pub fn get(
        &self,
        metric: Metric,
        scenario: Scenario,
        months: (Month, Month),
        until: Month,
    ) -> Option<Value> {
        self.find(metric, scenario, months, until, &mut vec![])
    }

    fn find(
        &self,
        metric: Metric,
        scenario: Scenario,
        months: (Month, Month),
        until: Month,
        tried: &mut Vec<Metric>,
    ) -> Option<Value> {
        let direct = if metric.adds_up() {
            self.path(metric, scenario, months, until)
        } else {
            let on_day = |f: &Fact| f.column.scenario == scenario && f.column.end == months.1;
            let fact = self.known(metric, until).find(|(_, f)| on_day(f));
            fact.map(|(at, fact)| Value { amount: fact.amount, from: vec![(1.0, at)] })
        };
        if direct.is_some() || tried.contains(&metric) {
            return direct;
        }
        tried.push(metric);
        // EBITDA is the gross profit less other costs, and it is also EBIT with depreciation added back.
        let sums = Metric::all().filter(|sum| *sum == metric || sum.parts().any(|(part, _)| part == metric));
        let found = sums.filter(|sum| sum.parts().next().is_some()).find_map(|sum| {
            let mut value = Value::default();
            let mut own = 1.0;
            let whole = std::iter::once((sum, -1.0));
            for (part, sign) in whole.chain(sum.parts()) {
                if part == metric {
                    own = -sign;
                    continue;
                }
                match self.find(part, scenario, months, until, tried) {
                    Some(found) => value.add(sign, found),
                    // Many companies have none of these, or not in every month.
                    None if matches!(&*part.get().key, "other_income" | "one_off")
                        && self.silent(part, scenario, months, until) => {}
                    None => return None,
                }
            }
            value.amount *= own;
            value.from.iter_mut().for_each(|(sign, _)| *sign *= own);
            Some(value)
        });
        tried.pop();
        found
    }

    /// No report says anything about this number in these months.
    fn silent(&self, metric: Metric, scenario: Scenario, (start, end): (Month, Month), until: Month) -> bool {
        let inside =
            |f: &Fact| f.column.scenario == scenario && f.column.start <= end && f.column.end >= start;
        !self.known(metric, until).any(|(_, f)| inside(f))
    }

    /// Each report has numbers for some spans of months. The fewest spans that lead from the start to the end are
    /// added up. A span can also be taken away: November is the year until November less the year until October.
    fn path(
        &self,
        metric: Metric,
        scenario: Scenario,
        (start, end): (Month, Month),
        until: Month,
    ) -> Option<Value> {
        let mut spans: BTreeMap<(Month, Month), usize> = BTreeMap::new();
        for (at, fact) in self.known(metric, until).filter(|(_, f)| f.column.scenario == scenario) {
            spans.entry((fact.column.start, fact.column.end.plus(1))).or_insert(at);
        }
        let goal = end.plus(1);
        let mut came: HashMap<Month, (Month, f64, usize)> = HashMap::new();
        let mut queue = VecDeque::from([start]);
        while let Some(here) = queue.pop_front() {
            if here == goal {
                break;
            }
            for (&(from, to), &fact) in &spans {
                let next = if from == here {
                    (to, 1.0)
                } else if to == here {
                    (from, -1.0)
                } else {
                    continue;
                };
                if next.0 != start && !came.contains_key(&next.0) {
                    came.insert(next.0, (here, next.1, fact));
                    queue.push_back(next.0);
                }
            }
        }
        let mut value = Value::default();
        let mut here = goal;
        while here != start {
            let &(before, sign, fact) = came.get(&here)?;
            value.add(sign, Value { amount: self.facts[fact].amount, from: vec![(1.0, fact)] });
            here = before;
        }
        value.from.reverse();
        Some(value)
    }

    /// Numbers of the newest report that are different from those of an earlier one.
    pub fn restated(&self, month: Month) -> Vec<Restated> {
        let new = self.facts.iter().enumerate().filter(|(_, f)| self.packs[f.pack].month == month);
        let new = new.filter(|(_, f)| f.column.scenario != Scenario::Forecast);
        new.filter_map(|(after, fact)| {
            let same = |f: &Fact| f.pack != fact.pack && f.column == fact.column;
            let (before, old) = self.known(fact.metric, month.plus(-1)).find(|(_, f)| same(f))?;
            let change = (fact.amount - old.amount).abs();
            (change > fact.rounding + old.rounding && change > 0.002 * old.amount.abs())
                .then_some(Restated { before, after })
        })
        .collect()
    }

    /// The year to date in a report, less what its months were in the reports before. If this is not zero, the company
    /// changed earlier months without saying so.
    pub fn booked_on_earlier_months(&self, metric: Metric, month: Month) -> Option<(f64, usize)> {
        let actual = |f: &Fact| f.column.scenario == Scenario::Actual && f.metric == metric;
        let in_pack = |pack: Month, start: Month, end: Month| {
            let fits = |f: &Fact| actual(f) && f.column.start == start && f.column.end == end;
            self.facts.iter().position(|f| self.packs[f.pack].month == pack && fits(f))
        };
        let to_date = self.facts.iter().position(|f| {
            actual(f) && self.packs[f.pack].month == month && f.column.end == month && f.column.start < month
        })?;
        let mut left = self.facts[to_date].amount;
        let mut rounding = self.facts[to_date].rounding;
        let mut at = self.facts[to_date].column.start;
        while at <= month {
            let fact = &self.facts[in_pack(at, at, at)?];
            left -= fact.amount;
            rounding += fact.rounding;
            at = at.plus(1);
        }
        (left.abs() > rounding && left.abs() > 0.002 * self.facts[to_date].amount.abs())
            .then_some((left, to_date))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::Amount;
    use crate::words::Unit;

    fn m(text: &str) -> Month {
        text.parse().unwrap()
    }

    /// A report with lines such as ("Sales", [("2026-01", "2026-03", 300.0)]).
    fn pack(month: &str, lines: &[(&str, &[(&str, &str, f64)])]) -> Pack {
        let amount = |(at, &(start, end, shown)): (usize, &(&str, &str, f64))| Amount {
            column: Column { scenario: Scenario::Actual, start: m(start), end: m(end) },
            shown,
            row: 0.0,
            left: at as f32,
        };
        let line = |(label, amounts): &(&str, &[(&str, &str, f64)])| Line {
            sheet: 0,
            table: 1,
            label: label.to_string(),
            section: String::new(),
            unit: Unit::default(),
            amounts: amounts.iter().enumerate().map(amount).collect(),
        };
        let lines = lines.iter().map(line).collect();
        Pack {
            file: format!("{month}.xlsx"),
            month: m(month),
            sheets: vec![],
            lines,
            found: vec![],
            link: None,
        }
    }

    fn books(packs: Vec<Pack>) -> Books {
        Books::new(packs, &Memory::new())
    }

    fn actual(books: &Books, key: &str, start: &str, end: &str) -> Option<f64> {
        let value = books.get(Metric::of(key), Scenario::Actual, (m(start), m(end)), m(end))?;
        Some(value.amount)
    }

    #[test]
    fn months_come_from_years_to_date() {
        let books = books(vec![
            pack("2026-10", &[("Sales", &[("2026-01", "2026-10", 1000.0), ("2025-01", "2025-10", 900.0)])]),
            pack("2026-11", &[("Sales", &[("2026-01", "2026-11", 1130.0), ("2025-01", "2025-11", 1005.0)])]),
            pack("2025-12", &[("Sales", &[("2025-01", "2025-12", 1100.0)])]),
        ]);
        assert_eq!(actual(&books, "sales", "2026-11", "2026-11"), Some(130.0));
        // The last twelve months: this year, last year, less last year until November.
        assert_eq!(actual(&books, "sales", "2025-12", "2026-11"), Some(1130.0 + 1100.0 - 1005.0));
        assert_eq!(actual(&books, "sales", "2026-09", "2026-09"), None);
    }

    #[test]
    fn a_missing_number_is_calculated_from_the_others() {
        let month = [("2026-11", "2026-11", 0.0)];
        let with = |amount: f64| [(month[0].0, month[0].1, amount)];
        let books = books(vec![pack(
            "2026-11",
            &[
                ("Sales", &with(500.0)),
                ("Depreciation", &with(20.0)),
                ("EBIT", &with(45.0)),
                ("Net debt", &with(300.0)),
            ],
        )]);
        assert_eq!(actual(&books, "ebitda", "2026-11", "2026-11"), Some(65.0));
        assert_eq!(actual(&books, "adjusted_ebitda", "2026-11", "2026-11"), Some(65.0));
        assert_eq!(actual(&books, "cash", "2026-11", "2026-11"), None);
        assert_eq!(actual(&books, "personnel", "2026-11", "2026-11"), None);
    }

    #[test]
    fn a_number_that_changed_later() {
        let books = books(vec![
            pack("2026-10", &[("EBITDA", &[("2026-10", "2026-10", 50.0)])]),
            pack("2026-11", &[("EBITDA", &[("2026-10", "2026-10", 41.0), ("2026-11", "2026-11", 52.0)])]),
        ]);
        let restated = books.restated(m("2026-11"));
        assert_eq!(restated.len(), 1);
        assert_eq!(books.facts[restated[0].before].amount - books.facts[restated[0].after].amount, 9.0);
        // Seen from October, it is still the old number.
        assert_eq!(actual(&books, "ebitda", "2026-10", "2026-10"), Some(50.0));
    }

    #[test]
    fn earlier_months_that_changed_silently() {
        let mut packs: Vec<Pack> = (1..=10)
            .map(|n| {
                let month = Month::new(2026, n).to_string();
                pack(&month, &[("EBITDA", &[(&month, &month, 100.0)])])
            })
            .collect();
        packs.push(pack(
            "2026-11",
            &[("EBITDA", &[("2026-11", "2026-11", 100.0), ("2026-01", "2026-11", 1060.0)])],
        ));
        let books = books(packs);
        assert_eq!(books.booked_on_earlier_months(Metric::of("ebitda"), m("2026-11")).unwrap().0, -40.0);
    }
}
