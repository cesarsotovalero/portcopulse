//! Texts about a company. A text never holds a number itself: it holds questions such as {ebitda month vs budget}, and
//! the answer is put in when the text is shown. So no text can disagree with the reports.

use serde::Serialize;

use crate::ask::View;
use crate::metrics::Metric;
use crate::month::Month;

/// A piece of a text: words, or the answer to a question.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Part {
    pub text: String,
    /// The question that this number answers.
    pub ask: Option<String>,
    /// Why this can't be sent to an investor.
    pub problem: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Act,
    Watch,
    Note,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Alert {
    pub level: Level,
    /// One or two words, such as "Covenant".
    pub about: &'static str,
    /// With questions in braces.
    pub text: String,
}

/// Puts the answers into a text, and finds everything that is a number without being an answer.
pub fn render(view: &View, text: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        words(&rest[..start], &mut parts);
        let Some(length) = rest[start..].find('}') else {
            let problem = Some("a brace is not closed".to_owned());
            parts.push(Part { text: rest[start..].into(), ask: None, problem });
            return parts;
        };
        let question = &rest[start + 1..start + length];
        let answer = view.ask(question);
        let ask = Some(question.trim().to_owned());
        parts.push(match answer {
            Ok(answer) => Part { text: answer.text, ask, problem: None },
            Err(error) => Part { text: format!("{{{question}}}"), ask, problem: Some(error.to_string()) },
        });
        rest = &rest[start + length + 1..];
    }
    words(rest, &mut parts);
    parts
}

/// Words that say an amount, and words that say which way it went. Both are claims that nobody could check.
const AMOUNTS: [&str; 26] = [
    "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "twenty",
    "hundred", "thousand", "million", "millions", "billion", "percent", "half", "halved", "double",
    "doubled", "twice", "tripled", "third", "quarters",
];
const DIRECTIONS: [&str; 24] = [
    "rose",
    "rise",
    "rising",
    "grew",
    "growth",
    "increase",
    "increased",
    "higher",
    "up",
    "above",
    "exceeded",
    "beat",
    "fell",
    "fall",
    "falling",
    "declined",
    "decline",
    "decrease",
    "decreased",
    "lower",
    "down",
    "below",
    "missed",
    "dropped",
];

fn words(text: &str, parts: &mut Vec<Part>) {
    let mut plain = String::new();
    let pieces: Vec<&str> = text.split_inclusive(char::is_whitespace).collect();
    let bare = |piece: &str| piece.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    for (at, piece) in pieces.iter().enumerate() {
        let word = bare(piece);
        // "The last three months" is a time and no claim.
        let time = pieces.get(at + 1).is_some_and(|next| {
            ["month", "months", "quarter", "quarters", "year", "years", "weeks"]
                .contains(&bare(next).as_str())
        });
        let problem = if piece.contains(|c: char| c.is_numeric()) || AMOUNTS.contains(&word.as_str()) && !time
        {
            "a number that no report was asked for. Write a question in braces instead"
        } else if DIRECTIONS.contains(&word.as_str()) {
            "a direction that nobody checked. Let the answer say it: “vs budget” gives “above” or “below”"
        } else {
            plain += piece;
            continue;
        };
        if !plain.is_empty() {
            parts.push(Part { text: std::mem::take(&mut plain), ask: None, problem: None });
        }
        parts.push(Part { text: (*piece).into(), ask: None, problem: Some(problem.into()) });
    }
    if !plain.is_empty() {
        parts.push(Part { text: plain, ask: None, problem: None });
    }
}

/// The time between two reports, as it is called in a question.
pub fn period(view: &View) -> &'static str {
    if view.fund.every == 3 { "quarter" } else { "month" }
}

