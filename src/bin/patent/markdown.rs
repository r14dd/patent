//! `--markdown` output: the verdict and ranked matches as a Markdown report.

use std::fmt::Write;

use patent::model::{Match, Saturation, Verdict};
use time::OffsetDateTime;

fn level_icon(level: Saturation) -> &'static str {
    match level {
        Saturation::Open => "🟢",
        Saturation::Crowded => "🟡",
        Saturation::Saturated => "🔴",
    }
}

/// Single-line text safe in a table cell or a paragraph: no line breaks (so no
/// injected headings or rows), no column breaks (backslashes escaped first so
/// `\|` can't unescape a pipe), and no `<` swallowed as an HTML tag (`Vec<T>`
/// would otherwise render as `Vec`).
fn inline(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('\\', "\\\\")
        .replace('|', "\\|")
        .replace('<', "&lt;")
}

/// The match name, linked to its URL when the URL can be a link destination.
fn name_cell(m: &Match) -> String {
    let name = inline(&m.name).replace('[', "\\[").replace(']', "\\]");
    let url = m.url.trim();
    let linkable =
        !url.is_empty() && !url.contains(|c: char| c == '<' || c == '>' || c.is_whitespace());
    if linkable {
        format!("[{name}](<{}>)", url.replace('|', "%7C"))
    } else {
        name
    }
}

fn popularity(p: Option<u64>) -> String {
    match p {
        None => "—".to_string(),
        Some(p) if p >= 1_000_000 => format!("{}M", p / 1_000_000),
        Some(p) if p >= 1_000 => format!("{}k", p / 1_000),
        Some(p) => p.to_string(),
    }
}

fn updated(m: &Match, now: OffsetDateTime) -> String {
    match m
        .last_updated
        .as_deref()
        .and_then(|ts| patent::freshness::age(ts, now))
    {
        Some(age) if age.stale => format!("{} (stale)", age.label),
        Some(age) => age.label,
        None => "—".to_string(),
    }
}

