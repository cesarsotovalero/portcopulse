//! Months, and what they are called.

use std::fmt;
use std::str::FromStr;

use anyhow::{Error, anyhow};
use serde::{Deserialize, Serialize};

/// A month, counted from the start of year 0, so that months can be subtracted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Month(pub i32);

impl Month {
    /// `month` counts from 1.
    pub const fn new(year: i32, month: i32) -> Self {
        Self(year * 12 + month - 1)
    }

    pub fn year(self) -> i32 {
        self.0.div_euclid(12)
    }

    /// From 1 to 12.
    pub fn number(self) -> i32 {
        self.0.rem_euclid(12) + 1
    }

    pub const fn plus(self, months: i32) -> Self {
        Self(self.0 + months)
    }

    /// "November 2026"
    pub fn name(self) -> String {
        const NAMES: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        format!("{} {}", NAMES[self.number() as usize - 1], self.year())
    }

    /// The first month of the financial year that this month is in.
    pub fn year_start(self, first: i32) -> Self {
        self.plus(-(self.number() - first).rem_euclid(12))
    }
}

impl fmt::Display for Month {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{:02}", self.year(), self.number())
    }
}

impl FromStr for Month {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Error> {
        let parts = text.split_once('-').and_then(|(y, m)| Some((y.parse().ok()?, m.parse().ok()?)));
        match parts {
            Some((year @ 1900..=2200, month @ 1..=12)) => Ok(Self::new(year, month)),
            _ => Err(anyhow!("“{text}” is not a month such as 2026-11")),
        }
    }
}

impl TryFrom<String> for Month {
    type Error = Error;

    fn try_from(text: String) -> Result<Self, Error> {
        text.parse()
    }
}

impl From<Month> for String {
    fn from(month: Month) -> Self {
        month.to_string()
    }
}

/// The number of a month from its Swedish, English or Norwegian name, whole or cut.
pub fn month_named(word: &str) -> Option<i32> {
    const NAMES: [&[&str]; 12] = [
        &["january", "januari", "januar"],
        &["february", "februari", "februar"],
        &["march", "mars"],
        &["april"],
        &["may", "maj", "mai"],
        &["june", "juni"],
        &["july", "juli"],
        &["august", "augusti"],
        &["september"],
        &["october", "oktober"],
        &["november"],
        &["december", "desember"],
    ];
    let len = word.chars().count();
    if len < 3 {
        return None;
    }
    // "mar" is March, and "sept" is as good as "sep".
    let fits = |name: &&str| *name == word || (len <= 4 && name.starts_with(word));
    NAMES.iter().position(|names| names.iter().any(|n| fits(n))).map(|at| at as i32 + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_count_across_years() {
        let month: Month = "2026-02".parse().unwrap();
        assert_eq!(month.plus(-3).to_string(), "2025-11");
        assert_eq!(month.year_start(1).to_string(), "2026-01");
        assert_eq!(month.year_start(5).to_string(), "2025-05");
        assert!("2026-13".parse::<Month>().is_err());
    }

    #[test]
    fn names_of_months() {
        let named = ["okt", "Oct", "maj", "may", "sept", "mars", "mar", "des"];
        assert_eq!(
            named.map(|n| month_named(&n.to_lowercase())),
            [Some(10), Some(10), Some(5), Some(5), Some(9), Some(3), Some(3), Some(12)]
        );
        assert_eq!([month_named("marginal"), month_named("ma"), month_named("novem")], [None; 3]);
    }
}
