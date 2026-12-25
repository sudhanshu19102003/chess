use std::time::{Duration, Instant};

use chess_net::connect::Servers;
use chess_tui::{app::App, engine::{self, Engine}, net::Net, render::Renderer};
use ratatui::crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event},
    execute, queue, terminal,
};

/// Redraw interval; drives the clock, the cursor pulse and piece slides.
const FRAME: Duration = Duration::from_millis(33);

const USAGE: &str = "\
usage: chess-tui [--server HOST[:PORT]] [--relay HOST[:PORT]] [--force-relay]

  --server   rendezvous server for peer-to-peer games: $CHESS_RENDEZVOUS,
             or play.chess.thesudhanshu.dev; port 7777
  --relay    relay: $CHESS_RELAY, or the server's host on port 443
  --force-relay  skip the direct connection (both players must pass it)
  --terminal print what the game sees of this terminal, for bug reports
  --version  print the version and licence";

/// The GPL's "appropriate legal notice", shown by `--version`.
const NOTICE: &str = "\
Copyright (C) 2026 Sudhanshu Suryawanshi
License GPL-3.0-or-later <https://www.gnu.org/licenses/gpl.html>
This is free software: you are free to change and redistribute it.
There is NO WARRANTY, to the extent permitted by law.
Source: https://github.com/sudhanshu19102003/chess";

fn main() -> std::io::Result<()> {
    let mut servers = Servers::from_env();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--server" => servers.rendezvous = args.next().unwrap_or_default(),
            "--relay" => servers.relay = args.next(),
            "--force-relay" => servers.force_relay = true,
            "--version" | "-V" => {
                println!("chess-tui {}\n{NOTICE}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "--terminal" => {
                terminal::enable_raw_mode()?;
                let report = chess_tui::terminal::report();
                terminal::disable_raw_mode()?;
                print!("{report}");
                return Ok(());
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(());
            }
            _ => {
                eprintln!("{USAGE}");
                std::process::exit(2);
            }
        }
    }

    let mut app = App::new(Instant::now());
    app.server = servers.rendezvous.clone();
    let mut net = Net::new(servers)?;
    let mut engine = Engine::new();
    let mut judge = Engine::new();
    let mut terminal = ratatui::init();
    let caps = chess_tui::terminal::detect();
    app.pixels = caps.pixels;
    // Taking the mouse also stops the terminal selecting text on a click or
    // drag. Give it back on a panic too, or the shell fills with mouse codes.
    execute!(std::io::stdout(), EnableMouseCapture)?;
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        _ = execute!(std::io::stdout(), DisableMouseCapture);
        hook(info);
    }));
    if let Ok(size) = terminal::size() {
        app.size = size;
    }
    let mut renderer = Renderer::new(caps.truecolor);
    let result = (|| {
        while !app.quit {
            for event in net.poll() {
                app.on_net(event, Instant::now());
            }
            for event in engine.poll() {
                app.on_engine(event, Instant::now());
            }
            for event in judge.poll() {
                app.on_judge(event);
            }
            let now = Instant::now();
            app.tick(now);
            for request in std::mem::take(&mut app.judge_requests) {
                // Only VS COMPUTER downloads Stockfish; without it, no bar.
                if engine::installed().is_some() {
                    judge.request(request);
                } else {
                    app.on_judge(engine::Event::Failed("Stockfish is not installed".into()));
                }
            }
            for request in app.requests.drain(..) {
                net.request(request);
            }
            for request in app.engine_requests.drain(..) {
                engine.request(request);
            }
            // Shown in one go by terminals that can, so no half-drawn frames.
            queue!(std::io::stdout(), terminal::BeginSynchronizedUpdate)?;
            let drawn = terminal.draw(|f| renderer.draw(f, &app, now)).map(|_| ());
            execute!(std::io::stdout(), terminal::EndSynchronizedUpdate)?;
            drawn?;
            if event::poll(FRAME)? {
                match event::read()? {
                    Event::Key(key) => app.on_key(key, Instant::now()),
                    Event::Mouse(mouse) => app.on_mouse(mouse, Instant::now()),
                    Event::Resize(cols, rows) => app.size = (cols, rows),
                    _ => {}
                }
            }
            for request in app.requests.drain(..) {
                net.request(request);
            }
            for request in app.engine_requests.drain(..) {
                engine.request(request);
            }
            if let Some(text) = app.clipboard.take() {
                app.copied = Some((Instant::now(), chess_tui::clipboard::copy(&text)));
            }
        }
        Ok(())
    })();
    drop((engine, judge));
    _ = execute!(std::io::stdout(), DisableMouseCapture);
    ratatui::restore();
    result
}
