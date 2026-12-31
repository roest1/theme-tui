//! `~/.config/dotfiles/theme.conf`: the one file every pick is written to.
//!
//! Keyed by lane, then by what is being set:
//!
//! ```text
//! shell.font         = 0xProto Nerd Font
//! shell.colors       = dracula
//! nvim.editor.colors = onedark
//! ```
//!
//! Two programs read it. wezterm.lua takes the fonts and the terminal's own
//! colors, and nvim's `external/theme.lua` takes the nvim colors. Each skips a
//! line it cannot read and ignores a key it does not know, and this file keeps
//! its half of that bargain: a key it does not know is WRITTEN BACK, so a
//! reader can gain one before the picker learns to set it.
//!
//! Two screens write it, the fonts and the colors, each holding only its own
//! picks. So a write is never "this is the file now": it reads the file, sets
//! what changed and writes the result. See [`update`].
//!
//! People write in it too, and so does dotfiles, which lists the keys nobody has
//! set on lines that start with `##`. So a write changes the lines of the keys
//! it sets and leaves every other line where it is. See [`edited`].

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::fonts;
use crate::lanes::LANES;

/// Every key in the file and what it is set to.
pub type Conf = BTreeMap<String, String>;

/// The keys this program sets, in the order the file lists them. Anything else
/// in the file follows, sorted.
const KEYS: [&str; 11] = [
    "shell.font",
    "shell.colors",
    "shell.opacity",
    "nvim.ui.font",
    "nvim.ui.colors",
    "nvim.ui.transparent",
    "nvim.editor.font",
    "nvim.editor.colors",
    "nvim.editor.transparent",
    "claude.font",
    "icons",
];

pub fn path() -> PathBuf {
    fonts::xdg("XDG_CONFIG_HOME", ".config")
        .join("dotfiles")
        .join("theme.conf")
}

/// Where the fonts were kept until they moved in here, keyed by the bare lane.
fn old_fonts_path() -> PathBuf {
    fonts::wezterm_dir().join("fonts.conf")
}

/// The `key = value` lines of a file, in order.
///
/// The same rule as the Lua readers' pattern, `^%s*([%a_][%w_.]*)%s*=%s*(.-)%s*$`
/// with an empty value refused: what this accepts and what they accept has to
/// be one set of lines, or a pick could be written that a reader then skips.
pub fn parse(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let (key, value) = line.split_once('=')?;
            let (key, value) = (key.trim(), value.trim());
            let mut chars = key.chars();
            let head = chars.next()?;
            let named = (head.is_ascii_alphabetic() || head == '_')
                && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.');
            (named && !value.is_empty()).then(|| (key.to_string(), value.to_string()))
        })
        .collect()
}

/// One `Conf` from the file and the two spellings that came before it.
///
/// `old_fonts` is `fonts.conf`, where `shell = Family` meant the font: it
/// becomes `shell.font`, underneath anything the file itself says.
///
/// A bare `nvim.ui = scheme` in the file is from the week it was nvim's
/// alone, when the only thing to set was a colorscheme: it becomes
/// `nvim.ui.colors`, underneath a `nvim.ui.colors` line. Both are folded in
/// here, so the first write puts everything in the one spelling.
pub fn merged(theme: &str, old_fonts: &str) -> Conf {
    let mut conf = Conf::new();
    for (lane, family) in parse(old_fonts) {
        if LANES.contains(&lane.as_str()) {
            conf.insert(format!("{lane}.font"), family);
        }
    }
    // The bare keys first, so a line in the new spelling lands on top of one
    // wherever in the file it is.
    let theirs = parse(theme);
    let bare = |key: &str| key == "nvim.ui" || key == "nvim.editor";
    for (key, value) in theirs.iter().filter(|(key, _)| bare(key)) {
        conf.insert(format!("{key}.colors"), value.clone());
    }
    for (key, value) in theirs.into_iter().filter(|(key, _)| !bare(key)) {
        conf.insert(key, value);
    }
    conf
}

pub fn load() -> Conf {
    merged(
        &fs::read_to_string(path()).unwrap_or_default(),
        &fs::read_to_string(old_fonts_path()).unwrap_or_default(),
    )
}

/// The file's text for `conf`, when there is no file yet.
fn render(conf: &Conf) -> String {
    let mut body = String::from(
        "# Written by `theme`. Machine-local: not in git, not linked, not in\n\
         # deps.conf — same footing as ~/.bash_local.\n\
         # Read by wezterm/wezterm.lua and nvim/lua/external/theme.lua. Delete this\n\
         # file to get the defaults.\n",
    );
    let known = KEYS
        .iter()
        .filter_map(|key| Some((*key, conf.get(*key)?.as_str())));
    let other = conf
        .iter()
        .filter(|(key, _)| !KEYS.contains(&key.as_str()))
        .map(|(key, value)| (key.as_str(), value.as_str()));
    for (key, value) in known.chain(other) {
        body.push_str(&format!("{key} = {value}\n"));
    }
    body
}

