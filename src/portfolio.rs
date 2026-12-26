//! A folder with a fund: `fund.toml`, `decisions.toml`, and a folder with reports for each company. The command line and
//! the page both work with it.

use std::collections::BTreeMap;

use anyhow::{Context, Result, ensure};
use serde::Serialize;

use crate::ask::{View, money};
use crate::books::{Books, Pack};
use crate::fund::Fund;
use crate::map::{How, Match, Memory, Why};
use crate::metrics::Metric;
use crate::month::Month;
use crate::table::Setting;

/// What a person decided, for each company by its folder.
pub type Decisions = BTreeMap<String, Memory>;

/// The file has the key of a metric for each label, or "" for a line that is not needed.
fn decisions(text: &str) -> Result<Decisions> {
    let read = |key: &String| {
        ensure!(key.is_empty() || Metric::find(key).is_some(), "there is no metric “{key}”");
        Ok(Metric::find(key))
    };
    let file: BTreeMap<String, BTreeMap<String, String>> = toml::from_str(text)?;
    let memory = |(folder, lines): (String, BTreeMap<String, String>)| {
        let lines = lines.iter().map(|(label, key)| Ok((label.clone(), read(key)?)));
        Ok((folder, lines.collect::<Result<_>>()?))
    };
    file.into_iter().map(memory).collect()
}

/// Somebody who only wants to try a few reports has no fund.toml. Then each folder is a company.
fn fund_of(files: &[(String, Vec<u8>)]) -> String {
    let folders: std::collections::BTreeSet<&str> =
        files.iter().filter_map(|(path, _)| Some(path.rsplit_once('/')?.0)).collect();
    let mut text = "name = \"Your reports\"\ncurrency = \"SEK\"\n".to_owned();
    for folder in folders {
        let folder = toml::Value::String(folder.into());
        text += &format!("[[company]]\nname = {folder}\nfolder = {folder}\ncurrency = \"SEK\"\n");
    }
    text
}

#[derive(Debug)]
pub struct Portfolio {
    pub fund: Fund,
    pub decisions: Decisions,
    /// In the order of the companies.
    pub books: Vec<Books>,
}

/// A line that a person has to decide.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Question {
    pub company: usize,
    /// As the company wrote it.
    pub line: String,
    /// The key of the decision.
    pub label: String,
    /// The metrics that fit best, the best one first.
    pub guesses: Vec<Metric>,
    pub why: Option<Why>,
    /// The newest report that has it, and its place there.
    pub pack: usize,
    pub at: usize,
    /// In so many reports.
    pub reports: usize,
}

impl Portfolio {
    /// `files` have paths from the folder of the fund, such as "tallmora-gjuteri/2026-11.xlsx". A file that can't be read
    /// does not stop the others: it comes back with its problem.
    pub fn read(files: &[(String, Vec<u8>)]) -> Result<(Self, Vec<String>)> {
        let text = |name: &str| -> Result<Option<&str>> {
            let file = files.iter().find(|(path, _)| path == name);
            file.map(|(_, data)| std::str::from_utf8(data).with_context(|| format!("{name} is no text")))
                .transpose()
        };
        let fund = match text("fund.toml")? {
            Some(text) => Fund::read(text)?,
            None => Fund::read(&fund_of(files))?,
        };
        let decisions = match text("decisions.toml")? {
            Some(text) => decisions(text).context("decisions.toml can't be read")?,
            None => Decisions::new(),
        };
        let mut problems = Vec::new();
        let books = fund
            .companies
            .iter()
            .map(|company| {
                let start = format!("{}/", company.folder);
                let setting = Setting { month: None, first: company.year_starts };
                let packs = files
                    .iter()
                    .filter_map(|(path, data)| Some((path.strip_prefix(&start)?, data)))
                    // Excel writes "~$" files next to an open one.
                    .filter(|(name, _)| !name.starts_with(['.', '~']))
                    .filter_map(|(name, data)| {
                        let pack = Pack::read(name, data, setting)
                            .map_err(|e| problems.push(format!("{start}{e:#}")))
                            .ok()?;
                        // A cell of Excel can hold whole kronor and show thousands. A page can't say so.
                        let printed = pack.sheets.iter().any(|sheet| sheet.paper.is_some());
                        if printed && pack.lines.iter().all(|line| line.unit.scale.is_none()) {
                            problems.push(format!(
                                "{start}{name} has no unit such as “tkr”, so its numbers are taken as they are"
                            ));
                        }
                        Some(pack)
                    })
                    .collect();
                Books::new(packs, decisions.get(&company.folder).unwrap_or(&Memory::new()))
            })
            .collect();
        Ok((Self { fund, decisions, books }, problems))
    }

