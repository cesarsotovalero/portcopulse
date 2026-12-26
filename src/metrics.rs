//! The list of known numbers, from `metrics.toml`.

use std::sync::LazyLock;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Money over some months.
    Flow,
    /// Money on the last day of a month.
    Level,
    /// People and other things on the last day of a month.
    Count,
    /// Things over some months, such as energy.
    Amount,
}

#[derive(Debug, Deserialize)]
pub struct Definition {
    pub key: String,
    pub name: String,
    pub kind: Kind,
    #[serde(default)]
    pub cost: bool,
    #[serde(default)]
    pub parts: Vec<String>,
    pub words: Vec<String>,
}

#[derive(Deserialize)]
struct File {
    unused: Vec<String>,
    metric: Vec<Definition>,
}

static FILE: LazyLock<File> =
    LazyLock::new(|| toml::from_str(include_str!("metrics.toml")).expect("the list of metrics is valid"));

/// Names of lines that no analysis needs.
pub fn unused() -> &'static [String] {
    &FILE.unused
}

/// A known number, by its place in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Metric(usize);

impl Metric {
    pub fn all() -> impl Iterator<Item = Self> {
        (0..FILE.metric.len()).map(Self)
    }

    pub fn find(key: &str) -> Option<Self> {
        FILE.metric.iter().position(|m| m.key == key).map(Self)
    }

    /// For the keys that the program itself names.
    pub fn of(key: &str) -> Self {
        Self::find(key).unwrap_or_else(|| panic!("there is no metric “{key}”"))
    }

    pub fn get(self) -> &'static Definition {
        &FILE.metric[self.0]
    }

    pub fn is_money(self) -> bool {
        matches!(self.get().kind, Kind::Flow | Kind::Level)
    }

    /// It is a sum over months, and not a number on a day.
    pub fn adds_up(self) -> bool {
        matches!(self.get().kind, Kind::Flow | Kind::Amount)
    }

    /// The parts that it is calculated from, with 1 or -1.
    pub fn parts(self) -> impl Iterator<Item = (Self, f64)> {
        self.get().parts.iter().map(|part| match part.strip_prefix('-') {
            Some(part) => (Self::of(part), -1.0),
            None => (Self::of(part), 1.0),
        })
    }
}

impl Serialize for Metric {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.get().key)
    }
}

impl<'de> Deserialize<'de> for Metric {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let key = String::deserialize(deserializer)?;
        Self::find(&key).ok_or_else(|| serde::de::Error::custom(format!("there is no metric “{key}”")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_sound() {
        let mut seen = std::collections::HashMap::new();
        for metric in Metric::all() {
            metric.parts().for_each(drop);
            for word in &metric.get().words {
                assert_eq!(word, &word.to_lowercase());
                assert_eq!(seen.insert(word, metric), None, "{word} stands for two metrics");
                assert!(!unused().contains(word), "{word} is needed and not needed");
            }
        }
    }
}
