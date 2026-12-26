# Questions

Every number on the page and in every text is the answer to a question. In a text, the question stands in braces:

```text
EBITDA was {ebitda month}, {ebitda month vs budget}, and the main reason is {reason month vs budget}.
```

> EBITDA was SEK 6.2m, SEK 2.4m below budget, and the main reason is a lower gross margin.

A question has up to three parts: **what**, **when** and **compared with what**. `ebitda month vs budget` is one of each.

## When, and compared with what

| Words | Meaning |
| --- | --- |
| `month` | The month of the newest report. Without a time, it is this one |
| `quarter` | The quarter until then |
| `ytd` | From the start of the financial year of the company |
| `ltm` | The last twelve months |
| `2026-08` | This month |
| `budget`, `forecast`, `last year` | Another number for the same time: `sales month budget` |
| `vs budget`, `vs last year`, `vs last quarter`, `vs last month` | The difference: `sales month vs last year` |
| `since purchase` | The difference since the fund bought the company. Only for the value and its effects |
| `%` | The difference in percent: `sales month vs budget %` |
| `reported 2026-08` | What was known then: `ebitda 2026-08 reported 2026-08` |

Twelve months are added up from the fewest reports that have them, such as the year to date of November and the month of
December before it. If reports disagree about a month, the newest one counts.

## Numbers of the reports

| Question | What it is |
| --- | --- |
| `sales month` | Net sales |
| `other income month` | Income that is no sale, and the change of the inventory of goods that the company makes |
| `direct costs month` | Material, goods and subcontractors |
| `gross profit month` | Sales less direct costs |
| `personnel month` | Wages, social charges and hired staff |
| `other costs month` | Rent, energy, marketing and everything else above EBITDA |
| `ebitda month` | Gross profit and other income, less personnel and other costs |
| `one off month` | Costs that the company calls unusual |
| `adjusted ebitda month` | EBITDA before one-off costs |
| `depreciation month` | Depreciation, amortisation and impairment |
| `ebit month` | EBITDA less depreciation |
| `interest month` | Interest and other financial costs, less financial income |
| `profit before tax month` | EBIT less interest |
| `working capital change month` | Cash that came from inventory, customers and suppliers |
| `operating cash flow month` | As the company reports it |
| `capex month` | Investments in buildings, machines, software and development |
| `inventory`, `receivables`, `payables` | At the end of the month |
| `cash`, `debt`, `net debt` | At the end of the month. Net debt is debt less cash |
| `orders month`, `order book` | New orders, and all orders that are not delivered |
| `employees` | People or full-time positions, as the company counts |
| `energy month` | Energy in MWh |
| `emissions month` | Scope 1 and 2, in tonnes of CO₂e |
| `injuries month` | Injuries at work |

With `margin` after its name, a number is shown as a share of sales: `ebitda margin ltm`, `personnel margin month`. A number
that no report has is calculated from its parts, if all of them are there. Click it to see which.

The last three rows are in the [EDCI](https://www.esgdc.org) set, which many investors ask private equity funds for.

## Why EBITDA is different

Four effects add up to the difference. Each needs `vs budget`, `vs last year`, `vs last quarter` or `vs last month`:

| Question | How it is calculated |
| --- | --- |
| `sales effect month vs budget` | The difference in sales, at the gross margin of the budget |
| `margin effect month vs budget` | The rest of the difference in gross profit |
| `personnel effect month vs budget` | The difference in personnel costs |
| `other effect month vs budget` | What is left |
| `reason month vs budget` | The largest of them, in words |

## Loan and cash

| Question | How it is calculated |
| --- | --- |
| `leverage` | Net debt divided by EBITDA of the last twelve months. One-off costs are added back if the loan agreement allows it |
| `leverage 2027-03` | The same in a later month, up to a year ahead. Net debt stays as it is, and each coming month differs from the same month of last year by as much as the last three did on average |
| `leverage limit` | The most that the loan agreement allows |
| `leverage headroom` | How much EBITDA can fall before the limit is passed |
| `leverage breach` | The first end of a quarter at which the limit is passed if the trend goes on |
| `runway` | How many months the cash lasts, if it falls like in the last three |

This is a trend and no forecast. It knows nothing about the next months that is not in the reports.

## The value of a holding

| Question | How it is calculated |
| --- | --- |
| `multiple` | The multiple at the purchase, moved with the listed peers since then |
| `peers` | Enterprise value to EBITDA of listed peers, from `fund.toml` |
| `value` | Multiple times EBITDA of twelve months, less net debt, times the part that the fund owns, in the currency of the fund |
| `cost` | What the fund paid |
| `received` | What the fund got back |
| `money multiple` | Value and money received, for each unit paid |
| `value vs last quarter` | The change in three months |
| `earnings effect vs last quarter` | The change in earnings, at the old multiple |
| `multiple effect vs last quarter` | The change in the multiple, at the new earnings |
| `debt effect vs last quarter` | The change in net debt, before money that went to the fund |
| `currency effect vs last quarter` | The change of the exchange rate, on the new value |
| `value reason vs last quarter` | The largest of them, in words |

`earnings effect since purchase` and the others also work since the purchase. The effects, less the money that the fund
received, add up to the change in value.

This follows an idea of the [IPEV guidelines](https://www.privateequityvaluation.com): the price that was paid says how the
company compares with listed ones, and later values keep that comparison. A company without earnings can be valued on
another number, such as sales. If the owner publishes its own value and multiple, they are used as they are, and the
earnings behind them are calculated backwards.
