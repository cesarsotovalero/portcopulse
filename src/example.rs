//! A made-up fund with eight companies, so that everybody can try the program. Each company has a report layout of its
//! own, and something happens in each of them.

use anyhow::Result;

use crate::generate::{Dice, Item, Language, Layout, Plan, Shape, Truth, Twist, UnitAt};
use crate::metrics::Metric;
use crate::month::Month;

const FUND: &str = include_str!("../example/fund.toml");
const DECISIONS: &str = include_str!("../example/decisions.toml");

/// The newest reports are the ones for this month.
const NOW: Month = Month::new(2026, 11);

struct Made {
    folder: &'static str,
    name: &'static str,
    truth: Truth,
    layout: Layout,
    /// From a month on, a line has another name.
    renamed: Option<(Month, &'static str, &'static str)>,
    newest: Month,
}

fn month(year: i32, month: i32) -> Month {
    Month::new(year, month)
}

const QUIET: Twist = Twist {
    from: Month::new(2024, 1),
    sales: 0.0,
    gross_margin: 0.0,
    personnel: 0.0,
    other_costs: 0.0,
    one_off: 0.0,
};
const EVEN: [f64; 12] = [0.96, 0.97, 1.05, 1.0, 1.02, 1.03, 0.72, 0.98, 1.08, 1.1, 1.08, 1.01];

fn part(label: &str, key: &str) -> Item {
    Item::part(label, key)
}

fn sum(label: &str, key: &str) -> Item {
    Item::sum(label, key)
}

fn sheet(name: &str, items: Vec<Item>) -> (String, Vec<Item>) {
    (name.into(), items)
}

const LAYOUT: Layout = Layout {
    language: Language::Swedish,
    shape: Shape::Compared,
    unit: UnitAt::Top,
    currency: "SEK",
    scale: 1e3,
    decimals: 0,
    minus: true,
    typed: false,
    merged: false,
    accounts: false,
    differences: false,
    hidden: false,
    year_starts: 1,
    sheets: vec![],
};

/// The gross margin falls from September, and the loan agreement gets stricter in December.
fn foundry() -> Made {
    let plan = Plan {
        sales: 620e6,
        growth: 0.03,
        season: EVEN,
        gross_margin: 0.38,
        personnel: 128e6,
        other_costs: 38e6,
        depreciation: 24e6,
        capex: 38e6,
        cash: 24e6,
        debt: 352e6,
        payback: 4e6,
        people: 212.0,
    };
    let twists = [Twist { from: month(2026, 9), gross_margin: -0.031, ..QUIET }];
    Made {
        folder: "tallmora-gjuteri",
        name: "Tallmora Gjuteri AB",
        truth: Truth::new(&plan, &twists, &mut Dice(11)),
        layout: Layout {
            merged: true,
            accounts: true,
            differences: true,
            sheets: vec![
                sheet(
                    "Resultat",
                    vec![
                        part("Nettoomsättning", "sales"),
                        Item::split("Råvaror och legoarbeten", "direct_costs", 0.91),
                        Item::split("Formar och modeller", "direct_costs", 0.09),
                        sum("Bruttoresultat", "gross_profit"),
                        Item::percent("Bruttomarginal", "gross_profit"),
                        part("Övriga rörelseintäkter", "other_income"),
                        part("Personalkostnader", "personnel"),
                        part("Övriga externa kostnader", "other_costs"),
                        sum("Rörelseresultat före avskrivningar (EBITDA)", "ebitda"),
                        part("Avskrivningar", "depreciation"),
                        sum("Rörelseresultat (EBIT)", "ebit"),
                        part("Finansnetto", "interest"),
                        sum("Resultat före skatt", "profit_before_tax"),
                    ],
                ),
                sheet(
                    "Balans och kassa",
                    vec![
                        part("Varulager", "inventory"),
                        part("Kundfordringar", "receivables"),
                        part("Likvida medel", "cash"),
                        part("Leverantörsskulder", "payables"),
                        part("Skulder till kreditinstitut", "debt"),
                        part("Kassaflöde från den löpande verksamheten", "operating_cash_flow"),
                        part("Investeringar", "capex"),
                    ],
                ),
                sheet(
                    "Nyckeltal",
                    vec![
                        part("Orderingång", "orders"),
                        part("Orderstock", "order_book"),
                        part("Antal anställda", "employees"),
                        part("Energianvändning, MWh", "energy"),
                        part("Utsläpp scope 1 och 2, ton", "emissions"),
                        part("Arbetsskador", "injuries"),
                    ],
                ),
            ],
            ..LAYOUT
        },
        renamed: None,
        newest: NOW,
    }
}

