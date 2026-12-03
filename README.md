# ribbon

A side-by-side terminal diff viewer in the style of IntelliJ. Changed blocks on the two sides
are joined by curved ribbons. The two sides scroll together, so unchanged lines always sit on
the same row, and the longer side of a change scrolls faster than the shorter side.

The ribbons use the Kitty graphics protocol (Kitty, Ghostty, WezTerm). Other terminals and tmux
get a half-block approximation.

## Build

```sh
cargo build --release   # binary: target/release/ribbon
```

## Use

Inside a git repository, `ribbon` takes the same arguments as `git diff`:

```sh
ribbon                                   # uncommitted changes
ribbon --cached                          # staged changes
ribbon origin/develop...HEAD             # this branch
ribbon -w --ignore-comments -- . ':!*.test.ts' ':!*__tests__*'
```

It passes everything it does not know to `git diff`, reads both versions of each changed file
from git, and shows them all in one view.

- `-w` compares lines without their whitespace. Files with only whitespace changes drop out.
- `--ignore-comments` compares lines without their comments. Changes to comments or blank
  lines alone are shown without highlighting and are not counted; files with only such
  changes drop out.

One commit, one stash, or a patch:

```sh
ribbon show [COMMIT]                     # like git show (default: HEAD)
ribbon stash [STASH]                     # like git stash show -p (default: stash@{0})
git show abc123 | ribbon                 # a patch on stdin (also `ribbon -`)
ribbon fix.patch                         # a .patch or .diff file
git config pager.diff ribbon             # git diff opens ribbon (also pager.show)
```

A patch from git names the file versions on its `index` lines; ribbon reads the full files
from git when it can, so `c` shows whole files. Otherwise it shows only what the patch has.
As a pager, input that is not a diff is printed as it is.

A pull request, with the [GitHub CLI](https://cli.github.com):

```sh
ribbon pr 123                            # or a URL
ribbon pr                                # this branch's pull request, or pick an open one
ribbon pr list                           # pick one of the open pull requests
ribbon pr 123 -- '*.ts'                  # only some files
```

The list of open pull requests shows each one's title, author, and branch; type to filter it.

ribbon fetches the pull request's commits when the clone does not have them (only
`FETCH_HEAD` changes) and shows what the pull request page shows: the head against the point
where it left the base. The status line shows the checks, read again every 30 seconds, such as
`CI ✗ 1 failed (lint) · 12 passed`. `e` opens the editor only when the pull request is checked
out with no local changes.

To comment, click a line number (or select lines), press `a`, and type. Then:

- `Ctrl-P` posts that comment at once, on its own.
- `Enter` keeps it as a note for the review.

`P` reviews the pull request: press `c` to comment, `a` to approve, or `r` to request changes,
type a summary if you want one, and press `Enter` to post. The open notes, and the findings
marked to fix, go with the review as comments on their lines; a note on lines the pull request
page does not show goes into the review text with its path and line. Posted notes show `posted`
and are no longer tasks for Claude.

Outside git mode:

```sh
ribbon OLD NEW          # two files
ribbon OLD_DIR NEW_DIR  # every changed file under two folders (git difftool --dir-diff)
GIT_EXTERNAL_DIFF=ribbon git --no-pager diff   # one view per file
```

When stdout is not a terminal (a pipe, a pager), ribbon prints a plain unified diff.

## Keys

`K` or `F1` lists every key, by group; type to filter the list (`copy`, `note`, `fold`).

The status line shows, from the left: the file and the change you are on, what the diff
compares (`main → working tree`, `staged changes`, a commit), and data about the review: open
notes, findings to decide, questions that wait for an answer, `● Claude listening` while a
`ribbon wait` runs, the pull request's checks, how many changes are reviewed, the share of
changed lines that ran in the tests, the size of the diff, and with `--watch` how long ago the
changes were read. On the right are the keys that act on what is on screen: `F`/`D` on a
finding, `m` on moved code, `U` on lines no test ran, `t`/`T` during a tour. When the
terminal is narrow, the least important pieces go first.

