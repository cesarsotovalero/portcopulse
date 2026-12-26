//! Leads a number back to the cells that it comes from.

use serde::Serialize;

use crate::ask::{Answer, View};
use crate::books::Pack;

/// One number of a report, as it stands there.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Source {
    /// Of the reports of the company.
    pub pack: usize,
    pub file: String,
    pub sheet: usize,
    /// "Resultat, D7", or "page 39".
    pub place: String,
    /// The row and the column of the sheet, to show the cell.
    pub at: (f32, f32),
    pub label: String,
    pub shown: f64,
    /// -1 if it was taken away.
    pub sign: f64,
    pub link: Option<String>,
}

/// "AB" for the column 27.
fn column(mut at: usize) -> String {
    let mut name = String::new();
    loop {
        name.insert(0, char::from(b'A' + (at % 26) as u8));
        if at < 26 {
            return name;
        }
        at = at / 26 - 1;
    }
}

fn source(at: usize, pack: &Pack, (line, amount): (usize, usize), sign: f64) -> Source {
    let line = &pack.lines[line];
    let number = &line.amounts[amount];
    let sheet = pack.sheets.get(line.sheet);
    let page = format!("page {}", line.sheet + 1);
    let place = match sheet {
        Some(sheet) if sheet.paper.is_none() => {
            format!("{}, {}{}", sheet.name, column(number.left as usize), number.row)
        }
        _ => page,
    };
    Source {
        pack: at,
        file: pack.file.clone(),
        sheet: line.sheet,
        place,
        at: (number.row, number.left),
        label: line.label.clone(),
        shown: number.shown,
        sign,
        link: pack.link.as_ref().map(|link| format!("{link}#page={}", line.sheet + 1)),
    }
}

/// The cells of one piece of an answer.
pub fn of(view: &View, facts: &[(f64, usize)]) -> Vec<Source> {
    let mut sources = Vec::new();
    for &(sign, fact) in facts {
        let fact = &view.books.facts[fact];
        let pack = &view.books.packs[fact.pack];
        sources.extend(fact.cells.iter().map(|&cell| source(fact.pack, pack, cell, sign)));
    }
    sources
}

/// All cells of an answer, each once.
pub fn all(view: &View, answer: &Answer) -> Vec<Source> {
    let mut sources: Vec<Source> = Vec::new();
    for source in answer.from.iter().flat_map(|piece| of(view, &piece.facts)) {
        let known = |s: &Source| (s.pack, s.sheet, s.at) == (source.pack, source.sheet, source.at);
        if !sources.iter().any(known) {
            sources.push(source);
        }
    }
    sources
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::example;
    use crate::portfolio::Portfolio;

    #[test]
    fn columns_have_letters() {
        assert_eq!([0, 25, 26, 701, 702].map(column), ["A", "Z", "AA", "ZZ", "AAA"]);
    }

    /// The cells of a number are really in the file, and add up to it.
    #[test]
    fn every_number_leads_to_its_cells() {
        let (portfolio, _) = Portfolio::read(&example::files().unwrap()).unwrap();
        let month = portfolio.month().unwrap();
        let mut seen = 0;
        for company in 0..portfolio.fund.companies.len() {
            let view = portfolio.view(company, month).unwrap();
            for question in ["sales month", "ebitda ltm", "net debt", "gross profit ytd", "employees"] {
                for piece in &view.ask(question).unwrap().from {
                    for source in of(&view, &piece.facts) {
                        let sheet = &view.books.packs[source.pack].sheets[source.sheet];
                        let row = sheet.rows.iter().find(|r| r.place == source.at.0).unwrap();
                        let cell = row.cells.iter().find(|c| c.left == source.at.1).unwrap();
                        let number = cell.number.unwrap_or_else(|| {
                            crate::words::number(&cell.text, crate::words::Comma::Decimal).unwrap()
                        });
                        assert_eq!(number, source.shown, "{source:?}");
                        seen += 1;
                    }
                }
            }
        }
        assert!(seen > 100, "{seen}");
    }
}
