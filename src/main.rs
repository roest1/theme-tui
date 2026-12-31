//! The `theme` binary — a thin entry point.
//!
//! Everything of substance is in the library beside this. What is left here is argument handling and the one process-level concern below.

use theme::{conf, show};
use tui_core::app;

fn main() -> std::io::Result<()> {
    // Rust ignores SIGPIPE and turns the resulting write error into a PANIC, so
    // `theme show | head` printed a backtrace instead of stopping. Every
    // other command-line tool on the machine dies quietly there; restoring the
    // default handler is what makes this one behave the same.
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }

    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut words = args.iter().map(String::as_str);
    let (command, extra) = (words.next(), words.next());
    // Refused before anything runs: `theme reset icons` reads as a reset of the
    // icons, and doing the whole reset instead cannot be undone.
    if let (Some(known @ ("show" | "reset" | "-h" | "--help")), Some(extra)) = (command, extra) {
        eprintln!("theme: {known} takes nothing after it: {extra}");
        std::process::exit(2);
    }

    match command {
        Some("show") => {
            // Exits non-zero when a lane names a family this machine does not
            // have. status_fonts (lib/status.sh) counts drift on that and on
            // nothing else here -- see the note on the exit code in show.rs.
            std::process::exit(show::run());
        }
        Some("reset") => {
            if let Err(e) = conf::reset() {
                eprintln!("theme: could not reset: {e}");
                std::process::exit(1);
            }
            println!("Themes, fonts and icons reset to the defaults wezterm.lua and nvim ship");
        }
        Some("-h" | "--help") => {
            println!("theme          pick the colors and the font for each of wezterm's lanes,");
            println!("               and the icon set files are drawn with");
            println!("theme show     what is set now, and whether wezterm honors it");
            println!("theme reset    back to the defaults wezterm.lua and nvim ship");
            println!();
            println!("Themes, Fonts and Icons are tabs: k off the top row reaches them.");
            println!("Browsing Google's fonts is inside the picker: open a lane,");
            println!("then the last row under it. The screen explains its own keys.");
            println!();
            println!("in the picker: j/k move · h/l close/open · gg/G ends");
            println!("               ctrl-d/u page · enter set · q quit");
        }
        // Anything else is refused. It used to open the picker, so `theme fonts`
        // looked like a way to reach the Fonts tab and landed on the first one:
        // a mistyped command that is accepted teaches the wrong command.
        Some(other) => {
            eprintln!("theme: no such command: {other}");
            eprintln!("theme takes show, reset or --help, and opens the picker with none of them");
            std::process::exit(2);
        }
        None => {
            app::run(Box::new(theme::screen()))?;
        }
    }
    Ok(())
}
