//! Compares the words of a company with the words that the program knows.

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::metrics::{Metric, unused};
use crate::words::{Measure, Unit};

/// A label without what does not matter: numbers of accounts, units, "total", dots and capital letters.
pub fn clean(label: &str) -> String {
    // "Operating profit (EBITA)" says in brackets what it is.
    if let Some((_, inside)) = label.split_once('(')
        && let Some((inside, _)) = inside.split_once(')')
        && let short = inside.trim().to_lowercase()
        && matches!(short.as_str(), "ebitda" | "ebita" | "ebit")
        && !label.to_lowercase().starts_with(&short)
    {
        return short;
    }
    let mut text = String::new();
    let mut depth = 0;
    for c in label.chars().flat_map(char::to_lowercase) {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            _ if depth > 0 => {}
            '.' | ':' | '*' | '/' | '=' | '"' | '_' => text.push(' '),
            '&' => text.push_str(" and "),
            '¹' | '²' | '³' => {}
            '–' | '‑' => text.push('-'),
            c => text.push(c),
        }
    }
    // "Sales, SEK m"
    let text = match text.rsplit_once(',') {
        Some((words, unit)) if Unit::alone(unit) => words.to_owned(),
        _ => text.replace(',', " "),
    };
    // American and British letters.
    let text = text.replace("ization", "isation").replace("ized", "ised").replace("d and a", "d&a");
    // In print, the number of an account can touch the label: "3060Varulager".
    let label = text.trim_start_matches(|c: char| c.is_ascii_digit());
    let touches = text.len() - label.len() >= 4 && label.starts_with(char::is_alphabetic);
    let text = if touches { label } else { &text };
    let mut words: Vec<&str> = text.split_whitespace().skip_while(|word| *word == "-").collect();
    while words.len() > 1 && (words[0].bytes().all(|b| b.is_ascii_digit()) || is_total(words[0])) {
        words.remove(0);
    }
    while words.len() > 1 && (is_total(words[words.len() - 1]) || Unit::alone(words[words.len() - 1])) {
        words.pop();
    }
    words.join(" ").trim_matches(['-', ' ']).to_owned()
}

fn is_total(word: &str) -> bool {
    matches!(word, "total" | "totala" | "totalt" | "summa" | "sum" | "varav" | "of" | "which" | "whereof")
}

/// "Of which rent" is already in the line above.
pub fn is_part(label: &str) -> bool {
    let label = label.trim_start_matches(['-', '–', ' ']).to_lowercase();
    ["varav", "of which", "whereof", "därav"].iter().any(|word| label.starts_with(word))
}

/// "Gross margin 45.2" in a table of thousands is a percentage, with or without the sign.
pub fn is_ratio(label: &str, unit: Unit) -> bool {
    let label = label.to_lowercase();
    unit.measure == Some(Measure::Percent)
        || [
            "tillväxt",
            "growth",
            "andel ",
            "share of",
            "per anställd",
            "per employee",
            "dagar",
            "days",
            "i % av",
        ]
        .iter()
        .any(|word| label.contains(word))
}

static KNOWN: LazyLock<HashMap<&str, Metric>> = LazyLock::new(|| {
    Metric::all()
        .flat_map(|metric| metric.get().words.iter().map(move |word| (word.as_str(), metric)))
        .collect()
});

/// The metric with exactly this name, or of the family that the name belongs to.
pub fn known(clean: &str) -> Option<Metric> {
    KNOWN.get(clean).copied().or_else(|| family(clean)).or_else(|| joined(clean))
}

/// "Raw materials and subcontractors" are two names of one metric.
fn joined(clean: &str) -> Option<Metric> {
    let (one, other) = [" och ", " and ", " og ", " & "].iter().find_map(|and| clean.split_once(and))?;
    known(one).filter(|metric| known(other) == Some(*metric))
}

/// Some lines come in many variants: "depreciation of" every kind of asset, "increase in" every kind of debtor.
fn family(clean: &str) -> Option<Metric> {
    let has = |words: &[&str]| words.iter().any(|word| clean.contains(word));
    let starts = |words: &[&str]| words.iter().any(|word| clean.starts_with(word));
    let shares =
        ["finansiell", "financial", "andelar", "aktier", "shares", "subsid", "dotter", "koncern", "group"];
    if has(&shares) || is_unused(clean) {
        return None;
    }
    let asset = [
        "materiella",
        "tangible",
        "inventarier",
        "nyttjanderätt",
        "right-of-use",
        "fixed assets",
        "equipment",
    ];
    let working = [
        "varulager",
        "fordringar",
        "rörelseskuld",
        "kortfristiga skulder",
        "rörelsekapital",
        "leverantörsskulder",
        "inventor",
        "receivable",
        "payable",
        "working capital",
        "operating liabilities",
    ];
    let moves = ["ökning", "minskning", "förändring", "change", "increase", "decrease"];
    let write_down = ["avskrivning", "nedskrivning", "av- och nedskrivning", "depreciation", "amortisation"];
    if starts(&write_down) && has(&asset) {
        Some(Metric::of("depreciation"))
    } else if starts(&["investering", "förvärv av", "investment", "acquisition of", "purchase of"])
        && has(&asset)
    {
        Some(Metric::of("capex"))
    } else if has(&moves)
        && has(&working)
        && !has(&["långfristig", "long-term"])
        && !starts(&["operating income", "rörelseintäkter", "rörelsens intäkter"])
    {
        Some(Metric::of("working_capital_change"))
    } else {
        None
    }
}

