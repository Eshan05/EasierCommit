use std::fmt::Write;

use easiercommit_core::heatmap::Heatmap;

use super::{describe, grid, projected};

const CELL: usize = 11;
const STEP: usize = 14;
const LEFT: usize = 30;
const TOP: usize = 18;

/// GitHub's light and dark greens for levels 0–4.
const LIGHT: [&str; 5] = ["#ebedf0", "#9be9a8", "#40c463", "#30a14e", "#216e39"];
const DARK: [&str; 5] = ["#161b22", "#0e4429", "#006d32", "#26a641", "#39d353"];

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn palette(colors: &[&str; 5], prefix: &str) -> String {
    let mut css = String::new();
    for (level, color) in colors.iter().enumerate() {
        let _ = write!(css, "{prefix}.now .n{level},{prefix}.after .p{level}{{fill:{color}}}");
    }
    css
}

/// A GitHub-style calendar. The root's class picks the state drawn: `after` (default) shows each day after a push,
/// with projected days outlined dashed, days past the warning outlined amber and days over the limit outlined red; `now` shows GitHub as it is.
pub fn heatmap(map: &Heatmap) -> String {
    heatmap_with_sources(map, "")
}

pub fn heatmap_with_sources(map: &Heatmap, sources: &str) -> String {
    let grid = grid(map);
    // Wide enough for the legend even when the window is only a few weeks.
    let width = (LEFT + grid.weeks * STEP + 4).max(LEFT + if map.warn_per_day > 0 { 270 } else { 170 });
    let legend_y = TOP + 7 * STEP + 10;
    let key_y = legend_y + STEP + 4;
    let source_lines: Vec<_> = sources.trim().split(" · ").filter(|s| !s.is_empty()).collect();
    let height = key_y + CELL + 6 + source_lines.len() * STEP;
    let mut svg = String::new();
    let _ = write!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" class=\"ec-heatmap after\" width=\"{width}\" height=\"{height}\" \
         viewBox=\"0 0 {width} {height}\" role=\"img\" aria-label=\"Contributions {} to {}\">",
        map.from, map.to
    );
    let _ = write!(
        svg,
        "<style>.ec-heatmap{{font:10px -apple-system,'Segoe UI',system-ui,sans-serif}}.ec-heatmap text{{fill:#57606a}}\
         .ec-heatmap rect{{shape-rendering:geometricPrecision}}{}\
         .ec-heatmap.after .x{{stroke:#0969da;stroke-width:1.5;stroke-dasharray:2.5 1.5}}\
         .ec-heatmap.after .w{{stroke:#bf8700;stroke-width:1.5;stroke-dasharray:none}}         .ec-heatmap.after .o{{stroke:#cf222e;stroke-width:1.5;stroke-dasharray:none}}\
         .ec-heatmap .key-x{{fill:none;stroke:#0969da;stroke-width:1.5;stroke-dasharray:2.5 1.5}}\
         .ec-heatmap .key-w{{fill:none;stroke:#bf8700;stroke-width:1.5}}         .ec-heatmap .key-o{{fill:none;stroke:#cf222e;stroke-width:1.5}}\
         @media (prefers-color-scheme:dark){{.ec-heatmap text{{fill:#8b949e}}{}\
         .ec-heatmap.after .x,.ec-heatmap .key-x{{stroke:#58a6ff}}.ec-heatmap.after .o,.ec-heatmap .key-o{{stroke:#f85149}}         .ec-heatmap.after .w,.ec-heatmap .key-w{{stroke:#d29922}}}}</style>",
        palette(&LIGHT, ".ec-heatmap"),
        palette(&DARK, ".ec-heatmap"),
    );

    for (index, source) in source_lines.iter().enumerate() {
        let _ = write!(svg, "<text x=\"0\" y=\"{}\">{}</text>",
            key_y + CELL + (index + 1) * STEP, escape(source));
    }

    for (week, label) in &grid.months {
        let _ = write!(svg, "<text x=\"{}\" y=\"{}\">{label}</text>", LEFT + week * STEP, TOP - 6);
    }
    for (row, label) in [(1, "Mon"), (3, "Wed"), (5, "Fri")] {
        let _ = write!(svg, "<text x=\"0\" y=\"{}\">{label}</text>", TOP + row * STEP + 9);
    }
    for (week, column) in grid.cells.iter().enumerate() {
        for (row, cell) in column.iter().enumerate() {
            let Some(day) = cell else { continue };
            let mut class = format!("n{} p{}", day.level, day.level_after_push);
            if projected(day) {
                class.push_str(" x");
            }
            if day.over_limit {
                class.push_str(" o");
            } else if day.over_warning {
                class.push_str(" w");
            }
            let _ = write!(
                svg,
                "<rect class=\"{class}\" x=\"{}\" y=\"{}\" width=\"{CELL}\" height=\"{CELL}\" rx=\"2\" data-date=\"{}\" \
                 data-count=\"{}\" data-after-push=\"{}\"><title>{}</title></rect>",
                LEFT + week * STEP,
                TOP + row * STEP,
                day.date,
                day.base,
                day.after_push,
                escape(&describe(day, map.max_per_day, map.warn_per_day)),
            );
        }
    }

    // Legend: less → more, then the two outlines.
    let mut x = LEFT;
    let _ = write!(svg, "<text x=\"{x}\" y=\"{}\">Less</text>", legend_y + 9);
    x += 28;
    for level in 0..5 {
        let _ = write!(
            svg,
            "<rect class=\"n{level} p{level}\" x=\"{x}\" y=\"{legend_y}\" width=\"{CELL}\" height=\"{CELL}\" rx=\"2\"/>"
        );
        x += STEP;
    }
    let _ = write!(svg, "<text x=\"{}\" y=\"{}\">More</text>", x + 2, legend_y + 9);
    let _ = write!(
        svg,
        "<rect class=\"key-x\" x=\"{LEFT}\" y=\"{key_y}\" width=\"{CELL}\" height=\"{CELL}\" rx=\"2\"/>\
         <text x=\"{}\" y=\"{}\">after push</text>",
        LEFT + 16,
        key_y + 9
    );
    let mut key_x = LEFT + 80;
    if map.warn_per_day > 0 {
        let _ = write!(
            svg,
            "<rect class=\"key-w\" x=\"{key_x}\" y=\"{key_y}\" width=\"{CELL}\" height=\"{CELL}\" rx=\"2\"/>             <text x=\"{}\" y=\"{}\">past {}/day</text>",
            key_x + 16,
            key_y + 9,
            map.warn_per_day
        );
        key_x += 90;
    }
    if map.max_per_day > 0 {
        let x = key_x;
        let _ = write!(
            svg,
            "<rect class=\"key-o\" x=\"{x}\" y=\"{key_y}\" width=\"{CELL}\" height=\"{CELL}\" rx=\"2\"/>\
             <text x=\"{}\" y=\"{}\">over {}/day</text>",
            x + 16,
            key_y + 9,
            map.max_per_day
        );
    }
    svg.push_str("</svg>\n");
    svg
}
