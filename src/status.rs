//! The status line: pieces of text with a priority, fitted to the width by dropping the
//! least important ones; and the table of keys that the help box (`K`, `F1`) lists.

use ratatui::style::Style;
use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthStr;

/// One piece of the status line. Pieces on the left are where you are and data; pieces on
/// the right are keys.
pub struct Piece {
    pub spans: Vec<Span<'static>>,
    /// Higher stays longer when the line is too narrow.
    pub priority: u8,
    pub right: bool,
}

impl Piece {
    pub fn left(priority: u8, spans: Vec<Span<'static>>) -> Self {
        Piece { spans, priority, right: false }
    }

    pub fn right(priority: u8, spans: Vec<Span<'static>>) -> Self {
        Piece { spans, priority, right: true }
    }

    fn width(&self) -> usize {
        self.spans.iter().map(|s| s.content.width()).sum()
    }
}

const LEFT_GAP: &str = "  ·  ";
const RIGHT_GAP: &str = "   ";

/// Fit the pieces in `width` columns: the left ones from the left, the right ones against the
/// right edge. While they do not fit, the piece with the lowest priority goes (the later one
/// of two with the same priority).
pub fn fit(pieces: Vec<Piece>, width: usize, style: Style) -> Line<'static> {
    let mut kept: Vec<Piece> = pieces.into_iter().filter(|p| p.width() > 0).collect();
    let needed = |kept: &[Piece]| {
        let side = |right: bool, gap: &str| {
            let widths: Vec<usize> = kept.iter().filter(|p| p.right == right).map(Piece::width).collect();
            widths.iter().sum::<usize>() + gap.width() * widths.len().saturating_sub(1)
        };
        let (left, right) = (side(false, LEFT_GAP), side(true, RIGHT_GAP));
        // A space at each edge, and two between the sides.
        2 + left + right + if left > 0 && right > 0 { 2 } else { 0 }
    };
    while !kept.is_empty() && needed(&kept) > width {
        let lowest = kept.iter().map(|p| p.priority).min().unwrap_or(0);
        let last = kept.iter().rposition(|p| p.priority == lowest).unwrap_or(0);
        kept.remove(last);
    }
    let mut spans = vec![Span::styled(" ", style)];
    let join = |spans: &mut Vec<Span<'static>>, right: bool, gap: &'static str| {
        for (i, piece) in kept.iter().filter(|p| p.right == right).enumerate() {
            if i > 0 {
                spans.push(Span::styled(gap, style));
            }
            spans.extend(piece.spans.iter().cloned());
        }
    };
    join(&mut spans, false, LEFT_GAP);
    let used: usize = spans.iter().map(|s| s.content.width()).sum();
    let right_width: usize = {
        let mut right = Vec::new();
        join(&mut right, true, RIGHT_GAP);
        right.iter().map(|s| s.content.width()).sum()
    };
    let pad = width.saturating_sub(used + right_width + 1);
    spans.push(Span::styled(" ".repeat(pad), style));
    join(&mut spans, true, RIGHT_GAP);
    spans.push(Span::styled(" ", style));
    Line::from(spans)
}

/// A bar of `cells` cells, filled in proportion to `done` of `total`.
pub fn bar(done: usize, total: usize, cells: usize) -> String {
    let filled = (done * cells + total / 2).checked_div(total).unwrap_or(0).min(cells);
    "▰".repeat(filled) + &"▱".repeat(cells - filled)
}

/// "5s ago", "3 min ago", "2 h ago".
pub fn ago(seconds: u64) -> String {
    match seconds {
        0..=4 => "just now".to_owned(),
        5..=59 => format!("{seconds}s ago"),
        60..=3599 => format!("{} min ago", seconds / 60),
        _ => format!("{} h ago", seconds / 3600),
    }
}

