# Contributing to PortcoPulse

Monthly reports of the companies of a fund, read and explained. Rust library in `src`, React page in `web`, real numbers of
Investor AB in `patricia`, meanings of real reports in `data`. Read `docs/architecture.md` before changing how a report is
read, and `docs/questions.md` before adding a number.

## Commands

```sh
cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test
cargo test --test pdf -- --ignored             # needs LibreOffice and the font Carlito, prints the example reports
cargo run --release -- check                   # the table with 17 kinds of mess
cargo run --release -- check --kept-aside      # the same with the words of unseen reports
cargo run --release -- lines <folder>          # real reports, after saving the PDF files of data/reports.toml

# The page. The wasm-bindgen program must have the same version as the library.
cargo install wasm-bindgen-cli --locked --version "$(cargo pkgid wasm-bindgen | cut -d@ -f2)"
cd web && npm ci && npm run engine             # again after every change in src
npm run dev
npm run lint && npm test && npm run build
```

## Terms

- **Report**: the file that a company sends for one month. In the code, a report that was read is a `Pack`.
- **Line**: a row of a table, with its label and its numbers.
- **Metric**: what a line means, such as EBITDA. All of them are in `src/metrics.toml`.
- **Fact**: the amount of one metric for some months in one report, with its cells.
- **Books**: the facts of all reports of one company.
- **Decision**: what a person said about a line.
- **View**: one company in one month. Questions are asked to it.
- **Effect**: a part of a difference. All effects together are the whole difference.
- **Headroom**: how much EBITDA can fall before the loan agreement is broken.
- **One-off costs**: costs that a company calls unusual.

## Rules

- The page calculates no number. It asks.
- A new name of a question needs a row in `docs/questions.md`, where a test asks it.
- A mistake in a report becomes a rule for all reports, or stays a mistake. No rule names a company.
- If a rule is changed because of a report, that report is no longer unseen. Say so in `docs/test.md`, and keep the result of
  the first try.
- After a change of the reader, run `check` and `lines` again and update the tables in `docs/test.md` and `README.md`.
- Only public documents, with their address and page. No files of companies in this repository.
- No numbers in texts. `src/say.rs` stops the report if there is one.
