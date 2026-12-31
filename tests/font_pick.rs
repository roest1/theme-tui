//! A pick on the Fonts tab, from the key to the file.
//!
//! A test binary of its own because it points HOME, the config directory and
//! PATH somewhere else, and those belong to the whole process.

use std::fs;
use std::os::unix::fs::PermissionsExt;

use theme::FontScreen;
use tui_core::{nav::Action, Screen};

/// `enter` on the family `name` under the lane at `row`, which is opened first.
fn pick(screen: &mut FontScreen, row: usize, name: &str) {
    screen.on_action(Action::Open, row);
    let at = screen
        .rows()
        .iter()
        .position(|r| r.label == name)
        .expect("the family is listed");
    screen.on_action(Action::Activate, at);
}

/// The screen used to write all four lanes from what it read when it opened.
/// One pick then set three lanes nobody had touched, and put back what another
/// window or an editor had changed since.
#[test]
fn a_font_pick_writes_its_own_lane_and_no_other() {
    let home = std::env::temp_dir().join(format!("theme-font-pick-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    let conf = home.join("config/dotfiles/theme.conf");
    fs::create_dir_all(conf.parent().unwrap()).expect("scratch dir");
    // A machine with one font, so the test does not depend on which it runs on.
    let fc_list = home.join("fc-list");
    fs::write(&fc_list, "#!/bin/sh\necho 'Test Mono'\n").expect("fc-list");
    fs::set_permissions(&fc_list, fs::Permissions::from_mode(0o755)).expect("chmod");
    std::env::set_var("HOME", &home);
    std::env::set_var("XDG_CONFIG_HOME", home.join("config"));
    std::env::set_var("PATH", &home);

    fs::write(&conf, "claude.font = Hack\n").expect("seed");
    let mut screen = FontScreen::new();
    // Changed elsewhere while the screen is open.
    fs::write(&conf, "claude.font = Iosevka\n").expect("seed");
    pick(&mut screen, 0, "Test Mono");

    let written = fs::read_to_string(&conf).expect("read");
    assert_eq!(written, "claude.font = Iosevka\nshell.font = Test Mono\n");
    let claude = screen.rows().pop().expect("the last lane");
    assert_eq!(claude.detail.as_deref(), Some("Iosevka"), "and says so");
    let _ = fs::remove_dir_all(&home);
}