/// Every key, by group, for the help box.
pub const KEYS: &[(&str, &[(&str, &str)])] = &[
    (
        "Move",
        &[
            ("j / k, arrows, wheel", "scroll"),
            ("space / Shift-space, PgDn / PgUp", "page down / up"),
            ("d / u", "half page down / up"),
            ("g / G", "top / end"),
            ("h / l, H / L, 0", "scroll sideways"),
            (":", "go to lines by number: 42, 40-52, o42 (old side), main.rs:42"),
            ("/", "search; then n / N for the next / previous match, Esc clears"),
        ],
    ),
    (
        "Changes and files",
        &[
            ("n / N", "next / previous change"),
            ("] / [", "next / previous file"),
            ("f, Tab", "file list (type to filter)"),
            ("m", "on moved code: go to the other end of the move"),
            ("r", "on a repeated edit: list every place it is made"),
            ("B", "who wrote the lines the change removes"),
            ("U", "next changed lines no test ran"),
            ("t / T", "next / previous stop of the guided tour"),
        ],
    ),
    (
        "View",
        &[
            ("c", "whole file / changes only"),
            ("z / Z", "open the fold on screen / close every opened fold"),
            ("w", "wrap long lines"),
            ("s", "split / unified layout"),
            ("< / >", "old side alone / new side alone"),
        ],
    ),
    (
        "Select and copy",
        &[
            ("v", "select lines with the keyboard: j/k extend, o other end, J/K move"),
            ("click the line numbers", "select whole lines"),
            ("y", "copy the selection; with none, a menu: path, file name, path:line, change"),
            ("Y", "copy the change as a patch"),
            ("e", "open the editor at the line"),
            ("click a word", "highlight its uses; click it again or Esc to clear"),
            ("i, Ctrl-click, Alt-click", "where the clicked (or selected) name is defined; in the box, click a name to go on, Backspace back"),
            ("Esc", "clear the selection"),
        ],
    ),
    (
        "Notes and Claude",
        &[
            ("a", "add a note for Claude on the selected lines"),
            ("?", "ask Claude about the selected lines"),
            ("} / {", "next / previous note"),
            ("A", "list of all notes"),
            ("x", "delete the note picked with } / {"),
            ("F / D", "on a finding: fix it (Claude does) / dismiss it"),
        ],
    ),
    (
        "Review",
        &[
            ("R", "mark the change reviewed, and go to the next one"),
            ("P", "in ribbon pr: post a review (comment, approve, request changes)"),
            ("Ctrl-P", "in the note box, in ribbon pr: post the note as a comment"),
        ],
    ),
    ("Quit", &[("q", "quit"), ("Q", "quit, and stop git difftool's file loop"), ("K, F1", "this list")]),
];

/// The rows of the help box for a filter: group titles (None key) and keys. A filter keeps
/// the keys whose words all appear in the key or its text.
pub fn help_rows(filter: &str) -> Vec<(Option<&'static str>, &'static str)> {
    let words: Vec<String> = filter.split_whitespace().map(str::to_lowercase).collect();
    let mut rows = Vec::new();
    for &(group, keys) in KEYS {
        let matching: Vec<_> = keys
            .iter()
            .filter(|(key, text)| {
                let haystack = format!("{key} {text}").to_lowercase();
                words.iter().all(|w| haystack.contains(w.as_str()))
            })
            .collect();
        if matching.is_empty() {
            continue;
        }
        rows.push((None, group));
        rows.extend(matching.iter().map(|&&(key, text)| (Some(key), text)));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(line: &Line) -> String {
        line.spans.iter().map(|s| s.content.to_string()).collect()
    }

    fn pieces() -> Vec<Piece> {
        vec![
            Piece::left(10, vec![Span::raw("main.rs 1/2")]),
            Piece::left(3, vec![Span::raw("+5 −2")]),
            Piece::left(6, vec![Span::raw("2 open notes")]),
            Piece::right(9, vec![Span::raw("K keys")]),
            Piece::right(4, vec![Span::raw("n next")]),
        ]
    }

    #[test]
    fn drops_the_least_important_pieces_first() {
        let wide = fit(pieces(), 80, Style::default());
        assert_eq!(text(&wide).width(), 80);
        assert!(text(&wide).starts_with(" main.rs 1/2  ·  +5 −2  ·  2 open notes"));
        assert!(text(&wide).ends_with("K keys   n next "));
        let narrow = text(&fit(pieces(), 40, Style::default()));
        assert_eq!(narrow.width(), 40);
        assert!(!narrow.contains("+5") && !narrow.contains("n next"));
        assert!(narrow.contains("main.rs") && narrow.contains("open notes") && narrow.contains("K keys"));
        assert!(text(&fit(pieces(), 14, Style::default())).contains("main.rs 1/2"));
    }

    #[test]
    fn filters_the_keys() {
        let rows = help_rows("copy");
        assert!(rows.iter().any(|r| r.0 == Some("Y")));
        assert!(!rows.iter().any(|r| r.0 == Some("q") || r.0 == Some("v")));
        assert!(help_rows("zzzz").is_empty());
        assert_eq!(bar(1, 4, 8), "▰▰▱▱▱▱▱▱");
        assert_eq!(ago(75), "1 min ago");
    }
}
