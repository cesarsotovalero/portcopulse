# Your fund as a file

A fund is a folder. Each company has a folder in it, with its reports:

```text
my-fund/
  fund.toml
  decisions.toml
  tallmora-gjuteri/2026-11.xlsx
  tallmora-gjuteri/2026-12.xlsx
  skjaervik/2026-11.pdf
```

`portcopulse example my-fund` writes such a folder, and you can change it into yours. Without `fund.toml`, every folder is a
company, and you see the numbers of its reports and no loans or values.

## Reports

- Excel (`.xlsx`, `.xlsb`, `.xls`) and PDF with text. A scan has no text, and a slide has to be saved as PDF first.
- The month is taken from the name of the file, such as `2026-11.xlsx` or `Månadsrapport nov 26.xlsx`, and otherwise from a
  title in it.
- Each table needs months, years, "budget" or similar words above its numbers.
- The unit is read from words such as "tkr", "MSEK" or "SEK m". A PDF file without one gets a warning.

`portcopulse read <file>` shows how each line is understood. `portcopulse read <file> --json` writes the numbers without the
file, and a fund can have that in the place of the report. The [companies of Patricia Industries](../patricia) are kept
like this.

## fund.toml

Only what no report says. This is a complete file:

```toml
name = "My fund"
about = "Two companies, for this example."
currency = "SEK"

# What one unit of another currency was worth on the last day of a month.
[rates.NOK]
2023-02 = 1.01
2026-11 = 0.98

[[company]]
name = "Tallmora Gjuteri"
folder = "tallmora-gjuteri"
about = "Casts iron parts for trucks"
currency = "SEK"
# 62 million of EBITDA, times 7.5, less net debt of 285 million. Listed peers were at 9.0 that day.
bought = { month = "2022-05", amount = 62e6, multiple = 7.5, net_debt = 285e6, peers = 9.0 }
# The listed peers later. The newest one that is not after the month counts.
peers = { 2026-08 = 8.9, 2026-11 = 8.6 }
# The most net debt to EBITDA that the loan allows, from each month on.
covenant = { limit = { 2022-05 = 5.0, 2026-12 = 4.5 }, one_offs_added_back = true }

[[company]]
name = "Skjærvik Havbruksservice"
folder = "skjaervik"
currency = "NOK"
owned = 0.8
year_starts = 5
bought = { month = "2023-02", on = "sales", amount = 210e6, multiple = 1.4, net_debt = 40e6, peers = 1.6 }
peers = { 2026-11 = 1.7 }
# Money that the fund got from the company, in the currency of the fund. With a minus, money that it paid.
paid_out = { 2025-04 = 12e6 }
```

| Word | Meaning |
| --- | --- |
| `currency` | Of the fund, and of each company |
| `every` | 3 if reports come each quarter. Otherwise they come each month |
| `month` | The month to look at. Otherwise the newest one with a report |
| `owned` | The part that the fund owns, 0.8 for 80%. Otherwise all of it |
| `year_starts` | The first month of the financial year. Otherwise January |
| `bought.on` | The number that the price was a multiple of. Otherwise `adjusted_ebitda` |
| `one_offs_added_back` | The loan agreement allows to add one-off costs back to EBITDA |
| `valued` | A value and a multiple that the owner has set, such as `2026-06 = { value = 75260e6, multiple = 13.8 }`. They are used as they are |
| `text` | A text of your own for a month, with [questions](questions.md) in braces. Otherwise the program writes one |

A word that is not in this list is an error, so that a typing mistake doesn't go unnoticed.

## decisions.toml

What you decided about lines that the program was not sure of. The page writes this file for you:

```toml
[tallmora-gjuteri]
"formar och modeller" = "direct_costs"
"bonus pot" = ""
```

A line is written in small letters. An empty text means that the line is not needed. A decision counts for all reports of
that company, and for no other company, because the same words can mean something else there.
