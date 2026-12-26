//! Decides which metric each line of a report is. The words suggest, the sums of the table confirm, and where neither
//! is enough a person decides. A decision is remembered for the next report of the same company.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::metrics::{Kind, Metric};
use crate::names::{clean, closest, is_part, is_ratio, is_unused, known};
use crate::sums;
use crate::table::{Column, Line};
use crate::words::Measure;

/// What a person decided about the lines of one company, by their cleaned label. `None` is "not needed".
pub type Memory = BTreeMap<String, Option<Metric>>;

/// How a line got its metric.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum How {
    /// The words are in the list.
    Words,
    /// The words are close to the list, and the sums agree.
    Sums,
    /// A person decided it earlier.
    Memory,
    /// A person has to decide it.
    Open,
    /// It is a percentage, a part of the line above, or a number that no analysis uses.
    Unused,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Match {
    pub label: String,
    pub metric: Option<Metric>,
    pub how: How,
    /// For an open line, the metric that is most likely.
    pub guess: Option<Metric>,
    /// Why the line is open, or what the sums said.
    pub why: Option<Why>,
    /// Counted into its metric. The parts of a sum are not, if the sum itself is.
    pub counted: bool,
    /// What makes the number as shown a number of the metric: its scale and its sign.
    pub factor: f64,
    /// The lines that this line is the sum of.
    pub parts: Vec<(usize, f64)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// It is one of the parts of EBITDA or gross profit.
    PartOfSum,
    /// Its words are close to the name of a metric.
    CloseWords,
    /// It is called EBITDA, but one-off costs are already added back.
    AlreadyAdjusted,
    /// It is called EBIT, and there is no depreciation above it.
    NoDepreciation,
    /// Its sum has other parts than its name says.
    OtherParts,
}

/// One match for each line.
pub fn matches(lines: &[Line], memory: &Memory) -> Vec<Match> {
    let mut found: Vec<Match> = lines.iter().map(|line| by_words(line, memory)).collect();
    let mut tables: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (at, line) in lines.iter().enumerate() {
        tables.entry(line.table).or_default().push(at);
    }
    for table in tables.values() {
        balance_sheet(lines, table, &mut found);
        cash_flow(table, &mut found);
        percentages(lines, table, &mut found);
        let rows: Vec<&Line> = table.iter().map(|&at| &lines[at]).collect();
        let skip = |at: usize| {
            found[table[at]].how == How::Unused && found[table[at]].why.is_none() && no_sum(rows[at])
        };
        for (at, parts) in sums::find(&rows, skip).into_iter().enumerate() {
            found[table[at]].parts = parts.into_iter().map(|(part, sign)| (table[part], sign)).collect();
        }
        by_sums(lines, table, &mut found);
        counted(table, &mut found);
        factors(lines, table, &mut found);
    }
    found
}

/// Percentages, parts of the line above, and things that are no money belong to no sum.
fn no_sum(line: &Line) -> bool {
    is_part(&line.label) || is_ratio(&line.label, line.unit) || line.unit.measure == Some(Measure::Other)
}

fn by_words(line: &Line, memory: &Memory) -> Match {
    let label = clean(&line.label);
    let mut found = Match {
        metric: None,
        how: How::Unused,
        guess: None,
        why: None,
        counted: false,
        factor: 1.0,
        parts: vec![],
        label,
    };
    if let Some(decided) = memory.get(&found.label) {
        found.metric = *decided;
        found.how = How::Memory;
    } else if is_part(&line.label) || is_ratio(&line.label, line.unit) || is_unused(&found.label) {
    } else if let Some(metric) = known(&found.label) {
        found.metric = Some(metric);
        found.how = How::Words;
    } else if let Some((metric, score, second)) = closest(&found.label) {
        found.guess = (score >= 0.5).then_some(metric);
        if score >= 0.8 {
            // Good enough if the sums agree, and if no other metric is as close.
            (found.how, found.why) = (How::Open, (score - second >= 0.1).then_some(Why::CloseWords));
        }
    }
    found
}

const MOVES: [&str; 14] = [
    "avskr",
    "nedskr",
    "deprec",
    "amorti",
    "invest",
    "expend",
    "förvärv",
    "acqui",
    "purchase",
    "förändr",
    "change",
    "ökning",
    "minskning",
    "crease",
];
const HOLDS: [&str; 6] = ["tillgångar", "skulder", "eget kapital", "assets", "liabilities", "equity"];

