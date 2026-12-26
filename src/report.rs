//! The report for investors, as one HTML file that prints well. Every number in it is asked again when it is written, and
//! has the cells that it comes from at the end.

use std::collections::BTreeMap;
use std::fmt::Write;

use anyhow::{Result, bail};

use crate::ask::View;
use crate::month::Month;
use crate::portfolio::Portfolio;
use crate::say::{commentary, period, render};
use crate::source;

const STYLE: &str = include_str!("report.css");

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The numbers with a source, in the order in which they come.
#[derive(Default)]
struct Notes {
    /// The company and the question, so that a number that comes twice has one note.
    known: BTreeMap<(usize, String), usize>,
    text: Vec<String>,
}

impl Notes {
    fn add(&mut self, company: usize, view: &View, question: &str) -> Option<usize> {
        if let Some(known) = self.known.get(&(company, question.to_owned())) {
            return Some(*known);
        }
        let answer = view.ask(question).ok()?;
        if answer.how.is_empty() {
            return None;
        }
        let sources = source::all(view, &answer);
        let cells: Vec<String> = sources
            .iter()
            .map(|s| {
                let place = format!("{} {}", s.file, s.place);
                match &s.link {
                    Some(link) => format!("<a href=\"{}\">{}</a>", escape(link), escape(&place)),
                    None => escape(&place),
                }
            })
            .collect();
        let number = self.text.len() + 1;
        let cells =
            if cells.is_empty() { String::new() } else { format!(" <span>{}</span>", cells.join("; ")) };
        let (name, text, how) = (escape(&view.company.name), escape(&answer.text), escape(&answer.how));
        self.text.push(format!("<li id=\"n{number}\"><b>{name}, {text}</b>: {how}.{cells}</li>"));
        self.known.insert((company, question.to_owned()), number);
        Some(number)
    }
}

