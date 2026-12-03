//! Where a name is defined, found with `git grep -F`: for the definition box (`i`, or Ctrl-click
//! or Alt-click on a word). It matches the words that start a definition in most languages
//! (`interface`, `type`, `class`, `struct`, `fn`, `def`, `const`, ...) followed by the name,
//! so it finds names, not meanings: a common name can have more than one definition.

use anyhow::{bail, Context};
use std::collections::HashMap;
use std::path::Path;
use std::process::Command;

/// One place a name is defined, with the lines to show: the definition and the comment above
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Definition {
    /// Relative to the top of the repository.
    pub path: String,
    /// 1-based line of the definition itself.
    pub line: usize,
    /// 1-based line of `lines[0]`.
    pub first: usize,
    pub lines: Vec<String>,
}

/// Words that start a definition, by how likely the name is a type: types first, then
/// functions, then values (a `const` or `let` is often a local).
const KINDS: &[(&str, u8)] = &[
    ("interface", 0),
    ("type", 0),
    ("class", 0),
    ("enum", 0),
    ("struct", 0),
    ("trait", 0),
    ("union", 0),
    ("protocol", 0),
    ("record", 0),
    ("typedef", 0),
    ("namespace", 0),
    ("fn", 1),
    ("func", 1),
    ("function", 1),
    ("def", 1),
    ("macro_rules!", 1),
    ("const", 2),
    ("static", 2),
    ("let", 2),
    ("var", 2),
];

/// Most results kept, and most lines shown for one definition.
const MAX_RESULTS: usize = 30;
const MAX_LINES: usize = 80;
/// Lines of a comment or attributes above a definition that are shown with it.
const MAX_COMMENT: usize = 12;

fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// A name that can be looked up: letters, digits, `_` and `$`, not starting with a digit.
pub fn is_name(word: &str) -> bool {
    word.chars().all(is_name_char) && word.chars().next().is_some_and(|c| !c.is_ascii_digit())
}

/// The name under display column `column` of a line, if there is one.
pub fn word_at(line: &str, column: usize) -> Option<String> {
    let at = crate::select::slice_columns(line, 0, column).len();
    let after = &line[at..];
    if !after.chars().next().is_some_and(is_name_char) {
        return None;
    }
    let start = line[..at].char_indices().rev().take_while(|&(_, c)| is_name_char(c)).last().map_or(at, |(i, _)| i);
    let end = at + after.char_indices().find(|&(_, c)| !is_name_char(c)).map_or(after.len(), |(i, _)| i);
    let word = &line[start..end];
    is_name(word).then(|| word.to_owned())
}

/// Byte ranges of `word` in `line` as a whole word: not inside a longer name.
pub fn find_word(line: &str, word: &str) -> Vec<std::ops::Range<usize>> {
    if word.is_empty() {
        return Vec::new();
    }
    line.match_indices(word)
        .filter(|&(at, _)| !line[..at].chars().next_back().is_some_and(is_name_char) && !line[at + word.len()..].chars().next().is_some_and(is_name_char))
        .map(|(at, _)| at..at + word.len())
        .collect()
}

/// How likely a line defines `name` (lower first), or None when it does not: the search
/// also matches imports, comments, and prose.
fn rank(text: &str, name: &str) -> Option<u8> {
    let trimmed = text.trim_start();
    let skipped = ["import ", "from ", "use ", "//", "/*", "* ", "#", "--", "\"", "'", "`"];
    if skipped.iter().any(|start| trimmed.starts_with(start)) || trimmed == "*" {
        return None;
    }
    let mut best = None;
    for (at, _) in text.match_indices(name) {
        let before = &text[..at];
        let after = &text[at + name.len()..];
        if before.chars().next_back().is_some_and(is_name_char) || after.chars().next().is_some_and(is_name_char) {
            continue;
        }
        // In a list, as in `import {\n  type Name,\n}`, it is a use, not a definition.
        if after.trim_start().starts_with([',', '}', ')']) {
            continue;
        }
        let keyword = before.trim_end();
        if keyword.len() == before.len() {
            continue;
        }
        let word_start = keyword.char_indices().rev().find(|&(_, c)| !is_name_char(c) && c != '!').map_or(0, |(i, c)| i + c.len_utf8());
        if let Some(&(_, kind)) = KINDS.iter().find(|(k, _)| *k == &keyword[word_start..]) {
            best = Some(best.map_or(kind, |b: u8| b.min(kind)));
        }
    }
    // Go: func (r *T) Name(
    if best.is_none() && trimmed.starts_with("func") && trimmed.contains(&format!(") {name}(")) {
        best = Some(1);
    }
    // `static name(` in a class is a method, not a C static value.
    if is_method(trimmed, name) {
        best = Some(best.map_or(1, |b| b.min(1)));
    }
    best
}

