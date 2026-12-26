//! What the words around a table mean: which months a column has, if it is a budget, and in which unit it is.

use serde::{Deserialize, Serialize};

use crate::month::{Month, month_named};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scenario {
    Actual,
    Budget,
    Forecast,
}

/// How long the time of a column is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Span {
    /// This many months, up to the month of the column.
    Months(i32),
    Quarter(i32),
    Half(i32),
    /// From the first month of the financial year.
    ToDate,
    Year,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Measure {
    Money,
    Percent,
    /// Pieces, people, tons and so on.
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Unit {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<f64>,
    #[serde(skip)]
    pub currency: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub measure: Option<Measure>,
}

impl Unit {
    /// This unit, with what it does not say taken from another one.
    pub fn or(self, other: Self) -> Self {
        Self {
            scale: self.scale.or(other.scale),
            currency: self.currency.or(other.currency),
            measure: self.measure.or(other.measure),
        }
    }
}

/// What the headings of a column say.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Heading {
    pub scenario: Option<Scenario>,
    /// The same time a year earlier.
    pub year_before: bool,
    /// A difference, an index or an opening balance. The program calculates these itself.
    pub ignored: bool,
    pub span: Option<Span>,
    pub month: Option<i32>,
    /// The first month in "January–September".
    pub from: Option<i32>,
    pub year: Option<i32>,
    pub unit: Unit,
}

const CURRENCIES: [&str; 6] = ["SEK", "NOK", "DKK", "EUR", "USD", "GBP"];

/// A word or number in small letters, and the sign right before it.
struct Token {
    text: String,
    before: char,
}

fn tokens(text: &str) -> Vec<Token> {
    let mut tokens: Vec<Token> = Vec::new();
    let mut before = ' ';
    let mut word = String::new();
    let mut end = |word: &mut String, before: char| {
        if !word.is_empty() {
            let cut = boundary(word);
            let rest = word.split_off(cut);
            tokens.push(Token { text: std::mem::take(word), before });
            if !rest.is_empty() {
                tokens.push(Token { text: rest, before: ' ' });
            }
        }
    };
    for c in text.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            word.push(c);
            continue;
        }
        end(&mut word, before);
        before = match c {
            '–' | '—' | '−' | '‑' => '-',
            c => c,
        };
        if matches!(before, '%' | '€' | '$' | 'δ' | '+') {
            word.push(before);
            end(&mut word, ' ');
            before = ' ';
        }
    }
    end(&mut word, before);
    tokens
}

/// Where "nov26", "fy26" and "2026q3" are two words. "Q3" and "R12" stay whole.
fn boundary(word: &str) -> usize {
    let digits = word.chars().take_while(char::is_ascii_digit).count();
    let letters = word.chars().take_while(|c| c.is_alphabetic()).map(char::len_utf8).sum::<usize>();
    if digits == 4 && word.len() > 4 && !word.as_bytes()[4].is_ascii_digit() {
        4
    } else if (letters >= 3 || word.starts_with("fy"))
        && word[letters..].starts_with(|c: char| c.is_ascii_digit())
    {
        letters
    } else {
        word.len()
    }
}

fn year(number: i32) -> Option<i32> {
    match number {
        15..=40 => Some(2000 + number),
        2015..=2040 => Some(number),
        _ => None,
    }
}