/// In a balance sheet "raw materials" are a part of the inventory, and no cost.
fn balance_sheet(lines: &[Line], table: &[usize], found: &mut [Match]) {
    let says = |text: &str, words: &[&str]| words.iter().any(|word| text.contains(word));
    let title = |at: usize| lines[at].section.to_lowercase();
    let titled = |at: usize| says(&title(at), &["balans", "balance"]) || says(&title(at), &HOLDS);
    let holds = |at: usize| {
        let label = &found[at].label;
        let ends = HOLDS.iter().any(|word| label.ends_with(word) || label.starts_with(word));
        ends && !says(label, &MOVES) && !is_ratio(&lines[at].label, lines[at].unit)
    };
    // One such line can be in any table, such as "net debt to equity" among the key figures.
    let one = table.iter().filter(|&&at| holds(at)).count() < 2;
    let mut inside = vec![false; table.len()];
    let mut now = false;
    let mut result_above = false;
    for (place, &at) in table.iter().enumerate() {
        let key = found[at].metric.map_or("", |m| m.get().key.as_str());
        let result = matches!(key, "sales" | "ebitda" | "ebit" | "operating_cash_flow" | "personnel");
        if result || says(&title(at), &["kassaflöde", "cash flow", "resultaträkning", "income statement"]) {
            now = false;
        } else if titled(at) || holds(at) && !one {
            if !now && !result_above {
                inside[..place].fill(true);
            }
            now = true;
        }
        result_above |= result;
        inside[place] = now;
    }
    for (&at, _) in table.iter().zip(inside).filter(|(_, inside)| *inside) {
        let m = &mut found[at];
        let flow = |metric: Option<Metric>| metric.is_some_and(|m| m.get().kind == Kind::Flow);
        if m.how != How::Memory && (flow(m.metric) || flow(m.guess)) {
            (m.metric, m.guess, m.how, m.why) = (None, None, How::Unused, None);
        }
    }
}

/// In a cash flow statement, "trade receivables" are the change of them. It starts with the profit and with what in it
/// is no cash.
fn cash_flow(table: &[usize], found: &mut [Match]) {
    let no_cash =
        ["ingår i kassaflöde", "kassaflödespåverkande", "affecting cash", "included in cash", "non-cash"];
    let mut inside = false;
    for &at in table {
        inside |= no_cash.iter().any(|words| found[at].label.contains(words));
        inside &= found[at].metric != Some(Metric::of("operating_cash_flow"));
        let key = found[at].metric.map_or("", |m| m.get().key.as_str());
        if inside && found[at].how == How::Words && matches!(key, "inventory" | "receivables" | "payables") {
            found[at].metric = Some(Metric::of("working_capital_change"));
        }
    }
}

/// "Gross margin 45.2" in a table of thousands is a percentage, also without the sign.
fn percentages(lines: &[Line], table: &[usize], found: &mut [Match]) {
    let largest = |at: usize| lines[at].amounts.iter().map(|a| a.shown.abs()).fold(0.0, f64::max);
    let sales = table
        .iter()
        .filter(|&&at| found[at].metric == Some(Metric::of("sales")))
        .map(|&at| largest(at))
        .fold(0.0, f64::max);
    for &at in table {
        let margin = found[at].label.contains("margin");
        if margin && found[at].how != How::Memory && largest(at) <= 100.0 && largest(at) < 0.9 * sales {
            (found[at].metric, found[at].how, found[at].why, found[at].guess) =
                (None, How::Unused, None, None);
        }
    }
}

/// What a metric is made of in the end: sales, each kind of cost and so on.
fn leaves(metric: Metric, sign: f64, into: &mut HashMap<Metric, f64>) {
    if metric.parts().next().is_none() {
        *into.entry(metric).or_default() += sign;
    }
    metric.parts().for_each(|(part, s)| leaves(part, s * sign, into));
}

/// The parts of a sum. "Total costs" is no metric itself, so its own parts take its place.
fn parts_of(at: usize, found: &[Match]) -> Vec<(usize, f64)> {
    let open = |part: usize| found[part].metric.is_none() && !found[part].parts.is_empty();
    let parts = found[at].parts.iter();
    parts
        .flat_map(|&(part, sign)| match open(part) {
            true => parts_of(part, found).into_iter().map(|(p, s)| (p, s * sign)).collect(),
            false => vec![(part, sign)],
        })
        .collect()
}