/// Wages pass the budget from May, and nurses from an agency have a line that no list knows.
fn clinics() -> Made {
    let plan = Plan {
        sales: 480e6,
        growth: 0.06,
        season: EVEN,
        gross_margin: 0.81,
        personnel: 293e6,
        other_costs: 57e6,
        depreciation: 15e6,
        capex: 14e6,
        cash: 31e6,
        debt: 214e6,
        payback: 5e6,
        people: 410.0,
    };
    let twists = [Twist { from: month(2026, 5), personnel: 0.045, ..QUIET }];
    Made {
        folder: "klarsund-kliniker",
        name: "Klarsund Kliniker AB",
        truth: Truth::new(&plan, &twists, &mut Dice(23)),
        layout: Layout {
            language: Language::English,
            scale: 1e6,
            decimals: 1,
            minus: false,
            sheets: vec![
                sheet(
                    "P&L",
                    vec![
                        part("Net sales", "sales"),
                        part("Medical supplies and materials", "direct_costs"),
                        sum("Gross profit", "gross_profit"),
                        part("Other operating income", "other_income"),
                        Item { budget_share: 0.95, ..Item::split("Personnel expenses", "personnel", 0.86) },
                        Item { budget_share: 0.05, ..Item::split("Agency nurses", "personnel", 0.14) },
                        part("Other external expenses", "other_costs"),
                        sum("EBITDA", "ebitda"),
                        Item::percent("EBITDA margin", "ebitda"),
                        part("Depreciation and amortisation", "depreciation"),
                        sum("EBIT", "ebit"),
                    ],
                ),
                sheet(
                    "Balance sheet",
                    vec![
                        part("Accounts receivable", "receivables"),
                        part("Cash and cash equivalents", "cash"),
                        part("Accounts payable", "payables"),
                        part("Interest-bearing debt", "debt"),
                        sum("Net debt", "net_debt"),
                    ],
                ),
                sheet(
                    "KPIs",
                    vec![
                        part("Employees (FTE)", "employees"),
                        part("Energy consumption, MWh", "energy"),
                        part("GHG emissions scope 1 and 2, tonnes", "emissions"),
                        part("Work-related injuries", "injuries"),
                    ],
                ),
            ],
            ..LAYOUT
        },
        renamed: None,
        newest: NOW,
    }
}

/// Grows fast and burns cash.
fn software() -> Made {
    let plan = Plan {
        sales: 96e6,
        growth: 0.24,
        season: [1.0; 12],
        gross_margin: 0.78,
        personnel: 78e6,
        other_costs: 24e6,
        depreciation: 6e6,
        capex: 9e6,
        cash: 162e6,
        debt: 6e6,
        payback: 1e6,
        people: 98.0,
    };
    let twists = [Twist { from: month(2026, 6), sales: -0.05, other_costs: 0.12, ..QUIET }];
    Made {
        folder: "nodfalt-software",
        name: "Nodfält Software AB",
        truth: Truth::new(&plan, &twists, &mut Dice(37)),
        layout: Layout {
            language: Language::English,
            shape: Shape::Across,
            sheets: vec![
                sheet(
                    "Monthly P&L",
                    vec![
                        part("Revenue", "sales"),
                        Item::split("Hosting costs", "direct_costs", 0.6),
                        Item::split("Cloud and support tools", "direct_costs", 0.4),
                        sum("Gross profit", "gross_profit"),
                        part("Capitalised development costs", "other_income"),
                        part("Salaries", "personnel"),
                        part("Sales and marketing", "other_costs"),
                        sum("EBITDA", "ebitda"),
                    ],
                ),
                sheet(
                    "Cash",
                    vec![
                        part("Cash at bank", "cash"),
                        part("Bank loans", "debt"),
                        part("Operating cash flow", "operating_cash_flow"),
                        part("Capex", "capex"),
                    ],
                ),
                sheet(
                    "Other",
                    vec![
                        part("Headcount", "employees"),
                        part("Energy use, MWh", "energy"),
                        part("Emissions scope 1 and 2, tonnes", "emissions"),
                        part("Injuries", "injuries"),
                    ],
                ),
            ],
            ..LAYOUT
        },
        renamed: None,
        newest: NOW,
    }
}

