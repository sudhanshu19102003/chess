//! What the terminal can draw, worked out once at startup: how fine the
//! pieces can be, and whether it has 24-bit colour. The terminal is asked for
//! its name and colours where it can be (`ask`), since the answer also comes
//! through SSH; environment variables fill the gaps. No terminal can say
//! whether it has a character, so `pixels` holds a table of the ones known to
//! draw them without the font's help.

/// How finely the pieces are drawn, by the characters used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pixels {
    /// 1x2 pixels a cell; every terminal has these.
    Half,
    /// 2x3 pixels a cell (Unicode 13).
    Sextant,
    /// 2x4 pixels a cell (Unicode 16), which shows the sprites exactly.
    Octant,
}

impl Pixels {
    /// The next one down, then round to the finest.
    pub fn next(self) -> Pixels {
        match self {
            Pixels::Octant => Pixels::Sextant,
            Pixels::Sextant => Pixels::Half,
            Pixels::Half => Pixels::Octant,
        }
    }

    /// As the settings panel calls it.
    pub fn name(self) -> &'static str {
        match self {
            Pixels::Octant => "finest (octants)",
            Pixels::Sextant => "fine (sextants)",
            Pixels::Half => "simple (half blocks)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caps {
    pub pixels: Pixels,
    pub truecolor: bool,
}

/// Works out what the terminal can do. Call it in raw mode, before anything
/// else reads the keyboard. `CHESS_PIXELS=octant|sextant|half` and
/// `CHESS_COLORS=256|truecolor` override.
pub fn detect() -> Caps {
    decide(&env, &reply())
}

/// What `detect` saw and chose, with samples to look at, for bug reports
/// (`--terminal`). Also needs raw mode.
pub fn report() -> String {
    const VARIABLES: [&str; 12] = [
        "TERM", "TERM_PROGRAM", "TERM_PROGRAM_VERSION", "COLORTERM", "VTE_VERSION", "KONSOLE_VERSION", "WT_SESSION",
        "TMUX", "HERDR_ENV", "HC_TERMINAL_ID", "CHESS_PIXELS", "CHESS_COLORS",
    ];
    let reply = reply();
    let caps = decide(&env, &reply);
    let mut out = format!("chess-tui {} on {}\n", env!("CARGO_PKG_VERSION"), std::env::consts::OS);
    out += &format!("chose: {:?} pieces, {} colours\n", caps.pixels, if caps.truecolor { "24-bit" } else { "256" });
    out += &format!("answer: {reply:?}\n");
    for name in VARIABLES {
        if let Some(value) = env(name) {
            // These only matter by being set, and TMUX holds a path.
            let value = if matches!(name, "TMUX" | "WT_SESSION" | "HERDR_ENV" | "HC_TERMINAL_ID") { "set" } else { &value };
            out += &format!("{name}={value}\n");
        }
    }
    let octants: String = [4, 29, 77, 116, 179, 238].map(|i| crate::octant::OCTANTS[i]).iter().collect();
    let sextants: String = [1, 13, 27, 38, 52, 62].map(crate::octant::sextant).iter().collect();
    out + &format!("Octant:  {octants}\nSextant: {sextants}\nHalf:    ▄▀▄▀▄▀\nWhich of these three show boxes or question marks?\n")
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn reply() -> String {
    let reply = if skip_asking(&env) { Vec::new() } else { ask() };
    String::from_utf8_lossy(&reply).into_owned()
}

/// Terminal.app before macOS 26 prints parts of the questions as text, and
/// the Linux console and dumb terminals don't answer.
fn skip_asking(env: &dyn Fn(&str) -> Option<String>) -> bool {
    env("TERM_PROGRAM").as_deref() == Some("Apple_Terminal")
        || matches!(env("TERM").as_deref(), None | Some("linux" | "dumb"))
}

/// The colour set and read back to see whether the terminal keeps all 24 bits.
const QUESTIONS: &[u8] = b"\x1b[>0q\x1b[48;2;1;2;3m\x1bP$qm\x1b\\\x1b[0m\x1b[c";

/// Sends the questions and returns everything up to the answer to the last,
/// which practically every terminal knows, so there is rarely any waiting.
#[cfg(unix)]
fn ask() -> Vec<u8> {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    use std::io::{IsTerminal, Write};
    use std::time::{Duration, Instant};

    let (stdin, mut stdout) = (std::io::stdin(), std::io::stdout());
    let mut reply = Vec::new();
    if !stdin.is_terminal() || !stdout.is_terminal() {
        return reply;
    }
    if stdout.write_all(QUESTIONS).and_then(|_| stdout.flush()).is_err() {
        return reply;
    }
    // Long enough for a slow SSH link: an answer arriving later would be
    // taken for typing.
    let end = Instant::now() + Duration::from_secs(1);
    while !answered(&reply) {
        let left = end.saturating_duration_since(Instant::now());
        let timeout = Timespec { tv_sec: left.as_secs() as _, tv_nsec: left.subsec_nanos() as _ };
        let mut fds = [PollFd::new(&stdin, PollFlags::IN)];
        if !matches!(poll(&mut fds, Some(&timeout)), Ok(n) if n > 0) {
            break;
        }
        // Read past std's buffer, or it could keep keys from crossterm.
        let mut buf = [0u8; 256];
        match rustix::io::read(&stdin, &mut buf) {
            Ok(n) if n > 0 => reply.extend_from_slice(&buf[..n]),
            _ => break,
        }
    }
    reply
}

/// Windows consoles hand answers over as key presses, and Windows Terminal
/// doesn't give its name anyway; there the environment has to do.
#[cfg(not(unix))]
fn ask() -> Vec<u8> {
    _ = QUESTIONS;
    Vec::new()
}

/// Whether the answer to the last question, `ESC [ ? ... c`, is in.
#[cfg_attr(not(unix), allow(dead_code))]
fn answered(reply: &[u8]) -> bool {
    reply.windows(3).enumerate().any(|(i, w)| {
        w == b"\x1b[?" && reply[i + 3..].iter().find(|b| !b.is_ascii_digit() && **b != b';') == Some(&b'c')
    })
}

/// The text of the reply's first device control string starting with `intro`.
fn dcs<'a>(reply: &'a str, intro: &str) -> Option<&'a str> {
    let start = reply.find(&format!("\x1bP{intro}"))? + 2 + intro.len();
    let text = &reply[start..];
    Some(&text[..text.find(['\x1b', '\x07'])?])
}

