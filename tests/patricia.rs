//! Investor AB publishes what each company of Patricia Industries is worth, and says in words what moved the value. The
//! program calculates the amounts behind these words. Here both are compared.

use std::fs;

use portcopulse::ask::View;
use portcopulse::month::Month;
use portcopulse::portfolio::Portfolio;

fn patricia() -> Portfolio {
    let mut files = vec![("fund.toml".to_owned(), fs::read("patricia/fund.toml").unwrap())];
    for folder in fs::read_dir("patricia").unwrap().map(|f| f.unwrap().path()).filter(|p| p.is_dir()) {
        for file in fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()) {
            let path = file.strip_prefix("patricia").unwrap().to_str().unwrap().replace('\\', "/");
            files.push((path, fs::read(&file).unwrap()));
        }
    }
    let (portfolio, problems) = Portfolio::read(&files).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    assert!(portfolio.questions().is_empty());
    portfolio
}

/// "Earnings and currency impacted positively, multiples impacted negatively" as effects and their directions.
fn said(text: &str) -> Vec<(&'static str, bool)> {
    let text = text.to_lowercase();
    let mut found = Vec::new();
    let mut up = true;
    for piece in text.split_inclusive(" impacted ").flat_map(|p| p.split_inclusive(" mitigated by")) {
        // The direction stands after the names: "multiples impacted | negatively, earnings impacted | positively".
        for (word, effect) in [
            ("earnings", "earnings"),
            ("multiples", "multiple"),
            ("currency", "currency"),
            ("cash flow", "debt"),
        ] {
            if let Some(at) = piece.find(word) {
                let after = &text[text.find(piece).unwrap() + at..];
                let mitigated = text[..text.find(piece).unwrap()].ends_with("mitigated by");
                let (plus, minus) = (after.find("positively"), after.find("negatively"));
                up = if mitigated { !up } else { plus.unwrap_or(usize::MAX) < minus.unwrap_or(usize::MAX) };
                found.push((effect, up));
            }
        }
    }
    found
}

#[test]
fn words_are_understood() {
    assert_eq!(
        said("Multiples and earnings impacted negatively, mitigated by currency."),
        [("earnings", false), ("multiple", false), ("currency", true)]
    );
    assert_eq!(
        said("Cash flow impacted positively, multiples impacted negatively."),
        [("debt", true), ("multiple", false)]
    );
}

#[test]
fn amounts_agree_with_the_words() {
    let portfolio = patricia();
    let (mut same, mut quarters) = (0, 0);
    for (company, books) in portfolio.fund.companies.iter().zip(&portfolio.books) {
        for (month, valued) in company.valued.iter().skip(1) {
            quarters += 1;
            let view = View { fund: &portfolio.fund, company, books, month: *month };
            for (effect, up) in said(&valued.said) {
                let amount = view.ask(&format!("{effect} effect vs last quarter")).unwrap().amount;
                let place =
                    format!("{} {month}: {effect} {:.0}m, “{}”", company.name, amount / 1e6, valued.said);
                assert_eq!(amount > 0.0, up, "{place}");
                same += 1;
            }
        }
    }
    assert_eq!((same, quarters), (78, 35));
}

/// Where the multiple is taken of the reported EBITDA, the report alone gives the value.
#[test]
fn values_on_reported_ebitda_are_found_again() {
    let portfolio = patricia();
    let mut found = 0;
    for (company, books) in portfolio.fund.companies.iter().zip(&portfolio.books) {
        for (month, valued) in &company.valued {
            // The multiple of Permobil was taken of the adjusted EBITDA until March 2026.
            if company.name != "Tre Skandinavien"
                && (company.name != "Permobil" || *month != Month::new(2026, 6))
            {
                continue;
            }
            let view = View { fund: &portfolio.fund, company, books, month: *month };
            let ask = |question: &str| view.ask(question).unwrap().amount;
            let value = (valued.multiple * ask("ebitda ltm") - ask("net debt")) * company.owned;
            assert!((value / valued.value - 1.0).abs() < 0.01, "{} {month}: {value}", company.name);
            found += 1;
        }
    }
    assert_eq!(found, 6);
}