/// The line is one of those that no analysis needs.
pub fn is_unused(clean: &str) -> bool {
    // Such as "cash flow from operating activities before changes in working capital".
    const OTHER: [&str; 9] = [
        "före förändring",
        "before change",
        "beginning of",
        "periodens början",
        "årets början",
        "after tax",
        "efter skatt",
        "non-interest",
        "icke räntebärande",
    ];
    OTHER.iter().any(|part| clean.contains(part)) || unused().iter().any(|word| word == clean)
}

/// Words that are in the names of many metrics, such as "costs", say little about which one it is.
static WEIGHTS: LazyLock<HashMap<&str, f64>> = LazyLock::new(|| {
    let mut metrics: HashMap<&str, Vec<Metric>> = HashMap::new();
    for (words, metric) in KNOWN.iter() {
        for word in words.split(' ') {
            let with = metrics.entry(word).or_default();
            if !with.contains(metric) {
                with.push(*metric);
            }
        }
    }
    metrics.into_iter().map(|(word, with)| (word, 1.0 / (with.len() as f64).sqrt())).collect()
});

fn weight(word: &str) -> f64 {
    WEIGHTS.get(word).copied().unwrap_or(match word {
        "och" | "and" | "of" | "av" | "för" | "for" | "i" | "in" | "the" | "till" | "to" | "from"
        | "från" => 0.1,
        _ => 0.8,
    })
}

/// How much a word of a label is the same as a word of a name, from 0 to 1: "kostn" is short for "kostnader", and
/// "persnal" has a typo.
fn alike(word: &str, name: &str) -> f64 {
    if word == name {
        return 1.0;
    }
    let count = word.chars().count().min(name.chars().count());
    let (short, long) = if word.chars().count() == count { (word, name) } else { (name, word) };
    // A longer word that starts like the name is a plural, or something else: "banklån" is no "bank".
    if count >= 3
        && long.starts_with(short)
        && (short == word || long.chars().count() <= count + 3 && count > 4)
    {
        return 0.9;
    }
    if count >= 5 && one_typo(short, long) {
        return 0.9;
    }
    // "perskostnader" is "personalkostnader" with letters left out in the middle.
    let same_start = short.chars().zip(long.chars()).take_while(|(a, b)| a == b).count();
    let same_end = short.chars().rev().zip(long.chars().rev()).take_while(|(a, b)| a == b).count();
    if same_start >= 3 && same_end >= 3 && same_start + same_end >= count {
        return 0.85;
    }
    // "råvarukostnader" ends like "varukostnader". Swedish joins words that English writes apart.
    if count >= 7 && long.ends_with(short) { 0.7 } else { 0.0 }
}

/// One letter is missing, wrong or swapped with the next one.
fn one_typo(short: &str, long: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (short.chars().collect(), long.chars().collect());
    let start = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[start..], &b[start..]);
    match b.len() - a.len() {
        0 => a.len() < 2 || a[1..] == b[1..] || (a[0], a[1]) == (b[1], b[0]) && a[2..] == b[2..],
        1 => a == &b[1..],
        _ => false,
    }
}

/// How close a label is to one name of a metric, from 0 to 1.
fn closeness(label: &[&str], name: &str) -> f64 {
    // Swedish writes words together that a short form can split: "pers kostnader".
    let together = alike(&label.concat(), &name.replace(' ', ""));
    let name: Vec<&str> = name.split(' ').collect();
    let mut used = vec![false; name.len()];
    let mut shared = 0.0;
    for word in label {
        let best = (0..name.len()).filter(|&at| !used[at]).map(|at| (at, alike(word, name[at])));
        if let Some((at, score)) = best.max_by(|a, b| a.1.total_cmp(&b.1)).filter(|(_, score)| *score > 0.0) {
            used[at] = true;
            shared += score * (weight(word) + weight(name[at]));
        }
    }
    let words = shared / label.iter().chain(&name).map(|word| weight(word)).sum::<f64>();
    if together >= 0.85 { words.max(together) } else { words }
}

/// The closest metric, how close it is, and how close the second one is.
pub fn closest(clean: &str) -> Option<(Metric, f64, f64)> {
    let label: Vec<&str> = clean.split(' ').collect();
    let mut best: Vec<(Metric, f64)> = Metric::all()
        .map(|metric| {
            (metric, metric.get().words.iter().map(|word| closeness(&label, word)).fold(0.0, f64::max))
        })
        .collect();
    best.sort_by(|a, b| b.1.total_cmp(&a.1));
    (best[0].1 > 0.0).then(|| (best[0].0, best[0].1, best[1].1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_cleaned() {
        assert_eq!(clean("Summa personalkostnader (tkr)"), "personalkostnader");
        assert_eq!(clean("3010 Försäljning varor"), "försäljning varor");
        assert_eq!(clean("3060Varulager"), "varulager");
        assert_eq!(clean("Adj. EBITDA, SEK m"), "adj ebitda");
        assert_eq!(clean("TOTAL REVENUE"), "revenue");
        assert_eq!(clean("- varav hyror"), "hyror");
        assert_eq!(clean("Rörelseresultat (EBITA)"), "ebita");
        assert!(is_part("- varav hyror") && !is_part("Hyror"));
    }

    #[test]
    fn close_words_find_their_metric() {
        for (label, key) in [
            ("övr ext kostn", "other_costs"),
            ("perskostnader", "personnel"),
            ("personalkostander", "personnel"),
            ("försäljning tjänster", "sales"),
            ("banklån sek", "debt"),
        ] {
            let (metric, score, second) = closest(label).unwrap();
            assert_eq!(metric.get().key, key, "{label} {score} {second}");
        }
        assert_eq!(known("tb1"), Some(Metric::of("gross_profit")));
        assert_eq!(known("råvaror och legoarbeten"), Some(Metric::of("direct_costs")));
        assert_eq!(known("råvaror och löner"), None);
    }
}