/// Its year starts in September, and the autumn was warm.
fn outdoor() -> Made {
    let plan = Plan {
        sales: 412e6,
        growth: 0.02,
        season: [0.75, 0.62, 0.8, 0.7, 0.72, 0.85, 0.7, 1.05, 1.35, 1.6, 1.6, 1.26],
        gross_margin: 0.47,
        personnel: 74e6,
        other_costs: 72e6,
        depreciation: 9e6,
        capex: 9e6,
        cash: 22e6,
        debt: 128e6,
        payback: 4e6,
        people: 131.0,
    };
    let twists = [Twist { from: month(2026, 9), sales: -0.1, ..QUIET }];
    Made {
        folder: "nattmyra-outdoor",
        name: "Nattmyra Outdoor AB",
        truth: Truth::new(&plan, &twists, &mut Dice(41)),
        layout: Layout {
            typed: true,
            year_starts: 9,
            sheets: vec![sheet(
                "Rapport",
                vec![
                    Item::heading("Resultaträkning"),
                    part("Försäljning", "sales"),
                    part("Kostnad sålda varor", "direct_costs"),
                    sum("Bruttovinst", "gross_profit"),
                    part("Övriga intäkter", "other_income"),
                    Item::split("Löner", "personnel", 0.72),
                    Item::split("Sociala avgifter", "personnel", 0.28),
                    Item::split("Marknadsföring", "other_costs", 0.55),
                    Item::split("Lokalkostnader", "other_costs", 0.45),
                    sum("EBITDA", "ebitda"),
                    Item::heading("Balansräkning"),
                    part("Varulager", "inventory"),
                    part("Kundfordringar", "receivables"),
                    part("Kassa och bank", "cash"),
                    part("Leverantörsskulder", "payables"),
                    part("Banklån", "debt"),
                    Item::heading("Övrigt"),
                    part("Medelantal anställda", "employees"),
                    part("Energiförbrukning, MWh", "energy"),
                    part("Koldioxidutsläpp, ton", "emissions"),
                    part("Arbetsplatsolyckor", "injuries"),
                ],
            )],
            ..LAYOUT
        },
        renamed: None,
        newest: NOW,
    }
}

/// Above its budget. The costs of August were corrected in November.
fn infrastructure() -> Made {
    let plan = Plan {
        sales: 890e6,
        growth: 0.07,
        season: [0.7, 0.72, 0.85, 1.0, 1.12, 1.18, 0.95, 1.15, 1.2, 1.18, 1.05, 0.9],
        gross_margin: 0.31,
        personnel: 168e6,
        other_costs: 53e6,
        depreciation: 26e6,
        capex: 31e6,
        cash: 38e6,
        debt: 235e6,
        payback: 12e6,
        people: 268.0,
    };
    let twists = [Twist { from: month(2026, 3), sales: 0.07, ..QUIET }];
    let mut truth = Truth::new(&plan, &twists, &mut Dice(59));
    truth.late.push((NOW, Metric::of("direct_costs"), month(2026, 8), 3.4e6));
    Made {
        folder: "stenbro-infraservice",
        name: "Stenbro Infraservice AB",
        truth,
        layout: Layout {
            shape: Shape::Across,
            unit: UnitAt::Format,
            hidden: true,
            sheets: vec![
                sheet(
                    "Resultat per månad",
                    vec![
                        part("Intäkter", "sales"),
                        part("Underentreprenörer och material", "direct_costs"),
                        sum("Täckningsbidrag", "gross_profit"),
                        part("Övriga intäkter", "other_income"),
                        part("Löner och sociala avgifter", "personnel"),
                        Item::split("Fordonskostnader", "other_costs", 0.6),
                        Item::split("Övriga kostnader", "other_costs", 0.4),
                        sum("EBITDA", "ebitda"),
                        part("Av- och nedskrivningar", "depreciation"),
                        sum("Rörelseresultat", "ebit"),
                    ],
                ),
                sheet(
                    "Ställning",
                    vec![
                        part("Likvida medel", "cash"),
                        part("Räntebärande skulder", "debt"),
                        sum("Nettoskuld", "net_debt"),
                        part("Orderstock", "order_book"),
                        part("Antal anställda", "employees"),
                        part("Energianvändning, MWh", "energy"),
                        part("Utsläpp scope 1 och 2, ton", "emissions"),
                        part("Arbetsskador", "injuries"),
                    ],
                ),
            ],
            ..LAYOUT
        },
        renamed: None,
        newest: NOW,
    }
}

