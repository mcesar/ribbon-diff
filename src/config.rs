//! The config file, `~/.config/ribbon/config.toml` (or under `$XDG_CONFIG_HOME`):
//!
//! ```toml
//! context = 5               # the same names as the long options
//! ignore-comments = true
//! watch = "500ms"           # or true
//! layout = "auto"
//! scroll-off = 4
//!
//! [keys]                    # a key = the key it acts as
//! "ctrl-d" = "pagedown"
//! "K" = "{"
//! ```
//!
//! Options on the command line win over the file.

use anyhow::{bail, Context};
use crossterm::event::{KeyCode, KeyModifiers};
use std::path::PathBuf;

/// A key and its modifiers.
pub type Key = (KeyCode, KeyModifiers);

pub fn path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(base.join("ribbon").join("config.toml"))
}

/// The config file's table, or an empty one when there is no file.
pub fn load() -> anyhow::Result<toml::Table> {
    let Some(path) = path() else { return Ok(toml::Table::new()) };
    match std::fs::read_to_string(&path) {
        Ok(text) => text.parse::<toml::Table>().with_context(|| format!("cannot read {}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(toml::Table::new()),
        Err(error) => Err(error).with_context(|| format!("cannot read {}", path.display())),
    }
}

/// A key name: one character (`x`, `{`), a name (`space`, `enter`, `tab`, `esc`, `backspace`,
/// `up`, `down`, `left`, `right`, `pageup`, `pagedown`, `home`, `end`), with `ctrl-` or
/// `alt-` in front if needed.
pub fn parse_key(spec: &str) -> anyhow::Result<Key> {
    let mut modifiers = KeyModifiers::NONE;
    let mut rest = spec;
    loop {
        if let Some(r) = rest.strip_prefix("ctrl-").filter(|r| !r.is_empty()) {
            modifiers |= KeyModifiers::CONTROL;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("alt-").filter(|r| !r.is_empty()) {
            modifiers |= KeyModifiers::ALT;
            rest = r;
        } else {
            break;
        }
    }
    let code = match rest {
        "space" => KeyCode::Char(' '),
        "enter" => KeyCode::Enter,
        "tab" => KeyCode::Tab,
        "esc" => KeyCode::Esc,
        "backspace" => KeyCode::Backspace,
        "up" => KeyCode::Up,
        "down" => KeyCode::Down,
        "left" => KeyCode::Left,
        "right" => KeyCode::Right,
        "pageup" => KeyCode::PageUp,
        "pagedown" => KeyCode::PageDown,
        "home" => KeyCode::Home,
        "end" => KeyCode::End,
        _ => {
            let mut chars = rest.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => KeyCode::Char(c),
                _ => bail!("unknown key {spec:?}"),
            }
        }
    };
    Ok((code, modifiers))
}

/// True when a path matches an `exclude` pattern: `*` matches any text (`/` too), `?` one
/// character. A pattern matches the whole path, its end after a `/` (`*.test.ts`,
/// `package-lock.json`), or a folder in it (`generated`, `src/vendor`).
pub fn excluded(path: &str, patterns: &[String]) -> bool {
    let starts = std::iter::once(0).chain(path.match_indices('/').map(|(i, _)| i + 1));
    let tails: Vec<&str> = starts.map(|start| &path[start..]).collect();
    patterns.iter().any(|pattern| {
        tails.iter().any(|tail| {
            let folders = tail.match_indices('/').map(|(i, _)| &tail[..i]);
            glob(pattern.as_bytes(), tail.as_bytes()) || folders.into_iter().any(|folder| glob(pattern.as_bytes(), folder.as_bytes()))
        })
    })
}

fn glob(pattern: &[u8], text: &[u8]) -> bool {
    let (mut p, mut t) = (0, 0);
    // Where the last `*` was, and the text it matched up to, to try again with one more.
    let mut star: Option<(usize, usize)> = None;
    while t < text.len() {
        match pattern.get(p) {
            Some(b'*') => {
                star = Some((p, t));
                p += 1;
            }
            Some(&c) if c == b'?' || c == text[t] => {
                p += 1;
                t += 1;
            }
            _ => match star {
                Some((sp, st)) => {
                    p = sp + 1;
                    t = st + 1;
                    star = Some((sp, st + 1));
                }
                None => return false,
            },
        }
    }
    pattern[p..].iter().all(|&c| c == b'*')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_key_names() {
        assert_eq!(parse_key("x").unwrap(), (KeyCode::Char('x'), KeyModifiers::NONE));
        assert_eq!(parse_key("ctrl-d").unwrap(), (KeyCode::Char('d'), KeyModifiers::CONTROL));
        assert_eq!(parse_key("pagedown").unwrap(), (KeyCode::PageDown, KeyModifiers::NONE));
        assert_eq!(parse_key("-").unwrap(), (KeyCode::Char('-'), KeyModifiers::NONE));
        assert!(parse_key("nope").is_err());
    }

    #[test]
    fn excludes_paths() {
        let patterns: Vec<String> = ["*.test.ts", "package-lock.json", "generated", "src/vendor"].map(String::from).to_vec();
        for path in ["a/b/c.test.ts", "x.test.ts", "frontend/package-lock.json", "a/generated/x.rs", "src/vendor/y.c", "app/src/vendor/y.c"] {
            assert!(excluded(path, &patterns), "{path}");
        }
        for path in ["a/c.test.tsx", "my-package-lock.json", "generated.rs", "src/vendors/y.c", "c.ts"] {
            assert!(!excluded(path, &patterns), "{path}");
        }
        assert!(excluded("a/b.spec.ts", &["*.spec.?s".into()]));
    }
}