/// Lets the sums of the table confirm or doubt what the words say.
fn by_sums(lines: &[Line], table: &[usize], found: &mut [Match]) {
    let of = Metric::of;
    // In an income statement, the change of the inventory is an income. Swedish law puts it there.
    for &at in table {
        let result = ["gross_profit", "ebitda", "adjusted_ebitda", "ebit"].map(of);
        if !found[at].metric.or(found[at].guess).is_some_and(|m| result.contains(&m)) {
            continue;
        }
        for (part, _) in parts_of(at, found) {
            let m = &mut found[part];
            if m.metric == Some(of("working_capital_change")) && m.how == How::Words {
                (m.metric, m.how) = (Some(of("other_income")), How::Sums);
            }
        }
    }
    let costs = ["other_costs", "personnel", "direct_costs", "one_off", "depreciation"].map(of);
    // 1 if the part makes the sum larger, whatever sign the company writes before costs.
    let direction = |part: usize, sign: f64| {
        let amounts = &lines[part].amounts;
        sign * amounts.iter().map(|a| a.shown).sum::<f64>().signum()
    };
    for &at in table {
        let parts = parts_of(at, found);
        let Some(metric) = found[at].metric.or(found[at].guess).filter(|_| !parts.is_empty()) else {
            continue;
        };
        let leaf = metric.parts().next().is_none();
        let mut inside = HashMap::new();
        let mut complete = true;
        for &(part, _) in &parts {
            match found[part].metric {
                Some(m) => leaves(m, if m.get().cost { -1.0 } else { 1.0 }, &mut inside),
                None => complete = false,
            }
        }
        let mut wanted = HashMap::new();
        leaves(metric, 1.0, &mut wanted);
        let extra: Vec<Metric> = inside.keys().filter(|leaf| !wanted.contains_key(leaf)).copied().collect();
        if found[at].how == How::Memory {
        } else if leaf && metric.get().cost && !extra.is_empty() {
            // "Operating expenses" with the personnel costs in it is a sum of several metrics, and none itself.
            let m = &mut found[at];
            (m.metric, m.guess, m.how, m.why) = (None, None, How::Unused, None);
        } else if metric == of("ebitda") && extra == [of("one_off")] {
            let m = &mut found[at];
            (m.metric, m.guess, m.how) = (Some(of("adjusted_ebitda")), None, How::Sums);
            m.why = Some(Why::AlreadyAdjusted);
        } else if !extra.is_empty() && !leaf {
            let m = &mut found[at];
            (m.metric, m.guess, m.how, m.why) = (None, Some(metric), How::Open, Some(Why::OtherParts));
        } else if found[at].how == How::Open && complete {
            let m = &mut found[at];
            (m.metric, m.how, m.why) = (m.guess, How::Sums, None);
        }
        // The other lines in the sum: a cost above gross profit is a direct one, and one above EBITDA another one.
        let Some(metric) = found[at].metric else { continue };
        let key = metric.get().key.as_str();
        for (part, sign) in parts {
            // In a cash flow statement, "trade receivables" are the change of them.
            let level = found[part]
                .metric
                .is_some_and(|m| ["inventory", "receivables", "payables"].map(of).contains(&m));
            if level
                && matches!(key, "operating_cash_flow" | "working_capital_change")
                && found[part].how == How::Words
            {
                (found[part].metric, found[part].how) = (Some(of("working_capital_change")), How::Sums);
            }
            if matches!(found[part].how, How::Memory | How::Words) || !found[part].parts.is_empty() {
                continue;
            }
            let m = &mut found[part];
            if leaf {
                if !matches!(key, "operating_cash_flow" | "cash" | "debt") {
                    // Sales of goods are sales, and the sum of all sales is counted.
                    (m.metric, m.how, m.why) = (Some(metric), How::Sums, None);
                }
                continue;
            }
            let up = direction(part, sign) > 0.0;
            let by_place = match key {
                "gross_profit" => {
                    if up {
                        "sales"
                    } else {
                        "direct_costs"
                    }
                }
                "adjusted_ebitda" if up && !inside.contains_key(&of("one_off")) => "one_off",
                "ebitda" | "adjusted_ebitda" | "ebit" => {
                    if up {
                        "other_income"
                    } else {
                        "other_costs"
                    }
                }
                _ => continue,
            };
            let fits = m.guess.is_some_and(|g| match key {
                "gross_profit" => g == of(by_place),
                "ebit" => costs.contains(&g) != up,
                _ => costs[..4].contains(&g) != up,
            });
            if m.why == Some(Why::CloseWords) && fits {
                (m.metric, m.how, m.why) = (m.guess, How::Sums, None);
            } else {
                (m.how, m.why) = (How::Open, Some(Why::PartOfSum));
                m.guess = if fits { m.guess } else { Some(of(by_place)) };
            }
        }
    }
    // A result after personnel costs and before depreciation is EBITDA, whatever it is called.
    let has = |key: &str| table.iter().any(|&at| found[at].metric == Some(of(key)));
    let depreciation = |m: &Match| m.guess == Some(of("depreciation"));
    if has("personnel")
        && !has("depreciation")
        && !table.iter().any(|&at| depreciation(&found[at]))
        && !has("ebitda")
        && !has("adjusted_ebitda")
    {
        for &at in table {
            if found[at].metric == Some(of("ebit"))
                && found[at].how != How::Memory
                && lines[at].amounts.len() > 1
            {
                let m = &mut found[at];
                (m.metric, m.how, m.why, m.guess) =
                    (None, How::Open, Some(Why::NoDepreciation), Some(of("ebitda")));
            }
        }
    }
}