Slow work runs in the background with a spinner on the status line: looking up a definition
(`i`), and posting to a pull request (`P`, `Ctrl-P`). `Esc` stops waiting for it. An open
question shows `⠋ Claude is answering` under its lines while a `ribbon wait` runs or after
one took the question, or says that no Claude session is listening.

| Key | Action |
| --- | --- |
| `j` / `k`, arrows, mouse wheel | scroll |
| `h` / `l`, `H` / `L`, `0`, Shift + wheel | scroll sideways |
| `space` / `Shift+Space` | page down / up (`Shift+Space` needs the Kitty keyboard protocol: Ghostty, Kitty, WezTerm; `PageUp` works everywhere) |
| `d` / `u` | half page down / up |
| `n` / `N` | next / previous change (continues into the next / previous file); `Y` copies it |
| `]` / `[` | next / previous file |
| `/` | search both sides as you type (lowercase ignores case); `Enter` keeps it, `Esc` cancels |
| `n` / `N` after a search | next / previous match; `Esc` clears the search |
| `f`, `Tab` | file list with each file's number of changes; type to filter it (words in any order), `↑`/`↓` to move, `Enter` to open |
| `c` | whole file / changes only |
| `z`, click a fold | show the lines of one fold (the first one on screen, for `z`) |
| `Z` | close every opened fold (`c` twice does too) |
| `w` | wrap long lines / scroll them sideways |
| `s` | split / unified layout (unified: removed lines above the lines that replace them, in one column) |
| `v` | select whole lines with the keyboard: `j`/`k` extend, `o` goes to the other end, `J`/`K` move the whole selection one line; then `y` copy, `a` note, `Y` change, `e` edit, `Esc` cancel |
| `m` | on moved code (purple), select where it went, or where it came from |
| `r` | on a repeated edit, list every place it is made (`Enter` goes to one) |
| `R` | mark the change reviewed (with every place of a repeated edit, or every change the selection covers), then go to the next change to review; `R` on a reviewed change takes the mark away |
| `B` | who wrote the lines the change removes, newest first (`Enter` copies the commit id) |
| `U` | select the next changed lines no test ran (needs a coverage file) |
| `t` / `T` | next / previous stop of a guided tour |
| `?` | ask the Claude session that wrote the code about the selected lines |
| `:` | select lines by number: `:42`, `:40-52`, `:o42` for the old side, `:main.rs:42` for another file (any part of its path). Folds open, and the keys of `v` work on the selection |
| click a line number | select that line; drag on the numbers or Shift-click another number for more lines. The keys of `v` work on it, so `a` adds a note on exactly those lines |
| `e` | open `$VISUAL` or `$EDITOR` at the line: the start of the selection, or else the first changed line on screen; the view reloads after the editor closes |
| click a word | highlight its uses, as whole words, on both sides; the status line counts them. Click it again, or press `Esc`, to clear |
| `i`, Ctrl-click, Alt-click | show where the clicked name (or the selected one) is defined: its lines and the comment above them. Click a name, then press `i`; or Ctrl-click or Alt-click it (some terminals keep Ctrl-click for a menu). `git grep` finds the lines that start a definition (`interface`, `type`, `class`, `struct`, `fn`, `def`, `const`, ...) followed by the name, so a common name can have more than one: `n`/`N` show the others. A name on the old side is looked up in the old commit; on the new side, in the new commit or the working tree. `Enter` goes to a definition in the diff, `e` opens it in the editor. Under the title, the box says whether the definition is in this diff (and changed: its changed line numbers are colored), and when its lines last changed, by whom, in which commit. Click a name in the box to see its definition; `Backspace` (or `b`, `Ctrl-O`) goes back |
| `<` / `>` | old side alone / new side alone, full width; the same key again shows both |
| `g` / `G` | top / end |
| mouse drag | select text on one side and copy it (OSC 52; also `pbcopy` on a local Mac); a file title copies its full path |
| `y` / `Esc` | copy the selection again / clear it |
| `y` with no selection | copy: `p` path, `a` absolute path, `f` file name, `l` path:line, `c` the change |
| `Y` | copy the current change (or the one with the selection) as a patch; with one side alone, that side's lines |
| `a` | add a note for Claude on the selected lines, or the line `e` would open. It opens a box next to the line: `Enter` saves, `Shift-Enter` starts a new line (`Alt-Enter` or `Ctrl-J` where the terminal does not send Shift-Enter), arrows move, pasted text keeps its lines, `Esc` cancels |
| `}` / `{` | next / previous note |
| `A` | list of all notes (`Enter` goes to one, `x` deletes it) |
| `x` | delete the note picked with `}` / `{` |
| `P` | in `ribbon pr`: review the pull request (comment, approve, or request changes) with the open notes as comments |
| `Ctrl-P` | while typing a note in `ribbon pr`: post it as a comment at once |
| `F` / `D` | on a code-review finding: fix it (Claude does) / dismiss it, then go to the next one; with no finding picked, go to the next one |
| `K`, `F1` | list of every key; type to filter it |
| `q` | quit (in per-file mode, git opens the next file) |
| `Q` | quit and stop git difftool's file loop |

