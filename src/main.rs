//! The command line. `portcopulse --help` explains it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use portcopulse::books::{Books, Kept, Pack};
use portcopulse::map::{How, Memory};
use portcopulse::month::Month;
use portcopulse::portfolio::Portfolio;
use portcopulse::say::{alerts, commentary, render};
use portcopulse::table::Setting;
use portcopulse::{check, example, report};

/// Reads the monthly reports of the companies of a fund, and shows what changed and why.
#[derive(Parser)]
#[command(version)]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Writes a made-up fund with eight companies and their reports into a folder.
    Example { folder: PathBuf },
    /// Reads the folder of a fund, and shows its companies, what to look at, and what to decide.
    Run {
        /// Has fund.toml and a folder with the reports of each company.
        folder: PathBuf,
    },
    /// Writes the report for investors, with the source cell of every number.
    Report {
        /// Has fund.toml and a folder with the reports of each company.
        folder: PathBuf,
        /// The HTML file to write.
        file: PathBuf,
        /// The newest month if nothing is said.
        #[arg(long)]
        month: Option<Month>,
    },
    /// Shows what each holding is worth, in the lines that the program carry reads.
    Values {
        /// Has fund.toml and a folder with the reports of each company.
        folder: PathBuf,
        /// The newest month if nothing is said.
        #[arg(long)]
        month: Option<Month>,
    },
    /// Shows how each line of one report is understood.
    Read {
        /// An Excel or PDF file.
        file: PathBuf,
        /// The month of the report, such as 2026-11, if the file does not say it.
        #[arg(long)]
        month: Option<Month>,
        /// The first month of the financial year.
        #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(i32).range(1..=12))]
        year_starts: i32,
        /// Every number as JSON. A fund can have such a file in the place of a report.
        #[arg(long)]
        json: bool,
    },
    /// Compares real reports with what a person wrote down about them, in data/reports.toml.
    Lines {
        /// A folder with the PDF files, each named by the last part of its address.
        folder: PathBuf,
        /// Show every line that is not right.
        #[arg(long)]
        details: bool,
    },
    /// Measures the reader on made-up reports, one kind of mess at a time.
    Check {
        /// How many made-up companies for each kind.
        #[arg(long, default_value_t = 40)]
        companies: u64,
        /// Use the words of the real reports that the rules were not written with.
        #[arg(long)]
        kept_aside: bool,
        /// Show every number that is not right.
        #[arg(long)]
        details: bool,
    },
}

fn main() -> Result<()> {
    match Args::parse().command {
        Command::Example { folder } => example(&folder),
        Command::Run { folder } => run(&folder),
        Command::Report { folder, file, month } => {
            let (portfolio, month) = open(&folder, month)?;
            std::fs::write(&file, report::write(&portfolio, month, &BTreeMap::new())?)
                .with_context(|| format!("{} can't be written", file.display()))
        }
        Command::Values { folder, month } => {
            let (portfolio, month) = open(&folder, month)?;
            print!("{}", portfolio.values(month));
            Ok(())
        }
        Command::Read { file, month, year_starts, json } => {
            read(&file, Setting { month, first: year_starts }, json)
        }
        Command::Lines { folder, details } => lines(&folder, details),
        Command::Check { companies, kept_aside, details } => {
            println!("{}", check::table(&check::packs(companies, kept_aside, details)?));
            Ok(())
        }
    }
}

fn example(folder: &Path) -> Result<()> {
    let files = example::files()?;
    for (path, data) in &files {
        let path = folder.join(path);
        std::fs::create_dir_all(path.parent().expect("it is in the folder"))?;
        std::fs::write(&path, data).with_context(|| format!("{} can't be written", path.display()))?;
    }
    println!("{} files are in {}", files.len(), folder.display());
    Ok(())
}

/// All files of a folder and of the folders in it, by their path from there.
fn files(folder: &Path) -> Result<Vec<(String, Vec<u8>)>> {
    let mut files = Vec::new();
    let open = |path: &Path| format!("{} can't be opened", path.display());
    for entry in std::fs::read_dir(folder).with_context(|| open(folder))? {
        let entry = entry?;
        let (path, name) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
        if path.is_file() {
            files.push((name, std::fs::read(&path).with_context(|| open(&path))?));
        } else {
            for file in std::fs::read_dir(&path)?.collect::<Result<Vec<_>, _>>()? {
                if file.path().is_file() {
                    let inner = format!("{name}/{}", file.file_name().to_string_lossy());
                    files.push((inner, std::fs::read(file.path()).with_context(|| open(&file.path()))?));
                }
            }
        }
    }
    Ok(files)
}