/// Counts a sum or its parts, and not both.
fn counted(table: &[usize], found: &mut [Match]) {
    for &at in table {
        found[at].counted = found[at].metric.is_some();
    }
    // From the bottom, so that the parts of a part are left out too.
    for &at in table.iter().rev() {
        let leaf = found[at].metric.is_some_and(|m| m.parts().next().is_none());
        for (part, _) in found[at].parts.clone() {
            if leaf || found[part].metric.is_some() && found[part].metric == found[at].metric {
                found[part].counted = false;
            }
        }
    }
    // The same number twice in one table, such as EBITDA at the end of the income statement and before the cash flow.
    let mut seen: HashSet<(Metric, String)> = HashSet::new();
    for &at in table {
        let Some(metric) = found[at].metric.filter(|_| found[at].counted) else { continue };
        // Long and short loans are both debt.
        let split = metric == Metric::of("debt") || metric == Metric::of("inventory");
        let result = metric.parts().next().is_some()
            || !metric.adds_up()
            || metric == Metric::of("operating_cash_flow");
        if result && !seen.insert((metric, if split { found[at].label.clone() } else { String::new() })) {
            found[at].counted = false;
        }
    }
}

fn costs_have_a_minus(lines: &[Line], table: &[usize], found: &[Match]) -> bool {
    let costs = table
        .iter()
        .filter(|&&at| found[at].metric.is_some_and(|m| m.get().cost && m != Metric::of("one_off")));
    costs.flat_map(|&at| &lines[at].amounts).map(|a| a.shown).sum::<f64>() < 0.0
}

fn factors(lines: &[Line], table: &[usize], found: &mut [Match]) {
    let minus = costs_have_a_minus(lines, table, found);
    // Added to a result or taken away from it.
    let signs: HashMap<usize, f64> = (table.iter())
        .filter(|&&at| found[at].metric == Some(Metric::of("profit_before_tax")))
        .flat_map(|&at| parts_of(at, found))
        .collect();
    for &at in table {
        let Some(metric) = found[at].metric else { continue };
        let definition = metric.get();
        let shown: f64 = lines[at].amounts.iter().map(|a| a.shown).sum();
        let flip = match definition.kind {
            // Investments are money that leaves, also where all other costs have no sign.
            Kind::Flow if definition.key == "capex" => shown < 0.0,
            // "Interest income" makes the net interest smaller.
            Kind::Flow if definition.key == "interest" && !minus => {
                let label = &found[at].label;
                let income = label.contains("intäkt") || label.contains("income");
                let alone = income && !label.contains("kostnad") && !label.contains("expense");
                signs.get(&at).map_or(alone, |sign| *sign > 0.0)
            }
            Kind::Flow => definition.cost && minus,
            Kind::Level => matches!(definition.key.as_str(), "debt" | "payables") && shown < 0.0,
            _ => false,
        };
        let scale = if metric.is_money() { lines[at].unit.scale.unwrap_or(1.0) } else { 1.0 };
        found[at].factor = if flip { -scale } else { scale };
    }
}