/// Norwegian words, Norwegian kroner, and a good year.
fn aquaculture() -> Made {
    let plan = Plan {
        sales: 338e6,
        growth: 0.09,
        season: [0.8, 0.82, 0.9, 1.0, 1.08, 1.15, 1.05, 1.15, 1.2, 1.1, 0.95, 0.8],
        gross_margin: 0.61,
        personnel: 113e6,
        other_costs: 32e6,
        depreciation: 21e6,
        capex: 42e6,
        cash: 21e6,
        debt: 236e6,
        payback: 9e6,
        people: 146.0,
    };
    let twists = [Twist { from: month(2026, 2), gross_margin: 0.013, ..QUIET }];
    Made {
        folder: "skjaervik-havbruksservice",
        name: "Skjærvik Havbruksservice AS",
        truth: Truth::new(&plan, &twists, &mut Dice(67)),
        layout: Layout {
            language: Language::Norwegian,
            currency: "NOK",
            minus: false,
            sheets: vec![
                sheet(
                    "Resultat",
                    vec![
                        part("Driftsinntekter", "sales"),
                        part("Varekostnad", "direct_costs"),
                        part("Andre driftsinntekter", "other_income"),
                        Item::split("Lønnskostnader", "personnel", 0.7),
                        Item::split("Dykkere og mannskap", "personnel", 0.3),
                        part("Andre driftskostnader", "other_costs"),
                        sum("EBITDA", "ebitda"),
                        part("Avskrivninger", "depreciation"),
                        sum("Driftsresultat", "ebit"),
                    ],
                ),
                sheet(
                    "Balanse",
                    vec![
                        part("Kundefordringer", "receivables"),
                        part("Bankinnskudd", "cash"),
                        part("Leverandørgjeld", "payables"),
                        part("Rentebærende gjeld", "debt"),
                        part("Antall ansatte", "employees"),
                        part("Energiforbruk, MWh", "energy"),
                        part("Klimagassutslipp scope 1 og 2, tonn", "emissions"),
                        part("Arbeidsulykker", "injuries"),
                    ],
                ),
            ],
            ..LAYOUT
        },
        renamed: None,
        newest: NOW,
    }
}

