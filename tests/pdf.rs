//! LibreOffice prints the reports of the example fund, and the PDF files must say the same as the workbooks.

use std::fs;
use std::process::Command;

use portcopulse::books::{Books, Pack};
use portcopulse::example;
use portcopulse::map::Memory;
use portcopulse::table::Setting;

#[test]
#[ignore = "needs LibreOffice and the font Carlito"]
fn a_printed_report_says_the_same() {
    let folder = std::env::temp_dir().join(format!("portcopulse-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let reports: Vec<(String, Vec<u8>)> = (example::files().unwrap().into_iter())
        .filter(|(path, _)| path.ends_with("2026-10.xlsx"))
        .map(|(path, data)| (path.replace('/', " "), data))
        .collect();
    for (name, data) in &reports {
        fs::write(folder.join(name), data).unwrap();
    }
    let profile = format!("-env:UserInstallation=file://{}", folder.join("profile").display());
    let printed = Command::new("soffice")
        .args([&profile, "--headless", "--convert-to", "pdf", "--outdir"])
        .arg(&folder)
        .args(reports.iter().map(|(name, _)| folder.join(name)))
        .output()
        .expect("LibreOffice is installed");
    assert!(printed.status.success(), "{printed:?}");

    let read = |name: &str, data: &[u8]| {
        let pack = Pack::read(name, data, Setting { month: None, first: 1 })?;
        anyhow::Ok(Books::new(vec![pack], &Memory::new()))
    };
    let (mut same, mut unread) = (0, 0);
    // Stenbro writes whole kronor, shows them as thousands, and says so nowhere. A printed page can't be understood.
    for (name, data) in reports.iter().filter(|(name, _)| !name.starts_with("stenbro")) {
        let pdf = fs::read(folder.join(name.replace(".xlsx", ".pdf"))).unwrap();
        // A page with a row for each month is not understood, and the program says so.
        let Ok(pdf) = read(name, &pdf) else {
            assert!(name.starts_with("sandhamra"), "{name}");
            continue;
        };
        for fact in &read(name, data).unwrap().facts {
            match pdf.facts.iter().find(|f| (f.metric, f.column) == (fact.metric, fact.column)) {
                Some(printed) => {
                    let gap = (printed.amount - fact.amount).abs();
                    assert!(gap <= printed.rounding + 1.0, "{name}: {fact:?} is printed as {printed:?}");
                    same += 1;
                }
                None => unread += 1,
            }
        }
    }
    fs::remove_dir_all(&folder).unwrap();
    println!("{same} numbers are the same, and {unread} are not read from the PDF files");
    assert!(same > 240, "{same}");
}