/// `text` with its keys set to `conf` and everything else in it kept.
///
/// A key `conf` does not have loses its line, and so does a second line for one
/// key: the readers take the last, which is the value `conf` holds. A `##` line
/// that shows the default of a key that is set goes too, or the file would say
/// two things about it.
fn edited(text: &str, conf: &Conf) -> String {
    let mut left = conf.clone();
    let mut body = String::new();
    for line in text.lines() {
        if let Some((key, _)) = parse(line).first() {
            if let Some(value) = left.remove(key) {
                body.push_str(&format!("{key} = {value}\n"));
            }
            continue;
        }
        let listed = line.trim_start().strip_prefix("##").map(parse);
        if listed.is_some_and(|l| l.first().is_some_and(|(key, _)| conf.contains_key(key))) {
            continue;
        }
        body.push_str(line);
        body.push('\n');
    }
    // Keys with no line yet go at the end, in the order `render` gives them.
    for line in render(&left).lines().filter(|l| !l.starts_with('#')) {
        body.push_str(line);
        body.push('\n');
    }
    body
}

/// Set (`Some`) or take out (`None`) each key, and write the file.
///
/// Read, changed and written in one go, because the other screen may have
/// written since this one last looked.
///
/// Truncate-and-write, deliberately, NOT write-to-temp-and-rename. wezterm
/// watches this path via add_to_config_reload_watch_list, and an atomic rename
/// swaps the inode out from under that watch: the repaint may simply never
/// happen. Rewriting in place keeps the inode the watcher is holding. The
/// torn-write window that buys back is harmless: both readers take the file a
/// line at a time and skip anything malformed, and nvim waits for the writes
/// to stop before it reads.
///
/// The fonts' old file goes once the new one is written. Left behind, it would
/// be read underneath by wezterm, and `theme reset` would fall back to it and
/// not to the defaults.
pub fn update(changes: &[(&str, Option<&str>)]) -> io::Result<Conf> {
    let mut conf = load();
    for (key, value) in changes {
        match value {
            Some(value) => conf.insert((*key).to_string(), (*value).to_string()),
            None => conf.remove(*key),
        };
    }
    let path = path();
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let text = match fs::read_to_string(&path) {
        Ok(text) => edited(&text, &conf),
        Err(e) if e.kind() == io::ErrorKind::NotFound => render(&conf),
        // Unreadable is not empty: writing over it would lose what it holds.
        Err(e) => return Err(e),
    };
    write_whole(&path, &text)?;
    let _ = fs::remove_file(old_fonts_path());
    Ok(conf)
}

/// Put `text` in `path`, in place, with a copy beside it until all of it is in.
///
/// In place means emptied first, so a disk that fills up right then would take
/// every pick with it. The copy in `theme.conf.new` is written before that: if
/// it does not fit, the file is never touched. One that is already there is from
/// a write that broke off, and may be the only whole copy, so it is not written
/// over. dotfiles' lib/machine.sh writes this file by the same rule.
fn write_whole(path: &Path, text: &str) -> io::Result<()> {
    let mut copy = path.as_os_str().to_owned();
    copy.push(".new");
    let copy = PathBuf::from(copy);
    if copy.exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!(
                "{} is left from a write that broke off; keep the better of the two, then delete it",
                copy.display()
            ),
        ));
    }
    // Asked before the copy is made. Found out after, a read-only file would
    // leave a copy behind, and that would refuse every later write as well.
    match fs::OpenOptions::new().write(true).open(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    if let Err(e) = fs::write(&copy, text) {
        let _ = fs::remove_file(&copy);
        return Err(e);
    }
    fs::write(path, text)?;
    fs::remove_file(&copy)
}