impl Heading {
    pub fn read(text: &str) -> Self {
        let tokens = tokens(text);
        let word = |at: usize| tokens.get(at).map_or("", |t| t.text.as_str());
        let number = |at: usize| word(at).parse::<i32>().ok();
        let small = |at: usize| number(at).filter(|_| word(at).len() <= 2);
        let mut heading = Self { unit: Unit::read(&tokens), ..Self::default() };
        // The place of the last name of a month, quarter or financial year, after which "26" is a year.
        let mut named: Option<usize> = None;
        let mut at = 0;
        while at < tokens.len() {
            let token = &tokens[at];
            let mut used = 1;
            if let Some(month) = month_named(&token.text) {
                let range = heading.month.is_some()
                    && named.is_some_and(|from| {
                        (from + 1..=at)
                            .any(|i| tokens[i].before == '-' || matches!(word(i), "to" | "till" | "til"))
                    });
                if range {
                    heading.from = heading.month;
                }
                heading.month = Some(month);
                named = Some(at);
            } else if let Some(n) = number(at) {
                let digits = token.text.len();
                let next = tokens.get(at + 1).map_or(' ', |t| t.before);
                if digits == 4 && year(n).is_some() {
                    heading.year = Some(n);
                    if let (Some(second), '-' | '/' | '.') = (small(at + 1), next) {
                        used = 2;
                        if second == (n + 1) % 100 {
                            heading.year = Some(n + 1); // the financial year 2025/26
                        } else if (1..=12).contains(&second) {
                            heading.month = Some(second);
                            // The day, if there is one.
                            used += usize::from(
                                tokens.get(at + 2).is_some_and(|t| t.before == next)
                                    && small(at + 2).is_some(),
                            );
                        } else {
                            used = 1;
                        }
                    }
                } else if digits == 4
                    && year(n / 100).is_some()
                    && (1..=12).contains(&(n % 100))
                    // "3110 Injuries" has the number of an account.
                    && (tokens.len() == 1
                        || (0..tokens.len()).any(|i| i != at && Self::read(word(i)) != Self::default()))
                {
                    (heading.year, heading.month) = (year(n / 100), Some(n % 100));
                } else if digits == 6 && year(n / 100).is_some() && (1..=12).contains(&(n % 100)) {
                    (heading.year, heading.month) = (Some(n / 100), Some(n % 100));
                } else if digits == 8 && year(n / 10_000).is_some() && (1..=12).contains(&(n / 100 % 100)) {
                    (heading.year, heading.month) = (Some(n / 10_000), Some(n / 100 % 100));
                } else if let (true, Some(second), '/' | '.' | '-') = (digits <= 2, small(at + 1), next) {
                    // A day and a month in either order, or the year 26 and a month.
                    let year_after = number(at + 2).and_then(year);
                    let (month, year_here) = match (n, second) {
                        (13.., 1..=12) if year_after.is_none() && next == '-' => (second, year(n)),
                        (1..=12, 13..) => (n, None),
                        (_, 1..=12) => (second, None),
                        _ => (0, None),
                    };
                    if month > 0 {
                        heading.month = Some(month);
                        heading.year = year_here.or(year_after).or(heading.year);
                        used = 2 + usize::from(year_after.is_some());
                    }
                } else if digits <= 2 && named == at.checked_sub(1) && named.is_some() && year(n).is_some() {
                    // Not in "Nov 30, 2026", where a year follows.
                    let year_follows = number(at + 1).is_some_and(|y| year(y).is_some() && y > 100);
                    heading.year = if year_follows { heading.year } else { year(n) };
                }
            } else {
                heading.word(&token.text, word(at + 1), at.checked_sub(1).map_or("", word));
                if heading.span.is_some() && token.text.len() <= 3 {
                    named = Some(at);
                }
            }
            at += used;
        }
        heading
    }

