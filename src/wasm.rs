//! What the web page calls. Everything travels as JSON.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use crate::ask::{View, better_when_higher};
use crate::map::How;
use crate::metrics::Metric;
use crate::month::Month;
use crate::portfolio::Portfolio;
use crate::say::{alerts, commentary, period, render};
use crate::{example, report, source};

fn error(error: impl std::fmt::Display) -> JsError {
    JsError::new(&format!("{error:#}"))
}

fn text(value: impl Serialize) -> Result<String, JsError> {
    serde_json::to_string(&value).map_err(error)
}

/// The files of a folder. They stay in the browser.
#[wasm_bindgen]
#[derive(Default)]
pub struct Files(Vec<(String, Vec<u8>)>);

#[wasm_bindgen]
impl Files {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    /// The made-up fund, with its reports as real workbooks.
    pub fn example() -> Result<Files, JsError> {
        Ok(Self(example::files().map_err(error)?))
    }

    pub fn add(&mut self, path: String, data: Vec<u8>) {
        self.0.push((path, data));
    }

    pub fn names(&self) -> Result<String, JsError> {
        text(self.0.iter().map(|(path, _)| path).collect::<Vec<_>>())
    }

    pub fn get(&self, path: &str) -> Option<Vec<u8>> {
        self.0.iter().find(|(name, _)| name == path).map(|(_, data)| data.clone())
    }
}

#[wasm_bindgen]
pub struct Page {
    portfolio: Portfolio,
    problems: Vec<String>,
}

impl Page {
    fn view(&self, company: usize, month: &str) -> Result<View<'_>, JsError> {
        let month: Month = month.parse().map_err(error)?;
        let known = company < self.portfolio.books.len();
        let view = if known { self.portfolio.view(company, month) } else { None };
        view.ok_or_else(|| JsError::new("there is no report"))
    }
}

/// An answer for a table: the short text, and if it is good news.
fn answer(view: &View, question: &str) -> Value {
    match view.ask(question) {
        Ok(answer) => {
            let change = question.contains(" vs ") || question.contains(" effect");
            let up = better_when_higher(question).filter(|_| change && answer.short != "0");
            let good = up.map(|up| (answer.amount > 0.0) == up);
            json!({ "question": question, "amount": answer.amount, "text": answer.text, "short": answer.short, "good": good })
        }
        Err(error) => json!({ "question": question, "error": error.to_string() }),
    }
}

#[wasm_bindgen]
impl Page {
    #[wasm_bindgen(constructor)]
    pub fn new(files: &Files) -> Result<Page, JsError> {
        let (portfolio, problems) = Portfolio::read(&files.0).map_err(error)?;
        if portfolio.month().is_none() {
            let problems = problems.join(". ");
            return Err(JsError::new(&format!("There is no report that can be read. {problems}")));
        }
        Ok(Self { portfolio, problems })
    }

    /// The fund and its companies at a month, or at the newest one.
    pub fn fund(&self, month: Option<String>) -> Result<String, JsError> {
        let portfolio = &self.portfolio;
        let newest = portfolio.month().expect("a page has a report");
        let month = match month {
            Some(month) => month.parse().map_err(error)?,
            None => newest,
        };
        let mut months: Vec<Month> = portfolio.books.iter().flat_map(|b| &b.packs).map(|p| p.month).collect();
        months.sort();
        months.dedup();
        let companies: Vec<Value> = (portfolio.fund.companies.iter().enumerate())
            .map(|(at, company)| {
                let view = portfolio.view(at, month);
                let found = view.map(|view| {
                    let alerts: Vec<Value> = alerts(&view, month)
                        .into_iter()
                        .map(|a| json!({ "level": a.level, "about": a.about, "parts": render(&view, &a.text) }))
                        .collect();
                    json!({ "month": view.month, "period": period(&view), "alerts": alerts })
                });
                json!({
                    "at": at, "name": company.name, "folder": company.folder, "about": company.about,
                    "currency": company.currency, "found": found, "covenant": company.covenant.is_some(),
                    "bought": company.bought.as_ref().map(|b| b.month.name()),
                    "said": company.valued.get(&month).map(|v| &v.said),
                    "reports": portfolio.books[at].packs.len(),
                })
            })
            .collect();
        text(json!({
            "name": portfolio.fund.name, "about": portfolio.fund.about, "currency": portfolio.fund.currency,
            "every": portfolio.fund.every, "month": month, "title": month.name(), "months": months,
            "companies": companies, "problems": self.problems,
        }))
    }

    /// The names of all metrics, for a list to choose from.
    pub fn metrics() -> Result<String, JsError> {
        text(Metric::all().map(|m| json!({ "key": m.get().key, "name": m.get().name })).collect::<Vec<_>>())
    }

