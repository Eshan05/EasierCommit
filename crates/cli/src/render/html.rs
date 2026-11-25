use std::collections::BTreeMap;
use std::fmt::Write;

use easiercommit_core::heatmap::Heatmap;
use serde::Serialize;

use super::svg::{self, escape};
use super::{describe, notable_day};

/// One commit as the page lists it under a clicked day.
#[derive(Serialize)]
pub struct DayCommit {
    pub repo: String,
    pub sha: String,
    /// HH:MM in the commit's own offset.
    pub time: String,
    pub subject: String,
    /// "pushed", "unpushed, will count" or "unpushed, won't count".
    pub state: &'static str,
}

/// A self-contained page: summary numbers, the calendar with a Now / After push switch, the days that change, and
/// the commits of any day you click.
pub fn heatmap(map: &Heatmap, warnings: &[String], commits: &BTreeMap<String, Vec<DayCommit>>, sources: &str) -> String {
    let t = &map.totals;
    let source = match (&map.github_login, map.source) {
        _ if map.repo.is_some() => format!("{} only, from its git history", map.repo.as_deref().map(escape).unwrap_or_default()),
        (Some(login), _) => format!("GitHub · {}", escape(login)),
        (None, "github") => "GitHub".to_string(),
        _ => "Pushed local commits (GitHub not asked)".to_string(),
    };
    let limit = match map.max_per_day {
        0 => "off".to_string(),
        n => format!("{n}/day"),
    };
    let over = map.over_limit_days.len();
    let warned = map.over_warning_days.len();
    let warning_stat = match map.warn_per_day {
        0 => String::new(),
        n => format!(
            "<div class=\"stat{}\"><span class=\"muted\">Warning {n}/day</span><b>{warned}</b><span class=\"muted\">days past it</span></div>",
            if warned > 0 { " warned" } else { "" }
        ),
    };

    let mut rows = String::new();
    for day in map.days.iter().filter(|d| notable_day(d)) {
        let class = if day.over_limit {
            " class=\"over\""
        } else if day.over_warning {
            " class=\"warned\""
        } else {
            ""
        };
        let _ = write!(
            rows,
            "<tr{class}><td>{}</td><td>{}</td><td>+{}</td><td>{}</td><td>{}</td></tr>",
            day.date,
            day.base,
            day.unpushed_counted,
            day.after_push,
            escape(describe(day, map.max_per_day, map.warn_per_day).split_once(": ").map_or("", |(_, r)| r)),
        );
    }
    let table = if rows.is_empty() {
        "<p class=\"muted\">No unpushed commits in this window.</p>".to_string()
    } else {
        format!(
            "<table><thead><tr><th>Day</th><th>Now</th><th>Push adds</th><th>After</th><th>Detail</th></tr></thead>\
             <tbody>{rows}</tbody></table>"
        )
    };
    let st = &map.streaks;
    let streak_after = if st.current_after_push != st.current {
        format!("{} after push · ", st.current_after_push)
    } else {
        String::new()
    };
    // Inside <script>, `<` is the only character that can end the element early; JSON allows it escaped.
    let commits_json = serde_json::to_string(commits).unwrap_or_else(|_| "{}".into()).replace('<', "\\u003c");
    let notes: String = warnings.iter().map(|w| format!("<p class=\"warn\">{}</p>", escape(w))).collect();
    let cached_notes = super::cached_notes(t.cached_pushed, t.cached_unverified);
    let cached_notes = if cached_notes.is_empty() { String::new() } else { format!("<p class=\"warn\">{}</p>", escape(&cached_notes)) };
    let sources = if sources.is_empty() { String::new() } else { format!("<p class=\"muted\">{}</p>", escape(sources.trim())) };

    format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Contribution Heatmap</title>
<style>
:root {{ --bg:#ffffff; --fg:#1f2328; --muted:#59636e; --line:#d1d9e0; --card:#f6f8fa; --red:#cf222e; --amber:#9a6700; --accent:#0969da; }}
@media (prefers-color-scheme: dark) {{ :root {{ --bg:#0d1117; --fg:#e6edf3; --muted:#9198a1; --line:#3d444d; --card:#151b23; --red:#f85149; --amber:#d29922; --accent:#58a6ff; }} }}
* {{ box-sizing:border-box; }}
body {{ margin:0; padding:24px 16px; background:var(--bg); color:var(--fg); font:14px/1.5 -apple-system,"Segoe UI",system-ui,sans-serif; }}
main {{ max-width:960px; margin:0 auto; }}
h1 {{ font-size:18px; margin:0 0 2px; }}
.muted {{ color:var(--muted); }}
.stats {{ display:flex; flex-wrap:wrap; gap:8px; margin:16px 0; }}
.stat {{ background:var(--card); border:1px solid var(--line); border-radius:6px; padding:8px 12px; min-width:110px; }}
.stat b {{ display:block; font-size:20px; font-variant-numeric:tabular-nums; }}
.stat.bad b {{ color:var(--red); }}
.stat.warned b {{ color:var(--amber); }}
.switch {{ display:inline-flex; border:1px solid var(--line); border-radius:6px; overflow:hidden; margin-bottom:8px; }}
.switch button {{ background:none; border:0; color:var(--fg); padding:4px 12px; font:inherit; cursor:pointer; }}
.switch button[aria-pressed="true"] {{ background:var(--accent); color:#fff; }}
.cal {{ overflow-x:auto; padding:8px 0; }}
table {{ border-collapse:collapse; width:100%; margin-top:16px; font-variant-numeric:tabular-nums; }}
th, td {{ text-align:left; padding:4px 8px; border-bottom:1px solid var(--line); }}
th {{ color:var(--muted); font-weight:500; }}
tr.over td {{ color:var(--red); }}
tr.warned td {{ color:var(--amber); }}
.warn {{ color:var(--red); }}
.ec-heatmap rect[data-date] {{ cursor:pointer; }}
.ec-heatmap rect.sel {{ stroke:var(--fg); stroke-width:2; stroke-dasharray:none; }}
.ec-heatmap rect[data-date]:focus {{ outline:none; stroke:var(--accent); stroke-width:2; }}
.hint {{ margin:4px 0 0; font-size:12px; }}
.day {{ background:var(--card); border:1px solid var(--line); border-radius:6px; padding:10px 12px; margin-top:8px; }}
.day h2 {{ font-size:14px; margin:0 0 6px; }}
.day ul {{ list-style:none; margin:0; padding:0; }}
.day li {{ display:grid; grid-template-columns:auto auto 1fr; gap:4px 10px; padding:3px 0; border-top:1px solid var(--line); }}
.day li:first-child {{ border-top:0; }}
.day code {{ font:12px ui-monospace,SFMono-Regular,Consolas,monospace; color:var(--muted); }}
.day .state {{ grid-column:3; font-size:12px; color:var(--muted); }}
.day .subject {{ overflow-wrap:anywhere; }}
</style>
</head>
<body>
<main>
<h1>Contributions {from} to {to}</h1>
<div class="muted">{source}</div>
{sources}{notes}{cached_notes}
<div class="stats">
<div class="stat"><span class="muted">Now</span><b>{base}</b></div>
<div class="stat"><span class="muted">Unpushed</span><b>{unpushed}</b><span class="muted">{counted} will count</span></div>
<div class="stat"><span class="muted">After push</span><b>{after}</b></div>
<div class="stat{bad}"><span class="muted">Limit {limit}</span><b>{over}</b><span class="muted">days over</span></div>
{warning_stat}
<div class="stat"><span class="muted">Streak</span><b>{streak}</b><span class="muted">{streak_after}longest {longest}</span></div>
</div>
<div class="switch" role="group" aria-label="Which state to draw">
<button type="button" data-state="after" aria-pressed="true">After push</button>
<button type="button" data-state="now" aria-pressed="false">Now</button>
</div>
<div class="cal">{svg}</div>
<section id="day" class="day" hidden aria-live="polite"></section>
<p class="muted hint">Click a day to see its commits.</p>
{table}
</main>
<script type="application/json" id="ec-commits">{commits_json}</script>
<script>
const cal = document.querySelector(".ec-heatmap");
const commits = JSON.parse(document.getElementById("ec-commits").textContent);
const panel = document.getElementById("day");
function el(tag, cls, text) {{ const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; }}
function show(cell) {{
  for (const s of cal.querySelectorAll("rect.sel")) s.classList.remove("sel");
  cell.classList.add("sel");
  const list = commits[cell.dataset.date] || [];
  panel.replaceChildren(el("h2", null, cell.querySelector("title").textContent));
  if (list.length === 0) {{
    const github = Number(cell.dataset.count) > 0;
    panel.append(el("p", "muted", github
      ? "No commits in your registered repositories. GitHub's count also includes pull requests, issues, reviews and repositories not registered here."
      : "No commits."));
  }} else {{
    const ul = el("ul");
    for (const c of list) {{
      const li = el("li");
      li.append(el("code", null, c.time), el("code", null, c.repo + " " + c.sha), el("span", "subject", c.subject), el("span", "state", c.state));
      ul.append(li);
    }}
    panel.append(ul);
  }}
  panel.hidden = false;
}}
for (const cell of cal.querySelectorAll("rect[data-date]")) {{
  cell.setAttribute("tabindex", "0");
  cell.setAttribute("role", "button");
}}
cal.addEventListener("click", (e) => {{ const cell = e.target.closest("rect[data-date]"); if (cell) show(cell); }});
cal.addEventListener("keydown", (e) => {{
  const cell = e.target.closest("rect[data-date]");
  if (cell && (e.key === "Enter" || e.key === " ")) {{ e.preventDefault(); show(cell); }}
}});
for (const button of document.querySelectorAll(".switch button")) {{
  button.addEventListener("click", () => {{
    cal.classList.remove("now", "after");
    cal.classList.add(button.dataset.state);
    for (const other of document.querySelectorAll(".switch button")) other.setAttribute("aria-pressed", String(other === button));
  }});
}}
</script>
</body>
</html>
"#,
        from = map.from,
        to = map.to,
        base = t.base,
        unpushed = t.unpushed,
        counted = t.unpushed_counted,
        after = t.after_push,
        bad = if over > 0 { " bad" } else { "" },
        svg = svg::heatmap(map),
        streak = st.current,
        longest = st.longest,
    )
}
