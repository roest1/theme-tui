//! The command line, run as a process. The picker itself needs a terminal and
//! is not started here; what is checked is which arguments get that far.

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

#[test]
fn help_is_still_a_command() {
    for arg in ["-h", "--help"] {
        let out = theme(arg);
        assert_eq!(out.status.code(), Some(0), "{arg}");
        assert!(String::from_utf8_lossy(&out.stdout).contains("theme reset"));
    }
}
