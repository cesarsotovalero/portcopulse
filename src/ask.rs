//! One small language for every number. The page, the alerts, the charts and the texts all ask questions such as
//! "ebitda month vs budget", so a number means the same everywhere and always leads back to its cells.
//!
//! A question is a name, then a time, then what to compare with:
//!
//! - names: every metric of `metrics.toml` ("net debt"), its share of sales ("ebitda margin"), and those of [`NAMES`]
//! - times: "month", "quarter", "ytd", "ltm" (the last twelve months), or one month such as "2026-03"
//! - "budget", "forecast" or "last year", and "vs budget", "vs last year", "vs last quarter", "vs last month"
//! - "%" for a difference in percent, and "reported 2026-10" for what was known then

use anyhow::{Result, anyhow, bail, ensure};
use serde::Serialize;

use crate::books::Books;
use crate::fund::{Bought, Company, Fund, Valued, latest};
use crate::metrics::{Kind, Metric};
use crate::month::Month;
use crate::words::Scenario;

/// One company, as it is seen at the end of a month.
#[derive(Clone, Copy)]
pub struct View<'a> {
    pub fund: &'a Fund,
    pub company: &'a Company,
    pub books: &'a Books,
    pub month: Month,
}

#[derive(Debug, Clone, Serialize)]
pub struct Answer {
    pub amount: f64,
    /// For a sentence: "SEK 1.2m below budget".
    pub text: String,
    /// For a table: "−1.2m".
    pub short: String,
    /// How it was calculated.
    pub how: String,
    pub from: Vec<Piece>,
}

/// A number that a report has, or that comes from several of them.
#[derive(Debug, Clone, Serialize)]
pub struct Piece {
    pub what: String,
    pub text: String,
    /// Facts of [`Books`], added or taken away.
    pub facts: Vec<(f64, usize)>,
}

