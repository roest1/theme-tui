//! `theme` — pick the colors and the font for each of wezterm's lanes, and the
//! icon set.
//!
//! A library plus a thin binary. dotfiles' `dots` console pushed these screens
//! too, until it was deleted on 2026-12-15; what the split still buys is that
//! everything but argument handling can be tested.

pub mod browse;
pub mod colors;
pub mod conf;
pub mod fetch;
pub mod fonts;
pub mod icons;
pub mod lanes;
pub mod render;
pub mod schemes;
pub mod show;
pub mod theme;

mod picker;

// Re-exported at the crate ROOT because that is where they already lived when
// this was one file. Keeping the paths identical is what made the split a
// move rather than a rewrite.
pub use colors::ColorScreen;
pub use icons::IconScreen;
pub use picker::{specimen, FontScreen, Preview};

/// Everything there is to set, as tabs: a lane's colors, a lane's font, and
/// the icons the whole terminal draws.
///
/// Tabs and not one tree, because they are siblings: the same terminal, asked
/// a different question. This is what `theme` runs, so another
/// thing to set is a tab added here and nowhere else.
///
/// Themes first: it is the tab the command is named for, and the one that
/// opens. It is called Themes on screen and `colors` everywhere else (the
/// module, the keys in the file), because what it sets per lane is a color
/// theme and what the file records is that lane's colors.
pub fn screen() -> tui_core::Host {
    tui_core::Host::new(
        None,
        vec![
            (
                "\u{1f3a8} Themes".into(),
                Box::new(ColorScreen::new()) as Box<dyn tui_core::Screen>,
            ),
            ("\u{1f524} Fonts".into(), Box::new(FontScreen::new())),
            ("\u{1f4c1} Icons".into(), Box::new(IconScreen::new())),
        ],
    )
}
