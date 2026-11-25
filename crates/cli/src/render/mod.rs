//! Heatmap pictures: a terminal grid, a GitHub-style SVG and a self-contained HTML page around it.

pub mod html;
pub mod svg;
pub mod text;

use chrono::{Datelike, Days, NaiveDate};
use easiercommit_core::heatmap::{HeatDay, Heatmap};

/// The heatmap laid out like GitHub's: one column per week starting on Sunday, one row per weekday.
pub struct Grid<'a> {
    pub weeks: usize,
    /// `cells[week][weekday]`, `None` outside the window.
    pub cells: Vec<[Option<&'a HeatDay>; 7]>,
    /// (week, label) where a month starts.
    pub months: Vec<(usize, String)>,
}

pub fn grid(map: &Heatmap) -> Grid<'_> {
    let from: NaiveDate = map.from.parse().expect("heatmap dates are ISO");
    let start = from - Days::new(u64::from(from.weekday().num_days_from_sunday()));
    let lead = (from - start).num_days() as usize;
    let weeks = (lead + map.days.len()).div_ceil(7);
    let mut cells = vec![[None; 7]; weeks];
    for (i, day) in map.days.iter().enumerate() {
        let slot = lead + i;
        cells[slot / 7][slot % 7] = Some(day);
    }
    // Each column is labelled with the month of its first day when that month differs from the previous column's.
    let mut months: Vec<(usize, String)> = Vec::new();
    let mut previous = None;
    for (week, column) in cells.iter().enumerate() {
        let Some(first) = column.iter().flatten().next() else { continue };
        let month = &first.date[..7];
        if previous != Some(month) {
            previous = Some(month);
            let label = first.date.parse::<NaiveDate>().map(|d| d.format("%b").to_string()).unwrap_or_default();
            // Labels need three columns; a partial first month gives way to the next one.
            if months.last().is_some_and(|(w, _)| week < w + 3) {
                months.pop();
            }
            months.push((week, label));
        }
    }
    Grid { weeks, cells, months }
}

/// "2026-11-23: 21 on GitHub, +3 unpushed (2 will count) → 23 after push, over the limit of 25"
pub fn describe(day: &HeatDay, max_per_day: u32, warn_per_day: u32) -> String {
    let base = match day.github {
        Some(n) => format!("{n} on GitHub"),
        None => format!("{} pushed", day.base),
    };
    let mut text = format!("{}: {base}", day.date);
    if day.unpushed > 0 {
        text += &format!(", +{} unpushed", day.unpushed);
        if day.unpushed_counted != day.unpushed {
            text += &format!(" ({} will count)", day.unpushed_counted);
        }
        text += &format!(" → {} after push", day.after_push);
    }
    let notes = cached_notes(day.cached_pushed, day.cached_unverified);
    if !notes.is_empty() {
        text += &format!(", {notes}");
    }
    if day.over_limit {
        text += &format!(", over the limit of {max_per_day}");
    } else if day.over_warning {
        text += &format!(", past the warning of {warn_per_day}");
    }
    text
}

pub fn cached_notes(pushed: u32, unverified: u32) -> String {
    let mut notes = Vec::new();
    if pushed > 0 {
        let noun = if pushed == 1 { "commit" } else { "commits" };
        notes.push(format!("{pushed} cached {noun} already on GitHub; contribution status unknown"));
    }
    if unverified > 0 {
        let noun = if unverified == 1 { "commit" } else { "commits" };
        notes.push(format!("{unverified} unverified cached {noun} excluded from the projection; daily limit status unknown"));
    }
    notes.join(". ")
}

pub fn notable_day(day: &HeatDay) -> bool {
    day.unpushed > 0 || day.over_limit || day.over_warning || day.cached_pushed > 0 || day.cached_unverified > 0
}

pub fn projected(day: &HeatDay) -> bool {
    day.after_push > day.base
}