    fn word(&mut self, word: &str, next: &str, last: &str) {
        let twelve = |w: &str| matches!(w, "12" | "12m" | "twelve" | "tolv");
        match word {
            "utfall" | "utf" | "actual" | "actuals" | "act" | "verkligt" | "verklig" | "outcome"
            | "faktisk" => self.scenario = Some(Scenario::Actual),
            "budget" | "budgeterat" | "budgeted" | "bud" | "budg" | "plan" | "budsjett" => {
                self.scenario = Some(Scenario::Budget)
            }
            "prognos" | "prognose" | "forecast" | "fcst" | "fc" => self.scenario = Some(Scenario::Forecast),
            "avvikelse" | "avvik" | "avv" | "diff" | "differens" | "difference" | "variance" | "var"
            | "change" | "förändring" | "förändr" | "endring" | "index" | "delta" | "δ" | "vs" | "mot"
            | "growth" | "tillväxt" | "ib" | "ingående" | "opening" | "total" | "totalt" | "summa"
            | "andel" | "share" => self.ignored = true,
            "py" | "ly" | "fjolår" | "fjolåret" | "ifjol" | "fgår" | "fjor" | "fjoråret" => {
                self.year_before = true
            }
            "föregående" | "föreg" | "fg" | "förra" | "prior" | "previous" | "prev" | "forrige" | "last"
            | "senaste" | "rullande" | "rolling" | "siste" | "past" => {
                if twelve(next) {
                    self.span = Some(Span::Months(12));
                } else if next.starts_with("år") || next == "året" || next == "year" || next == "yr" {
                    self.year_before = true;
                } else if matches!(next, "månad" | "mån" | "month" | "period") {
                    self.ignored = true;
                }
            }
            "f" if next == "å" => self.year_before = true,
            "r12" | "r12m" | "rtm" | "ltm" | "ttm" | "l12m" => self.span = Some(Span::Months(12)),
            "3m" | "6m" | "9m" | "12m" => {
                self.span = Some(Span::Months(word.trim_end_matches('m').parse().expect("a number")))
            }
            "ack" | "ackum" | "ackumulerat" | "ackumulerad" | "acc" | "ytd" | "cumulative" | "hittills"
            | "hittil" => self.span = Some(Span::ToDate),
            "date" if last == "to" => self.span = Some(Span::ToDate),
            "helår" | "helåret" | "fullyear" | "fy" => self.span = Some(Span::Year),
            "full" if next == "year" => self.span = Some(Span::Year),
            "hela" if next.starts_with("år") => self.span = Some(Span::Year),
            "månad" | "månaden" | "mån" | "måned" | "month" | "mth" | "mtd" if self.span.is_none() => {
                self.span = Some(Span::Months(1))
            }
            "kvartal" | "kvartalet" | "quarter" | "qtr" => self.span = Some(Span::Months(3)),
            "h1" | "h2" => self.span = Some(Span::Half(i32::from(word == "h2") + 1)),
            _ => {
                let quarter = word.strip_prefix("kv").or(word.strip_prefix('q'));
                if let Some(quarter @ 1..=4) = quarter.and_then(|q| q.parse().ok()) {
                    self.span = Some(Span::Quarter(quarter));
                }
            }
        }
    }

    /// The heading says something about time or about budget and actual.
    pub fn says_when(&self) -> bool {
        self.scenario.is_some()
            || self.year_before
            || self.ignored
            || self.span.is_some()
            || self.month.is_some()
            || self.year.is_some()
    }

    /// The last month that the heading names.
    pub fn named_month(&self) -> Option<Month> {
        Some(Month::new(self.year?, self.month?))
    }
}

impl Unit {
    pub fn of(text: &str) -> Self {
        Self::read(&tokens(text))
    }

