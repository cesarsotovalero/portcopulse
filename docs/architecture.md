# Architecture

One Rust library does all the work. The command line uses it directly, and the page runs it in the browser as WebAssembly.

```mermaid
flowchart LR
    file["Report"] --> grid["Rows of cells<br/>grid.rs, pdf.rs"]
    grid --> table["Lines and columns<br/>table.rs, words.rs"]
    table --> map["Meaning of each line<br/>map.rs"]
    names["Words<br/>names.rs"] --> map
    sums["Sums<br/>sums.rs"] --> map
    map --> books["All reports of a company<br/>books.rs"]
    books --> ask["Questions<br/>ask.rs"]
    fund["fund.toml<br/>fund.rs"] --> ask
    ask --> say["Texts and alerts<br/>say.rs"]
    ask --> source["Cells of a number<br/>source.rs"]
    say --> report["Report for investors<br/>report.rs"]
    source --> report
    say --> wasm["Page<br/>wasm.rs, web"]
    source --> wasm
    report --> wasm
    say --> cli["Command line<br/>main.rs"]
```

| File | What it does |
| --- | --- |
| `src/grid.rs`, `src/pdf.rs` | Excel and PDF files as rows of cells that know their place |
| `src/table.rs`, `src/words.rs` | Which number stands under which month, and in which unit. What a line means is not decided here |
| `src/metrics.toml`, `src/metrics.rs` | The known numbers, their names in three languages, and what they are the sum of |
| `src/names.rs` | Compares the words of a company with the known names, also with typos and short forms |
| `src/sums.rs` | Which lines add up to which other lines. It doesn't look at the words |
| `src/map.rs` | Puts words, sums and earlier decisions together, and asks if they are not enough |
| `src/books.rs` | Finds a number in all reports of a company, or adds it up from the fewest that have it |
| `src/fund.rs`, `src/portfolio.rs` | The folder of a fund |
| `src/ask.rs` | Answers questions |
| `src/say.rs` | Texts, alerts, and the check that a text has no number of its own |
| `src/source.rs`, `src/report.rs` | Cells behind an answer, and the report for investors |
| `src/generate.rs`, `src/example.rs`, `src/check.rs` | Made-up reports, the example fund, and the measurements |
| `src/wasm.rs` | What the page calls |
| `web` | The page, with React. It shows answers and calculates no number |

## Decisions

### Words suggest, sums decide

"Rörelsekostnader" is one line of costs in one report and the sum of all costs in another. A list of synonyms can't know
that, but the table can: if the line is the sum of the lines above it, it is a sum. So the program first finds out which
lines add up, in every column and without looking at words. Then it compares this with what the words say:

- They agree: the line has its meaning.
- The words are only similar, such as "Persnal", and the sum fits: the line has its meaning too.
- The words say nothing, but the line is in a sum: a cost above gross profit is a direct cost, and one between gross
  profit and EBITDA is another cost. A person is asked about it, with this as the suggestion.
- They disagree: a person is asked.

A sum also shows the sign. Some companies write costs with a minus and some without, and the result is the same.

### Asking costs little, a wrong number costs a lot

A person who decides about a line does it once, because each company keeps its layout. A wrong number can stay unseen for
years. So the program asks when it is not sure, and the [test](test.md) counts questions and mistakes separately.

### No number is written in a text

A text is a sentence with questions in it: `EBITDA was {ebitda month}`. The numbers are put in when it is shown. If a report
is corrected, all texts are right again. If somebody types a number next to the questions, the report for investors isn't
written, because nobody could say where this number comes from.

### One way to ask

The table of the page, the lines of the pulse, the alerts and the report use the same questions. There is no second
calculation of leverage that could disagree with the first one. A question is short enough to type, so it is also how a
person writes a text of their own.

### A number knows its cells

Each answer has the list of numbers that it was calculated from, and each of them its file, sheet and cell. A sum over
twelve months takes the fewest reports, so that a person has few cells to check: the year to date of November, and December
from the year before.

### No server

Monthly reports are secret. The page has no address to send them to. It reads files that a person chooses, and forgets them
when it is closed. That is also why decisions are a file that you save, and not an account.

### A PDF file has no tables

It only has letters at places on a page. The program makes rows of letters at the same height, and cells of letters that
are close to each other. A number belongs to the heading that has the same right edge or is the nearest one above it.
`tests/pdf.rs` prints workbooks with LibreOffice and compares both.
