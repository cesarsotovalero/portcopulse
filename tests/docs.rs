//! What the documentation says is true.

use std::fs;

use portcopulse::ask::{NAMES, View};
use portcopulse::fund::Fund;
use portcopulse::metrics::Metric;
use portcopulse::month::Month;
use portcopulse::portfolio::Portfolio;
use portcopulse::say::{alerts, render};
use portcopulse::{check, example};

/// All texts between two marks.
fn between<'a>(text: &'a str, start: &str, end: &'a str) -> Vec<&'a str> {
    text.split(start).skip(1).filter_map(|rest| rest.split(end).next()).collect()
}

fn plain(view: &View, text: &str) -> String {
    render(view, text).into_iter().map(|part| part.text).collect()
}

/// A quote in Markdown as one line without its marks.
fn quote(text: &str, start: &str) -> String {
    let lines = text.lines().skip_while(|line| !line.starts_with(&format!("> {start}")));
    let lines = lines.take_while(|line| line.starts_with("> ")).map(|line| &line[2..]);
    lines.collect::<Vec<_>>().join(" ").replace("**", "")
}

#[test]
fn every_question_has_an_answer() {
    let (portfolio, _) = Portfolio::read(&example::files().unwrap()).unwrap();
    let text = fs::read_to_string("docs/questions.md").unwrap();
    let month = portfolio.month().unwrap();
    let (mut asked, mut unanswered) = (Vec::new(), Vec::new());
    for row in text.lines().filter(|line| line.starts_with("| `")) {
        let cells: Vec<&str> = row.split(" | ").collect();
        let places = if cells[1].contains(": `") { cells[1] } else { cells[0] };
        for question in between(places, "`", "`").into_iter().step_by(2) {
            let time = ["month", "quarter", "ytd", "ltm", "%", "budget", "forecast", "last year"];
            if time.contains(&question)
                || question.starts_with("20")
                || question.starts_with("vs ")
                || question == "since purchase"
            {
                continue;
            }
            // Not every company has each number, or burns its cash.
            let answers = |&company: &usize| portfolio.view(company, month).unwrap().ask(question).is_ok();
            if !(0..portfolio.fund.companies.len()).any(|company| answers(&company)) {
                unanswered.push(question);
            }
            asked.push(question);
        }
    }
    // No company of the example reports it.
    assert_eq!(unanswered, ["working capital change month"]);
    let names = NAMES.iter().map(|(name, _)| name.to_string());
    for name in names.chain(Metric::all().map(|m| m.get().key.replace('_', " "))).filter(|n| n != "month") {
        assert!(asked.iter().any(|question| question.starts_with(&name)), "{name} is not explained");
    }
    let view = portfolio.view(0, month).unwrap();
    assert_eq!(plain(&view, between(&text, "```text\n", "\n```")[0]), quote(&text, "EBITDA"));
}

#[test]
fn the_files_can_be_read() {
    let text = fs::read_to_string("docs/fund.md").unwrap();
    let files = between(&text, "```toml\n", "```");
    assert_eq!(Fund::read(files[0]).unwrap().companies.len(), 2);
    let decisions = ("decisions.toml".to_owned(), files[1].as_bytes().to_vec());
    let mut fund = example::files().unwrap();
    fund.retain(|(path, _)| path != "decisions.toml");
    fund.push(decisions);
    assert!(Portfolio::read(&fund).unwrap().1.is_empty());
}

#[test]
fn the_example_of_the_readme_is_real() {
    let text = fs::read_to_string("README.md").unwrap();
    let (portfolio, _) = Portfolio::read(&example::files().unwrap()).unwrap();
    let month = portfolio.month().unwrap();
    let view = portfolio.view(0, month).unwrap();
    let covenant = alerts(&view, month).into_iter().find(|alert| alert.about == "Covenant").unwrap();
    assert_eq!(plain(&view, &covenant.text), quote(&text, "Net debt"));
    assert!(text.contains(&format!("{} kinds of mess", check::MESSES.len())));

    let fund = Fund::read(&fs::read_to_string("patricia/fund.toml").unwrap()).unwrap();
    let mut files = vec![("fund.toml".to_owned(), fs::read("patricia/fund.toml").unwrap())];
    for file in fs::read_dir("patricia/molnlycke").unwrap().map(|f| f.unwrap()) {
        let name = format!("molnlycke/{}", file.file_name().to_str().unwrap());
        files.push((name, fs::read(file.path()).unwrap()));
    }
    assert_eq!(fund.companies[0].name, "Mölnlycke");
    let (portfolio, _) = Portfolio::read(&files).unwrap();
    let view = portfolio.view(0, Month::new(2026, 6)).unwrap();
    for (name, sign) in [("earnings", "+"), ("multiple", ""), ("debt", "+"), ("currency", "+")] {
        let amount = view.ask(&format!("{name} effect vs last quarter")).unwrap().short;
        let amount = format!("{sign}{}", amount.trim_end_matches('m'));
        assert!(text.contains(&format!("{amount} |")) || text.contains(&format!("{amount}** |")), "{amount}");
    }
}