/// Names that are no metric, and what they mean.
pub const NAMES: [(&str, &str); 22] = [
    ("month", "the month that is looked at"),
    ("leverage", "net debt to EBITDA of the last twelve months, as the loan agreement defines it"),
    ("leverage limit", "the most that the loan agreement allows"),
    ("leverage headroom", "how much EBITDA can fall before the limit is passed"),
    ("leverage breach", "the quarter in which the limit is passed if the trend goes on"),
    ("runway", "how long the cash lasts at the pace of the last three months"),
    ("sales effect", "what more or fewer sales did to EBITDA"),
    ("margin effect", "what the gross margin did to EBITDA"),
    ("personnel effect", "what the personnel costs did to EBITDA"),
    ("other effect", "what all other costs and income did to EBITDA"),
    ("reason", "the largest of these effects, in words"),
    ("value", "the fair value of the holding, in the currency of the fund"),
    ("value reason", "the largest of its effects, in words"),
    ("multiple", "the multiple behind the value"),
    ("peers", "the multiple of similar listed companies"),
    ("cost", "what the fund paid"),
    ("received", "what the fund got back since the purchase"),
    ("money multiple", "value and money received, for each unit paid"),
    ("earnings effect", "what higher or lower earnings did to the value"),
    ("multiple effect", "what the multiple did to the value"),
    ("debt effect", "what paying back debt and paying out cash did to the value"),
    ("currency effect", "what the exchange rate did to the value"),
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum What {
    Metric(Metric),
    /// Its share of sales.
    Margin(Metric),
    Name(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum When {
    Month,
    Quarter,
    ToDate,
    Twelve,
    On(Month),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Against {
    Budget,
    /// So many months earlier.
    Earlier(i32),
    Purchase,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Question {
    what: What,
    when: Option<When>,
    scenario: Scenario,
    /// "Last year" shows the number of twelve months earlier.
    shift: i32,
    against: Option<Against>,
    percent: bool,
    reported: Option<Month>,
}

/// How to write an amount.
#[derive(Debug, Clone, PartialEq)]
enum Form {
    Money(String),
    /// 0.119 is 11.9%.
    Share,
    Times,
    Months,
    Count,
    Words(String),
}

#[derive(Debug, Clone)]
struct Number {
    amount: f64,
    form: Form,
    how: String,
    from: Vec<Piece>,
}

fn parse(question: &str) -> Result<Question> {
    let lower = question.trim().to_lowercase().replace('_', " ");
    let mut words: Vec<&str> = lower.split_whitespace().collect();
    let metrics = Metric::all().map(|m| (m.get().key.replace('_', " "), What::Metric(m)));
    let names = NAMES.iter().map(|(name, _)| (name.to_string(), What::Name(name)));
    let starts =
        |name: &str| lower == name || lower.strip_prefix(name).is_some_and(|rest| rest.starts_with(' '));
    let (name, mut what) = metrics
        .chain(names)
        .filter(|(name, _)| starts(name))
        .max_by_key(|(name, _)| name.len())
        .ok_or_else(|| anyhow!("“{question}” starts with no known number"))?;
    words.drain(..name.split(' ').count());
    if let (What::Metric(metric), Some(&"margin")) = (what, words.first()) {
        words.remove(0);
        what = What::Margin(metric);
    }
    let mut asked = Question {
        what,
        when: None,
        scenario: Scenario::Actual,
        shift: 0,
        against: None,
        percent: false,
        reported: None,
    };
    let mut rest = words.as_slice();
    while let Some((word, after)) = rest.split_first() {
        let mut used = 1;
        match (*word, after) {
            ("month", _) => asked.when = Some(When::Month),
            ("quarter", _) => asked.when = Some(When::Quarter),
            ("ytd", _) => asked.when = Some(When::ToDate),
            ("ltm", _) => asked.when = Some(When::Twelve),
            ("budget", _) => asked.scenario = Scenario::Budget,
            ("forecast", _) => asked.scenario = Scenario::Forecast,
            ("%", _) => asked.percent = true,
            ("last", ["year", ..]) => (asked.shift, used) = (-12, 2),
            ("vs", ["budget", ..]) => (asked.against, used) = (Some(Against::Budget), 2),
            ("vs", ["last", "year", ..]) => (asked.against, used) = (Some(Against::Earlier(12)), 3),
            ("vs", ["last", "quarter", ..]) => (asked.against, used) = (Some(Against::Earlier(3)), 3),
            ("vs", ["last", "month", ..]) => (asked.against, used) = (Some(Against::Earlier(1)), 3),
            ("since", ["purchase", ..]) => (asked.against, used) = (Some(Against::Purchase), 2),
            ("reported", [month, ..]) => (asked.reported, used) = (Some(month.parse()?), 2),
            (month, _) if month.starts_with("20") => asked.when = Some(When::On(month.parse()?)),
            (word, _) => bail!("“{word}” in “{question}” is not known"),
        }
        rest = &rest[used..];
    }
    Ok(asked)
}

/// "1,240"
fn grouped(number: f64, decimals: usize) -> String {
    let text = format!("{:.decimals$}", number.abs());
    let (whole, rest) = text.split_once('.').map_or((text.as_str(), ""), |(whole, rest)| (whole, rest));
    let mut out = String::new();
    for (at, digit) in whole.chars().enumerate() {
        if at > 0 && (whole.len() - at) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    if rest.is_empty() { out } else { format!("{out}.{rest}") }
}

impl Form {
    /// Without a sign and without the currency.
    fn plain(&self, amount: f64) -> String {
        match self {
            Self::Money(_) if amount.abs() < 500.0 => "0".into(),
            Self::Money(_) if amount.abs() < 95_000.0 => format!("{}k", grouped(amount / 1e3, 0)),
            Self::Money(_) if amount.abs() < 99.95e6 => format!("{}m", grouped(amount / 1e6, 1)),
            Self::Money(_) => format!("{}m", grouped(amount / 1e6, 0)),
            Self::Share => format!("{}%", grouped(100.0 * amount, 1)),
            Self::Times => format!("{}x", grouped(amount, if amount.abs() < 9.995 { 2 } else { 1 })),
            Self::Months => match amount.abs().floor() {
                1.0 => "1 month".into(),
                months => format!("{months} months"),
            },
            Self::Count => grouped(amount, 0),
            Self::Words(text) => text.clone(),
        }
    }

    fn sentence(&self, amount: f64) -> String {
        let minus = if amount < 0.0 && self.plain(amount) != self.plain(0.0) { "−" } else { "" };
        match self {
            Self::Money(currency) => format!("{currency} {minus}{}", self.plain(amount)),
            _ => format!("{minus}{}", self.plain(amount)),
        }
    }

    fn short(&self, amount: f64) -> String {
        let minus = if amount < 0.0 && self.plain(amount) != self.plain(0.0) { "−" } else { "" };
        format!("{minus}{}", self.plain(amount))
    }

    /// A difference between two of them, without its sign.
    fn gap(&self, amount: f64) -> String {
        match self {
            Self::Share => format!("{} points", grouped(100.0 * amount, 1)),
            Self::Money(currency) => format!("{currency} {}", self.plain(amount)),
            _ => self.plain(amount),
        }
    }
}

/// An amount for a sentence, and for a table.
pub fn money(currency: &str, amount: f64) -> (String, String) {
    let form = Form::Money(currency.into());
    (form.sentence(amount), form.short(amount))
}

impl View<'_> {
    pub fn ask(&self, question: &str) -> Result<Answer> {
        let asked = parse(question)?;
        let Some(against) = asked.against.filter(|_| !self.is_effect(asked.what)) else {
            let number = self.number(asked)?;
            let (text, short) = (number.form.sentence(number.amount), number.form.short(number.amount));
            return Ok(Answer { amount: number.amount, text, short, how: number.how, from: number.from });
        };
        let now = self.number(asked)?;
        let (other, name) = match against {
            Against::Budget => (Question { scenario: Scenario::Budget, ..asked }, "budget"),
            Against::Earlier(months) => {
                let name = match months {
                    12 => "last year",
                    3 => "last quarter",
                    _ => "last month",
                };
                (Question { shift: -months, ..asked }, name)
            }
            Against::Purchase => (Question { what: What::Name("cost"), ..asked }, "the purchase"),
        };
        let then = self.number(other)?;
        let mut amount = now.amount - then.amount;
        let mut size = now.form.gap(amount);
        if asked.percent {
            ensure!(
                then.amount > 0.0,
                "there is no change in percent from {}",
                then.form.sentence(then.amount)
            );
            amount /= then.amount;
            size = Form::Share.plain(amount);
        }
        let zero = if asked.percent { Form::Share.plain(0.0) } else { now.form.gap(0.0) };
        let (text, short) = if size == zero {
            let same =
                if name == "budget" { "in line with budget".into() } else { format!("the same as {name}") };
            (same, size.trim_start_matches("SEK ").to_owned())
        } else {
            let (word, sign) = if amount > 0.0 { ("above", "+") } else { ("below", "−") };
            let plain =
                if asked.percent || now.form == Form::Share { size.clone() } else { now.form.plain(amount) };
            (format!("{size} {word} {name}"), format!("{sign}{}", plain.replace("points", "pts")))
        };
        let how = format!("{} less {}", now.form.sentence(now.amount), then.form.sentence(then.amount));
        let how =
            if asked.percent { format!("{how}, in % of {}", then.form.sentence(then.amount)) } else { how };
        Ok(Answer { amount, text, short, how, from: [now.from, then.from].concat() })
    }

    /// An effect is a difference already.
    fn is_effect(&self, what: What) -> bool {
        matches!(what, What::Name(name) if name.ends_with(" effect") || matches!(name, "reason" | "value reason" | "received"))
    }

    /// The first and the last month of a time.
    fn months(&self, when: Option<When>, shift: i32) -> (Month, Month) {
        let end = self.month.plus(shift);
        match when {
            Some(When::Quarter) => {
                let into = (end.number() - self.company.year_starts).rem_euclid(3);
                (end.plus(-into), end)
            }
            Some(When::ToDate) => (end.year_start(self.company.year_starts), end),
            Some(When::Twelve) => (end.plus(-11), end),
            Some(When::On(month)) => (month.plus(shift), month.plus(shift)),
            Some(When::Month) | None => (end, end),
        }
    }

    fn money(&self) -> Form {
        Form::Money(self.company.currency.clone())
    }

    fn metric(
        &self,
        metric: Metric,
        scenario: Scenario,
        months: (Month, Month),
        until: Month,
    ) -> Result<Number> {
        let span = if !metric.adds_up() || months.0 == months.1 {
            months.1.name()
        } else if months.1 == months.0.plus(11) {
            format!("twelve months to {}", months.1.name())
        } else {
            format!("{} to {}", months.0.name(), months.1.name())
        };
        let scenario_name = match scenario {
            Scenario::Actual => "",
            Scenario::Budget => ", budget",
            Scenario::Forecast => ", forecast",
        };
        let what = format!("{}, {span}{scenario_name}", metric.get().name);
        let value = self.books.get(metric, scenario, months, until);
        // The first report of a company also shows months from before it.
        let value = value.or_else(|| self.books.get(metric, scenario, months, Month(i32::MAX)));
        let value = value.ok_or_else(|| anyhow!("no report has {what}"))?;
        let form = if metric.is_money() { self.money() } else { Form::Count };
        let text = form.sentence(value.amount);
        let piece = Piece { what: what.clone(), text, facts: value.from };
        Ok(Number { amount: value.amount, form, how: what, from: vec![piece] })
    }

    fn actual(&self, key: &str, months: (Month, Month)) -> Result<Number> {
        self.metric(Metric::of(key), Scenario::Actual, months, self.month)
    }

    fn twelve(&self, key: &str) -> Result<Number> {
        self.actual(key, (self.month.plus(-11), self.month))
    }

    fn number(&self, asked: Question) -> Result<Number> {
        let months = self.months(asked.when, asked.shift);
        let until = asked.reported.unwrap_or(self.month);
        match asked.what {
            What::Metric(metric) => self.metric(metric, asked.scenario, months, until),
            What::Margin(metric) => {
                let part = self.metric(metric, asked.scenario, months, until)?;
                let sales = self.metric(Metric::of("sales"), asked.scenario, months, until)?;
                ensure!(sales.amount > 0.0, "there are no sales in {}", months.1.name());
                Ok(ratio(part, sales, Form::Share))
            }
            What::Name(name) => {
                let month = match asked.when {
                    Some(When::On(month)) => month,
                    _ => self.month.plus(asked.shift),
                };
                // A value of last quarter is the one that was published then, so it only knows the reports of that time.
                let then = View { month: month.min(self.month), ..*self };
                match name {
                    "month" => Ok(words(self.month.name())),
                    "leverage" if month > self.month => self.projected_leverage(month),
                    "leverage" => then.leverage(),
                    "leverage limit" => self.limit(month),
                    "leverage headroom" => then.headroom(),
                    "leverage breach" => self.breach(),
                    "runway" => then.runway(),
                    "multiple" => then.multiple(),
                    "peers" => then.peers(),
                    "value" => then.value(),
                    "cost" => self.cost(),
                    "received" => Ok(then.received(asked.against)),
                    "money multiple" => then.money_multiple(),
                    "reason" => self.reason(asked),
                    "value reason" => then.value_reason(asked.against),
                    "sales effect" | "margin effect" | "personnel effect" | "other effect" => {
                        let effects = self.effects(asked)?;
                        let place =
                            effects.iter().position(|(effect, _)| *effect == name).expect("one of the four");
                        Ok(effects[place].1.clone())
                    }
                    _ => then.value_effect(name, asked.against),
                }
            }
        }
    }

    // Loans and cash

    fn leverage(&self) -> Result<Number> {
        let debt = self.actual("net_debt", (self.month, self.month))?;
        let ebitda = self.twelve(self.ebitda_of_the_loan())?;
        ensure!(ebitda.amount > 0.0, "EBITDA of the last twelve months is not above zero");
        Ok(ratio(debt, ebitda, Form::Times))
    }

    fn ebitda_of_the_loan(&self) -> &'static str {
        let added = self.company.covenant.as_ref().is_none_or(|c| c.one_offs_added_back);
        if added { "adjusted_ebitda" } else { "ebitda" }
    }

    fn limit(&self, month: Month) -> Result<Number> {
        let covenant =
            self.company.covenant.as_ref().ok_or_else(|| anyhow!("{} has no covenant", self.company.name))?;
        let limit = latest(&covenant.limit, month)
            .ok_or_else(|| anyhow!("there is no limit for {}", month.name()))?;
        let how = format!(
            "the loan agreement, from {}",
            covenant.limit.range(..=month).next_back().expect("found").0.name()
        );
        Ok(Number { amount: limit, form: Form::Times, how, from: vec![] })
    }

    fn headroom(&self) -> Result<Number> {
        let (leverage, limit) = (self.leverage()?, self.limit(self.month)?);
        let how = format!("1 less {} divided by the limit of {}", self.show(&leverage), self.show(&limit));
        Ok(Number {
            amount: 1.0 - leverage.amount / limit.amount,
            form: Form::Share,
            how,
            from: leverage.from,
        })
    }

    fn show(&self, number: &Number) -> String {
        number.form.sentence(number.amount)
    }

    /// Each coming month differs from the same month of last year by as much as the last three did on average. Net debt
    /// stays as it is.
    fn projected_leverage(&self, month: Month) -> Result<Number> {
        let key = self.ebitda_of_the_loan();
        let one = |month: Month| self.actual(key, (month, month));
        let recent = self.actual(key, (self.month.plus(-2), self.month))?;
        let before = self.actual(key, (self.month.plus(-14), self.month.plus(-12)))?;
        let trend = (recent.amount - before.amount) / 3.0;
        let mut ebitda = 0.0;
        for at in 0..12 {
            let at = month.plus(-at);
            ebitda += if at <= self.month { one(at)?.amount } else { one(at.plus(-12))?.amount + trend };
        }
        ensure!(month <= self.month.plus(12), "a trend is not carried on for more than a year");
        ensure!(ebitda > 0.0, "EBITDA would not be above zero");
        let debt = self.actual("net_debt", (self.month, self.month))?;
        let how = format!(
            "net debt of {}, and an EBITDA of {} if each coming month is {} {} than a year before, like the last three on average",
            self.show(&debt),
            self.money().sentence(ebitda),
            self.money().gap(trend),
            if trend < 0.0 { "less" } else { "more" },
        );
        Ok(Number {
            amount: debt.amount / ebitda,
            form: Form::Times,
            how,
            from: [debt.from, recent.from, before.from].concat(),
        })
    }

    /// The first quarter end at which the leverage is above the limit. Loans are tested then.
    fn breach(&self) -> Result<Number> {
        let into = (self.month.number() - self.company.year_starts).rem_euclid(3);
        let next = self.month.plus(2 - into);
        for test in (0..4).map(|quarter| next.plus(3 * quarter)) {
            let leverage = if test > self.month { self.projected_leverage(test)? } else { self.leverage()? };
            if leverage.amount > self.limit(test)?.amount {
                let how = format!("{} in {}: {}", self.show(&leverage), test.name(), leverage.how);
                return Ok(Number {
                    amount: f64::from(test.0 - self.month.0),
                    form: Form::Words(test.name()),
                    how,
                    from: leverage.from,
                });
            }
        }
        bail!("the limit is not passed within a year")
    }

    fn runway(&self) -> Result<Number> {
        let cash = self.actual("cash", (self.month, self.month))?;
        let before = self.actual("cash", (self.month.plus(-3), self.month.plus(-3)))?;
        let burn = (before.amount - cash.amount) / 3.0;
        ensure!(burn > 0.0, "the cash is not falling");
        let how = format!("{} divided by {} a month", self.show(&cash), self.money().sentence(burn));
        Ok(Number {
            amount: cash.amount / burn,
            form: Form::Months,
            how,
            from: [cash.from, before.from].concat(),
        })
    }

    // Why EBITDA is different

    /// The four effects add up to the difference in EBITDA.
    fn effects(&self, asked: Question) -> Result<[(&'static str, Number); 4]> {
        let months = self.months(asked.when, 0);
        let (scenario, then) = match asked.against {
            Some(Against::Budget) => (Scenario::Budget, months),
            Some(Against::Earlier(earlier)) => (Scenario::Actual, self.months(asked.when, -earlier)),
            _ => bail!("an effect needs “vs budget” or “vs last year”"),
        };
        let pair = |key: &str| -> Result<(Number, Number)> {
            let metric = Metric::of(key);
            let now = self.metric(metric, Scenario::Actual, months, self.month)?;
            Ok((now, self.metric(metric, scenario, then, self.month)?))
        };
        let (sales, sales_then) = pair("sales")?;
        let (gross, gross_then) = pair("gross_profit")?;
        let (people, people_then) = pair("personnel")?;
        let (ebitda, ebitda_then) = pair("ebitda")?;
        ensure!(sales_then.amount > 0.0, "there are no sales to compare with");
        let margin = gross_then.amount / sales_then.amount;
        let volume = (sales.amount - sales_then.amount) * margin;
        let price = gross.amount - gross_then.amount - volume;
        let personnel = people_then.amount - people.amount;
        let rest = ebitda.amount - ebitda_then.amount - volume - price - personnel;
        let effect = |amount: f64, how: String, from: Vec<&Number>| Number {
            amount,
            form: self.money(),
            how,
            from: from.into_iter().flat_map(|n| n.from.clone()).collect(),
        };
        let share = |amount: f64| Form::Share.sentence(amount);
        Ok([
            (
                "sales effect",
                effect(
                    volume,
                    format!("the change in sales, at the old gross margin of {}", share(margin)),
                    vec![&sales, &sales_then, &gross_then],
                ),
            ),
            (
                "margin effect",
                effect(
                    price,
                    format!(
                        "a gross margin of {} instead of {}",
                        share(gross.amount / sales.amount),
                        share(margin)
                    ),
                    vec![&gross, &gross_then, &sales, &sales_then],
                ),
            ),
            (
                "personnel effect",
                effect(personnel, "the change in personnel costs".into(), vec![&people, &people_then]),
            ),
            (
                "other effect",
                effect(
                    rest,
                    "what is left of the change in EBITDA after the other three effects".into(),
                    vec![&ebitda, &ebitda_then, &gross, &gross_then, &people, &people_then],
                ),
            ),
        ])
    }

    /// The effect that explains most of the difference.
    fn reason(&self, asked: Question) -> Result<Number> {
        let effects = self.effects(asked)?;
        let total: f64 = effects.iter().map(|(_, n)| n.amount).sum();
        let largest = effects.iter().max_by(|a, b| (a.1.amount * total).total_cmp(&(b.1.amount * total)));
        let (name, number) = largest.expect("there are four");
        let up = number.amount > 0.0;
        let text = match (*name, up) {
            ("sales effect", true) => "higher sales",
            ("sales effect", false) => "lower sales",
            ("margin effect", true) => "a higher gross margin",
            ("margin effect", false) => "a lower gross margin",
            ("personnel effect", true) => "lower personnel costs",
            ("personnel effect", false) => "higher personnel costs",
            (_, true) => "lower other costs",
            (_, false) => "higher other costs",
        };
        let how = format!("the largest of four effects, {}: {}", self.show(number), number.how);
        Ok(Number { amount: number.amount, form: Form::Words(text.into()), how, from: number.from.clone() })
    }

    // The value of the holding

    fn bought(&self) -> Result<&Bought> {
        self.company
            .bought
            .as_ref()
            .ok_or_else(|| anyhow!("fund.toml does not say how {} was bought", self.company.name))
    }

    fn peers(&self) -> Result<Number> {
        let peers = latest(&self.company.peers, self.month);
        let amount = peers.ok_or_else(|| {
            anyhow!("there are no peers for {} in {}", self.company.name, self.month.name())
        })?;
        Ok(Number {
            amount,
            form: Form::Times,
            how: "fund.toml, the middle of the listed peers".into(),
            from: vec![],
        })
    }

    /// What the owner itself published for this month.
    fn valued(&self) -> Option<&Valued> {
        self.company.valued.get(&self.month)
    }

    /// The purchase shows how this company compares with its listed peers. The multiple moves with them from there.
    fn multiple(&self) -> Result<Number> {
        if let Some(valued) = self.valued() {
            let how = "set by the owner, from fund.toml".into();
            return Ok(Number { amount: valued.multiple, form: Form::Times, how, from: vec![] });
        }
        let (bought, peers) = (self.bought()?, self.peers()?);
        let how = format!(
            "{} at the purchase, moved with the peers from {} to {}",
            Form::Times.sentence(bought.multiple),
            Form::Times.sentence(bought.peers),
            self.show(&peers)
        );
        Ok(Number {
            amount: bought.multiple * peers.amount / bought.peers,
            form: Form::Times,
            how,
            from: vec![],
        })
    }

    fn rate(&self, month: Month) -> Result<f64> {
        let rate = self.fund.rate(&self.company.currency, month);
        rate.ok_or_else(|| anyhow!("there is no rate for {} in {}", self.company.currency, month.name()))
    }

    /// What the multiple is taken of, and net debt.
    fn earnings_and_debt(&self) -> Result<(Number, Number)> {
        let debt = self.actual("net_debt", (self.month, self.month))?;
        let Some(valued) = self.valued() else { return Ok((self.twelve(&self.bought()?.on)?, debt)) };
        let whole = valued.value / self.rate(self.month)? / self.company.owned;
        let how = format!(
            "the EBITDA behind a value of {}: with net debt {}, divided by {}",
            self.money().sentence(whole),
            self.money().sentence(whole + debt.amount),
            Form::Times.sentence(valued.multiple),
        );
        let amount = (whole + debt.amount) / valued.multiple;
        Ok((Number { amount, form: self.money(), how, from: debt.from.clone() }, debt))
    }

    fn value(&self) -> Result<Number> {
        let multiple = self.multiple()?;
        let (earnings, debt) = self.earnings_and_debt()?;
        let rate = self.rate(self.month)?;
        let whole = (multiple.amount * earnings.amount - debt.amount).max(0.0);
        let how = if self.valued().is_some() { "set by the owner, from fund.toml: " } else { "" };
        let mut how =
            format!("{how}({} × {} − {})", self.show(&multiple), self.show(&earnings), self.show(&debt));
        if self.company.owned < 1.0 {
            how += &format!(" × {} owned", Form::Share.sentence(self.company.owned));
        }
        if self.company.currency != self.fund.currency {
            how += &format!(" × {rate} {} for 1 {}", self.fund.currency, self.company.currency);
        }
        Ok(Number {
            amount: whole * self.company.owned * rate,
            form: Form::Money(self.fund.currency.clone()),
            how,
            from: [earnings.from, debt.from].concat(),
        })
    }

    fn cost(&self) -> Result<Number> {
        let bought = self.bought()?;
        let price = bought.multiple * bought.amount - bought.net_debt;
        let amount = price * self.company.owned * self.rate(bought.month)?;
        let how = format!("the price of the shares in {}, from fund.toml", bought.month.name());
        Ok(Number { amount, form: Form::Money(self.fund.currency.clone()), how, from: vec![] })
    }

    fn received(&self, against: Option<Against>) -> Number {
        let start = match against {
            Some(Against::Earlier(months)) => self.month.plus(1 - months),
            _ => Month(i32::MIN),
        };
        let amount = self.company.paid_out.range(start..=self.month).map(|(_, paid)| paid).sum();
        let form = Form::Money(self.fund.currency.clone());
        Number {
            amount,
            form,
            how: "payments between the company and the fund, from fund.toml".into(),
            from: vec![],
        }
    }

    fn money_multiple(&self) -> Result<Number> {
        let (value, cost) = (self.value()?, self.cost()?);
        let payments = || self.company.paid_out.range(..=self.month).map(|(_, paid)| *paid);
        let got: f64 = payments().filter(|paid| *paid > 0.0).sum();
        let given: f64 = payments().filter(|paid| *paid < 0.0).sum();
        let how = format!(
            "{} and {} received, divided by {} paid",
            self.show(&value),
            value.form.sentence(got),
            value.form.sentence(cost.amount - given)
        );
        Ok(Number {
            amount: (value.amount + got) / (cost.amount - given),
            form: Form::Times,
            how,
            from: value.from,
        })
    }

    /// The effect that explains most of the change.
    fn value_reason(&self, against: Option<Against>) -> Result<Number> {
        let effects = [
            ("earnings effect", "lower earnings", "higher earnings"),
            ("multiple effect", "a lower multiple", "a higher multiple"),
            ("debt effect", "money that left the company", "money that the company earned"),
            ("currency effect", "the exchange rate", "the exchange rate"),
        ];
        let effects = effects.map(|(name, down, up)| (self.value_effect(name, against), down, up));
        let total: f64 = effects.iter().flat_map(|(effect, ..)| effect).map(|e| e.amount).sum();
        let mut largest: Option<(Number, &str)> = None;
        for (effect, down, up) in effects {
            let effect = effect?;
            if largest.as_ref().is_none_or(|(l, _)| effect.amount * total > l.amount * total) {
                let name = if effect.amount < 0.0 { down } else { up };
                largest = Some((effect, name));
            }
        }
        let (number, name) = largest.expect("there are four");
        let how = format!("the largest of four effects, {}: {}", self.show(&number), number.how);
        Ok(Number { form: Form::Words(name.into()), how, ..number })
    }

    /// The effects and the money received add up to the change of the value.
    fn value_effect(&self, name: &str, against: Option<Against>) -> Result<Number> {
        let (e1, d1) = self.earnings_and_debt()?;
        let (m1, rate1) = (self.multiple()?.amount, self.rate(self.month)?);
        let (value0, e0, m0, rate0, received, mut from) = match against {
            Some(Against::Earlier(months))
                if self.company.bought.as_ref().is_none_or(|b| self.month.plus(-months) > b.month) =>
            {
                let then = View { month: self.month.plus(-months), ..*self };
                let (e0, d0) = then.earnings_and_debt()?;
                let value = then.value()?.amount;
                let from = [e0.from, d0.from].concat();
                (
                    value,
                    e0.amount,
                    then.multiple()?.amount,
                    then.rate(then.month)?,
                    self.received(against),
                    from,
                )
            }
            Some(Against::Purchase | Against::Earlier(_)) => {
                let bought = self.bought()?;
                let cost = self.cost()?.amount;
                (cost, bought.amount, bought.multiple, self.rate(bought.month)?, self.received(None), vec![])
            }
            _ => bail!("“{name}” needs “vs last quarter” or “since purchase”"),
        };
        let owned = self.company.owned;
        let earnings = (e1.amount - e0) * m0 * owned * rate0;
        let multiple = (m1 - m0) * e1.amount * owned * rate0;
        let currency = (rate1 - rate0) * (m1 * e1.amount - d1.amount) * owned;
        let total = self.value()?.amount + received.amount - value0;
        let times = |amount: f64| Form::Times.sentence(amount);
        let (amount, how) = match name {
            "earnings effect" => {
                let change = self.money().gap(e1.amount - e0);
                let more = if e1.amount < e0 { "less" } else { "more" };
                (earnings, format!("{change} {more} a year, at the old multiple of {}", times(m0)))
            }
            "multiple effect" => (
                multiple,
                format!("a multiple of {} instead of {}, on {}", times(m1), times(m0), self.show(&e1)),
            ),
            "currency effect" if self.company.currency == self.fund.currency => {
                (0.0, "the company reports in the currency of the fund".into())
            }
            "currency effect" => (currency, format!("a rate of {rate1} instead of {rate0}")),
            _ => (
                total - earnings - multiple - currency,
                "the change of net debt, and the money paid to the fund".into(),
            ),
        };
        from.splice(..0, [e1.from, d1.from].concat());
        Ok(Number { amount, form: Form::Money(self.fund.currency.clone()), how, from })
    }
}

fn words(text: String) -> Number {
    Number { amount: 0.0, form: Form::Words(text), how: String::new(), from: vec![] }
}

fn ratio(top: Number, bottom: Number, form: Form) -> Number {
    let how = format!("{} divided by {}", top.form.sentence(top.amount), bottom.form.sentence(bottom.amount));
    Number { amount: top.amount / bottom.amount, form, how, from: [top.from, bottom.from].concat() }
}

/// A higher number is good news, bad news, or neither.
pub fn better_when_higher(question: &str) -> Option<bool> {
    match parse(question).ok()?.what {
        What::Metric(m) | What::Margin(m) => {
            let definition = m.get();
            match definition.key.as_str() {
                "debt" | "net_debt" | "emissions" | "injuries" | "energy" => Some(false),
                "employees"
                | "inventory"
                | "receivables"
                | "payables"
                | "working_capital_change"
                | "capex" => None,
                _ => Some(!definition.cost && definition.kind != Kind::Count),
            }
        }
        What::Name("leverage" | "cost") => Some(false),
        What::Name("month" | "reason" | "value reason" | "leverage limit") => None,
        What::Name(_) => Some(true),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::books::Pack;
    use crate::map::Memory;
    use crate::table::{Amount, Column, Line};
    use crate::words::Unit;

    pub const FUND: &str = r#"
        name = "Test fund"
        currency = "SEK"
        [rates.NOK]
        2024-01 = 1.0
        2026-08 = 0.95
        2026-11 = 0.9
        [[company]]
        name = "Ett"
        folder = "ett"
        currency = "NOK"
        owned = 0.8
        peers = { 2024-01 = 10.0, 2026-08 = 9.5, 2026-11 = 9.0 }
        paid_out = { 2025-06 = 10e6 }
        [company.bought]
        month = "2024-01"
        amount = 100e6
        multiple = 8.0
        net_debt = 300e6
        peers = 10.0
        [company.covenant]
        limit = { 2024-01 = 4.5, 2026-12 = 3.5 }
    "#;

    /// Two years of months. EBITDA falls in the last three.
    pub fn books() -> Books {
        let month = |at: i32| Month::new(2024, 12).plus(at);
        let line = |label: &str, value: &dyn Fn(i32, bool) -> f64| Line {
            sheet: 0,
            table: 1,
            label: label.into(),
            section: String::new(),
            unit: Unit { scale: Some(1e6), ..Unit::default() },
            amounts: (0..24)
                .flat_map(|at| [(at, Scenario::Actual), (at, Scenario::Budget)])
                .map(|(at, scenario)| Amount {
                    column: Column { scenario, start: month(at), end: month(at) },
                    shown: value(at, scenario == Scenario::Budget),
                    row: 1.0,
                    left: at as f32,
                })
                .collect(),
        };
        let squeeze = |at: i32, budget: bool| if at > 20 && !budget { 3.0 } else { 0.0 };
        let lines = vec![
            line("Sales", &|_, budget| if budget { 105.0 } else { 100.0 }),
            line("Direct costs", &|at, budget| if budget { 63.0 } else { 60.0 + squeeze(at, budget) }),
            line("Personnel", &|_, _| 20.0),
            line("Other costs", &|_, budget| if budget { 10.0 } else { 10.5 }),
            line("EBITDA", &|at, budget| if budget { 12.0 } else { 9.5 - squeeze(at, budget) }),
            line("Net debt", &|_, _| 360.0),
            line("Cash", &|at, _| 100.0 - f64::from(at)),
        ];
        let pack = Pack {
            file: "a.xlsx".into(),
            month: month(23),
            sheets: vec![],
            lines,
            found: vec![],
            link: None,
        };
        Books::new(vec![pack], &Memory::new())
    }

    fn with<T>(run: impl Fn(View) -> T) -> T {
        let (fund, books) = (Fund::read(FUND).unwrap(), books());
        run(View { fund: &fund, company: &fund.companies[0], books: &books, month: Month::new(2026, 11) })
    }

    #[test]
    fn numbers_and_differences() {
        with(|view| {
            let text = |question: &str| view.ask(question).map_or_else(|e| e.to_string(), |a| a.text);
            assert_eq!(text("month"), "November 2026");
            assert_eq!(text("sales month"), "NOK 100m");
            assert_eq!(text("sales month vs budget %"), "4.8% below budget");
            assert_eq!(text("ebitda month vs budget"), "NOK 5.5m below budget");
            assert_eq!(text("ebitda margin month vs last year"), "3.0 points below last year");
            assert_eq!(text("sales ytd vs last year"), "the same as last year");
            assert_eq!(text("sales monthly"), "“monthly” in “sales monthly” is not known");
            assert_eq!(text("profit month"), "“profit month” starts with no known number");
            assert_eq!(text("orders month"), "no report has Order intake, November 2026");
            assert_eq!(view.ask("ebitda month vs budget").unwrap().short, "−5.5m");
        });
    }

    #[test]
    fn effects_add_up() {
        with(|view| {
            let amount = |question: &str| view.ask(question).unwrap().amount;
            let effects = ["sales", "margin", "personnel", "other"]
                .map(|e| amount(&format!("{e} effect month vs budget")));
            assert!((effects.iter().sum::<f64>() - amount("ebitda month vs budget")).abs() < 1.0);
            // 5 less sales at 40%, then 3 points of margin, then half a million of other costs.
            assert_eq!(effects.map(|e| (e / 1e5).round() as i32), [-20, -30, 0, -5]);
            assert_eq!(view.ask("reason month vs budget").unwrap().text, "a lower gross margin");
        });
    }

    #[test]
    fn a_covenant_is_followed_into_the_next_year() {
        with(|view| {
            let ask = |question: &str| view.ask(question).unwrap();
            // Twelve months of 9.5 less three times 3.
            assert!((ask("leverage").amount - 360.0 / 105.0).abs() < 1e-9);
            assert_eq!(ask("leverage limit").text, "4.50x");
            // December: one more weak month, and the limit goes down.
            assert!((ask("leverage 2026-12").amount - 360.0 / 102.0).abs() < 1e-9);
            assert_eq!(ask("leverage breach").text, "December 2026");
            assert_eq!(ask("runway").text, "77 months");
        });
    }

    #[test]
    fn value_and_its_effects() {
        with(|view| {
            let amount = |question: &str| view.ask(question).unwrap().amount;
            let value = (8.0 * 0.9 * 105e6 - 360e6) * 0.8 * 0.9;
            assert!((amount("value") - value).abs() < 1.0);
            assert_eq!(view.ask("cost").unwrap().text, "SEK 400m");
            for (when, start) in
                [("since purchase", 400e6), ("vs last quarter", (8.0 * 0.95 * 114e6 - 360e6) * 0.8 * 0.95)]
            {
                let effects = ["earnings", "multiple", "debt", "currency"]
                    .map(|e| amount(&format!("{e} effect {when}")));
                let received = amount(&format!("received {when}"));
                assert!((start + effects.iter().sum::<f64>() - received - value).abs() < 1.0, "{when}");
            }
            assert!((amount("money multiple") - (value + 10e6) / 400e6).abs() < 1e-9);
        });
    }
}
