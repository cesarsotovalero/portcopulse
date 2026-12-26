//! The command line. `portcopulse --help` explains it.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use portcopulse::books::{Books, Pack};
use portcopulse::check;
use portcopulse::map::{How, Memory};
use portcopulse::month::Month;
use portcopulse::table::Setting;

/// Reads the monthly reports of the companies of a fund, and shows what changed and why.
#[derive(Parser)]
#[command(version)]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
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
        Command::Read { file, month, year_starts } => read(&file, Setting { month, first: year_starts }),
        Command::Lines { folder, details } => lines(&folder, details),
        Command::Check { companies, kept_aside, details } => {
            println!("{}", check::table(&check::packs(companies, kept_aside, details)?));
            Ok(())
        }
    }
}

fn open(file: &Path, setting: Setting) -> Result<Pack> {
    let data = std::fs::read(file).with_context(|| format!("{} can't be opened", file.display()))?;
    Pack::read(&file.file_name().unwrap_or_default().to_string_lossy(), &data, setting)
}

fn read(file: &Path, setting: Setting) -> Result<()> {
    let books = Books::new(vec![open(file, setting)?], &Memory::new());
    let pack = &books.packs[0];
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