/// `texts` are the ones that a person wrote, by the folder of the company. The others are written by the program.
pub fn write(portfolio: &Portfolio, month: Month, texts: &BTreeMap<String, String>) -> Result<String> {
    let mut notes = Notes::default();
    let mut rows = String::new();
    let mut chapters = String::new();
    let mut open = Vec::new();
    let with_cost = portfolio.fund.companies.iter().any(|c| c.bought.is_some());
    for (at, company) in portfolio.fund.companies.iter().enumerate() {
        let Some(view) = portfolio.view(at, month) else {
            open.push(format!("There is no report from {}.", company.name));
            continue;
        };
        if view.month < month {
            open.push(format!("The numbers of {} are the ones of {}.", company.name, view.month.name()));
        }
        let mut cell = |question: &str| -> String {
            let Ok(answer) = view.ask(question) else { return "<td></td>".into() };
            let note = notes.add(at, &view, question);
            let note = note.map_or(String::new(), |n| format!("<sup><a href=\"#n{n}\">{n}</a></sup>"));
            format!("<td>{}{note}</td>", escape(&answer.short))
        };
        let name = escape(&company.name);
        write!(rows, "<tr><th scope=\"row\"><a href=\"#c{at}\">{name}</a></th>")?;
        let columns: &[&str] =
            if with_cost { &["cost", "received", "value", "money multiple"] } else { &["value"] };
        columns.iter().chain(&["value vs last quarter"]).for_each(|question| rows += &cell(question));
        rows += "</tr>\n";

        let written = texts.get(&company.folder).cloned();
        let text = written
            .or_else(|| company.text.get(&view.month).cloned())
            .unwrap_or_else(|| commentary(&view, true));
        let mut paragraph = String::new();
        for part in render(&view, &text) {
            if let Some(problem) = part.problem {
                bail!("{}: “{}” is {problem}", company.name, part.text.trim());
            }
            let note = part.ask.as_ref().and_then(|question| notes.add(at, &view, question));
            paragraph += &escape(&part.text);
            if let Some(n) = note {
                write!(paragraph, "<sup><a href=\"#n{n}\">{n}</a></sup>")?;
            }
        }
        let mut cell = |question: &str| -> Option<String> {
            let answer = view.ask(question).ok()?;
            let note = notes.add(at, &view, question);
            let note = note.map_or(String::new(), |n| format!("<sup><a href=\"#n{n}\">{n}</a></sup>"));
            Some(format!("<td>{}{note}</td>", escape(&answer.short)))
        };
        let base = period(&view);
        let currency = &company.currency;
        let mut table = format!(
            "<table><thead><tr><th>{currency}</th><th>{}</th><th>last year</th><th>twelve months</th></tr></thead><tbody>\n",
            if base == "month" { "month" } else { "quarter" }
        );
        for (name, key) in [
            ("Sales", "sales"),
            ("EBITDA", "ebitda"),
            ("EBITDA margin", "ebitda margin"),
            ("Net debt", "net debt"),
            ("Employees", "employees"),
            ("Energy use, MWh", "energy"),
            ("Emissions, scope 1 and 2, tonnes", "emissions"),
            ("Injuries at work", "injuries"),
        ] {
            let level = matches!(key, "net debt" | "employees");
            let twelve = if level { None } else { cell(&format!("{key} ltm")) };
            let cells = [cell(&format!("{key} {base}")), cell(&format!("{key} {base} last year")), twelve];
            if cells.iter().any(Option::is_some) {
                let cells = cells.map(|c| c.unwrap_or_else(|| "<td></td>".into())).concat();
                writeln!(table, "<tr><th scope=\"row\">{name}</th>{cells}</tr>")?;
            }
        }
        table += "</tbody></table>";
        write!(
            chapters,
            "<section id=\"c{at}\"><h2>{name}</h2>\n<p class=\"about\">{}</p>\n<p>{paragraph}</p>\n{table}</section>\n",
            escape(&company.about)
        )?;
    }
    for question in portfolio.questions() {
        let company = &portfolio.fund.companies[question.company].name;
        open.push(format!("Nobody has decided what “{}” of {company} is.", question.line));
    }
    let total = portfolio.total("value", month).map_or(String::new(), |(_, text)| {
        format!("<p class=\"total\">The companies are worth {text} together.</p>")
    });
    let cost = if with_cost { "<th>paid</th><th>received</th>" } else { "" };
    let multiple = if with_cost { "<th>times paid</th>" } else { "" };
    let open: String = open.iter().map(|text| format!("<li>{}</li>", escape(text))).collect();
    let open = if open.is_empty() { open } else { format!("<h2>Still open</h2><ul>{open}</ul>") };
    let fund = &portfolio.fund;
    Ok(format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" \
         content=\"width=device-width, initial-scale=1\"><title>{name}, {month}</title><style>{STYLE}</style></head>\n\
         <body><header><h1>{name}</h1><p>{month}. {about}</p></header>\n{total}\n<table><thead><tr><th>{currency}</th>{cost}\
         <th>value</th>{multiple}<th>in the quarter</th></tr></thead><tbody>\n{rows}</tbody></table>\n{chapters}{open}\n\
         <h2>Where the numbers come from</h2>\n<ol>{notes}</ol>\n</body></html>\n",
        name = escape(&fund.name),
        month = month.name(),
        about = escape(&fund.about),
        currency = fund.currency,
        notes = notes.text.join("\n"),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::example;

    #[test]
    fn a_text_with_a_loose_number_is_not_released() {
        let (portfolio, _) = Portfolio::read(&example::files().unwrap()).unwrap();
        let month = portfolio.month().unwrap();
        let report = write(&portfolio, month, &BTreeMap::new()).unwrap();
        assert!(report.contains("Still open") && report.contains("“Agency nurses”"));
        // Every note that a number has is in the list.
        let last = report.matches("<li id=\"n").count();
        assert!(last > 200 && !report.contains(&format!("\"#n{}\"", last + 1)));

        let folder = portfolio.fund.companies[0].folder.clone();
        let texts = |text: &str| BTreeMap::from([(folder.clone(), text.to_owned())]);
        assert!(
            write(&portfolio, month, &texts("Sales were {sales month} <b>")).unwrap().contains("&lt;b&gt;")
        );
        let refused =
            write(&portfolio, month, &texts("Sales were about 60 million.")).unwrap_err().to_string();
        assert!(
            refused.starts_with("Tallmora Gjuteri: “60” is a number that no report was asked for"),
            "{refused}"
        );
    }
}
