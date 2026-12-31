//! The command line, run as a process. The picker itself needs a terminal and
//! is not started here; what is checked is which arguments get that far.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn theme(arg: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_theme"))
        .arg(arg)
        .output()
        .expect("the theme binary runs")
}

/// `theme fonts` used to open the picker on its first tab, as if it had been
/// understood.
#[test]
fn an_argument_that_is_not_a_command_is_refused() {
    for arg in ["fonts", "icons", "themes", "--show"] {
        let out = theme(arg);
        assert_eq!(out.status.code(), Some(2), "{arg}");
        assert!(out.stdout.is_empty(), "{arg} drew something");
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(said.contains(arg), "{arg} is not named in: {said}");
    }
}

/// `theme reset icons` used to reset everything: the second word was not read.
#[test]
fn a_command_with_something_after_it_is_refused() {
    let home = std::env::temp_dir().join(format!("theme-extra-{}", std::process::id()));
    let conf = home.join("dotfiles/theme.conf");
    let picks = "shell.font = Iosevka\nicons = nerd\n";
    std::fs::create_dir_all(conf.parent().unwrap()).expect("scratch dir");
    std::fs::write(&conf, picks).expect("seed");
    for args in [["reset", "icons"], ["reset", "--help"], ["show", "shell"]] {
        let out = Command::new(env!("CARGO_BIN_EXE_theme"))
            .args(args)
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", &home)
            .output()
            .expect("the theme binary runs");
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?} did something");
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(said.contains(args[1]), "{args:?} is not named in: {said}");
        let now = std::fs::read_to_string(&conf).ok();
        assert_eq!(now.as_deref(), Some(picks), "{args:?}");
    }
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn help_is_still_a_command() {
    for arg in ["-h", "--help"] {
        let out = theme(arg);
        assert_eq!(out.status.code(), Some(0), "{arg}");
        assert!(String::from_utf8_lossy(&out.stdout).contains("theme reset"));
    }
}

/// `theme reset`, on a machine whose home is `home`.
fn reset(home: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_theme"))
        .arg("reset")
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .output()
        .expect("the theme binary runs")
}

/// An empty home of the test's own, and where its theme.conf goes.
fn scratch(name: &str) -> (PathBuf, PathBuf) {
    let home = std::env::temp_dir().join(format!("theme-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    let conf = home.join("config/dotfiles/theme.conf");
    fs::create_dir_all(conf.parent().unwrap()).expect("scratch dir");
    (home, conf)
}

/// It used to delete the file. wezterm watches the file itself, so the next
/// pick made a new one that nothing was watching and did not repaint, and
/// whatever a person had written in it was gone.
#[test]
fn a_reset_takes_out_the_picks_and_nothing_else() {
    use std::os::unix::fs::MetadataExt;
    let (home, conf) = scratch("reset");
    let inode = || fs::metadata(&conf).map(|m| m.ino()).ok();
    fs::write(
        &conf,
        "# tried Hack, too wide\nshell.font = Iosevka\nnvim.ui = dracula\n\
         icons = nerd\ncursor.shape = bar\n",
    )
    .expect("seed");
    let old_fonts = home.join("config/wezterm/fonts.conf");
    fs::create_dir_all(old_fonts.parent().unwrap()).expect("scratch dir");
    fs::write(&old_fonts, "shell = Hack\n").expect("seed");
    let was = inode();

    assert_eq!(reset(&home).status.code(), Some(0));
    assert_eq!(inode(), was, "the file wezterm is watching");
    assert_eq!(
        fs::read_to_string(&conf).expect("read"),
        "# tried Hack, too wide\ncursor.shape = bar\n"
    );
    assert!(!old_fonts.exists(), "wezterm would fall back to it");
    let _ = fs::remove_dir_all(&home);
}

/// No pick is written to a file that is not UTF-8, so a reset is the way out.
#[test]
fn a_file_with_a_bad_byte_in_it_can_be_reset() {
    let (home, conf) = scratch("reset-bad-byte");
    fs::write(&conf, b"# caf\xe9\nicons = nerd\n").expect("seed");
    assert_eq!(reset(&home).status.code(), Some(0));
    assert_eq!(fs::read_to_string(&conf).expect("read"), "# caf\u{fffd}\n");
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn a_reset_with_nothing_picked_is_fine() {
    let (home, conf) = scratch("reset-nothing");
    assert_eq!(reset(&home).status.code(), Some(0));
    assert!(!conf.exists(), "and writes no file");
    let _ = fs::remove_dir_all(&home);
}

/// It said the picks were reset whether or not they were.
#[test]
fn a_reset_that_could_not_be_done_says_so() {
    let (home, conf) = scratch("reset-fails");
    // Not a file, so it can be neither read nor removed as one.
    fs::create_dir(&conf).expect("seed");
    let out = reset(&home);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty(), "claimed a reset");
    assert!(String::from_utf8_lossy(&out.stderr).contains("could not reset"));
    let _ = fs::remove_dir_all(&home);
}

/// The copy the write makes first used to stay, and refused every later pick
/// and reset too, after the file could be written again.
#[test]
fn a_read_only_file_is_refused_and_can_be_reset_later() {
    let (home, conf) = scratch("reset-read-only");
    let writable = |yes: bool| {
        let mut mode = fs::metadata(&conf).expect("stat").permissions();
        mode.set_readonly(!yes);
        fs::set_permissions(&conf, mode).expect("chmod");
    };
    fs::write(&conf, "icons = nerd\n").expect("seed");
    writable(false);
    assert_eq!(reset(&home).status.code(), Some(1));
    assert_eq!(fs::read_to_string(&conf).expect("read"), "icons = nerd\n");

    writable(true);
    assert_eq!(reset(&home).status.code(), Some(0));
    assert_eq!(fs::read_to_string(&conf).expect("read"), "");
    let _ = fs::remove_dir_all(&home);
}
