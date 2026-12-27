<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/logo-dark.svg">
    <img src="docs/images/logo.svg" alt="PortcoPulse" height="72">
  </picture>
</p>

<h3 align="center">Every company of a fund reports in its own way. See which one needs somebody now, and the cell that says so.</h3>

<p align="center">
  <a href="https://github.com/cesarsotovalero/portcopulse/actions/workflows/ci.yml"><img src="https://github.com/cesarsotovalero/portcopulse/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/badge/real%20reports%20tested-19-24508f" alt="19 real reports tested">
  <img src="https://img.shields.io/badge/numbers%20without%20a%20source-0-24508f" alt="No number without a source">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-24508f" alt="MIT licence"></a>
</p>

<p align="center">
  <a href="https://www.cesarsotovalero.net/portcopulse/"><b>Try it in the browser</b></a> &nbsp;|&nbsp;
  <a href="#quick-start">Quick start</a> &nbsp;|&nbsp;
  <a href="docs/questions.md">Questions</a> &nbsp;|&nbsp;
  <a href="docs/test.md">The test</a> &nbsp;|&nbsp;
  <a href="docs/architecture.md">Architecture</a>
</p>

A private equity fund owns a handful of companies, and each of them sends a report every month: another spreadsheet, other
words, another language. PortcoPulse reads them all, compares them with budget and last year, and says what to look at. It
has no server, so the reports stay on your computer.

![Eight companies as lines on the paper of a heart recorder. Each beat is one month of EBITDA against its budget](docs/images/page.png)

## One company, four months ahead

Tallmora Gjuteri is a made-up foundry in Småland. Its workbook for November 2026 has these lines, in thousands of kronor:

| Resultat | Utfall | Budget | Avvikelse | Föreg. år |
| --- | ---: | ---: | ---: | ---: |
| Nettoomsättning | 59 669 | 60 675 | -1005 | 58 344 |
| Bruttoresultat | 20 626 | 23 056 | -2431 | 22 068 |
| Rörelseresultat före avskrivningar (EBITDA) | 6249 | 8675 | -2426 | 8163 |

This is what PortcoPulse makes of its twelve workbooks:

> Net debt is **4.22x** EBITDA, and the limit is **4.75x**. If the trend of the last three months goes on, **March 2027**
> ends with **4.75x**, and the limit is **4.50x** then.

The loan is fine today, and no report says that it won't be in March. Click a number, and you see where it comes from:

![The number 4.22x is debt less cash in cells C11 and C9, divided by EBITDA of twelve months from two workbooks](docs/images/source.png)

## Six words, SEK 12 billion

With real numbers: Investor AB publishes every quarter what its unlisted companies are worth, and says in words what changed.
For Mölnlycke, the largest one, it wrote in the second quarter of 2026: "Multiples impacted negatively, earnings impacted
positively." PortcoPulse calculates how much, from the [published numbers](docs/test.md#are-the-reasons-right):

| Value of Mölnlycke, SEK million | |
| --- | ---: |
| 31 March 2026 | 82,262 |
| Higher earnings | +5,649 |
| **Lower multiple, 13.8x after 15.6x** | **−12,414** |
| Debt and cash | +942 |
| Exchange rate | +1,021 |
| Dividend to Investor AB | −2,200 |
| 30 June 2026 | 75,260 |

Mölnlycke earned more, but each krona of its earnings was valued lower. The published multiple has one decimal, so the first
two amounts can be off by up to SEK 0.7 billion.

## Why trust it

