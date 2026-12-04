//! The four lanes, and what each is set to when nothing has been picked.
//!
//! The same defaults are spelled in dotfiles' readers: DEFAULT_FONTS and the
//! default palette in wezterm/wezterm.lua, DEFAULT_UI and DEFAULT_EDITOR in
//! nvim's external/theme.lua, and the icon set in all three readers. This
//! crate stands alone, so it cannot read them from there. dotfiles' CI holds
//! the colorscheme constants to its own (the step that compares them with the
//! pinned `tui/theme`); the fonts are still kept in step by hand, which is
//! affordable because disagreeing is harmless: the readers ignore keys they do
//! not know and fall back to their own defaults for keys they do not get.

use crate::conf::{self, Conf};

pub const LANES: [&str; 4] = ["shell", "nvim.ui", "nvim.editor", "claude"];

/// The lanes that have colors of their own. `claude` is not one: a Claude pane
/// is a terminal pane, and wezterm colors a window, not a pane.
pub const COLOR_LANES: [&str; 3] = ["shell", "nvim.ui", "nvim.editor"];

/// The terminal's palette when `shell.colors` is not set.
pub const DEFAULT_PALETTE: &str = "rose-pine";

/// nvim's ui colorscheme when `nvim.ui.colors` is not set.
pub const DEFAULT_UI_SCHEME: &str = "dracula";

/// nvim's editor colorscheme when neither `nvim.editor.colors` nor
/// `nvim.ui.colors` is set. A ui scheme that IS set is followed instead, so
/// one pick still moves both lanes.
pub const DEFAULT_EDITOR_SCHEME: &str = "onedark";

pub fn covers(lane: &str) -> &'static str {
    match lane {
        "shell" => "the shell — any pane that is not nvim or Claude",
        // Named for the whole of nvim's chrome, not for oil. Oil is the most
        // visible thing it draws; it is also telescope, the statusline, the
        // gutter and every float, because it is the window's base font while
        // nvim holds focus.
        "nvim.ui" => "nvim's chrome — oil, telescope, statusline, gutter",
        "nvim.editor" => "the file you are editing in nvim",
        _ => "Claude Code panes (pinned)",
    }
}

pub fn default_for(lane: &str) -> &'static str {
    if lane == "nvim.editor" {
        "JetBrainsMono Nerd Font"
    } else {
        "0xProto Nerd Font"
    }
}

pub fn state_path() -> std::path::PathBuf {
    conf::path()
}

/// Each lane's font, in `LANES` order.
pub fn fonts_of(conf: &Conf) -> Vec<(String, String)> {
    LANES
        .iter()
        .map(|lane| {
            let family = conf
                .get(&format!("{lane}.font"))
                .cloned()
                .unwrap_or_else(|| default_for(lane).into());
            ((*lane).to_string(), family)
        })
        .collect()
}

pub fn read() -> Vec<(String, String)> {
    fonts_of(&conf::load())
}

/// Write the four fonts, and leave everything else in the file as it is.
pub fn write(state: &[(String, String)]) -> std::io::Result<()> {
    let keys: Vec<String> = state
        .iter()
        .map(|(lane, _)| format!("{lane}.font"))
        .collect();
    let changes: Vec<(&str, Option<&str>)> = keys
        .iter()
        .zip(state)
        .map(|(key, (_, family))| (key.as_str(), Some(family.as_str())))
        .collect();
    conf::update(&changes).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::{default_for, fonts_of, LANES};
    use crate::conf::merged;

    #[test]
    fn a_lane_nothing_names_gets_its_default() {
        let fonts = fonts_of(&merged("nvim.ui.font = Hack\nshell.colors = dracula\n", ""));
        let lanes: Vec<&str> = fonts.iter().map(|(lane, _)| lane.as_str()).collect();
        assert_eq!(lanes, LANES);
        assert_eq!(fonts[1].1, "Hack");
        assert_eq!(fonts[0].1, default_for("shell"));
        assert_eq!(fonts[2].1, default_for("nvim.editor"));
    }
}