/// What a person should look at, the most urgent first. `now` is the month in which all reports should be there.
pub fn alerts(view: &View, now: Month) -> Vec<Alert> {
    let mut alerts = Vec::new();
    let mut add = |level, about, text: String| alerts.push(Alert { level, about, text });
    let amount = |question: &str| view.ask(question).ok().map(|answer| answer.amount);
    let month = view.month;
    if month < now {
        add(
            Level::Act,
            "Report missing",
            "The newest report is the one for {month}. A newer one has not arrived.".into(),
        );
    }
    if let (Some(leverage), Some(limit)) = (amount("leverage"), amount("leverage limit")) {
        let limits = "Net debt is {leverage} EBITDA, and the limit is {leverage limit}.";
        let breach = amount("leverage breach");
        if leverage > limit {
            add(Level::Act, "Covenant", format!("{limits} It is passed."));
        } else if let Some(months) = breach {
            let level = if months <= 6.0 { Level::Act } else { Level::Watch };
            let end = month.plus(months as i32);
            let text = format!(
                "{limits} If the trend of the last three months goes on, {{leverage breach}} ends with \
                 {{leverage {end}}}, and the limit is {{leverage limit {end}}} then."
            );
            add(level, "Covenant", text);
        } else if 1.0 - leverage / limit < 0.1 {
            add(
                Level::Watch,
                "Covenant",
                format!("{limits} EBITDA has a headroom of {{leverage headroom}}."),
            );
        }
    }
    // A company that earns money every year also has months in which its cash falls.
    let burns =
        amount("cash").zip(amount(&format!("cash {}", month.plus(-12)))).is_none_or(|(now, then)| now < then);
    if let Some(months) = amount("runway").filter(|months| *months < 18.0 && burns) {
        let level = if months < 9.0 { Level::Act } else { Level::Watch };
        add(level, "Cash", "The cash of {cash} lasts {runway} at the pace of the last three months.".into());
    }
    let behind = amount("ebitda ytd vs budget").zip(amount("ebitda ytd budget"));
    if behind.is_some_and(|(gap, budget)| gap < -0.1 * budget.abs()) {
        let text = "EBITDA of the year to date is {ebitda ytd}, {ebitda ytd vs budget}. The main reason is \
                    {reason ytd vs budget}.";
        add(Level::Watch, "Budget", text.into());
    }
    for (share, name) in
        [("gross profit margin", "gross margin"), ("personnel margin", "personnel cost of each krona sold")]
    {
        let of = |month: Month| amount(&format!("{share} {month}"));
        let before: Vec<f64> = (1..=12).filter_map(|back| of(month.plus(-back))).collect();
        let Some(now) = of(month).filter(|_| before.len() == 12) else { continue };
        let mean = before.iter().sum::<f64>() / 12.0;
        let spread = (before.iter().map(|share| (share - mean).powi(2)).sum::<f64>() / 12.0).sqrt();
        let outside = before.iter().all(|share| now > *share) || before.iter().all(|share| now < *share);
        if outside && (now - mean).abs() > (2.5 * spread).max(0.01) {
            let text = format!(
                "The {name} was {{{share} month}}, {{{share} month vs last year}}. No month of the year before was like it."
            );
            add(Level::Watch, "Unusual month", text);
            break;
        }
    }
    let restated = view.books.restated(month);
    let share = |r: &crate::books::Restated| {
        let (before, after) = (&view.books.facts[r.before], &view.books.facts[r.after]);
        ((after.amount - before.amount) / before.amount.abs().max(1.0)).abs()
    };
    // EBITDA matters most, then what is above it.
    let order =
        ["ebitda", "adjusted_ebitda", "sales", "gross_profit", "personnel", "other_costs"].map(Metric::of);
    let place = |r: &crate::books::Restated| {
        let metric = view.books.facts[r.after].metric;
        order.iter().position(|m| *m == metric).unwrap_or(order.len())
    };
    let one = |r: &&crate::books::Restated| {
        let column = view.books.facts[r.after].column;
        column.start == column.end && place(r) < order.len()
    };
    let main = restated
        .iter()
        .filter(one)
        .min_by(|a, b| place(a).cmp(&place(b)).then(share(b).total_cmp(&share(a))));
    if let Some(change) = main {
        let (before, after) = (&view.books.facts[change.before], &view.books.facts[change.after]);
        let name = after.metric.get().key.replace('_', " ");
        let (then, end) = (view.books.packs[before.pack].month, after.column.end);
        let text = format!(
            "{} for {} was {{{name} {end} reported {then}}} in an earlier report. Now it is {{{name} {end}}}.",
            after.metric.get().name,
            if end.year() == month.year() {
                end.name().split(' ').next().expect("a name").to_owned()
            } else {
                "last year".into()
            },
        );
        add(Level::Watch, "Changed later", text);
    } else if view.books.booked_on_earlier_months(Metric::of("ebitda"), month).is_some() {
        let text =
            "EBITDA of the year to date, {ebitda ytd}, is not the sum of the months that were reported.";
        add(Level::Watch, "Changed later", text.into());
    }
    let added_back = amount("one off ltm").zip(amount("adjusted ebitda ltm"));
    if added_back.is_some_and(|(one_off, ebitda)| one_off > 0.1 * ebitda.abs()) {
        let text = "One-off costs of {one off ltm} in twelve months were added back to reach an adjusted EBITDA of \
                    {adjusted ebitda ltm}.";
        add(Level::Note, "One-off costs", text.into());
    }
    alerts.sort_by_key(|alert| alert.level);
    alerts
}