| Question | How it is tested |
| --- | --- |
| Does it understand real reports? | 19 reports of listed Swedish companies, 1,143 lines. 96% are right, 2% are asked, 2% are missed, and 7 lines are wrong. On 9 reports that the rules had never seen, [the first try](docs/test.md#real-reports) was much worse: 72% |
| Does it survive messy spreadsheets? | 82,877 numbers in made-up reports with [17 kinds of mess](docs/test.md#made-up-reports), such as hidden sheets and numbers typed as text. 98.7% are right, a person is asked about 1.3%, and none is wrong |
| Are the reasons right? | Investor AB says 78 times in which direction something moved the value of a company. The calculated amount has that direction 78 times |
| Can a text have a wrong number? | A text has questions and no numbers, and the reports answer them. A number that somebody types stops the report for investors |

## What you can use it for

- **Read the reports of the month in seconds.** 95 workbooks take 0.2 seconds in the browser, and what is late or unclear is listed.
- **See a problem early.** Loan terms, cash, budget, unusual months, and numbers that changed after they were reported.
- **Explain a difference.** Sales, gross margin, personnel and other costs, month or year to date, against budget or last year.
- **Value the holdings.** Multiples move with listed peers from the day of the purchase, as the [IPEV guidelines](https://www.privateequityvaluation.com) suggest.
- **Report to investors.** One file with a note for every number. The values also fit into
  [carry](https://github.com/cesarsotovalero/carry), which calculates fees and carried interest.
- **Test your own reader.** The made-up fund is a public set of 95 messy reports with known answers.

## Quick start

### In the browser

Open the [page](https://www.cesarsotovalero.net/portcopulse/), and choose *Your reports* to try your own Excel or PDF file.
There is nothing to install, and the files are sent nowhere.

### On the command line

You need [Rust](https://rustup.rs) 1.100.

```sh
cargo install --git https://github.com/cesarsotovalero/portcopulse
portcopulse example my-fund       # a made-up fund with 95 reports
portcopulse run my-fund
```

| Command | What you get |
| --- | --- |
| `portcopulse run my-fund` | Each company in a few sentences, what to look at, and what to decide |
| `portcopulse report my-fund report.html` | The report for investors, with the source cell of every number |
| `portcopulse values my-fund` | What each holding is worth, in the lines that carry reads |
| `portcopulse read 2026-11.xlsx` | How each line of one report is understood. With `--json`, everything for other programs |
| `portcopulse check` | The table with 17 kinds of mess |

### Your own fund

```text
my-fund/
  fund.toml                       what no report says: price, loan terms, listed peers
  decisions.toml                  what you decided about unclear lines
  tallmora-gjuteri/2026-11.xlsx   one folder for each company
  tallmora-gjuteri/2026-12.xlsx
```

[How to write fund.toml](docs/fund.md) has one page. Without that file you still see the numbers of each report.

To run the page on your computer, see [Contributing](CONTRIBUTING.md#commands).

## How it works

### Reading a report

Words alone are not enough. "Övriga kostnader" can be a cost or a sum of costs, and only the arithmetic of the table shows
which one it is.

```mermaid
flowchart LR
    file["Excel or PDF"] --> table["Which number stands<br/>under which month"]
    table --> words["What the words mean"]
    table --> sums["Which lines<br/>add up to others"]
    words --> both{"Do they agree?"}
    sums --> both
    both -- yes --> number["Number"]
    both -- no --> person["A person decides once"]
    person -- "for all later reports" --> number
```

### Asking for a number

The page, the alerts, the charts and the texts all ask [questions](docs/questions.md) such as `ebitda ytd vs budget`. There
is one place that answers, so a number is the same everywhere, and always knows its cells.

```mermaid
flowchart LR
    reports["Numbers of all reports,<br/>each with its cell"] --> ask["Questions"]
    fund["fund.toml<br/>price, loan, peers"] --> ask
    ask --> page["Page"]
    ask --> alerts["What to look at"]
    ask --> text["Texts"]
    alerts --> page
    text --> report["Report for investors"]
```

| Read more | |
| --- | --- |
| [Questions](docs/questions.md) | Every number that you can ask for, and how it is calculated |
| [Your fund as a file](docs/fund.md) | `fund.toml` and `decisions.toml` |
| [The test](docs/test.md) | Real reports, made-up reports, printed reports, and Investor AB |
| [Architecture](docs/architecture.md) | Modules, and why it is built like this |
| [Contributing](CONTRIBUTING.md) | Terms, commands, rules |

## Limits

- Reports in Swedish, Norwegian and English. No scans and no slides, unless they are saved as a PDF file with text.
- A PDF page with one row for each month is not understood, and the program says so. In Excel it is.
- A PDF table that is wider than its page is read only as far as its labels go.
- A company is valued with one multiple. Options, preference shares and discounts are not included.
- The page keeps nothing. Save `decisions.toml`, or your decisions are gone when you close it.

Next: a small language model that runs in the browser and suggests a meaning for unknown lines.

## Cite

GitHub shows the citation under *Cite this repository*. It comes from [CITATION.cff](CITATION.cff).

## Disclaimer

For research and education. Not investment, legal or tax advice. A personal project, built only from public knowledge,
public documents and a made-up fund. It is not affiliated with or endorsed by Investor AB, its companies, the companies in
the test, or any employer.

## Licence

[MIT](LICENSE)