fn source_list(sources: &[patent::Source]) -> String {
    sources
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Render the report. `now` is a parameter so ages are testable.
pub fn render(idea: &str, verdict: &Verdict, matches: &[Match], now: OffsetDateTime) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# Prior art: {}\n", idea.trim());
    let _ = writeln!(
        out,
        "**{} {}** — {}\n",
        level_icon(verdict.level),
        verdict.level,
        inline(&verdict.headline)
    );

    if !verdict.gaps.is_empty() {
        let _ = writeln!(out, "## Gaps\n");
        for gap in &verdict.gaps {
            let _ = writeln!(out, "- {}", inline(gap));
        }
        out.push('\n');
    }

    let _ = writeln!(out, "## Matches\n");
    if matches.is_empty() {
        let _ = writeln!(out, "No matches found.\n");
    } else {
        let _ = writeln!(
            out,
            "| # | Name | Source | Similarity | Popularity | Updated | Description |"
        );
        let _ = writeln!(out, "|---|---|---|---|---|---|---|");
        for (i, m) in matches.iter().enumerate() {
            let _ = writeln!(
                out,
                "| {} | {} | {} | {:.2} | {} | {} | {} |",
                i + 1,
                name_cell(m),
                m.source,
                m.similarity,
                popularity(m.popularity),
                updated(m, now),
                inline(&m.description),
            );
        }
        out.push('\n');
    }

    let checked = if verdict.sources_checked.is_empty() {
        "none".to_string()
    } else {
        source_list(&verdict.sources_checked)
    };
    let _ = writeln!(out, "Sources checked: {checked}.");
    if !verdict.sources_failed.is_empty() {
        let _ = writeln!(
            out,
            "Sources that failed: {}.",
            source_list(&verdict.sources_failed)
        );
    }
    let _ = writeln!(out, "\n> {}", verdict.caveat.trim());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use patent::Source;

    fn now() -> OffsetDateTime {
        patent::freshness::parse("2026-11-28T12:00:00Z").unwrap()
    }

    fn verdict() -> Verdict {
        Verdict {
            level: Saturation::Crowded,
            headline: "A few tools do this.".to_string(),
            gaps: vec![],
            sources_checked: vec![Source::CratesIo, Source::Npm],
            sources_failed: vec![],
            caveat: "Only the sources listed were checked.".to_string(),
        }
    }

    fn m(name: &str, url: &str) -> Match {
        Match {
            name: name.to_string(),
            source: Source::CratesIo,
            url: url.to_string(),
            description: "kills a port".to_string(),
            popularity: Some(12_345),
            similarity: 0.8123,
            last_updated: None,
        }
    }

    #[test]
    fn renders_header_table_and_footer() {
        let out = render(
            "port killer",
            &verdict(),
            &[m("portkill", "https://crates.io/crates/portkill")],
            now(),
        );
        assert!(out.starts_with("# Prior art: port killer\n"), "{out}");
        assert!(
            out.contains("**🟡 Crowded** — A few tools do this."),
            "{out}"
        );
        assert!(
            out.contains(
                "| 1 | [portkill](<https://crates.io/crates/portkill>) | crates.io | 0.81 | 12k | — | kills a port |"
            ),
            "{out}"
        );
        assert!(out.contains("Sources checked: crates.io, npm."), "{out}");
        assert!(
            out.contains("> Only the sources listed were checked."),
            "{out}"
        );
        assert!(!out.contains("## Gaps"), "{out}");
        assert!(!out.contains("failed"), "{out}");
    }

    #[test]
    fn says_so_when_there_are_no_matches() {
        let out = render("port killer", &verdict(), &[], now());
        assert!(out.contains("No matches found."), "{out}");
        assert!(!out.contains("| # |"), "{out}");
    }

    #[test]
    fn lists_gaps_and_failed_sources() {
        let mut v = verdict();
        v.gaps = vec!["Nothing for Windows.".to_string()];
        v.sources_failed = vec![Source::PyPI];
        let out = render("port killer", &v, &[], now());
        assert!(out.contains("## Gaps\n\n- Nothing for Windows.\n"), "{out}");
        assert!(out.contains("Sources that failed: PyPI."), "{out}");
    }

    #[test]
    fn escapes_cells_and_skips_unlinkable_urls() {
        let mut odd = m("a|b [x]", "");
        odd.description = "takes a Vec<T>\nand | pipes".to_string();
        let out = render("port killer", &verdict(), &[odd], now());
        assert!(
            out.contains("| a\\|b \\[x\\] | crates.io |"),
            "plain escaped name: {out}"
        );
        assert!(out.contains("| takes a Vec&lt;T> and \\| pipes |"), "{out}");
        let spaced = render("i", &verdict(), &[m("n", "https://x.dev/a b")], now());
        assert!(spaced.contains("| n | crates.io |"), "{spaced}");
        let mut slash = m("n", "");
        slash.description = r"matches C:\|D:\ paths".to_string();
        let out = render("i", &verdict(), &[slash], now());
        assert!(out.contains(r"| matches C:\\\|D:\\ paths |"), "{out}");
    }

    #[test]
    fn keeps_model_text_on_one_line() {
        let mut v = verdict();
        v.headline = "Some do.\n\nMost don't.".to_string();
        v.gaps = vec!["No Windows.\n## Install\n| a | b |".to_string()];
        let out = render("port killer", &v, &[], now());
        assert!(
            out.contains("**🟡 Crowded** — Some do. Most don't.\n"),
            "{out}"
        );
        assert!(
            out.contains("- No Windows. ## Install \\| a \\| b \\|\n"),
            "{out}"
        );
        assert!(!out.contains("\n## Install"), "{out}");
    }

    #[test]
    fn marks_stale_dates_and_dashes_missing_ones() {
        let mut old = m("old", "https://x.dev/old");
        old.last_updated = Some("2019-01-01T00:00:00Z".to_string());
        let out = render("port killer", &verdict(), &[old], now());
        assert!(out.contains("7 years ago (stale)"), "{out}");
    }
}