/// Words that can come before a method's name in a class or an interface.
const MODIFIERS: &[&str] = &["public", "private", "protected", "static", "async", "readonly", "override", "abstract", "get", "set", "declare"];

/// A method has no word such as `function` in front: `name(a: T): R;` in an interface,
/// `async name(a: T) {` in a class, or `name = async (a) => {` as a field. A call at the
/// start of a line, `name(a);`, is not one.
fn is_method(trimmed: &str, name: &str) -> bool {
    let mut rest = trimmed;
    let mut modified = false;
    loop {
        rest = rest.trim_start_matches('*').trim_start();
        let end = rest.find(|c: char| !is_name_char(c)).unwrap_or(rest.len());
        let word = &rest[..end];
        if word != name && MODIFIERS.contains(&word) && rest[end..].starts_with(' ') {
            rest = &rest[end..];
            modified = true;
        } else {
            break;
        }
    }
    let Some(after) = rest.strip_prefix(name) else { return false };
    if after.starts_with(is_name_char) {
        return false;
    }
    let mut after = after.trim_start_matches(['?', '!']);
    // A field that holds a function: `name = async (a) => {`, `name: Fn = (a) => {`.
    if let Some((declared, value)) = after.split_once(" = ") {
        let declared = declared.trim();
        let value = value.trim_start();
        if (declared.is_empty() || declared.starts_with(':')) && !declared.contains('(') {
            return value.contains("=>") || value.starts_with("function") || value.starts_with("async ");
        }
    }
    // Type parameters: `name<T>(`.
    if after.starts_with('<') {
        let mut depth = 0;
        let Some(close) = after.char_indices().find(|&(_, c)| {
            depth += match c {
                '<' => 1,
                '>' => -1,
                _ => 0,
            };
            depth == 0
        }) else {
            return false;
        };
        after = &after[close.0 + 1..];
    }
    let Some(inside) = after.strip_prefix('(') else { return false };
    let mut depth = 1;
    let close = inside.char_indices().find(|&(_, c)| {
        depth += match c {
            '(' => 1,
            ')' => -1,
            _ => 0,
        };
        depth == 0
    });
    match close {
        // After the parameters: a return type or a body, not `;`, `.` or `,` as after a call.
        Some((at, _)) => {
            let tail = inside[at + 1..].trim_start();
            tail.starts_with(':') || tail.starts_with('{')
        }
        // The parameters go on below: a method when a modifier or a typed parameter says so.
        None => modified || (inside.contains(':') && !inside.contains('{')),
    }
}

/// Matches of `git grep -n` as (path, 1-based line, text). With a revision, each line
/// starts with `revision:`.
fn parse(output: &str, revision: Option<&str>) -> Vec<(String, usize, String)> {
    output
        .lines()
        .filter_map(|line| {
            let line = match revision {
                Some(revision) => line.strip_prefix(revision)?.strip_prefix(':')?,
                None => line,
            };
            let (path, rest) = line.split_once(':')?;
            let (number, text) = rest.split_once(':')?;
            Some((path.to_owned(), number.parse().ok()?, text.to_owned()))
        })
        .collect()
}