/// The text that the program writes if nobody else does. Sentences without an answer are left out. The alerts can be left
/// out where they are shown next to it.
pub fn commentary(view: &View, with_alerts: bool) -> String {
    let base = period(view);
    let budget = view.ask(&format!("sales {base} budget")).is_ok();
    let against = if budget { "budget" } else { "last year" };
    // Without a reason, if the report has only EBITDA and not the costs above it, or if there is nothing to explain.
    let ebitda = format!("EBITDA was {{ebitda {base}}}, {{ebitda {base} vs {against}}}");
    let gap = view.ask(&format!("ebitda {base} vs {against}"));
    let on_target = gap.is_ok_and(|a| a.text.starts_with("in line") || a.text.starts_with("the same"));
    let reason = format!("reason {base} vs {against}");
    let explained = !on_target && view.ask(&reason).is_ok();
    let mut sentences = vec![
        format!("Sales were {{sales {base}}}, {{sales {base} vs {against} %}}."),
        if explained {
            format!("{ebitda}, and the main reason is {{{reason}}}.")
        } else {
            format!("{ebitda}.")
        },
        "The EBITDA of the last twelve months is {ebitda ltm}, or {ebitda margin ltm} of sales.".to_owned(),
    ];
    if budget {
        sentences.insert(1, format!("That is {{sales {base} vs last year %}}."));
    }
    let urgent = alerts(view, view.month)
        .into_iter()
        .filter(|a| with_alerts && matches!(a.about, "Covenant" | "Cash" | "One-off costs"));
    sentences.extend(urgent.map(|alert| alert.text));
    sentences.push(
        "The holding is worth {value}, {value vs last quarter}, and the main reason is {value reason vs last quarter}."
            .into(),
    );
    let good = |text: &String| render(view, text).iter().all(|part| part.problem.is_none());
    sentences.into_iter().filter(good).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ask::tests::{FUND, books};
    use crate::fund::Fund;

    fn with<T>(run: impl Fn(&View) -> T) -> T {
        let (fund, books) = (Fund::read(FUND).unwrap(), books());
        run(&View { fund: &fund, company: &fund.companies[0], books: &books, month: Month::new(2026, 11) })
    }

    fn shown(parts: &[Part]) -> String {
        parts.iter().map(|part| part.text.as_str()).collect()
    }

    #[test]
    fn a_number_without_a_question_is_refused() {
        with(|view| {
            let problems = |text: &str| -> Vec<String> {
                render(view, text)
                    .into_iter()
                    .filter(|p| p.problem.is_some())
                    .map(|p| p.text.trim().to_owned())
                    .collect()
            };
            assert!(problems("Sales were {sales month} in the last three months.").is_empty());
            assert_eq!(problems("Sales were 101m and EBITDA {ebitda month}."), ["101m"]);
            assert_eq!(problems("Sales doubled in Q3, and costs fell."), ["doubled", "Q3,", "fell."]);
            assert_eq!(problems("Sales were {sales of the moon}."), ["{sales of the moon}"]);
            assert_eq!(problems("Sales were {sales month"), ["{sales month"]);
        });
    }

    #[test]
    fn the_program_writes_only_what_it_can_prove() {
        with(|view| {
            let text = commentary(view, true);
            let parts = render(view, &text);
            assert!(parts.iter().all(|part| part.problem.is_none()), "{parts:?}");
            let words = text.split('{').map(|piece| piece.split_once('}').map_or(piece, |(_, after)| after));
            assert!(words.into_iter().all(|piece| !piece.contains(|c: char| c.is_ascii_digit())));
            let shown = shown(&parts);
            assert!(
                shown.starts_with("Sales were NOK 100m, 4.8% below budget. That is the same as last year."),
                "{shown}"
            );
            assert!(shown.contains("the main reason is a lower gross margin"), "{shown}");
            assert!(shown.contains("Net debt is 3.43x EBITDA, and the limit is 4.50x."), "{shown}");
        });
    }

    #[test]
    fn alerts_come_with_the_most_urgent_first() {
        with(|view| {
            let found = alerts(view, Month::new(2026, 12));
            let about: Vec<_> = found.iter().map(|a| (a.level, a.about)).collect();
            assert_eq!(about[..2], [(Level::Act, "Report missing"), (Level::Act, "Covenant")]);
            assert!(about.contains(&(Level::Watch, "Budget")));
            assert!(
                found.iter().all(|a| render(view, &a.text).iter().all(|p| p.problem.is_none())),
                "{found:?}"
            );
        });
    }
}
