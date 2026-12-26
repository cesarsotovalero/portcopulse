use anyhow::{Context, Result};
use portcopulse::{grid, table, map};
fn main() -> Result<()> {
    let path = std::env::args().nth(1).context("file")?;
    let first = std::env::args().nth(2).map_or(1, |a| a.parse().unwrap());
    let sheets = grid::read(&std::fs::read(&path)?)?;
    let name = std::path::Path::new(&path).file_name().unwrap().to_string_lossy().into_owned();
    let reading = table::read(&name, &sheets, table::Setting { month: None, first }).context("no month")?;
    if std::env::var("CELLS").is_ok() { for s in &sheets { println!("=== {} {} {:?}", s.name, s.hidden, s.paper); for r in &s.rows { print!("{:.0}:", r.place); for c in &r.cells { print!(" [{:.0}-{:.0} {}{}]", c.left, c.right, c.text, if c.number.is_some() {"#"} else {""}); } println!(); } } }
    println!("month {}", reading.month);
    let found = map::matches(&reading.lines, &Default::default());
    let mut table = 0;
    for (i, (l, m)) in reading.lines.iter().zip(&found).enumerate() {
        if l.table != table { table = l.table; println!("--- {} table {}", sheets[l.sheet].name, table); }
        print!("{i} {:44.44} {:?} {}{} {:?} {:?} {}x {:?}", l.label, m.how, m.metric.map_or("-", |m| &m.get().key), if m.counted {"*"} else {""}, m.guess.map(|m| &m.get().key), m.why, m.factor, m.parts);
        for a in &l.amounts { print!(" | {:?} {}..{} {}", a.column.scenario, a.column.start, a.column.end, a.shown); }
        println!();
    }
    Ok(())
}
