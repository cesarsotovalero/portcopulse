//! Finds out which lines of a table add up to which other lines. This needs no words: "gross profit" is the line that
//! is sales less costs in every column.

use std::collections::BTreeMap;

use crate::table::{Column, Line};

/// For each line, the lines that it is the sum of, with 1 or -1.
pub type Sums = Vec<Vec<(usize, f64)>>;

/// The numbers of one line under each heading, and how exact they are.
struct Values {
    at: usize,
    shown: BTreeMap<Column, f64>,
}

/// `skip` are lines that belong to no sum, such as percentages. All lines have to be from one table.
pub fn find(lines: &[&Line], skip: impl Fn(usize) -> bool) -> Sums {
    let mut sums: Sums = vec![vec![]; lines.len()];
    // One of the smallest steps between two numbers of the table: 1, 0.1 or 0.01.
    let step = lines.iter().flat_map(|l| &l.amounts).map(|a| step_of(a.shown)).fold(1.0, f64::min);
    let mut open: Vec<Values> = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let shown: BTreeMap<_, _> = line.amounts.iter().map(|a| (a.column, a.shown)).collect();
        if skip(at) || shown.values().all(|v| *v == 0.0) {
            continue;
        }
        let new = Values { at, shown };
        if let Some((from, signs)) = parts_of(&new, &open, step) {
            sums[at] = open[from..].iter().zip(&signs).map(|(v, sign)| (v.at, *sign)).collect();
            open.truncate(from);
        } else if let Some((inside, from, signs)) = parts_after_detour(&new, &open, &sums, lines, step) {
            // "EBITDA, one-off costs, adjusted EBITDA, depreciation, EBIT": the last one starts from EBITDA again.
            sums[at] = vec![(inside, 1.0)];
            sums[at].extend(open[from..].iter().zip(&signs).map(|(v, sign)| (v.at, *sign)));
            open.truncate(from - 1);
        }
        open.push(new);
    }
    sums
}

fn step_of(number: f64) -> f64 {
    [1.0, 0.1].into_iter().find(|step| (number / step - (number / step).round()).abs() < 1e-6).unwrap_or(0.01)
}

/// The shortest run of open lines right above that adds up to the new one, and the sign of each.
fn parts_of(new: &Values, open: &[Values], step: f64) -> Option<(usize, Vec<f64>)> {
    (2..=open.len().min(14)).find_map(|count| {
        let from = open.len() - count;
        let parts: Vec<&BTreeMap<Column, f64>> = open[from..].iter().map(|v| &v.shown).collect();
        signs(&new.shown, &parts, step).map(|signs| (from, signs))
    })
}

/// The same, but starting from a line that is already a part of the sum above.
fn parts_after_detour(
    new: &Values,
    open: &[Values],
    sums: &Sums,
    lines: &[&Line],
    step: f64,
) -> Option<(usize, usize, Vec<f64>)> {
    (2..=open.len().min(6)).find_map(|count| {
        let from = open.len() - count + 1;
        let (inside, _) = *sums[open[from - 1].at].first().filter(|(at, _)| !sums[*at].is_empty())?;
        let start: BTreeMap<_, _> = lines[inside].amounts.iter().map(|a| (a.column, a.shown)).collect();
        let mut parts = vec![&start];
        parts.extend(open[from..].iter().map(|v| &v.shown));
        signs(&new.shown, &parts, step).map(|signs| (inside, from, signs[1..].to_vec()))
    })
}

