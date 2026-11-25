use std::fmt::Write;

use easiercommit_core::heatmap::Heatmap;

use super::{describe, grid, projected};

/// ANSI 256 colours for levels 0–4, close to GitHub's dark greens.
const GREENS: [u8; 5] = [237, 22, 28, 34, 41];
const RED: u8 = 196;
const AMBER: u8 = 214;
const PLAIN: [char; 5] = ['·', '░', '▒', '▓', '█'];

/// The grid as it will look after a push. Projected days are ◆ (or + without colour), days past the warning amber
/// (or ~), days over the limit red (or !).
pub fn heatmap(map: &Heatmap, color: bool) -> String {
    let grid = grid(map);
    let mut text = String::new();

    let mut header = vec![' '; 4 + grid.weeks * 2 + 3];
    for (week, label) in &grid.months {
        for (i, ch) in label.chars().enumerate() {
            if let Some(slot) = header.get_mut(4 + week * 2 + i) {
                *slot = ch;
            }
        }
    }
    let _ = writeln!(text, "{}", header.iter().collect::<String>().trim_end());

    for row in 0..7 {
        let label = match row {
            1 => "Mon ",
            3 => "Wed ",
            5 => "Fri ",
            _ => "    ",
        };
        let mut line = String::from(label);
        for column in &grid.cells {
            match column[row] {
                None => line.push_str("  "),
                Some(day) => {
                    let level = usize::from(day.level_after_push);
                    if color {
                        let glyph = if projected(day) { '◆' } else { '■' };
                        let shade = if day.over_limit { RED } else if day.over_warning { AMBER } else { GREENS[level] };
                        let _ = write!(line, "\x1b[38;5;{shade}m{glyph}\x1b[0m ");
                    } else {
                        let glyph = if day.over_limit {
                            '!'
                        } else if day.over_warning {
                            '~'
                        } else if projected(day) {
                            '+'
                        } else {
                            PLAIN[level]
                        };
                        let _ = write!(line, "{glyph} ");
                    }
                }
            }
        }
        let _ = writeln!(text, "{}", line.trim_end());
    }

    let legend = if color {
        let cells: String = GREENS.iter().map(|g| format!("\x1b[38;5;{g}m■\x1b[0m ")).collect();
        format!("    less {cells}more   \x1b[38;5;{}m◆\x1b[0m after push   \x1b[38;5;{RED}m■\x1b[0m over limit", GREENS[2])
    } else {
        "    less · ░ ▒ ▓ █ more   + after push   ! over limit".to_string()
    };
    let _ = writeln!(text, "{legend}\n");
    text.push_str(&summary(map));
    text
}

pub fn summary(map: &Heatmap) -> String {
    let mut text = String::new();
    let source = match (&map.github_login, map.source) {
        _ if map.repo.is_some() => format!("{} only, from its git history", map.repo.as_deref().unwrap_or_default()),
        (Some(login), _) => format!("GitHub ({login})"),
        (None, "github") => "GitHub".to_string(),
        _ => "pushed local commits; GitHub not asked".to_string(),
    };
    let t = &map.totals;
    let _ = writeln!(text, "{} to {} · {source}", map.from, map.to);
    let _ = writeln!(
        text,
        "now {} · unpushed {} ({} will count) · after push {}",
        t.base, t.unpushed, t.unpushed_counted, t.after_push
    );
    match map.max_per_day {
        0 => text.push_str("no daily limit\n"),
        max if map.over_limit_days.is_empty() => {
            let label = if t.cached_unverified > 0 { "no verified day over it" } else { "no day over it" };
            let _ = writeln!(text, "limit {max}/day · {label}");
        }
        max => {
            let _ = writeln!(text, "limit {max}/day · over on {}", map.over_limit_days.join(", "));
        }
    }
    if map.warn_per_day > 0 {
        let days = if map.over_warning_days.is_empty() {
            if t.cached_unverified > 0 { "no verified day past it" } else { "no day past it" }.to_string()
        } else {
            format!("past on {}", map.over_warning_days.join(", "))
        };
        let _ = writeln!(text, "warning {}/day · {days}", map.warn_per_day);
    }
    let s = &map.streaks;
    let _ = write!(text, "streak {} day{} · longest {}", s.current, if s.current == 1 { "" } else { "s" }, s.longest);
    if (s.current_after_push, s.longest_after_push) != (s.current, s.longest) {
        let _ = write!(text, " · after push {} (longest {})", s.current_after_push, s.longest_after_push);
    }
    text.push('\n');
    let notable: Vec<_> = map.days.iter().filter(|d| super::notable_day(d)).collect();
    if !notable.is_empty() {
        text.push('\n');
        for day in notable {
            let _ = writeln!(text, "  {}", describe(day, map.max_per_day, map.warn_per_day));
        }
    }
    text
}