/// The lines of a definition that starts at `index`: the comment above it, and down to where
/// its brackets close, its statement ends, or (Python) its indented body ends. Returns the
/// first and last index.
fn extent(lines: &[String], index: usize) -> (usize, usize) {
    let mut first = index;
    while first > 0 && index - (first - 1) <= MAX_COMMENT {
        let above = lines[first - 1].trim_start();
        let comment = ["///", "//", "/*", "*", "#[", "@", "#"].iter().any(|start| above.starts_with(start));
        if !comment || above.is_empty() {
            break;
        }
        first -= 1;
    }
    let start = lines[index].as_str();
    let indent = |line: &str| line.len() - line.trim_start().len();
    let last_allowed = (index + MAX_LINES - 1).min(lines.len() - 1);
    // Python: `def name(...):` or `class Name:` and an indented body.
    if start.trim_end().ends_with(':') && !start.contains('{') {
        let mut last = index;
        for (i, line) in lines.iter().enumerate().take(last_allowed + 1).skip(index + 1) {
            if line.trim().is_empty() {
                continue;
            }
            if indent(line) <= indent(start) {
                break;
            }
            last = i;
        }
        return (first, last);
    }
    let continues = |line: &str| {
        let end = line.trim_end();
        ["=", "(", ",", "<", "|", "&", "=>", "->", "extends", "implements", "where"].iter().any(|t| end.ends_with(t))
    };
    let next_continues = |i: usize| {
        lines.get(i + 1).is_some_and(|next| {
            let next = next.trim_start();
            ["{", "|", "&", "=", ".", ")", "]", ">", "?", "where", "extends", "implements"].iter().any(|t| next.starts_with(t))
        })
    };
    let mut depth = 0i32;
    let mut braces = false;
    for (i, line) in lines.iter().enumerate().take(last_allowed + 1).skip(index) {
        let line = line.as_str();
        for c in line.chars() {
            match c {
                '{' => {
                    depth += 1;
                    braces = true;
                }
                '(' | '[' => depth += 1,
                '}' | ')' | ']' => depth -= 1,
                _ => {}
            }
        }
        if depth > 0 {
            continue;
        }
        let closed_block = braces;
        let statement_end = line.trim_end().ends_with(';');
        if closed_block || statement_end || (!continues(line) && !next_continues(i)) {
            return (first, i);
        }
    }
    (first, last_allowed)
}

fn git(top: &Path, args: &[&str]) -> anyhow::Result<Option<String>> {
    let output = Command::new("git").arg("-C").arg(top).args(args).output().context("cannot run git")?;
    match output.status.code() {
        Some(0) => Ok(Some(String::from_utf8_lossy(&output.stdout).into_owned())),
        // git grep: no match.
        Some(1) if output.stderr.is_empty() => Ok(None),
        _ => bail!("{}", String::from_utf8_lossy(&output.stderr).trim()),
    }
}

