// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// Arke-ytm fork, added 2026-12-31.

//! Per-reference properties. Unknown keys survive a round trip through older clients.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Attributes {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub video_ranges: Vec<Range>,
    #[serde(flatten)]
    extra: BTreeMap<String, serde_json::Value>,
}
impl Attributes {
    pub(super) fn is_empty(&self) -> bool {
        self.video_ranges.is_empty() && self.extra.is_empty()
    }
    pub(super) fn text(&self) -> String {
        self.video_ranges
            .iter()
            .map(|r| format!("{}-{}", clock(r.start_ms), clock(r.end_ms)))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Range {
    pub start_ms: u64,
    pub end_ms: u64,
}
impl Range {
    pub(crate) fn start(self) -> f64 {
        self.start_ms as f64 / 1000.
    }
    pub(crate) fn end(self) -> f64 {
        self.end_ms as f64 / 1000.
    }
}
fn clock(ms: u64) -> String {
    let mut text = format!(
        "{:02}:{:02}:{:02}",
        ms / 3600000,
        ms / 60000 % 60,
        ms / 1000 % 60
    );
    if !ms.is_multiple_of(1000) {
        use std::fmt::Write as _;
        let _ = write!(text, ".{:03}", ms % 1000);
    }
    text
}
fn timestamp(s: &str) -> Option<u64> {
    let (time, frac) = s.trim().split_once('.').unwrap_or_else(|| (s.trim(), "0"));
    if frac.is_empty() || frac.len() > 3 || !frac.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut seconds = 0u64;
    for (i, part) in time.split(':').enumerate() {
        if i >= 3 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let n = part.parse::<u64>().ok()?;
        if i > 0 && n >= 60 {
            return None;
        }
        seconds = seconds.checked_mul(60)?.checked_add(n)?;
    }
    seconds
        .checked_mul(1000)?
        .checked_add(format!("{frac:0<3}").parse().ok()?)
}
pub(super) fn valid(ranges: &[Range]) -> bool {
    ranges.iter().all(|r| r.start_ms < r.end_ms)
        && ranges.windows(2).all(|w| w[0].end_ms <= w[1].start_ms)
}
pub(super) fn parse(s: &str) -> Option<Vec<Range>> {
    if s.trim().is_empty() {
        return Some(Vec::new());
    }
    let ranges = s
        .split([',', '，', ';', '；', '\n'])
        .map(|item| {
            let (a, b) = item.split_once('-')?;
            Some(Range {
                start_ms: timestamp(a)?,
                end_ms: timestamp(b)?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    valid(&ranges).then_some(ranges)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn video_ranges_validate_and_preserve_custom_keys() {
        let mut a: Attributes = serde_json::from_str(r#"{"future":{"rating":4}}"#).unwrap();
        a.video_ranges = parse("0.25-00:03， 1:20-01:02:03.001").unwrap();
        assert_eq!(a.text(), "00:00:00.250-00:00:03, 00:01:20-01:02:03.001");
        assert_eq!(parse(&a.text()).unwrap(), a.video_ranges);
        assert_eq!(serde_json::to_value(&a).unwrap()["future"]["rating"], 4);
        for bad in [
            "-1-2",
            "2-2",
            "3-2",
            "1-3,2-5",
            "0-1:60",
            "1-NaN",
            "0-1.0001",
            "0-18446744073709551615",
        ] {
            assert!(parse(bad).is_none());
        }
        assert!(parse("").unwrap().is_empty());
    }
}