    /// Many questions about one company at once.
    /// Without a report, no question has an answer.
    pub fn answers(&self, company: usize, month: &str, questions: &str) -> Result<String, JsError> {
        let view = self.view(company, month).ok();
        let questions: Vec<String> = serde_json::from_str(questions).map_err(error)?;
        let answer = |question: &String| match &view {
            Some(view) => answer(view, question),
            None => json!({ "question": question, "error": "there is no report" }),
        };
        text(questions.iter().map(answer).collect::<Vec<_>>())
    }

    /// One answer with all cells behind it.
    pub fn explain(&self, company: usize, month: &str, question: &str) -> Result<String, JsError> {
        let view = self.view(company, month)?;
        let answer = view.ask(question).map_err(error)?;
        let pieces: Vec<Value> = (answer.from.iter())
            .map(|piece| {
                json!({ "what": piece.what, "text": piece.text, "sources": source::of(&view, &piece.facts) })
            })
            .collect();
        text(json!({ "text": answer.text, "how": answer.how, "pieces": pieces }))
    }

    /// One sheet as it is in the file.
    pub fn sheet(&self, company: usize, pack: usize, sheet: usize) -> Result<String, JsError> {
        let found = self.portfolio.books.get(company).and_then(|b| b.packs.get(pack)?.sheets.get(sheet));
        let sheet = found.ok_or_else(|| JsError::new("only the numbers of this report were kept"))?;
        let rows: Vec<Value> = (sheet.rows.iter())
            .map(|row| {
                let cells = row.cells.iter().map(
                    |c| json!({ "left": c.left, "right": c.right, "text": c.text, "number": c.number.is_some() }),
                );
                json!({ "place": row.place, "cells": cells.collect::<Vec<_>>() })
            })
            .collect();
        text(json!({ "name": sheet.name, "paper": sheet.paper, "rows": rows }))
    }

    /// Puts the answers into a text, and shows what can't be sent.
    pub fn render(&self, company: usize, month: &str, words: &str) -> Result<String, JsError> {
        text(render(&self.view(company, month)?, words))
    }

    pub fn commentary(&self, company: usize, month: &str, with_alerts: bool) -> Result<String, JsError> {
        let view = self.view(company, month)?;
        Ok(view.company.text.get(&view.month).cloned().unwrap_or_else(|| commentary(&view, with_alerts)))
    }

    /// The newest report of a company, line by line, with what each line was read as.
    pub fn lines(&self, company: usize, month: &str) -> Result<String, JsError> {
        let view = self.view(company, month)?;
        let at = view.books.packs.iter().rposition(|p| p.month == view.month).expect("the view has it");
        let pack = &view.books.packs[at];
        let lines: Vec<Value> = (pack.lines.iter().zip(&pack.found))
            .map(|(line, found)| {
                let first = line.amounts.first();
                json!({
                    "line": line.label, "label": found.label, "sheet": line.sheet, "metric": found.metric,
                    "how": found.how, "guess": found.guess.filter(|_| found.how == How::Open),
                    "shown": first.map(|a| a.shown), "at": first.map(|a| (a.row, a.left)),
                    "sheetName": pack.sheets.get(line.sheet).map(|s| &s.name),
                })
            })
            .collect();
        text(json!({ "pack": at, "file": pack.file, "lines": lines }))
    }

    /// The lines that nobody has decided yet.
    pub fn questions(&self) -> Result<String, JsError> {
        let questions: Vec<Value> = (self.portfolio.questions().into_iter())
            .map(|q| {
                let pack = &self.portfolio.books[q.company].packs[q.pack];
                let line = &pack.lines[q.at];
                let first = line.amounts.first();
                json!({
                    "company": q.company, "line": q.line, "label": q.label, "guesses": q.guesses, "why": q.why,
                    "pack": q.pack, "file": pack.file, "sheet": line.sheet, "reports": q.reports,
                    "at": first.map(|a| (a.row, a.left)), "shown": first.map(|a| a.shown),
                })
            })
            .collect();
        text(questions)
    }

    /// No metric means that the line is not needed.
    pub fn decide(&mut self, company: usize, label: &str, metric: Option<String>) {
        self.portfolio.decide(company, label, metric.as_deref().and_then(Metric::find));
    }

    /// For the file decisions.toml.
    pub fn decisions(&self) -> String {
        self.portfolio.decisions_text()
    }

    /// The sum over all companies.
    pub fn total(&self, month: &str, question: &str) -> Result<Option<String>, JsError> {
        let total = self.portfolio.total(question, month.parse().map_err(error)?);
        total.map(|(amount, words)| text(json!({ "amount": amount, "text": words }))).transpose()
    }

    /// The report for investors. It is refused if a text has a number without a source.
    pub fn report(&self, month: &str, texts: &str) -> Result<String, JsError> {
        let texts: BTreeMap<String, String> = serde_json::from_str(texts).map_err(error)?;
        report::write(&self.portfolio, month.parse().map_err(error)?, &texts).map_err(error)
    }

    /// The values in the lines of carry.
    pub fn values(&self, month: &str) -> Result<String, JsError> {
        Ok(self.portfolio.values(month.parse().map_err(error)?))
    }
}
