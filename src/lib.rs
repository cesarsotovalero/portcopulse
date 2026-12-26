//! Reads the monthly reports of the companies of a fund, and shows what changed and why.

pub mod ask;
pub mod books;
pub mod check;
pub mod example;
pub mod fund;
pub mod generate;
pub mod grid;
pub mod map;
pub mod metrics;
pub mod month;
pub mod names;
pub mod pdf;
pub mod portfolio;
pub mod report;
pub mod say;
pub mod source;
pub mod sums;
pub mod table;
#[cfg(target_arch = "wasm32")]
pub mod wasm;
pub mod words;