/// Its own EBITDA leaves out the costs of a new bakery line, and the loan agreement does not allow that.
fn food() -> Made {
    let plan = Plan {
        sales: 745e6,
        growth: 0.035,
        season: [0.95, 0.93, 0.98, 0.97, 0.99, 1.02, 0.94, 1.0, 1.02, 1.04, 1.08, 1.08],
        gross_margin: 0.34,
        personnel: 118e6,
        other_costs: 56e6,
        depreciation: 25e6,
        capex: 36e6,
        cash: 58e6,
        debt: 384e6,
        payback: 8e6,
        people: 204.0,
    };
    let twists = [Twist { from: month(2026, 2), one_off: 17e6, ..QUIET }];
    Made {
        folder: "kvarnhult-livsmedel",
        name: "Kvarnhult Livsmedel AB",
        truth: Truth::new(&plan, &twists, &mut Dice(73)),
        layout: Layout {
            sheets: vec![
                sheet(
                    "RR",
                    vec![
                        part("Nettoomsättning", "sales"),
                        part("Kostnad för sålda varor", "direct_costs"),
                        sum("Bruttoresultat", "gross_profit"),
                        part("Övriga rörelseintäkter", "other_income"),
                        part("Personalkostnader", "personnel"),
                        part("Övriga rörelsekostnader", "other_costs"),
                        Item::added_back("Jämförelsestörande poster", "one_off"),
                        sum("Justerad EBITDA", "adjusted_ebitda"),
                        Item::percent("Marginal", "adjusted_ebitda"),
                    ],
                ),
                sheet(
                    "BR",
                    vec![
                        part("Varulager", "inventory"),
                        part("Kundfordringar", "receivables"),
                        part("Kassa", "cash"),
                        part("Leverantörsskulder", "payables"),
                        part("Räntebärande skulder", "debt"),
                    ],
                ),
                sheet(
                    "Hållbarhet",
                    vec![
                        part("Antal anställda", "employees"),
                        part("Energianvändning, MWh", "energy"),
                        part("Växthusgasutsläpp scope 1 och 2, ton", "emissions"),
                        part("Olyckor med frånvaro", "injuries"),
                    ],
                ),
            ],
            ..LAYOUT
        },
        renamed: Some((month(2026, 7), "Jämförelsestörande poster", "Strategiska projekt")),
        newest: NOW,
    }
}

/// One row for each month, no budget, and the newest report has not arrived.
fn logistics() -> Made {
    let plan = Plan {
        sales: 515e6,
        growth: 0.04,
        season: EVEN,
        gross_margin: 0.36,
        personnel: 98e6,
        other_costs: 33e6,
        depreciation: 17e6,
        capex: 33e6,
        cash: 19e6,
        debt: 176e6,
        payback: 7e6,
        people: 187.0,
    };
    Made {
        folder: "sandhamra-logistik",
        name: "Sandhamra Logistik AB",
        truth: Truth::new(&plan, &[], &mut Dice(83)),
        layout: Layout {
            shape: Shape::Down,
            sheets: vec![
                sheet(
                    "Månader",
                    vec![
                        part("Omsättning", "sales"),
                        part("Direkta kostnader", "direct_costs"),
                        part("Övriga intäkter", "other_income"),
                        part("Personal", "personnel"),
                        part("Övriga kostnader", "other_costs"),
                        sum("EBITDA", "ebitda"),
                    ],
                ),
                sheet(
                    "Balans",
                    vec![
                        part("Kundfordringar", "receivables"),
                        part("Kassa", "cash"),
                        part("Leverantörsskulder", "payables"),
                        part("Banklån", "debt"),
                    ],
                ),
                sheet(
                    "Personal och miljö",
                    vec![
                        part("Antal anställda", "employees"),
                        part("Energiförbrukning, MWh", "energy"),
                        part("Utsläpp scope 1 och 2, ton", "emissions"),
                        part("Arbetsskador", "injuries"),
                    ],
                ),
            ],
            ..LAYOUT
        },
        renamed: None,
        newest: NOW.plus(-1),
    }
}

/// Every file of the example, by its path: the fund, the decisions, and twelve reports of each company.
pub fn files() -> Result<Vec<(String, Vec<u8>)>> {
    let mut files = vec![("fund.toml".into(), FUND.into()), ("decisions.toml".into(), DECISIONS.into())];
    let companies =
        [foundry(), clinics(), software(), outdoor(), infrastructure(), aquaculture(), food(), logistics()];
    for made in companies {
        let mut layout = made.layout;
        for month in (-11..=0).map(|back| NOW.plus(back)).filter(|month| *month <= made.newest) {
            if let Some((_, old, new)) = made.renamed.filter(|(from, ..)| *from == month) {
                let items = layout.sheets.iter_mut().flat_map(|(_, items)| items);
                for item in items.filter(|item| item.label == old) {
                    item.label = new.into();
                }
            }
            let data = layout.write(made.name, &made.truth, month)?;
            files.push((format!("{}/{month}.xlsx", made.folder), data));
        }
    }
    Ok(files)
}
