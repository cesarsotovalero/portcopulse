# The test

Four tests, each for another question. All of them can be repeated.

| Test | Question | Repeat it |
| --- | --- | --- |
| [Real reports](#real-reports) | Does it understand the words of real companies? | `portcopulse lines <folder>` |
| [Made-up reports](#made-up-reports) | Does it survive messy spreadsheets? | `portcopulse check` |
| [Printed reports](#printed-reports) | Does a PDF file say the same as its workbook? | `cargo test --test pdf -- --ignored` |
| [Investor AB](#are-the-reasons-right) | Are the reasons for a new value right? | `cargo test --test patricia` |

Four results are possible for each line. **Right**: it has the meaning that it should have. **Asked**: the program is not
sure and asks a person, who decides once for all later reports. **Missed**: the program ignores a line that it should know.
**Wrong**: the program takes it for something else and doesn't say so. Only the last one is dangerous.

## Real reports

Monthly reports of private companies are secret, so this test uses quarterly reports of companies that are listed in
Sweden. They are written by many different people, in Swedish and English, and are harder to read than a monthly report:
they are PDF files with long tables of notes.

[`data/reports.toml`](../data/reports.toml) has the meaning of every line, written down from reading each report. The
PDF files stay with their companies, and the links are here. Save them in one folder to repeat the test.

The rules were written with 10 of the reports. The other 9 were read only after the rules were finished, so they show what
happens with a company that nobody has seen before:

| | Lines | Right | Asked | Missed | Wrong |
| --- | ---: | ---: | ---: | ---: | ---: |
| 9 unseen reports, first try | 499 | **72%** | 10% | 15% | 3% |
| The same 9, after learning from them | 492 | 94% | 3% | 2% | 1% |
| The 10 reports of the rules | 651 | 98% | 1% | 1% | 0.3% |

Expect about 72% for the first report of a new company, and not 94%. The last column has the first try for the 9 reports.
The number of lines is a little different, because the program reads some tables in another way now.

| Report | Lines | Right | Asked | Missed | Wrong | Right at the first try |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [OptiCept Technologies](https://storage.mfn.se/5a68391c-12ca-4108-beb4-8bdd3ba2ad80/q3-rapport-2026.pdf) | 98 | 91 | 2 | 5 | 0 |  |
| [Railcare Group](https://storage.mfn.se/bc25861b-3faf-4079-ad89-f7ab109a1fd8/railcare-delarsrapport-q226-final.pdf) | 62 | 62 | 0 | 0 | 0 |  |
| [Midaq](https://storage.mfn.se/91808eac-e81a-4fbd-992d-7c241ab20e76/midaq-delarsrapport-q2-2026.pdf) | 56 | 56 | 0 | 0 | 0 |  |
| [W5 Solutions](https://storage.mfn.se/60cba407-7025-4159-a39f-76d1ff64d543/w5-solutions-q1-2026-se.pdf) | 43 | 43 | 0 | 0 | 0 |  |
| [Hanza](https://storage.mfn.se/95ff7db3-593f-4be1-8b15-5b471ef12ea2/hanza-interim-report-q3-2026.pdf) | 45 | 45 | 0 | 0 | 0 |  |
| [Humble Group](https://storage.mfn.se/ab58590a-d372-400c-90b3-f4416ce053ee/interim-report-humble-group-q3-2026.pdf) | 87 | 85 | 1 | 1 | 0 |  |
| [Idun Industrier](https://storage.mfn.se/ce51ec06-0a45-4e2f-9abf-810992beaeb3/idun-delarsrapport-januari-juni-2026.pdf) | 48 | 47 | 1 | 0 | 0 |  |
| [Midsona](https://storage.mfn.se/034e1523-325e-4690-952c-263e4e764357/midsona-delarsrapport-q1-2026.pdf) | 105 | 103 | 1 | 0 | 1 |  |
| [Albert Group](https://storage.mfn.se/c6d9179f-cb2f-4dfe-9120-a77009728fe1/albert-group-q3-report-2026.pdf) | 51 | 50 | 0 | 0 | 1 |  |
| [Axvik Group](https://storage.mfn.se/411442d3-4ff3-4a12-8ec6-bc30839e73f9/axvik-group-interim-report-january-september-2026.pdf) | 56 | 54 | 1 | 1 | 0 |  |
| [Bergman & Beving](https://storage.mfn.se/048d76cd-bdfe-4ca0-9f58-9a74bef89a25/bergman-beving-delarsrapport-1-april-30-juni-2026.pdf) | 63 | 56 | 5 | 1 | 1 | 47 of 67 |
| [Climeon](https://storage.mfn.se/4bfc841b-14f5-4b51-90b8-ad8cadf96ea1/climeon-interim-report-2026-q3.pdf) | 62 | 61 | 0 | 1 | 0 | 47 of 63 |
| [Genovis](https://storage.mfn.se/6e089ba7-bcdd-4655-8b7d-5ffe5565f68f/genovis-interim-report-january-march-2026.pdf) | 33 | 32 | 0 | 0 | 1 | 28 of 33 |
| [KEO Capital](https://storage.mfn.se/b8436bbd-8eec-48ed-95c2-260a1478e8de/report-q2-2026-keo-capital-swe.pdf) | 36 | 33 | 3 | 0 | 0 | 24 of 37 |
| [RVRC Holding](https://storage.mfn.se/a644728c-4ce3-4fad-90c6-c2cb4a6e8909/delarsrapport-q4-2025-26.pdf) | 56 | 54 | 1 | 0 | 1 | 43 of 57 |
| [Unlimited Travel Group](https://storage.mfn.se/95ffec54-0a49-48e4-a6fe-16e9cf07f3fa/unlimited-travel-group-andra-kvartalet-2026.pdf) | 52 | 50 | 1 | 1 | 0 | 30 of 52 |
| [mResell Holding](https://mb.cision.com/Main/23593/4351296/4105436.pdf) | 46 | 41 | 0 | 4 | 1 | 35 of 46 |
| [Tourn International](https://mb.cision.com/Main/12120/4380979/4211559.pdf) | 62 | 61 | 1 | 0 | 0 | 49 of 62 |
| [Cavotec Group](https://storage.mfn.se/12a5a722-d0e6-4761-9668-73a6776f073f/3q26.pdf) | 82 | 73 | 3 | 5 | 1 | 56 of 82 |

These are the seven wrong lines:

- Three costs of a write-down or of rented buildings that are only a part of the depreciation, and were counted too.
- Two times "Operating expenses", which is the sum of all costs in one report and was taken for other costs.
- A heading about costs of an incentive programme, whose numbers were taken for sales.
- "Accounts payable" in a cash flow statement, which was taken for the balance at the end of the period.

## Made-up reports

The program writes monthly workbooks itself, so that every number in them is known. For each kind of mess, 40
companies write one report each, with words and layouts drawn at random. The three columns on the right use other
words: those of the 9 unseen reports.

| Mess | Right | Asked | Other words: right | Asked | Missed |
| --- | ---: | ---: | ---: | ---: | ---: |
| Costs with a minus, a unit at the top, one row of headings | 100.0% | 0.0% | 98.8% | 0.0% | 1.2% |
| Costs without a minus | 100.0% | 0.0% | 98.8% | 0.0% | 1.2% |
| Numbers typed as text, such as 1 234 and (56) | 100.0% | 0.0% | 98.8% | 0.0% | 1.2% |
| The upper one merged, with a column of differences | 100.0% | 0.0% | 98.8% | 0.0% | 1.2% |
| The number of an account before each line | 100.0% | 0.0% | 98.8% | 0.0% | 1.2% |
| No gross profit and no EBIT, only EBITDA | 99.3% | 0.7% | 98.0% | 0.8% | 1.2% |
| Sales and costs split over several lines, without their sum | 100.0% | 0.0% | 98.8% | 0.0% | 1.2% |
| Whole kronor in the cell, shown as thousands | 100.0% | 0.0% | 98.8% | 0.0% | 1.2% |
| The unit only on the first of three sheets | 100.0% | 0.0% | 98.8% | 0.0% | 1.2% |
| Millions with one decimal, so sums prove less | 100.0% | 0.0% | 98.7% | 0.1% | 1.2% |
| Only the year to date | 100.0% | 0.0% | 98.8% | 0.0% | 1.2% |
| All months next to each other, the budget on its own sheet | 100.0% | 0.0% | 98.9% | 0.0% | 1.1% |
| One row for each month | 100.0% | 0.0% | 98.3% | 0.0% | 1.7% |
| A financial year from September | 100.0% | 0.0% | 98.9% | 0.0% | 1.1% |
| An old hidden sheet with other numbers | 100.0% | 0.0% | 98.8% | 0.0% | 1.2% |
| A letter missing or swapped in every third label | 82.7% | 17.3% | 82.4% | 17.6% | 0.0% |
| One cost with a name that nobody has seen before | 95.5% | 4.5% | 93.4% | 5.6% | 0.5% |
| **All** | 98.7% | 1.3% | 97.5% | 1.4% | 1.1% |

None of the 82,877 numbers in the first two columns is missed or wrong. With other words, 0.5% are wrong in the last kind
of mess, and none in the others.

The first try with other words had 81.6% right, 17.0% asked and 1.4% missed, and none wrong. So an unknown company costs a
person some answers in the first month, and the program doesn't guess.

These reports are easier than real ones. The program that writes them and the one that reads them are from the same author,
and share their idea of what a report looks like. The real reports above show how much that matters.

## Printed reports

LibreOffice prints one report of each company in the example fund as a PDF file, and both files are read. All 246 numbers
that are read from PDF files are the same as in the workbooks.

Two of the eight reports can't be compared. One doesn't say its unit when it is printed, and the program warns about that.
The other one has a row for each month, which the program reads in Excel but not in PDF, and it says so.

A table has to fit on the width of a page. If its last columns are printed on a page of their own, they have no labels
there, and their numbers are missed.

## Are the reasons right?

Investor AB publishes every quarter what each company of Patricia Industries is worth and at which multiple, and says in
words what changed. It doesn't publish the amounts behind the words. PortcoPulse calculates them, and the test compares
the directions: if Investor AB writes "earnings impacted positively", the earnings effect has to be above zero.

- **78 of 78 directions are the same**, in 35 values of nine companies, from the third quarter of 2025 to the second
  quarter of 2026.
- For six values, the published multiple belongs to an EBITDA that is in the same report. Multiple times EBITDA less net
  debt gives the published value again, less than 1% away from it.

How the amounts are calculated:

1. The value, the net debt and the multiple are published. The EBITDA behind the value follows from them:
   `(value + net debt) / multiple`.
2. The effects are the ones in [Questions](questions.md#the-value-of-a-holding).

What limits this:

- A multiple is published with one decimal. For Mölnlycke, a difference of 0.05 in both multiples moves SEK 0.7 billion
  between the earnings effect and the multiple effect. Their sum stays the same.
- Investor AB owns between 95% and 99.7% of most companies, and 40% of Tre. The published value is for its part. Except
  for Tre, the calculation takes each company as wholly owned, so the EBITDA behind the value is up to 5% too low.
- The exchange rates at the end of each quarter come from the quarterly reports of other companies listed in Stockholm.
- Vectura is left out. Its value comes from the value of its buildings, and not from a multiple.

The numbers are in [`patricia`](../patricia), each with the link to its report and the page.

## Speed

`portcopulse run` reads the 95 workbooks of the example fund and answers all questions in 0.12 seconds on a cloud
computer with four cores. The page needs about 0.2 seconds for the same.