/// The definitions of `name` in the working tree (revision None) or in a commit, best first:
/// types before functions before values, then the file `near` (the one the name was found
/// in), then the files `in_diff` says are in the diff, and tests last.
pub fn find(top: &Path, revision: Option<&str>, name: &str, near: &str, in_diff: &dyn Fn(&str) -> bool) -> anyhow::Result<Vec<Definition>> {
    if !is_name(name) {
        bail!("{name:?} is not a name");
    }
    // A fixed string is fast even in a large repository; `rank` then keeps the definitions.
    let mut args = vec!["grep", "-n", "-I", "-w", "-F", "--no-color"];
    if revision.is_none() {
        // New files are the ones most likely looked up while reviewing.
        args.push("--untracked");
    }
    args.extend(["-e", name]);
    if let Some(revision) = revision {
        args.push(revision);
    }
    let output = git(top, &args)?.unwrap_or_default();
    let is_test = |path: &str| [".test.", ".spec.", "_test.", "/tests/", "/test/", "__tests__"].iter().any(|t| path.contains(t));
    let mut found: Vec<(u8, bool, bool, bool, String, usize)> = parse(&output, revision)
        .into_iter()
        .filter_map(|(path, line, text)| {
            let kind = rank(&text, name)?;
            Some((kind, path != near, !in_diff(&path), is_test(&path), path, line))
        })
        .collect();
    found.sort();
    found.truncate(MAX_RESULTS);

    let mut files: HashMap<String, Vec<String>> = HashMap::new();
    let mut definitions = Vec::new();
    for (_, _, _, _, path, line) in found {
        if !files.contains_key(&path) {
            let text = match revision {
                Some(revision) => git(top, &["show", &format!("{revision}:{path}")])?.unwrap_or_default(),
                None => std::fs::read(top.join(&path)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default(),
            };
            files.insert(path.clone(), text.lines().map(|l| l.replace('\t', "    ")).collect());
        }
        let lines = &files[&path];
        if line == 0 || line > lines.len() {
            continue;
        }
        let (first, last) = extent(lines, line - 1);
        definitions.push(Definition { path, line, first: first + 1, lines: lines[first..=last].to_vec() });
    }
    Ok(definitions)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_owned).collect()
    }

    #[test]
    fn finds_the_word_under_a_column() {
        assert_eq!(word_at("  let total: PriceRow = x;", 14).as_deref(), Some("PriceRow"));
        assert_eq!(word_at("  let total: PriceRow = x;", 20).as_deref(), Some("PriceRow"));
        assert_eq!(word_at("  let total: PriceRow = x;", 21), None);
        assert_eq!(word_at("a.$scope", 3).as_deref(), Some("$scope"));
        assert_eq!(word_at("x = 42", 4), None);
    }

    #[test]
    fn ranks_definitions_and_skips_imports_and_comments() {
        assert_eq!(rank("export interface PriceRow {", "PriceRow"), Some(0));
        assert_eq!(rank("pub(crate) struct PriceRow<T> {", "PriceRow"), Some(0));
        assert_eq!(rank("export const PriceRow = styled.div``", "PriceRow"), Some(2));
        assert_eq!(rank("func (r *Repo) Save(ctx context.Context) error {", "Save"), Some(1));
        assert_eq!(rank("macro_rules! bail {", "bail"), Some(1));
        assert_eq!(rank("import type PriceRow from './row';", "PriceRow"), None);
        assert_eq!(rank("// the type PriceRow holds", "PriceRow"), None);
        assert_eq!(rank("const PriceRows = []", "PriceRow"), None);
        assert_eq!(rank("  type PriceRow,", "PriceRow"), None);
        assert_eq!(rank("the “type PriceRow” alias", "PriceRow"), Some(0));
        assert_eq!(rank("—type PriceRow = 1", "PriceRow"), Some(0));
        assert_eq!(rank("export { type PriceRow } from './row';", "PriceRow"), None);
        assert_eq!(rank("type PriceRow struct {", "PriceRow"), Some(0));
    }

    #[test]
    fn finds_whole_words() {
        assert_eq!(find_word("rate = priceRate + rate_x + rate;", "rate"), vec![0..4, 28..32]);
        assert_eq!(find_word("é rate", "rate"), vec![3..7]);
        assert!(find_word("rates", "rate").is_empty());
    }

    #[test]
    fn finds_methods() {
        let name = "getLines";
        for line in [
            "  getLines(billId: string, qr: QueryRunner): Promise<Line[]>;",
            "    async getLines(billId: string, qr: QueryRunner): Promise<Line[]> {",
            "  private static getLines<T>(rows: T[]): T[] {",
            "  getLines() {",
            "  getLines?(id: string): void;",
            "  async getLines(",
            "  getLines(billId: string,",
            "  getLines = async (id) => {",
            "  readonly getLines: Fn = (id: string) => [];",
            "  *getLines() {",
        ] {
            assert_eq!(rank(line, name), Some(1), "{line}");
        }
        for line in ["  getLines(bill.id, qr);", "getLines(a).then(x)", "  getLines: jest.fn(),", "  getLines = 5;", "  getLines(", "  getLines({ a: 1,", "  getLinesMore(a: T) {"] {
            assert_eq!(rank(line, name), None, "{line}");
        }
    }

    #[test]
    fn parses_grep_output() {
        assert_eq!(parse("src/a.ts:12:type A = 1;\n", None), vec![("src/a.ts".into(), 12, "type A = 1;".into())]);
        assert_eq!(parse("HEAD~1:src/a.ts:3:x: y\n", Some("HEAD~1")), vec![("src/a.ts".into(), 3, "x: y".into())]);
    }

    #[test]
    fn takes_the_whole_definition() {
        let ts = lines("x\n/** A row. */\nexport interface Row {\n  id: string;\n  nested: { a: 1 };\n}\nafter");
        assert_eq!(extent(&ts, 2), (1, 5));
        let alias = lines("type Id =\n  | string\n  | number;\nnext");
        assert_eq!(extent(&alias, 0), (0, 2));
        let go = lines("type Id int\nfunc x() {}");
        assert_eq!(extent(&go, 0), (0, 0));
        let rust = lines("#[derive(Debug)]\npub struct P {\n    a: u8,\n}\n");
        assert_eq!(extent(&rust, 1), (0, 3));
        let call = lines("fn f(\n    a: u8,\n) -> u8\nwhere\n    T: X,\n{\n    a\n}\nz");
        assert_eq!(extent(&call, 0), (0, 7));
        let py = lines("class A:\n    x = 1\n\n    def f(self):\n        pass\nB = 2");
        assert_eq!(extent(&py, 0), (0, 4));
    }
}