/// The signs with which the parts add up in every column. The first one is always added. `None` if there are no such
/// signs, or if it could be chance.
fn signs(sum: &BTreeMap<Column, f64>, parts: &[&BTreeMap<Column, f64>], step: f64) -> Option<Vec<f64>> {
    let columns: Vec<_> = sum.iter().filter(|(_, v)| **v != 0.0).collect();
    let value = |part: &BTreeMap<Column, f64>, column| part.get(column).copied().unwrap_or(0.0);
    // Every number is rounded by up to half a step.
    let slack = 0.51 * step * (parts.len() + 1) as f64;
    let fits = |signs: &[f64]| {
        columns.iter().all(|(column, target)| {
            let total: f64 = parts.iter().zip(signs).map(|(part, sign)| sign * value(part, column)).sum();
            (total - *target).abs() <= slack
        })
    };
    // How likely it is that a wrong try fits all columns.
    let chance: f64 = columns.iter().map(|(_, v)| (2.0 * slack / v.abs()).min(1.0)).product();
    let real = parts.iter().filter(|part| columns.iter().any(|(c, _)| value(part, c) != 0.0)).count();
    if real < 2 || chance > 1e-3 {
        return None;
    }
    let others = parts.len() - 1;
    let all = |sign: f64| std::iter::once(1.0).chain(std::iter::repeat_n(sign, others)).collect::<Vec<f64>>();
    let simple = [all(1.0), all(-1.0)].into_iter().find(|signs| fits(signs));
    // Other income in the middle of costs has a sign of its own, so try all signs of a short run.
    simple.or_else(|| {
        let tries = 1_u32 << others.min(10);
        if others > 10 || chance * f64::from(tries) > 1e-2 {
            return None;
        }
        let pattern = |bits: u32| {
            std::iter::once(1.0)
                .chain((0..others).map(|at| if bits >> at & 1 == 1 { -1.0 } else { 1.0 }))
                .collect::<Vec<f64>>()
        };
        (0..tries).map(pattern).find(|signs| fits(signs))
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::month::Month;
    use crate::table::Amount;
    use crate::words::{Scenario, Unit};

    /// Lines of one table with a number for each month from January 2026.
    pub fn table(rows: &[(&str, &[f64])]) -> Vec<Line> {
        let amount = |(at, shown): (usize, &f64)| {
            let month = Month::new(2026, 1 + at as i32);
            let column = Column { scenario: Scenario::Actual, start: month, end: month };
            Amount { column, shown: *shown, row: 0.0, left: at as f32 }
        };
        let line = |(label, numbers): &(&str, &[f64])| Line {
            sheet: 0,
            table: 1,
            label: label.to_string(),
            section: String::new(),
            unit: Unit { scale: Some(1000.0), ..Unit::default() },
            amounts: numbers.iter().enumerate().map(amount).collect(),
        };
        rows.iter().map(line).collect()
    }

    fn sums(rows: &[(&str, &[f64])]) -> Sums {
        let lines = table(rows);
        find(&lines.iter().collect::<Vec<_>>(), |_| false)
    }

    #[test]
    fn costs_with_and_without_a_minus() {
        let plain = sums(&[
            ("sales", &[1000.0, 1100.0]),
            ("goods", &[400.0, 450.0]),
            ("gross", &[600.0, 650.0]),
            ("people", &[300.0, 310.0]),
            ("income", &[7.0, 11.0]),
            ("rent", &[50.0, 52.0]),
            ("ebitda", &[257.0, 299.0]),
        ]);
        assert_eq!(plain[2], [(0, 1.0), (1, -1.0)]);
        assert_eq!(plain[6], [(2, 1.0), (3, -1.0), (4, 1.0), (5, -1.0)]);
        let minus = sums(&[("a", &[1000.0, 1100.0]), ("b", &[-400.0, -450.0]), ("c", &[600.0, 650.0])]);
        assert_eq!(minus[2], [(0, 1.0), (1, 1.0)]);
    }

    #[test]
    fn a_detour_over_adjusted_ebitda() {
        let found = sums(&[
            ("sales", &[1000.0, 1100.0]),
            ("costs", &[800.0, 850.0]),
            ("ebitda", &[200.0, 250.0]),
            ("one-off", &[20.0, 13.0]),
            ("adjusted", &[220.0, 263.0]),
            ("depreciation", &[41.0, 43.0]),
            ("ebit", &[159.0, 207.0]),
        ]);
        assert_eq!(found[4], [(2, 1.0), (3, 1.0)]);
        assert_eq!(found[6], [(2, 1.0), (5, -1.0)]);
    }

    #[test]
    fn small_numbers_are_no_proof() {
        assert_eq!(sums(&[("a", &[3.0]), ("b", &[4.0]), ("c", &[7.0])])[2], []);
    }
}