fn decide(env: &dyn Fn(&str) -> Option<String>, reply: &str) -> Caps {
    // Lower case, with the version after the first space or bracket:
    // `kitty(0.40.1)`, `ghostty 1.2.0`.
    let full = if multiplexed(env) {
        String::new()
    } else {
        dcs(reply, ">|").map(str::to_lowercase).or_else(|| from_env(env)).unwrap_or_default()
    };
    let (name, version) = full.split_once(['(', ' ']).unwrap_or((&full, ""));
    let version: Vec<u32> = version.split(|c: char| !c.is_ascii_digit()).map_while(|n| n.parse().ok()).collect();

    // `1$r0;48:2::1:2:3m`, with colons or semicolons.
    let kept = dcs(reply, "1$r").is_some_and(|s| s.replace(':', ";").trim_end_matches('m').ends_with(";1;2;3"));
    let truecolor = match env("CHESS_COLORS").as_deref() {
        Some("256") => false,
        Some("truecolor") => true,
        _ => {
            cfg!(windows)
                || kept
                || matches!(env("COLORTERM").as_deref(), Some("truecolor" | "24bit"))
                || match name {
                    "apple_terminal" => version >= vec![470],
                    "alacritty" | "foot" | "ghostty" | "iterm.app" | "iterm2" | "kitty" | "konsole" | "rio" | "vscode"
                    | "vte" | "wezterm" | "windows" | "xterm.js" | "zed" => true,
                    _ => false,
                }
        }
    };
    let pixels = match env("CHESS_PIXELS").as_deref() {
        Some("octant") => Pixels::Octant,
        Some("sextant") => Pixels::Sextant,
        Some("half") => Pixels::Half,
        // Other programs use Ghostty's engine and answer with its name, but
        // draw the text themselves. The real one sets its own `TERM`.
        _ if name == "ghostty" && env("TERM").as_deref() != Some("xterm-ghostty") => Pixels::Half,
        _ => pixels(name, &version),
    };
    Caps { pixels, truecolor }
}