    fn read(tokens: &[Token]) -> Self {
        let mut unit = Self::default();
        let mut money = |scale: Option<f64>, currency: Option<&'static str>| {
            unit.scale = scale.or(unit.scale);
            unit.currency = currency.or(unit.currency);
            unit.measure = Some(Measure::Money);
        };
        let scale_of = |word: &str| match word {
            "k" | "t" | "000" | "000s" | "tusen" | "tusental" | "thousand" | "thousands" => Some(1e3),
            "m" | "mn" | "mln" | "million" | "millions" | "miljon" | "miljoner" => Some(1e6),
            "bn" | "md" | "mdr" | "billion" | "miljarder" => Some(1e9),
            _ => None,
        };
        let mut other = None;
        for (at, token) in tokens.iter().enumerate() {
            let word = token.text.as_str();
            let near = |at: Option<usize>| at.and_then(|at| tokens.get(at)).map_or("", |t| t.text.as_str());
            let currency = CURRENCIES.into_iter().find_map(|code| {
                let low = code.to_lowercase();
                let rest = word.strip_prefix(&low).or(word.strip_suffix(&low))?;
                (rest.is_empty() || scale_of(rest).is_some()).then(|| (code, scale_of(rest)))
            });
            match (word, currency) {
                (_, Some((code, scale))) => {
                    // "SEK m", "M SEK", "SEK '000"
                    let scale = scale.or(scale_of(near(Some(at + 1)))).or(scale_of(near(at.checked_sub(1))));
                    money(scale, Some(code));
                }
                ("kr" | "kronor", _) => money(Some(scale_of(near(at.checked_sub(1))).unwrap_or(1.0)), None),
                ("tkr" | "kkr", _) => money(Some(1e3), None),
                ("mkr" | "mnkr" | "mkkr", _) => money(Some(1e6), None),
                ("mdkr" | "mdrkr", _) => money(Some(1e9), None),
                ("teur", _) => money(Some(1e3), Some("EUR")),
                ("€", _) => money(scale_of(near(Some(at + 1))), Some("EUR")),
                ("$", _) => money(scale_of(near(Some(at + 1))), Some("USD")),
                ("thousands" | "tusental" | "millions" | "miljoner" | "000s", _) => {
                    money(scale_of(word), None)
                }
                ("%" | "procent" | "percent", _) => other = Some(Measure::Percent),
                (
                    "st" | "antal" | "number" | "fte" | "ton" | "tonn" | "tonnes" | "tco2e" | "mwh" | "kwh"
                    | "gwh" | "tim",
                    _,
                ) => other = Some(Measure::Other),
                _ => {}
            }
        }
        unit.measure = other.or(unit.measure);
        unit
    }

    /// The text has a unit and nothing else, such as "SEK m" or "Belopp i tkr".
    pub fn alone(text: &str) -> bool {
        let known = |t: &Token| {
            let small = Self::read(std::slice::from_ref(t));
            small != Self::default()
                || matches!(
                    t.text.as_str(),
                    "belopp"
                        | "beløp"
                        | "amounts"
                        | "amount"
                        | "i"
                        | "in"
                        | "k"
                        | "m"
                        | "t"
                        | "mn"
                        | "mln"
                        | "000"
                        | "million"
                        | "thousand"
                        | "tusen"
                )
        };
        Self::of(text) != Self::default() && tokens(text).iter().all(known)
    }
}