/// The numbers of a report by metric and months, each with the lines that it is the sum of.
pub fn facts(lines: &[Line], found: &[Match]) -> BTreeMap<(Metric, Column), Vec<(usize, usize)>> {
    // The same metric can be in more than one table. The one with the smallest unit is the most exact.
    let mut tables: BTreeMap<Metric, Vec<(f64, usize)>> = BTreeMap::new();
    for (line, m) in lines.iter().zip(found).filter(|(_, m)| m.counted) {
        let metric = m.metric.expect("a counted line has a metric");
        tables.entry(metric).or_default().push((m.factor.abs(), line.table));
    }
    let mut facts: BTreeMap<(Metric, Column), (usize, Vec<(usize, usize)>)> = BTreeMap::new();
    for (metric, mut places) in tables {
        places.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        places.dedup();
        for (_, table) in places {
            for (at, line) in
                lines.iter().enumerate().filter(|(at, l)| l.table == table && found[*at].counted)
            {
                if found[at].metric != Some(metric) {
                    continue;
                }
                for (place, amount) in line.amounts.iter().enumerate() {
                    // In January, the month and the year to date are the same.
                    if line.amounts[..place].iter().any(|a| a.column == amount.column) {
                        continue;
                    }
                    let fact = facts.entry((metric, amount.column)).or_insert((table, vec![]));
                    if fact.0 == table {
                        fact.1.push((at, place));
                    }
                }
            }
        }
    }
    facts.into_iter().map(|(key, (_, places))| (key, places)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sums::tests::table;

    fn keys(rows: &[(&str, &[f64])], memory: &Memory) -> Vec<(String, How)> {
        let lines = table(rows);
        let found = matches(&lines, memory);
        found.iter().map(|m| (m.metric.map_or("-", |m| &m.get().key).to_owned(), m.how)).collect()
    }

    const PACK: [(&str, &[f64]); 9] = [
        ("Försäljning varor", &[900.0, 1000.0]),
        ("Försäljning tjänster", &[100.0, 110.0]),
        ("Summa nettoomsättning", &[1000.0, 1110.0]),
        ("Varukostnad", &[-400.0, -450.0]),
        ("Bruttoresultat", &[600.0, 660.0]),
        ("Pers.kostnader", &[-300.0, -310.0]),
        ("Verktyg och förbrukning", &[-52.0, -57.0]),
        ("Rörelseresultat före avskrivningar", &[248.0, 293.0]),
        ("EBITDA-marginal", &[24.8, 26.4]),
    ];

    #[test]
    fn words_and_sums_together() {
        let lines = table(&PACK);
        let found = matches(&lines, &Memory::new());
        let key = |at: usize| found[at].metric.map(|m| m.get().key.as_str());
        assert_eq!(
            [key(0), key(2), key(3), key(4)],
            [Some("sales"), Some("sales"), Some("direct_costs"), Some("gross_profit")]
        );
        assert!(!found[0].counted && found[2].counted, "a sum and its parts are not counted twice");
        // The words are only close, but the sum agrees.
        assert_eq!((key(5), found[5].how), (Some("personnel"), How::Sums));
        // Nobody knows these words. The place in the table says that they are a cost.
        assert_eq!((found[6].how, found[6].guess.unwrap().get().key.as_str()), (How::Open, "other_costs"));
        assert_eq!((key(7), found[8].how), (Some("ebitda"), How::Unused));
        assert_eq!((found[3].factor, found[2].factor), (-1000.0, 1000.0));
        let facts = facts(&lines, &found);
        assert_eq!(facts.keys().filter(|(m, _)| *m == Metric::of("sales")).count(), 2);
    }

    #[test]
    fn a_decision_is_remembered() {
        let memory = Memory::from([("verktyg och förbrukning".to_owned(), Some(Metric::of("other_costs")))]);
        assert_eq!(keys(&PACK, &memory)[6], ("other_costs".into(), How::Memory));
    }

    #[test]
    fn an_ebitda_with_one_off_costs_added_back() {
        let found = keys(
            &[
                ("Net sales", &[1000.0, 1100.0]),
                ("Personnel costs", &[700.0, 720.0]),
                ("Items affecting comparability", &[31.0, 17.0]),
                ("EBITDA", &[331.0, 397.0]),
            ],
            &Memory::new(),
        );
        assert_eq!(found[3], ("adjusted_ebitda".into(), How::Sums));
    }

    #[test]
    fn an_ebit_without_depreciation_is_asked_about() {
        let found = keys(
            &[
                ("Omsättning", &[1000.0, 1100.0]),
                ("Personalkostnader", &[700.0, 720.0]),
                ("Rörelseresultat", &[300.0, 380.0]),
            ],
            &Memory::new(),
        );
        assert_eq!(found[2], ("-".into(), How::Open));
    }
}