/// Back to what the readers ship: every key this program sets taken out, in
/// either spelling. Everything else in the file stays, as it does for a pick.
///
/// Not by removing the file. wezterm watches the file itself, so with it gone
/// the next pick makes one that nothing watches, and does not repaint.
pub fn reset() -> io::Result<()> {
    let path = path();
    match fs::read(&path) {
        Ok(bytes) => {
            // Lossy, so that a file with a bad byte in it, which no pick will
            // write to, can still be reset.
            let text = String::from_utf8_lossy(&bytes);
            let mut conf = merged(&text, "");
            conf.retain(|key, _| !KEYS.contains(&key.as_str()));
            write_whole(&path, &edited(&text, &conf))?;
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    match fs::remove_file(old_fonts_path()) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::{edited, merged, parse, render, write_whole};
    use std::fs;

    fn pairs(text: &str) -> Vec<(String, String)> {
        parse(text)
    }

    /// The Lua readers skip these lines, so the writer must not count them.
    #[test]
    fn only_a_line_the_readers_take_is_a_pick() {
        let got = pairs(
            "# a comment = not a key\n\
             shell.font = 0xProto Nerd Font\n\
             \x20 nvim.ui.colors=dracula  \n\
             empty.value =\n\
             9lives = no\n\
             has space = no\n\
             a-dash = no\n\
             no equals sign\n\
             _private = yes\n\
             eq = a = b\n",
        );
        assert_eq!(
            got,
            [
                ("shell.font", "0xProto Nerd Font"),
                ("nvim.ui.colors", "dracula"),
                ("_private", "yes"),
                ("eq", "a = b"),
            ]
            .map(|(k, v)| (k.to_string(), v.to_string()))
        );
    }

    #[test]
    fn the_fonts_old_file_moves_in_underneath() {
        let conf = merged(
            "shell.font = Hack\n",
            "shell = Fira Code\nnvim.editor = Iosevka\nnot.a.lane = X\n",
        );
        assert_eq!(conf["shell.font"], "Hack", "the new file wins");
        assert_eq!(conf["nvim.editor.font"], "Iosevka");
        assert!(!conf.contains_key("not.a.lane.font"));
        assert!(!conf.contains_key("nvim.editor"), "the bare key is gone");
    }

    /// In theme.conf a bare `nvim.ui` was a colorscheme, never a font.
    #[test]
    fn a_bare_nvim_lane_in_the_file_is_its_colorscheme() {
        let conf = merged("nvim.ui = dracula\nnvim.editor = onedark\n", "");
        assert_eq!(conf["nvim.ui.colors"], "dracula");
        assert_eq!(conf["nvim.editor.colors"], "onedark");
        assert!(!conf.contains_key("nvim.ui") && !conf.contains_key("nvim.ui.font"));

        let both = merged("nvim.ui.colors = onedark\nnvim.ui = dracula\n", "");
        assert_eq!(both["nvim.ui.colors"], "onedark", "the new key wins");
    }

    /// A key a reader gained before this program learned to set it.
    #[test]
    fn a_key_nobody_here_knows_is_written_back() {
        let conf = merged(
            "cursor.shape = bar\nclaude.font = Hack\nshell.colors = dracula\nshell.font = Hack\n",
            "",
        );
        let text = render(&conf);
        let lines: Vec<&str> = text.lines().filter(|l| !l.starts_with('#')).collect();
        assert_eq!(
            lines,
            [
                "shell.font = Hack",
                "shell.colors = dracula",
                "claude.font = Hack",
                "cursor.shape = bar",
            ]
        );
        assert_eq!(merged(&text, ""), conf, "and it reads back as written");
    }

    /// dotfiles lists the unset keys on `##` lines, and people leave notes.
    #[test]
    fn a_pick_changes_its_own_line_and_keeps_the_rest() {
        let text = "## dotfiles' header\n\
                    ##   shell.colors = rose-pine\n\
                    ##   icons = material\n\
                    \n\
                    # tried Hack, too wide\n\
                    claude.font = Hack\n\
                    shell.font = Iosevka\n\
                    cursor.shape = bar\n";
        let mut conf = merged(text, "");
        conf.insert("claude.font".into(), "Fira Code".into());
        conf.insert("shell.colors".into(), "dracula".into());
        conf.remove("shell.font");
        assert_eq!(
            edited(text, &conf),
            "## dotfiles' header\n\
             ##   icons = material\n\
             \n\
             # tried Hack, too wide\n\
             claude.font = Fira Code\n\
             cursor.shape = bar\n\
             shell.colors = dracula\n"
        );
    }

    /// The readers take the last line of a key, and the bare spelling moves.
    #[test]
    fn a_write_leaves_one_line_for_each_key() {
        let text = "shell.font = Hack\nnvim.ui = dracula\nshell.font = Iosevka\n";
        let conf = merged(text, "");
        assert_eq!(
            edited(text, &conf),
            "shell.font = Iosevka\nnvim.ui.colors = dracula\n"
        );
    }

    /// A write that cannot finish must leave the picks somewhere.
    #[test]
    fn a_write_never_leaves_the_picks_in_neither_file() {
        let dir = std::env::temp_dir().join("theme-conf-write");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch dir");
        let (path, copy) = (dir.join("theme.conf"), dir.join("theme.conf.new"));
        let read = |p| fs::read_to_string(p).expect("read");

        write_whole(&path, "icons = nerd\n").expect("write");
        assert_eq!(read(&path), "icons = nerd\n");
        assert!(!copy.exists(), "the copy goes once the file is whole");

        fs::write(&copy, "from a write that broke off\n").expect("seed");
        assert!(write_whole(&path, "icons = material\n").is_err());
        assert_eq!(read(&path), "icons = nerd\n");
        assert_eq!(read(&copy), "from a write that broke off\n");
    }
}