    /// The month in which all reports should be there.
    pub fn month(&self) -> Option<Month> {
        self.fund.month.or_else(|| self.books.iter().flat_map(|b| &b.packs).map(|p| p.month).max())
    }

    /// A company at its newest report that is not after a month.
    pub fn view(&self, company: usize, month: Month) -> Option<View<'_>> {
        let books = &self.books[company];
        let newest = books.packs.iter().map(|p| p.month).filter(|m| *m <= month).max()?;
        Some(View { fund: &self.fund, company: &self.fund.companies[company], books, month: newest })
    }

    /// The sum of a number over all companies that have it, in the currency of the fund, and how it is written.
    pub fn total(&self, question: &str, month: Month) -> Option<(f64, String)> {
        let views = (0..self.books.len()).filter_map(|at| self.view(at, month));
        let amounts: Vec<f64> = views.filter_map(|view| Some(view.ask(question).ok()?.amount)).collect();
        let sum = amounts.iter().sum();
        (!amounts.is_empty()).then(|| (sum, money(&self.fund.currency, sum).0))
    }

    /// The values in the lines of carry, a program for fees and carried interest.
    pub fn values(&self, month: Month) -> String {
        let last_day =
            [31, if month.year() % 4 == 0 { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        let day = last_day[month.number() as usize - 1];
        let line = |at: usize| {
            let value = self.view(at, month)?.ask("value").ok()?.amount;
            let name = &self.fund.companies[at].name;
            Some(format!("{month}-{day} value \"{name}\" at {:.0}m\n", value / 1e6))
        };
        (0..self.books.len()).filter_map(line).collect()
    }

    /// Keeps a decision, and reads the lines of the company again with it.
    pub fn decide(&mut self, company: usize, label: &str, metric: Option<Metric>) {
        let memory = self.decisions.entry(self.fund.companies[company].folder.clone()).or_default();
        memory.insert(label.into(), metric);
        self.books[company].decide(memory);
    }

    /// For `decisions.toml`.
    pub fn decisions_text(&self) -> String {
        let key = |metric: &Option<Metric>| metric.map_or("", |m| &m.get().key);
        let file: BTreeMap<&String, BTreeMap<&String, &str>> = self
            .decisions
            .iter()
            .map(|(folder, memory)| (folder, memory.iter().map(|(label, m)| (label, key(m))).collect()))
            .collect();
        toml::to_string(&file).expect("texts can be written")
    }

    /// Every line that no rule was sure of, once for each company.
    pub fn questions(&self) -> Vec<Question> {
        let mut questions: Vec<Question> = Vec::new();
        for (company, books) in self.books.iter().enumerate() {
            let is_open = |m: &&Match, label: &str| m.how == How::Open && m.label == label;
            let first = questions.len();
            for (pack, found) in books.packs.iter().enumerate().rev() {
                for (at, line) in found.found.iter().enumerate().filter(|(_, m)| m.how == How::Open) {
                    if questions[first..].iter().any(|q| q.label == line.label) {
                        continue;
                    }
                    let has_it = |p: &&Pack| p.found.iter().any(|m| is_open(&m, &line.label));
                    questions.push(Question {
                        company,
                        line: found.lines[at].label.clone(),
                        label: line.label.clone(),
                        guesses: self.guesses(&line.label, line.guess),
                        why: line.why,
                        pack,
                        at,
                        reports: books.packs.iter().filter(has_it).count(),
                    });
                }
            }
        }
        questions
    }

    /// What was decided about the same words in another company comes first.
    fn guesses(&self, label: &str, guess: Option<Metric>) -> Vec<Metric> {
        let elsewhere = self.decisions.values().filter_map(|memory| *memory.get(label)?);
        let mut guesses: Vec<Metric> = Vec::new();
        for metric in elsewhere.chain(guess) {
            if !guesses.contains(&metric) {
                guesses.push(metric);
            }
        }
        guesses
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::example;
    use crate::say::{alerts, commentary, render};

    fn example() -> Portfolio {
        let (portfolio, problems) = Portfolio::read(&example::files().unwrap()).unwrap();
        assert!(problems.is_empty(), "{problems:?}");
        portfolio
    }

    #[test]
    fn something_happens_in_each_company_of_the_example() {
        let mut portfolio = example();
        let month = portfolio.month().unwrap();
        let about = |portfolio: &Portfolio, company: usize| -> Vec<&str> {
            alerts(&portfolio.view(company, month).unwrap(), month).iter().map(|alert| alert.about).collect()
        };
        let expected: [&[&str]; 8] = [
            &["Covenant"],
            &["Budget"],
            &["Cash", "Budget"],
            &["Budget"],
            &["Changed later"],
            &[],
            &["Covenant", "Budget", "One-off costs"],
            &["Report missing"],
        ];
        for (company, expected) in expected.into_iter().enumerate() {
            assert_eq!(about(&portfolio, company), expected, "{}", portfolio.fund.companies[company].name);
        }
        for company in 0..portfolio.fund.companies.len() {
            let view = portfolio.view(company, month).unwrap();
            let parts = render(&view, &commentary(&view, true));
            assert!(parts.len() > 8 && parts.iter().all(|part| part.problem.is_none()), "{parts:?}");
        }
        // One decision changes the reason.
        let reason = |portfolio: &Portfolio| {
            portfolio.view(1, month).unwrap().ask("reason ytd vs budget").unwrap().text
        };
        assert_eq!(reason(&portfolio), "higher other costs");
        let lines: Vec<String> = portfolio.questions().into_iter().map(|q| q.label).collect();
        assert_eq!(lines, ["medical supplies and materials", "agency nurses", "strategiska projekt"]);
        portfolio.decide(1, "agency nurses", Some(Metric::of("personnel")));
        assert_eq!(reason(&portfolio), "higher personnel costs");
        assert_eq!(portfolio.questions().len(), 2);
    }

    #[test]
    fn a_folder_without_a_fund_can_be_read() {
        let files = example::files().unwrap();
        let only: Vec<_> = files.into_iter().filter(|(path, _)| path.starts_with("tall")).collect();
        let (portfolio, _) = Portfolio::read(&only).unwrap();
        assert_eq!(portfolio.fund.companies.len(), 1);
        assert_eq!(
            portfolio.view(0, portfolio.month().unwrap()).unwrap().ask("sales month").unwrap().text,
            "SEK 59.7m"
        );
        assert_eq!(portfolio.values(Month::new(2026, 11)), "");
    }

    #[test]
    fn values_can_go_into_carry() {
        let values = example().values(Month::new(2026, 11));
        assert!(values.starts_with("2026-11-30 value \"Tallmora Gjuteri\" at 222m\n"), "{values}");
        assert_eq!(values.lines().count(), 8);
    }

    #[test]
    fn decisions_can_be_written_and_read() {
        let mut portfolio = example();
        portfolio.decide(1, "agency nurses", Some(Metric::of("personnel")));
        portfolio.decide(1, "parking", None);
        assert_eq!(decisions(&portfolio.decisions_text()).unwrap(), portfolio.decisions);
        assert!(decisions("[a]\n\"parking\" = \"cars\"").is_err());
    }
}