## Notes for Claude

Select lines (or scroll to a change) and press `a` to write a note, such as "use a constant
here". Notes are kept in `.ribbon/notes.json` at the top of the repository; the `.ribbon`
folder ignores itself in git. Each note shows under its last line, and a note inside a fold
opens the fold.

Then ask Claude to handle the notes. `ribbon skill` prints a Claude Code skill that teaches it
the file: Claude makes the changes, marks each note `done`, and adds a reply. It can also add
its own notes that explain why it changed something. ribbon reads the file again every
second, so replies show at once; with `--watch`, the code changes do too.

To install the skill:

```sh
mkdir -p ~/.claude/skills/ribbon-notes && ribbon skill > ~/.claude/skills/ribbon-notes/SKILL.md
```

### Code-review findings

After a code review, Claude can put each finding on its lines with `ribbon send finding` (the
skill tells it to). A finding is a cyan note that waits for a decision. Press `F` to go to the
first one, then `F` again to have Claude fix it or `D` to dismiss it; ribbon goes on to the next
one. Then ask Claude to handle the notes: it fixes the findings you marked and replies on each.

The file uses [Hunk](https://github.com/modem-dev/hunk)'s agent-context format, so Hunk can read
it too. `--agent-context FILE` shows such a file from another tool, read-only.

## Reading a large change

- **Reviewed changes:** `R` marks a change reviewed. The mark is kept in `.ribbon/reviewed.json` by a hash of the change's lines, so after a new push the changes that are the same keep their mark and only new or changed ones show as unreviewed. Reviewed changes show dimmer, and `n`/`N` skip them. The status line counts them.
- **Removed code that is recent:** ribbon runs `git blame` on the removed lines in the background. A change that removes code someone else committed in the last 30 days (`--recent-days N`) gets a label with the commit, such as "Removes code added 9 days ago by Ana in 1a2b3c4d: fix the cascade lock". Your own recent code (git's `user.name`) gets none. `B` lists who wrote any change's removed lines.
- **Lines no test ran:** with an lcov file (`--coverage FILE`, or `coverage/lcov.info` or `lcov.info` at the top), changed lines that no test ran have their numbers on orange. `U` goes to the next ones. The status line says when the coverage file is older than the changes.
- **Ribbons:** a ribbon is faint when its change is reviewed or repeats an edit shown before, and has thick orange edges when the change adds lines no test ran or removes recent code of someone else.
- **Guided tour:** Claude can write `.ribbon/tour.json`, the stops in the order to read the change, each with a sentence (the skill tells it how). `t` goes to the next stop and selects its lines; the stop's text shows under them.
- **Questions:** select lines, press `?`, and ask. The question is a note for the Claude session that wrote the code: that session runs `ribbon wait` in the background, wakes when you ask, and answers under the lines.

## Claude controls the view

`ribbon --listen` takes commands on a local socket, `.ribbon/ribbon.sock` at the top of the
repository (or a short path under `/tmp` when that path is too long for a socket). `ribbon send`
is the client, so Claude can show you the line it talks about:

```sh
ribbon send navigate src/main.rs:120         # scroll to a line, opening its fold
ribbon send highlight src/main.rs:120-131    # mark lines (cyan line numbers) and scroll there
ribbon send clear                            # remove the mark
ribbon send reload                           # read the files and notes again
ribbon send note src/main.rs:120 "Why this changed" --rationale "..." [--author NAME]
ribbon send finding src/main.rs:120-131 "A problem" --rationale "How it fails"
ribbon send status                           # the file and line on screen, as JSON
ribbon send '{"command":"navigate","path":"src/main.rs","line":120}'
```

`--old` puts the lines on the old version; `--socket PATH` (or `RIBBON_SOCKET`) picks another
socket. Each request and reply is one line of JSON, so any program can talk to the socket. With
no ribbon listening, `note` and `finding` write `.ribbon/notes.json` directly.

## Options

- `--untracked`: also show untracked files (not ignored) as new files, when the diff compares with the working tree (not with `--cached` or two commits). Pathspecs apply to them too.
- `--ignore-imports`: compare lines without import statements (JavaScript, TypeScript, Python, Rust, Go). A file whose only changes are imports drops out.
- `--watch[=INTERVAL]`: reload when the files change, and stay on the same file and line. It checks every second (or every INTERVAL, such as `500ms` or `2s`) by asking git for the changed files and looking at their times. Works in git mode and two-path mode.
- `-U, --context N`: unchanged lines shown around each change (default 3). When a fold hides the line that starts the function (or method, or class) around the next change, that line stays visible inside the fold.
- `--layout auto|split|unified`: two sides with ribbons, or one column. `auto` (the default) is unified in terminals under 120 columns; `s` switches.
- `--wrap`: start with long lines wrapped.
- Repeated edits: when the same edit is made in many places (such as `fetch(url)` → `fetch(url, ctx)` in 30 calls, or the same import added to 10 files), the first place gets a label with the count, the other places show dimmer, and `n`/`N` skip them. `r` lists the places. Edits are the same when their removed and added words are the same, ignoring spacing; tiny edits (under 4 characters, like `1` → `2`) don't count.
- `--exclude GLOB`: leave out the files that match. `*` matches any text, `/` too, and `?` one character. A pattern matches the whole path, its end (`*.test.ts`, `package-lock.json`), or a folder in it (`generated`). Give it again for more patterns. `exclude = [...]` in the config file sets them for every ribbon, and `--no-exclude` drops them for one run.
- `--no-moved`: do not mark moved code. By default, a removed block that comes back as added lines elsewhere (in the same file or another one, with any indentation) shows in purple on both sides instead of red and green, like `git diff --color-moved`; `m` selects its other end. A block needs at least 20 letters and digits to count, so a lone `}` is not a move. `moved = false` in the config file turns it off.
- `--scroll-off N`: rows kept above a change, a match, or a note the view jumps to, and around the end of a keyboard selection (default 3).
- `--agent-context FILE`: show notes from an agent beside the diff, read-only (Hunk's agent-context JSON).
- `--listen[=SOCKET]`: take commands from `ribbon send` (see above). `listen = true` in the config file turns it on for every ribbon.
- `--graphics auto|kitty|blocks`: how to draw ribbons. `auto` asks the terminal if it shows Kitty graphics.
- `--theme NAME`: syntect theme (default `base16-ocean.dark`).
- `--name PATH`: display name, also used to pick the syntax.

## Config file

`~/.config/ribbon/config.toml` (or under `$XDG_CONFIG_HOME`) sets defaults with the long option
names. The command line wins over it.

```toml
context = 5
ignore-comments = true
layout = "split"
watch = "500ms"   # or true
scroll-off = 4
wrap = true
exclude = ["*.test.ts", "*.spec.ts"]   # files to leave out

[keys]            # a key = the key it acts as
"ctrl-d" = "pagedown"
"K" = "{"
```

Key names are one character, or `space`, `enter`, `tab`, `esc`, `backspace`, `up`, `down`, `left`,
`right`, `pageup`, `pagedown`, `home`, `end`, with `ctrl-` or `alt-` in front.

## License

MIT. See [LICENSE](LICENSE).