/// The fund of a folder, at a month or at its newest one.
fn open(folder: &Path, month: Option<Month>) -> Result<(Portfolio, Month)> {
    let (portfolio, problems) = Portfolio::read(&files(folder)?)?;
    problems.iter().for_each(|problem| eprintln!("Problem: {problem}"));
    let month = month.or(portfolio.month()).context("no report could be read")?;
    Ok((portfolio, month))
}

fn run(folder: &Path) -> Result<()> {
    let (portfolio, month) = open(folder, None)?;
    println!("{}, {}", portfolio.fund.name, month.name());
    for (at, company) in portfolio.fund.companies.iter().enumerate() {
        let Some(view) = portfolio.view(at, month) else {
            println!("\n{}: no report", company.name);
            continue;
        };
        println!("\n{}", company.name);
        let text = |text: &str| -> String { render(&view, text).into_iter().map(|part| part.text).collect() };
        println!("  {}", text(&commentary(&view, true)));
        for alert in alerts(&view, month) {
            println!("  {:?}: {}: {}", alert.level, alert.about, text(&alert.text));
        }
        for name in ["value", "money multiple"] {
            if let Ok(answer) = view.ask(name) {
                println!("  {name}: {} = {}", answer.text, answer.how);
            }
        }
    }
    let questions = portfolio.questions();
    if !questions.is_empty() {
        println!("\nTo decide, in decisions.toml:");
    }
    for question in questions {
        let company = &portfolio.fund.companies[question.company];
        let guess = question.guesses.first().map_or("", |m| m.get().key.as_str());
        println!(
            "  [{}] \"{}\" = \"{guess}\"  # in {} reports",
            company.folder, question.label, question.reports
        );
    }
    Ok(())
}

fn pack(file: &Path, setting: Setting) -> Result<Pack> {
    let data = std::fs::read(file).with_context(|| format!("{} can't be opened", file.display()))?;
    Pack::read(&file.file_name().unwrap_or_default().to_string_lossy(), &data, setting)
}

fn read(file: &Path, setting: Setting, json: bool) -> Result<()> {
    let books = Books::new(vec![pack(file, setting)?], &Memory::new());
    let pack = &books.packs[0];
    if json {
        let kept = Kept { month: pack.month, link: None, lines: pack.lines.clone() };
        println!("{}", serde_json::to_string(&kept)?);
        return Ok(());
    }
    println!("Report for {}", pack.month.name());
    let mut table = 0;
    for (line, found) in pack.lines.iter().zip(&pack.found) {
        if line.table != table {
            table = line.table;
            println!("\n{}, table {table}", pack.sheets[line.sheet].name);
        }
        let guess = found.guess.filter(|_| found.how == How::Open);
        let metric = found.metric.or(guess).map_or("", |m| m.get().key.as_str());
        let how = match found.how {
            How::Words => "words",
            How::Sums => "sums",
            How::Memory => "decided",
            How::Open => "ASK",
            How::Unused => "",
        };
        let shown = line.amounts.first().map_or(String::new(), |a| {
            format!("{:?} {} to {}: {}", a.column.scenario, a.column.start, a.column.end, a.shown)
        });
        println!("{how:8}{metric:24}{:60}{shown}", line.label);
    }
    Ok(())
}

fn lines(folder: &Path, details: bool) -> Result<()> {
    println!(
        "| Report | Kept aside | Lines | Right | Asked | Missed | Wrong |\n|---|---|---:|---:|---:|---:|---:|"
    );
    for report in check::reports() {
        let name = report.url.rsplit('/').next().expect("an address has a last part");
        let Ok(data) = std::fs::read(folder.join(name)) else {
            println!("| {} | | not in the folder |", report.company);
            continue;
        };
        let (score, notes) = check::lines(&report, &data)?;
        let aside = if report.kept_aside { "yes" } else { "" };
        let numbers =
            [score.right, score.asked, score.missed, score.wrong].map(|n| n.to_string()).join(" | ");
        println!("| [{}]({}) | {aside} | {} | {numbers} |", report.company, report.url, score.all());
        if details {
            println!("  {}", notes.join("\n  "));
        }
    }
    Ok(())
}