/// A number as people type it: "1 234,5", "(12)", "−3.4", "1.234.567". A dash is zero. `comma` tells what a comma
/// before three digits is.
pub fn number(text: &str, comma: Comma) -> Option<f64> {
    let text = text.trim();
    if matches!(text, "-" | "–" | "—" | "−") {
        return Some(0.0);
    }
    let (inside, brackets) = match text.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        Some(inside) => (inside, true),
        None => (text, false),
    };
    let mut digits = String::new();
    let mut negative = brackets;
    let count = inside.chars().count();
    for (at, c) in inside.chars().enumerate() {
        match c {
            '0'..='9' | '.' | ',' => digits.push(c),
            '-' | '–' | '−' if at == 0 || at + 1 == count => negative = true,
            '+' if at == 0 => {}
            '%' if at + 1 == count => {}
            '\'' | '’' => {}
            c if c.is_whitespace() => {}
            _ => return None,
        }
    }
    if !digits.starts_with(|c: char| c.is_ascii_digit()) && !digits.starts_with(['.', ',']) {
        return None;
    }
    let points = digits.matches('.').count();
    let commas = digits.matches(',').count();
    let last = digits.rfind(['.', ',']);
    let three_after = last.is_some_and(|at| digits.len() - at == 4);
    let plain = match (points, commas) {
        (0, 0) => digits,
        // The last of two different signs is the decimal one.
        (1.., 1..) => {
            let decimal = last.map(|at| digits.as_bytes()[at] as char)?;
            let group = if decimal == ',' { '.' } else { ',' };
            digits.replace(group, "").replace(decimal, ".")
        }
        (0, 1) if !three_after || comma == Comma::Decimal => digits.replace(',', "."),
        (1, 0) if !three_after || comma == Comma::Group => digits,
        _ if three_after => digits.replace(['.', ','], ""),
        _ => return None,
    };
    plain.parse::<f64>().ok().map(|n| if negative { -n } else { n })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comma {
    Decimal,
    Group,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn when(text: &str) -> (Option<i32>, Option<i32>, Option<Span>) {
        let heading = Heading::read(text);
        (heading.year, heading.month, heading.span)
    }

    #[test]
    fn dates_in_many_forms() {
        for text in [
            "nov-26",
            "Nov 2026",
            "2026-11",
            "2611",
            "202611",
            "2026-11-30",
            "30/11/2026",
            "11/30 2026",
            "30 nov 2026",
            "Nov 30, 2026",
            "November 2026",
            "nov26",
            "30.11.2026",
            "26-11",
            "20261130",
        ] {
            assert_eq!(when(text), (Some(2026), Some(11), None), "{text}");
        }
        assert_eq!(when("2025/26"), (Some(2026), None, None));
        assert_eq!(when("Q3 2026"), (Some(2026), None, Some(Span::Quarter(3))));
        assert_eq!(when("Q3 26"), (Some(2026), None, Some(Span::Quarter(3))));
        assert_eq!(when("FY25"), (Some(2025), None, Some(Span::Year)));
        assert_eq!(when("2026 H1"), (Some(2026), None, Some(Span::Half(1))));
    }

    #[test]
    fn spans_and_scenarios() {
        let range = Heading::read("jan–sep 2026");
        assert_eq!((range.from, range.month, range.year), (Some(1), Some(9), Some(2026)));
        assert_eq!(Heading::read("Last 12 months").span, Some(Span::Months(12)));
        assert_eq!(Heading::read("Rullande 12 mån").span, Some(Span::Months(12)));
        assert_eq!(Heading::read("Ack. utfall").span, Some(Span::ToDate));
        assert_eq!(Heading::read("Ack. utfall").scenario, Some(Scenario::Actual));
        assert_eq!(Heading::read("Budget nov").scenario, Some(Scenario::Budget));
        assert!(Heading::read("Fg år").year_before && Heading::read("Last year").year_before);
        assert!(Heading::read("Avvikelse budget").ignored && Heading::read("Δ PY").ignored);
        assert_eq!(Heading::read("Sales and margin"), Heading::default());
    }

    #[test]
    fn units_in_many_forms() {
        for text in ["MSEK", "SEK m", "SEKm", "Mkr", "Belopp i mnkr", "SEK million", "(M SEK)", "mSEK"] {
            assert_eq!(Unit::of(text).scale, Some(1e6), "{text}");
            assert!(Unit::alone(text), "{text}");
        }
        for text in ["tkr", "KSEK", "SEK '000", "TSEK", "SEK thousand", "kkr", "SEKk"] {
            assert_eq!(Unit::of(text).scale, Some(1e3), "{text}");
        }
        assert_eq!(Unit::of("kr").scale, Some(1.0));
        assert_eq!(Unit::of("EUR m").currency, Some("EUR"));
        assert_eq!(Unit::of("EBITDA, %").measure, Some(Measure::Percent));
        assert!(!Unit::alone("Income statement items, EUR m"));
    }

    #[test]
    fn numbers_as_people_type_them() {
        let read = |text| number(text, Comma::Decimal);
        assert_eq!(read("1 234,5"), Some(1234.5));
        assert_eq!(read("1\u{a0}234"), Some(1234.0));
        assert_eq!(read("(12)"), Some(-12.0));
        assert_eq!(read("−3,4"), Some(-3.4));
        assert_eq!(read("12-"), Some(-12.0));
        assert_eq!(read("1.234.567"), Some(1234567.0));
        assert_eq!(read("1,234.5"), Some(1234.5));
        assert_eq!(read("1,234"), Some(1.234));
        assert_eq!(number("1,234", Comma::Group), Some(1234.0));
        assert_eq!(read("24,3 %"), Some(24.3));
        assert_eq!(read("–"), Some(0.0));
        assert_eq!([read("n/a"), read("Q3"), read(""), read("2026-11")], [None; 4]);
    }
}