/// The finest characters each terminal draws itself, from its changelog or
/// source (December 2026). Anything unknown gets half blocks: a missing
/// character shows as a box, which is far worse than a blocky piece.
fn pixels(name: &str, version: &[u32]) -> Pixels {
    // The first version with each kind.
    let (sextant, octant): (&[u32], Option<&[u32]>) = match name {
        "ghostty" => (&[], Some(&[])),
        "kitty" => (&[], Some(&[0, 40])),
        "foot" => (&[], Some(&[1, 20])),
        "vte" => (&[], Some(&[7800])),
        "rio" => (&[0, 2, 13], Some(&[0, 2, 13])),
        // Nightly builds only, so far; versions are dates.
        "wezterm" => (&[], Some(&[20250209])),
        "konsole" => (&[22, 4], None),
        "alacritty" => (&[], None),
        "xterm.js" => (&[6, 1], None),
        // Cursor says `vscode` too, with its own numbers: 3.24 has them, and
        // nothing is known of 2.x.
        "vscode" if version.first() == Some(&2) => return Pixels::Half,
        "vscode" => (&[1, 108], None),
        "zed" => (&[1, 14], None),
        // Built in since 1.25; before that they come from its default font.
        "windows" => (&[], None),
        _ => return Pixels::Half,
    };
    if octant.is_some_and(|v| version >= v) {
        Pixels::Octant
    } else if version >= sextant {
        Pixels::Sextant
    } else {
        Pixels::Half
    }
}

/// Whether another program sits between the game and the window: tmux,
/// screen or Herdr. It answers for itself (Herdr as Ghostty), and the other
/// variables may be a past terminal's, so what draws the text is unknown.
fn multiplexed(env: &dyn Fn(&str) -> Option<String>) -> bool {
    let term = env("TERM").unwrap_or_default();
    ["TMUX", "HERDR_ENV", "HC_TERMINAL_ID"].iter().any(|name| env(name).is_some())
        || term.starts_with("tmux")
        || term.starts_with("screen")
}

