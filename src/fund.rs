//! What a person knows about the fund and no report says: what was paid, the terms of the loans, listed peers. It is one
//! text file, `fund.toml`.

use std::collections::BTreeMap;

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

use crate::metrics::Metric;
use crate::month::Month;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fund {
    pub name: String,
    #[serde(default)]
    pub about: String,
    pub currency: String,
    /// The month that is looked at. If it is missing, the newest one with a report.
    pub month: Option<Month>,
    /// Reports come every month, or every three months.
    #[serde(default = "one")]
    pub every: i32,
    /// What one unit of a currency was worth on the last day of a month, in the currency of the fund.
    #[serde(default)]
    pub rates: BTreeMap<String, BTreeMap<Month, f64>>,
    #[serde(rename = "company")]
    pub companies: Vec<Company>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Company {
    pub name: String,
    /// The folder with its reports.
    pub folder: String,
    #[serde(default)]
    pub about: String,
    pub currency: String,
    /// The first month of its financial year.
    #[serde(default = "one")]
    pub year_starts: i32,
    /// The part that the fund owns, 0.72 for 72%.
    #[serde(default = "whole")]
    pub owned: f64,
    pub bought: Option<Bought>,
    /// Enterprise value to EBITDA of similar listed companies, in the middle of the group.
    #[serde(default)]
    pub peers: BTreeMap<Month, f64>,
    /// Money between the fund and the company after the purchase, in the currency of the fund. Positive if the fund
    /// received it.
    #[serde(default)]
    pub paid_out: BTreeMap<Month, f64>,
    /// Values that the owner has set itself. They are used as they are, and not calculated.
    #[serde(default)]
    pub valued: BTreeMap<Month, Valued>,
    pub covenant: Option<Covenant>,
    /// Texts that a person wrote instead of the ones that the program writes.
    #[serde(default)]
    pub text: BTreeMap<Month, String>,
}

/// The purchase, in the currency of the company.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bought {
    pub month: Month,
    /// The number that the price was a multiple of. A company without a profit is often priced on its sales.
    #[serde(default = "adjusted_ebitda")]
    pub on: String,
    /// That number for the twelve months before.
    pub amount: f64,
    pub multiple: f64,
    pub net_debt: f64,
    /// The peers on that day.
    pub peers: f64,
}

/// A value from somebody else, in the currency of the fund.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Valued {
    pub value: f64,
    pub multiple: f64,
    /// What they wrote about the change.
    #[serde(default)]
    pub said: String,
}

/// Net debt to EBITDA of the last twelve months, tested at the end of each quarter.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Covenant {
    /// The limit from a month on.
    pub limit: BTreeMap<Month, f64>,
    /// The loan agreement allows to add one-off costs back.
    #[serde(default)]
    pub one_offs_added_back: bool,
}

fn adjusted_ebitda() -> String {
    "adjusted_ebitda".into()
}

fn one() -> i32 {
    1
}

fn whole() -> f64 {
    1.0
}

/// The newest entry that is not after a month.
pub fn latest(list: &BTreeMap<Month, f64>, month: Month) -> Option<f64> {
    list.range(..=month).next_back().map(|(_, value)| *value)
}

impl Fund {
    pub fn read(text: &str) -> Result<Self> {
        let fund: Self = toml::from_str(text).context("fund.toml can't be read")?;
        ensure!(matches!(fund.every, 1 | 3), "“every” has to be 1 or 3 months");
        for company in &fund.companies {
            let name = &company.name;
            ensure!((1..=12).contains(&company.year_starts), "{name}: “year_starts” is a month from 1 to 12");
            ensure!(
                company.owned > 0.0 && company.owned <= 1.0,
                "{name}: “owned” is a part of 1, such as 0.72"
            );
            let multiples = company.valued.values().map(|v| v.multiple);
            ensure!(multiples.into_iter().all(|m| m > 0.0), "{name}: a multiple has to be more than zero");
            if let Some(bought) = &company.bought {
                ensure!(bought.peers > 0.0, "{name}: the multiple of the peers has to be more than zero");
                ensure!(Metric::find(&bought.on).is_some(), "{name}: there is no number “{}”", bought.on);
            }
            ensure!(
                company.currency == fund.currency || fund.rates.contains_key(&company.currency),
                "{name}: there are no rates for {}",
                company.currency
            );
        }
        Ok(fund)
    }

    /// The worth of one unit of a currency in the currency of the fund.
    pub fn rate(&self, currency: &str, month: Month) -> Option<f64> {
        if currency == self.currency { Some(1.0) } else { latest(self.rates.get(currency)?, month) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mistakes_in_the_file_are_named() {
        let company = "[[company]]\nname = \"A\"\nfolder = \"a\"\ncurrency = \"NOK\"\n";
        let head = "name = \"F\"\ncurrency = \"SEK\"\n";
        assert_eq!(
            Fund::read(&format!("{head}{company}")).unwrap_err().to_string(),
            "A: there are no rates for NOK"
        );
        let fund = Fund::read(&format!("{head}rates.NOK.\"2026-09\" = 0.95\n{company}")).unwrap();
        assert_eq!(fund.rate("NOK", Month::new(2026, 11)), Some(0.95));
        assert!(Fund::read(&format!("{head}owner = 1\n{company}")).is_err());
    }
}