/// `name version` for terminals that don't answer.
fn from_env(env: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let term = env("TERM").unwrap_or_default();
    // `TERM` first: it comes through SSH, and unlike the rest it is never
    // left over from the terminal this one was started from.
    for name in ["alacritty", "foot", "ghostty", "kitty", "rio", "wezterm"] {
        if term.trim_start_matches("xterm-").split('-').next() == Some(name) {
            return Some(name.into());
        }
    }
    if let Some(program) = env("TERM_PROGRAM") {
        return Some(format!("{program} {}", env("TERM_PROGRAM_VERSION").unwrap_or_default()).to_lowercase());
    }
    if let Some(version) = env("VTE_VERSION") {
        return Some(format!("vte {version}"));
    }
    if let Some(v) = env("KONSOLE_VERSION").and_then(|v| v.parse::<u32>().ok()) {
        // 220401 is 22.04.1.
        return Some(format!("konsole {}.{}", v / 10000, v / 100 % 100));
    }
    env("WT_SESSION").map(|_| "windows terminal".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use Pixels::*;

    fn caps(vars: &[(&str, &str)], reply: &str) -> (Pixels, bool) {
        let env = |name: &str| vars.iter().find(|v| v.0 == name).map(|v| v.1.to_string());
        let c = decide(&env, reply);
        (c.pixels, c.truecolor)
    }

    #[test]
    fn terminals_that_answer() {
        for (name, want) in [
            ("kitty(0.40.0)", Octant),
            ("kitty(0.39.1)", Sextant),
            ("foot(1.20.0)", Octant),
            ("foot(1.16.2)", Sextant),
            ("VTE(7600)", Sextant),
            ("VTE(8203)", Octant),
            ("WezTerm 20240203-110809-5046fc22", Sextant),
            ("WezTerm 20260117-154428-05343b38", Octant),
            ("Konsole 24.12.3", Sextant),
            ("Konsole 21.12.3", Half),
            ("xterm.js(6.1.0-beta.337)", Sextant),
            ("xterm.js(5.5.0)", Half),
            ("tmux 3.5a", Half),
            ("XTerm(390)", Half),
        ] {
            let reply = format!("\x1bP>|{name}\x1b\\\x1bP1$r0m\x1b\\\x1b[?62;4c");
            assert_eq!(caps(&[], &reply).0, want, "{name}");
            // The answer beats variables left by a terminal further out.
            assert_eq!(caps(&[("TERM_PROGRAM", "ghostty")], &reply).0, want, "{name}");
        }
    }

    #[test]
    fn only_the_real_ghostty_gets_octants() {
        let reply = "\x1bP>|ghostty 1.3.2-dev\x1b\\\x1bP1$r0;48:2::1:2:3m\x1b\\\x1b[?62;22c";
        assert_eq!(caps(&[("TERM", "xterm-ghostty")], reply), (Octant, true));
        // Herdr, then the same over SSH, without its variables.
        assert_eq!(caps(&[("TERM", "xterm-256color"), ("HC_TERMINAL_ID", "1")], reply), (Half, true));
        assert_eq!(caps(&[("TERM", "xterm-256color")], reply), (Half, true));
        assert_eq!(caps(&[("TERM", "xterm-ghostty"), ("HERDR_ENV", "1")], reply), (Half, true));
    }

    #[cfg(not(windows))]
    #[test]
    fn colours_survive_ssh() {
        // Nothing in the environment: the colour read back decides.
        for sgr in ["0;48:2:1:2:3", "0;48:2::1:2:3", "0;48;2;1;2;3"] {
            assert!(caps(&[], &format!("\x1bP1$r{sgr}m\x1b\\\x1b[?1c")).1, "{sgr}");
        }
        for reply in ["", "\x1b[?1c", "\x1bP1$r0m\x1b\\", "\x1bP1$r0;48;5;16m\x1b\\", "\x1bP0$r\x1b\\"] {
            assert!(!caps(&[("TERM", "xterm-256color")], reply).1, "{reply:?}");
        }
        assert!(caps(&[("COLORTERM", "truecolor")], "").1);
        assert!(caps(&[("TERM", "alacritty")], "").1);
        assert!(!caps(&[("COLORTERM", "truecolor"), ("CHESS_COLORS", "256")], "").1);
    }

    #[test]
    fn terminals_that_do_not_answer() {
        for (vars, want) in [
            (&[("TERM", "alacritty")][..], Sextant),
            (&[("TERM", "xterm-kitty")], Sextant),
            (&[("WT_SESSION", "x")], Sextant),
            (&[("TERM_PROGRAM", "vscode"), ("TERM_PROGRAM_VERSION", "1.151.1")], Sextant),
            (&[("TERM_PROGRAM", "vscode"), ("TERM_PROGRAM_VERSION", "1.107.0")], Half),
            (&[("TERM_PROGRAM", "vscode"), ("TERM_PROGRAM_VERSION", "3.24.18")], Sextant),
            (&[("TERM_PROGRAM", "vscode"), ("TERM_PROGRAM_VERSION", "2.4.0")], Half),
            (&[("TERM_PROGRAM", "zed"), ("TERM_PROGRAM_VERSION", "1.14.2")], Sextant),
            (&[("TERM_PROGRAM", "iTerm.app"), ("TERM_PROGRAM_VERSION", "3.6")], Half),
            (&[("VTE_VERSION", "7802")], Octant),
            (&[("KONSOLE_VERSION", "220401")], Sextant),
            (&[("KONSOLE_VERSION", "211203")], Half),
            (&[("TERM", "tmux-256color"), ("VTE_VERSION", "7802")], Half),
            (&[("TERM", "xterm-256color")], Half),
            (&[("CHESS_PIXELS", "octant")], Octant),
            (&[("TERM_PROGRAM", "ghostty"), ("CHESS_PIXELS", "sextant")], Sextant),
        ] {
            assert_eq!(caps(vars, "").0, want, "{vars:?}");
        }
    }

    #[cfg(not(windows))]
    #[test]
    fn terminal_app_has_full_colour_since_macos_26() {
        let app = |v| caps(&[("TERM_PROGRAM", "Apple_Terminal"), ("TERM_PROGRAM_VERSION", v)], "");
        assert_eq!(app("470.2"), (Half, true));
        assert_eq!(app("466"), (Half, false));
    }

    #[test]
    fn the_last_answer_ends_the_wait() {
        assert!(answered(b"\x1bP>|foot(1.20.0)\x1b\\\x1b[?62;4;22c"));
        assert!(answered(b"q\x1b[?6c"));
        assert!(!answered(b"\x1bP>|foot(1.20.0)\x1b\\\x1b[?62;4"));
        assert!(!answered(b""));
    }
}
