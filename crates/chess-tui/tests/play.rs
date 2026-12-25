//! Playing through the keyboard: only legal moves go through.

use std::time::Instant;

use chess_core::{Color, Game, Kind, Position, parse_square};
use chess_tui::app::{App, Screen};
use ratatui::crossterm::event::{KeyCode, KeyEvent};

fn sq(name: &str) -> usize {
    parse_square(name).unwrap()
}

/// A game past its countdown, ready for moves.
fn game() -> App {
    let mut app = App::new(Instant::now());
    app.screen = Screen::Playing;
    app
}

fn press(app: &mut App, code: KeyCode) {
    app.on_key(KeyEvent::from(code), Instant::now());
}

/// Puts the cursor on `at` and presses Enter.
fn click(app: &mut App, at: &str) {
    app.cursor = sq(at);
    press(app, KeyCode::Enter);
}

/// A game just ended by fool's mate at `t0`.
fn mated(t0: Instant) -> App {
    let mut app = game();
    for uci in ["f2f3", "e7e5", "g2g4", "d8h4"] {
        assert!(app.play_uci(uci, t0));
    }
    app.tick(t0);
    app
}

#[test]
fn only_the_side_to_move_can_pick_up_a_piece() {
    let mut app = game();
    click(&mut app, "e7");
    assert_eq!(app.selected, None);
    click(&mut app, "e2");
    assert_eq!(app.selected, Some(sq("e2")));
    let mut targets: Vec<_> = app.targets().iter().map(|m| m.to).collect();
    targets.sort();
    assert_eq!(targets, vec![sq("e3"), sq("e4")]);
}

#[test]
fn an_illegal_drop_does_not_move() {
    let mut app = game();
    click(&mut app, "e2");
    click(&mut app, "e5");
    assert!(app.history.is_empty());
    assert_eq!(app.selected, None);
    assert_eq!(app.piece_at(sq("e2")).map(|p| p.kind), Some(Kind::Pawn));
}

#[test]
fn choosing_another_own_piece_switches_selection() {
    let mut app = game();
    click(&mut app, "e2");
    click(&mut app, "g1");
    assert_eq!(app.selected, Some(sq("g1")));
    click(&mut app, "f3");
    assert_eq!(app.history[0].san, "Nf3");
    assert_eq!(app.to_move(), Color::Black);
}

#[test]
fn promotion_asks_for_a_piece() {
    let mut app = game();
    app.game = Game::from_position(Position::from_fen("1n2k3/P7/8/8/8/8/8/4K3 w - - 0 1").unwrap());
    click(&mut app, "a7");
    click(&mut app, "b8");
    assert!(app.promotion.is_some(), "the picker opens");
    assert!(app.history.is_empty());
    // Esc puts the pawn back; it stays picked up.
    press(&mut app, KeyCode::Esc);
    assert!(app.promotion.is_none());
    click(&mut app, "b8");
    // White promotes at the top of the screen, so the picker runs down:
    // queen, rook, bishop, knight.
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.history[0].san, "axb8=N");
    assert_eq!(app.piece_at(sq("b8")).map(|p| p.kind), Some(Kind::Knight));
}

#[test]
fn castling_slides_the_rook_too() {
    let mut app = game();
    app.game = Game::from_position(Position::from_fen("4k3/8/8/8/8/8/8/4K2R w K - 0 1").unwrap());
    click(&mut app, "e1");
    click(&mut app, "g1");
    assert_eq!(app.history[0].san, "O-O");
    assert_eq!(app.slide.as_ref().unwrap().movers.len(), 2);
    assert_eq!(app.piece_at(sq("f1")).map(|p| p.kind), Some(Kind::Rook));
}

#[test]
fn nothing_moves_after_checkmate() {
    let mut app = game();
    for m in ["f2f3", "e7e5", "g2g4", "d8h4"] {
        assert!(app.play_uci(m, Instant::now()));
    }
    assert_eq!(app.result(), Some((Some(Color::Black), "checkmate")));
    assert_eq!(app.clock.running(), None, "clocks stop");
    click(&mut app, "a2");
    assert_eq!(app.selected, None);
}

#[test]
fn the_home_screen_counts_down_then_starts_whites_clock() {
    use chess_tui::app::{COUNTDOWN, Mode};
    use std::time::Duration;
    let t0 = Instant::now();
    let mut app = App::new(t0);
    assert_eq!(app.screen, Screen::Home);
    // VS COMPUTER opens its setup first; Esc comes back.
    assert_eq!(app.mode, Mode::PeerToPeer);
    app.on_key(KeyEvent::from(KeyCode::Down), t0);
    assert_eq!(app.mode, Mode::Computer);
    app.on_key(KeyEvent::from(KeyCode::Enter), t0);
    assert_eq!(app.screen, Screen::Setup);
    app.on_key(KeyEvent::from(KeyCode::Esc), t0);
    assert_eq!(app.screen, Screen::Home);
    app.on_key(KeyEvent::from(KeyCode::Down), t0);
    app.on_key(KeyEvent::from(KeyCode::Enter), t0);
    assert_eq!(app.screen, Screen::Countdown { go: t0 + COUNTDOWN });
    assert_eq!(app.countdown(t0), Some(3));
    assert_eq!(app.countdown(t0 + Duration::from_millis(2500)), Some(1));
    // The board waits during the countdown.
    app.cursor = sq("e2");
    app.on_key(KeyEvent::from(KeyCode::Enter), t0 + Duration::from_secs(1));
    assert_eq!(app.selected, None);
    app.tick(t0 + Duration::from_secs(2));
    assert_eq!(app.clock.running(), None);
    app.tick(t0 + Duration::from_secs(4));
    assert_eq!(app.screen, Screen::Playing);
    assert_eq!(app.clock.running(), Some(Color::White));
    assert_eq!(app.clock.remaining(Color::White, t0 + Duration::from_secs(4)), Duration::from_secs(599));
    // R goes back to the menu.
    app.on_key(KeyEvent::from(KeyCode::Char('r')), t0 + Duration::from_secs(5));
    assert_eq!(app.screen, Screen::Home);
}

fn typed(app: &mut App, s: &str) {
    for c in s.chars() {
        press(app, KeyCode::Char(c));
    }
}

#[test]
fn a_typed_piece_and_square_plays_the_move() {
    let mut app = game();
    typed(&mut app, "N");
    let found: Vec<String> = app.suggestions().into_iter().map(|s| s.san).collect();
    assert_eq!(found, ["Na3", "Nc3", "Nf3", "Nh3"]);
    typed(&mut app, "f3");
    assert_eq!(app.history[0].san, "Nf3");
    assert!(app.input.is_none());
    // Pawns go by P, and a capture can be typed with or without the x.
    typed(&mut app, "Pe5");
    typed(&mut app, "Pe4");
    typed(&mut app, "Pd5");
    typed(&mut app, "Pxd5");
    assert_eq!(app.history.last().unwrap().san, "exd5");
}

#[test]
fn a_typed_move_with_several_matches_waits_for_enter() {
    let mut app = game();
    app.game = Game::from_position(Position::from_fen("4k3/8/8/8/8/8/8/1N2KN2 w - - 0 1").unwrap());
    typed(&mut app, "Nd2");
    assert!(app.history.is_empty(), "two knights reach d2");
    let found: Vec<String> = app.suggestions().into_iter().map(|s| s.san).collect();
    assert_eq!(found, ["Nbd2", "Nfd2"]);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.history[0].san, "Nfd2");
}

#[test]
fn typed_moves_show_five_and_esc_gives_up() {
    let mut app = game();
    typed(&mut app, "P");
    assert_eq!(app.suggestions().len(), 16);
    // q types while a move is being typed, rather than quitting.
    typed(&mut app, "q");
    assert!(!app.quit);
    assert!(app.suggestions().is_empty());
    press(&mut app, KeyCode::Backspace);
    press(&mut app, KeyCode::Esc);
    assert!(app.input.is_none());
    assert!(app.history.is_empty());
}

#[test]
fn typed_promotion_and_castling() {
    let mut app = game();
    app.game = Game::from_position(Position::from_fen("4k3/P7/8/8/8/8/8/4K2R w K - 0 1").unwrap());
    typed(&mut app, "Pa8");
    assert_eq!(app.suggestions().len(), 4, "one per piece");
    typed(&mut app, "=N");
    assert_eq!(app.history[0].san, "a8=N");
    typed(&mut app, "Kd7");
    typed(&mut app, "O-O");
    assert_eq!(app.history[2].san, "O-O");
}

#[test]
fn the_end_of_a_game_offers_a_new_game_or_home() {
    use chess_tui::app::{END_PAUSE, EndChoice};
    let t0 = Instant::now();
    let later = t0 + END_PAUSE;
    let key = |app: &mut App, code: KeyCode| app.on_key(KeyEvent::from(code), later);

    // The pop-up waits a moment, so the last move is seen landing.
    let mut app = mated(t0);
    assert_eq!(app.ended_at, Some(t0));
    assert!(!app.end_popup(t0));
    assert!(app.end_popup(later));
    // Esc puts it away to look at the board, and brings it back.
    key(&mut app, KeyCode::Esc);
    assert!(!app.end_popup(later));
    key(&mut app, KeyCode::Esc);
    assert!(app.end_popup(later));
    // NEW GAME comes first: another countdown, same mode, fresh board.
    assert_eq!(app.end_choice, EndChoice::NewGame);
    key(&mut app, KeyCode::Enter);
    assert!(matches!(app.screen, Screen::Countdown { .. }));
    assert!(app.history.is_empty() && app.ended_at.is_none());

    // HOME is the other button, or `r`.
    let mut app = mated(t0);
    key(&mut app, KeyCode::Right);
    assert_eq!(app.end_choice, EndChoice::Home);
    key(&mut app, KeyCode::Enter);
    assert_eq!(app.screen, Screen::Home);
    let mut app = mated(t0);
    key(&mut app, KeyCode::Char('r'));
    assert_eq!(app.screen, Screen::Home);
}

mod mouse {
    use super::*;
    use chess_tui::layout;
    use ratatui::crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};

    /// The middle cell of a square.
    fn cell(app: &App, name: &str) -> (u16, u16) {
        let g = layout::compute(app.size.0 as i32, app.size.1 as i32).unwrap().g;
        let (x, y) = g.square_px(sq(name), app.flipped);
        ((x + g.s / 2) as u16, ((y + g.s / 2) / 2) as u16)
    }

    fn mouse(app: &mut App, kind: MouseEventKind, at: (u16, u16)) {
        let ev = MouseEvent { kind, column: at.0, row: at.1, modifiers: KeyModifiers::NONE };
        app.on_mouse(ev, Instant::now());
    }

    fn tap(app: &mut App, name: &str) {
        let at = cell(app, name);
        mouse(app, MouseEventKind::Down(MouseButton::Left), at);
        mouse(app, MouseEventKind::Up(MouseButton::Left), at);
    }

    #[test]
    fn every_cell_of_a_square_is_that_square() {
        let app = game();
        let g = layout::compute(app.size.0 as i32, app.size.1 as i32).unwrap().g;
        for s in 0..64 {
            let (x, y) = g.square_px(s, false);
            for (col, row) in [(x, y / 2), (x + g.s - 1, (y + g.s - 1) / 2)] {
                assert_eq!(g.square_at_cell(col, row, false), Some(s));
            }
        }
        assert_eq!(g.square_at_cell(g.x, g.y / 2, false), None, "the frame");
    }

    #[test]
    fn click_then_click_moves() {
        let mut app = game();
        tap(&mut app, "g1");
        assert_eq!(app.selected, Some(sq("g1")));
        tap(&mut app, "g1");
        assert_eq!(app.selected, None, "a second click puts it down");
        tap(&mut app, "g1");
        tap(&mut app, "f3");
        assert_eq!(app.history[0].san, "Nf3");
    }

    #[test]
    fn drag_and_drop_moves() {
        let mut app = game();
        let at = cell(&app, "e2");
        mouse(&mut app, MouseEventKind::Down(MouseButton::Left), at);
        let at = cell(&app, "e3");
        mouse(&mut app, MouseEventKind::Drag(MouseButton::Left), at);
        let at = cell(&app, "e4");
        mouse(&mut app, MouseEventKind::Drag(MouseButton::Left), at);
        assert!(app.drag.is_some_and(|d| d.moved));
        let at = cell(&app, "e4");
        mouse(&mut app, MouseEventKind::Up(MouseButton::Left), at);
        assert_eq!(app.history[0].san, "e4");
        assert!(app.slide.is_none(), "a dropped piece is already there");
        // An illegal drop puts the piece back.
        let at = cell(&app, "e7");
        mouse(&mut app, MouseEventKind::Down(MouseButton::Left), at);
        let at = cell(&app, "e4");
        mouse(&mut app, MouseEventKind::Up(MouseButton::Left), at);
        assert_eq!(app.history.len(), 1);
        assert_eq!(app.selected, None);
    }

    #[test]
    fn clicking_a_picker_tile_promotes() {
        let mut app = game();
        app.game = Game::from_position(Position::from_fen("1n2k3/P7/8/8/8/8/8/4K3 w - - 0 1").unwrap());
        tap(&mut app, "a7");
        tap(&mut app, "a8");
        assert!(app.promotion.is_some());
        // Queen, rook, bishop, knight down the a-file.
        tap(&mut app, "a6");
        assert_eq!(app.history[0].san, "a8=B");
    }

    #[test]
    fn the_end_pop_up_buttons_click() {
        use chess_tui::app::{END_PAUSE, EndChoice};
        use chess_tui::{layout, panel};
        let mut app = mated(Instant::now() - END_PAUSE);
        let g = layout::compute(app.size.0 as i32, app.size.1 as i32).unwrap().g;
        let cell_of = |choice| {
            let cells = (0..app.size.1 as i32).flat_map(|row| (0..app.size.0 as i32).map(move |col| (col, row)));
            cells.into_iter().find(|&(col, row)| panel::end_hit(&g, col, row) == Some(choice)).unwrap()
        };
        let (home, new_game) = (cell_of(EndChoice::Home), cell_of(EndChoice::NewGame));
        assert_eq!(home.1, new_game.1);
        assert!(home.0 > new_game.0);
        // A click on the board under the pop-up does nothing.
        let a1 = cell(&app, "a1");
        mouse(&mut app, MouseEventKind::Down(MouseButton::Left), a1);
        assert_eq!(app.screen, Screen::Playing);
        mouse(&mut app, MouseEventKind::Down(MouseButton::Left), (home.0 as u16, home.1 as u16));
        assert_eq!(app.screen, Screen::Home);
    }

    #[test]
    fn home_buttons_click() {
        use chess_tui::app::{Lobby, Mode};
        use chess_tui::panel::{HOME_W, home_origin};
        let mut app = App::new(Instant::now());
        let (x, y) = home_origin(app.size.0 as i32, app.size.1 as i32);
        // The middle of the first button, peer to peer, one above the second.
        let at = ((x + HOME_W / 2) as u16, (y + 15) as u16);
        mouse(&mut app, MouseEventKind::Down(MouseButton::Left), (at.0, at.1 - 4));
        assert_eq!(app.mode, Mode::PeerToPeer);
        assert_eq!(app.screen, Screen::Lobby);
        // Then the second lobby button: host on this network.
        mouse(&mut app, MouseEventKind::Down(MouseButton::Left), at);
        assert!(app.lobby.lan());
        // Back, and the third: join.
        app.on_key(KeyCode::Esc.into(), Instant::now());
        mouse(&mut app, MouseEventKind::Down(MouseButton::Left), (at.0, at.1 + 4));
        assert!(matches!(app.lobby, Lobby::Code { .. }));
    }
}

#[test]
fn offline_resign_and_draw() {
    let mut app = game();
    // The side to move resigns, with a second press.
    press(&mut app, KeyCode::Char('x'));
    assert!(app.result().is_none());
    press(&mut app, KeyCode::Char('x'));
    assert_eq!(app.result(), Some((Some(Color::Black), "resignation")));

    // White offers and moves; Black accepts.
    let mut app = game();
    press(&mut app, KeyCode::Char('d'));
    assert_eq!(app.draw_offer, Some(Color::White));
    click(&mut app, "e2");
    click(&mut app, "e4");
    press(&mut app, KeyCode::Char('d'));
    assert_eq!(app.result(), Some((None, "agreement")));
    click(&mut app, "e7");
    assert_eq!(app.selected, None, "nothing moves after the draw");

    // Black moves instead: the offer lapses.
    let mut app = game();
    press(&mut app, KeyCode::Char('d'));
    app.play_uci("e2e4", Instant::now());
    app.play_uci("e7e5", Instant::now());
    assert_eq!(app.draw_offer, None);
    press(&mut app, KeyCode::Char('d'));
    assert_eq!(app.draw_offer, Some(Color::White), "a fresh offer");
}

#[test]
fn auto_flip_turns_the_board_after_the_piece_lands() {
    let mut app = game();
    assert!(app.auto_flip && !app.flipped);
    let t = Instant::now();
    click(&mut app, "e2");
    click(&mut app, "e4");
    // The move stays in view while the piece slides and for a moment after.
    app.tick(t + std::time::Duration::from_millis(100));
    assert!(!app.flipped);
    app.tick(t + std::time::Duration::from_secs(2));
    assert!(app.flipped, "Black to move, so Black at the bottom");

    let t = Instant::now();
    click(&mut app, "e7");
    click(&mut app, "e5");
    app.tick(t + std::time::Duration::from_secs(2));
    assert!(!app.flipped, "White to move again");
}

#[test]
fn a_turns_auto_flip_off_and_on() {
    let mut app = game();
    press(&mut app, KeyCode::Char('a'));
    assert!(!app.auto_flip);
    let t = Instant::now();
    click(&mut app, "e2");
    click(&mut app, "e4");
    app.tick(t + std::time::Duration::from_secs(2));
    assert!(!app.flipped, "off: the board stays put");

    // Turning it back on turns the board to the side to move at once.
    press(&mut app, KeyCode::Char('a'));
    app.tick(Instant::now());
    assert!(app.auto_flip && app.flipped);
}

#[test]
fn with_auto_flip_a_new_game_starts_from_whites_side() {
    let mut app = game();
    app.flipped = true;
    press(&mut app, KeyCode::Char('r'));
    assert_eq!(app.screen, Screen::Home);
    press(&mut app, KeyCode::Enter);
    assert!(!app.flipped);
}

/// A VS COMPUTER game up to the end of its countdown, the engine ready.
fn versus(colour_presses: usize) -> (App, Instant) {
    use chess_tui::app::{COUNTDOWN, Mode};
    use chess_tui::engine::{Event, Request};
    let t0 = Instant::now();
    let mut app = App::new(t0);
    app.mode = Mode::Computer;
    app.on_key(KeyEvent::from(KeyCode::Enter), t0);
    assert_eq!(app.screen, Screen::Setup);
    assert_eq!(std::mem::take(&mut app.engine_requests), [Request::Prepare]);
    // Not ready yet: Enter waits.
    app.on_key(KeyEvent::from(KeyCode::Enter), t0);
    assert_eq!(app.screen, Screen::Setup);
    app.on_engine(Event::Progress { got: 10, total: 80 }, t0);
    app.on_engine(Event::Ready { name: "Stockfish 19".into() }, t0);
    app.on_key(KeyEvent::from(KeyCode::Char('2')), t0);
    app.on_key(KeyEvent::from(KeyCode::Down), t0);
    for _ in 0..colour_presses {
        app.on_key(KeyEvent::from(KeyCode::Right), t0);
    }
    app.on_key(KeyEvent::from(KeyCode::Enter), t0);
    assert!(matches!(app.screen, Screen::Countdown { .. }));
    let go = t0 + COUNTDOWN;
    app.tick(go);
    (app, go)
}

#[test]
fn the_computer_answers_the_players_moves() {
    use chess_tui::engine::{Event, Request};
    let (mut app, go) = versus(0);
    assert_eq!(app.versus.as_ref().unwrap().human, Color::White);
    assert_eq!(app.versus.as_ref().unwrap().level, 1);
    assert!(app.engine_requests.is_empty(), "White moves first");
    assert!(app.play_uci("e2e4", go));
    // The computer's pieces are not the player's.
    app.cursor = sq("e7");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.selected, None);
    // Asked once the piece has landed.
    let later = go + std::time::Duration::from_secs(1);
    app.tick(later);
    app.tick(later);
    let think = match std::mem::take(&mut app.engine_requests).as_slice() {
        [Request::Think(t)] => t.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(think.moves, ["e2e4"]);
    assert!(think.new_game);
    // A stale or illegal answer is not played.
    app.on_engine(Event::Move { id: think.id + 1, uci: "e7e5".into() }, later);
    assert_eq!(app.history.len(), 1);
    app.on_engine(Event::Move { id: think.id, uci: "e7e5".into() }, later);
    assert_eq!(app.history.len(), 2);
    assert_eq!(app.history[1].san, "e5");
    assert!(app.play_uci("g1f3", later));
}

#[test]
fn playing_black_the_computer_opens_and_the_board_turns() {
    use chess_tui::engine::{Event, Request};
    let (mut app, go) = versus(1);
    assert_eq!(app.versus.as_ref().unwrap().human, Color::Black);
    assert!(app.flipped);
    let id = match std::mem::take(&mut app.engine_requests).as_slice() {
        [Request::Think(t)] => t.id,
        other => panic!("{other:?}"),
    };
    assert!(!app.play_uci("e2e4", go), "not the player's pieces");
    app.on_engine(Event::Move { id, uci: "d2d4".into() }, go);
    assert!(app.play_uci("d7d5", go));
    // Leaving stops the search.
    app.on_key(KeyEvent::from(KeyCode::Char('r')), go);
    assert_eq!(app.screen, Screen::Home);
    assert!(app.engine_requests.contains(&Request::Stop));
}

#[test]
fn an_engine_failure_stops_the_game() {
    use chess_tui::engine::Event;
    let (mut app, go) = versus(0);
    app.on_engine(Event::Failed("Stockfish stopped unexpectedly".into()), go);
    assert!(app.over());
    assert!(!app.play_uci("e2e4", go));
}

#[test]
fn the_judge_rates_positions_and_moves() {
    use chess_tui::engine::{Event, Request, Score};
    use chess_tui::rating::Rating;
    let mut app = game();
    let now = Instant::now();
    // Fool's mate, played faster than the judge thinks. The scores are for
    // the side to move, as UCI has them.
    for uci in ["f2f3", "e7e5", "g2g4", "d8h4"] {
        assert!(app.play_uci(uci, now));
    }
    for (ply, (score, best)) in [(20, "e2e4"), (60, "e7e5"), (-60, "e2e4")].into_iter().enumerate() {
        app.tick(now);
        app.tick(now);
        match std::mem::take(&mut app.judge_requests).as_slice() {
            [Request::Think(t)] => assert_eq!((t.id, t.moves.len()), (ply as u64, ply), "one at a time, in order"),
            other => panic!("{other:?}"),
        }
        // A late answer about another position is dropped.
        app.on_judge(Event::Score { id: 9, line: 1, score: Score::Cp(900) });
        app.on_judge(Event::Score { id: ply as u64, line: 1, score: Score::Cp(score) });
        // The second-best line does not move the bar.
        app.on_judge(Event::Score { id: ply as u64, line: 2, score: Score::Cp(score - 10) });
        assert_eq!(app.score, Some(Score::Cp(if ply % 2 == 0 { score } else { -score })), "for White");
        app.on_judge(Event::Move { id: ply as u64, uci: best.into() });
    }
    app.tick(now);
    app.on_judge(Event::Score { id: 3, line: 1, score: Score::Mate(1) });
    app.on_judge(Event::Score { id: 3, line: 2, score: Score::Cp(150) });
    app.on_judge(Event::Move { id: 3, uci: "d8h4".into() });
    // The mate itself needs no judge.
    app.judge_requests.clear();
    app.tick(now);
    assert!(app.judge_requests.is_empty());
    let ratings: Vec<_> = app.history.iter().map(|m| m.rating).collect();
    assert_eq!(ratings, [Some(Rating::Inaccuracy), None, Some(Rating::Blunder), None], "giving mate is plain to see");
    app.tick(now);
}

#[test]
fn a_judge_failure_hides_the_bar_and_moves_on() {
    use chess_tui::engine::{Event, Score};
    let mut app = game();
    let now = Instant::now();
    app.tick(now);
    app.on_judge(Event::Score { id: 0, line: 1, score: Score::Cp(20) });
    app.on_judge(Event::Failed("gone".into()));
    assert_eq!(app.score, None);
    app.judge_requests.clear();
    assert!(app.play_uci("e2e4", now));
    app.tick(now);
    assert_eq!(app.judge_requests.len(), 1, "asked again");
}

/// Plays `uci` for whichever side is to move; the computer's moves come as
/// its engine's answers.
fn either(app: &mut App, uci: &str, now: Instant) {
    let n = app.history.len();
    if app.me() == Some(app.to_move()) {
        app.play_uci(uci, now);
    } else {
        app.versus.as_mut().unwrap().asked = Some(99);
        app.on_engine(chess_tui::engine::Event::Move { id: 99, uci: uci.into() }, now);
    }
    assert_eq!(app.history.len(), n + 1, "{uci}");
}

/// Fool's mate by the computer, over at the time returned.
fn mated_by_the_computer() -> (App, Instant) {
    let (mut app, go) = versus(0);
    for uci in ["f2f3", "e7e5", "g2g4", "d8h4"] {
        either(&mut app, uci, go);
    }
    app.tick(go);
    assert!(app.over());
    (app, go)
}

#[test]
fn undo_takes_back_a_move_and_its_time() {
    use std::time::Duration;
    let (mut app, go) = versus(0);
    let key = |app: &mut App, c: char, at: Instant| app.on_key(KeyEvent::from(KeyCode::Char(c)), at);
    key(&mut app, 'u', go);
    assert!(app.history.is_empty(), "nothing to undo");
    for (uci, secs) in [("e2e4", 5), ("e7e5", 15), ("g1f3", 35), ("b8c6", 40)] {
        either(&mut app, uci, go + Duration::from_secs(secs));
    }
    let at = go + Duration::from_secs(60);
    key(&mut app, 'u', at);
    assert_eq!((app.history.len(), app.to_move()), (2, Color::White));
    assert_eq!(app.last_move, Some((sq("e7"), sq("e5"))));
    // The times as they were when 2. Nf3 was made.
    assert_eq!(app.clock.remaining(Color::White, at), Duration::from_secs(575));
    assert_eq!(app.clock.remaining(Color::Black, at), Duration::from_secs(590));
    assert_eq!(app.clock.running(), Some(Color::White));
    // A finished game goes on, from the pop-up too.
    let (mut app, go) = mated_by_the_computer();
    let popup = go + Duration::from_secs(5);
    assert!(app.end_popup(popup));
    key(&mut app, 'u', popup);
    assert!(!app.over() && !app.end_popup(popup));
    assert_eq!(app.history.len(), 2);
    assert!(app.play_uci("d2d4", popup));
}

#[test]
fn two_players_get_no_undo_or_hint() {
    let mut app = game();
    assert!(app.play_uci("e2e4", Instant::now()));
    press(&mut app, KeyCode::Char('u'));
    press(&mut app, KeyCode::Char('?'));
    assert_eq!((app.history.len(), app.hint), (1, 0));
    // Nor after the game, though it can be stepped through.
    let t0 = Instant::now();
    let mut app = mated(t0);
    let later = t0 + std::time::Duration::from_secs(5);
    for code in [KeyCode::Char('u'), KeyCode::Esc, KeyCode::Left, KeyCode::Char('u')] {
        app.on_key(KeyEvent::from(code), later);
    }
    assert_eq!((app.history.len(), app.shown_ply(), app.over()), (4, 3, true));
}

#[test]
fn undo_against_the_computer_returns_to_the_players_turn() {
    use chess_tui::engine::{Event, Request};
    let (mut app, go) = versus(0);
    let think = |app: &mut App, at: Instant| {
        app.tick(at);
        app.engine_requests.drain(..).find_map(|r| match r { Request::Think(t) => Some(t), _ => None })
    };
    let undo = |app: &mut App, at: Instant| app.on_key(KeyEvent::from(KeyCode::Char('u')), at);
    let later = go + std::time::Duration::from_secs(1);
    // While it thinks: only the player's move comes back.
    assert!(app.play_uci("e2e4", go));
    let stale = think(&mut app, later).unwrap().id;
    undo(&mut app, later);
    assert!(app.engine_requests.contains(&Request::Stop));
    assert!(app.history.is_empty());
    app.on_engine(Event::Move { id: stale, uci: "e7e5".into() }, later);
    assert!(app.history.is_empty(), "a late answer is dropped");
    // After its reply: both moves.
    assert!(app.play_uci("d2d4", later));
    let id = think(&mut app, later + std::time::Duration::from_secs(1)).unwrap().id;
    app.on_engine(Event::Move { id, uci: "d7d5".into() }, later);
    undo(&mut app, later);
    assert_eq!((app.history.len(), app.to_move()), (0, Color::White));

    // As Black, the computer's opening move stays.
    let (mut app, go) = versus(1);
    let id = think(&mut app, go).unwrap().id;
    app.on_engine(Event::Move { id, uci: "e2e4".into() }, go);
    undo(&mut app, go);
    assert_eq!(app.history.len(), 1);
}

#[test]
fn undo_drops_the_judges_late_answer() {
    use chess_tui::engine::{Event, Request, Score, Think};
    let (mut app, now) = versus(0);
    let first = app.judge_requests.drain(..).next();
    let ask = |app: &mut App| {
        app.tick(now);
        match app.judge_requests.drain(..).next_back() { Some(Request::Think(t)) => t, other => panic!("{other:?}") }
    };
    let answer = |app: &mut App, id, cp, best: &str| {
        app.on_judge(Event::Score { id, line: 1, score: Score::Cp(cp) });
        app.on_judge(Event::Move { id, uci: best.into() });
    };
    let Some(Request::Think(Think { id, .. })) = first else { panic!() };
    answer(&mut app, id, 20, "e2e4");
    assert!(app.play_uci("g2g4", now));
    let stale = ask(&mut app).id;
    press(&mut app, KeyCode::Char('u'));
    assert_eq!(app.score, Some(Score::Cp(20)));
    assert!(app.play_uci("e2e4", now));
    let think = ask(&mut app);
    assert_eq!(think.moves, ["e2e4"]);
    answer(&mut app, stale, 900, "d7d5");
    assert_eq!(app.score, Some(Score::Cp(20)));
    answer(&mut app, think.id, -25, "e7e5");
    assert_eq!(app.score, Some(Score::Cp(25)));
    assert_eq!(app.history[0].rating, None);
}

#[test]
fn a_hint_shows_the_piece_and_then_the_square() {
    use chess_tui::engine::Event;
    let (mut app, go) = versus(0);
    press(&mut app, KeyCode::Char('?'));
    assert!(app.hint_squares().is_empty());
    assert_eq!(app.hint_line().unwrap(), "looking for a hint…");
    app.on_judge(Event::Move { id: 0, uci: "g1f3".into() });
    assert_eq!(app.hint_squares(), [sq("g1")]);
    assert!(app.hint_line().unwrap().contains("knight on g1"));
    press(&mut app, KeyCode::Char('?'));
    assert_eq!(app.hint_squares(), [sq("g1"), sq("f3")]);
    assert_eq!(app.hint_line().unwrap(), "hint: Nf3");
    either(&mut app, "e2e4", go);
    assert_eq!(app.hint_line(), None, "the hint was for the last position");
    press(&mut app, KeyCode::Char('?'));
    assert_eq!(app.hint, 0, "not on the computer's turn");
    either(&mut app, "e7e5", go);
    // Without an answer it says so.
    for _ in 0..2 {
        app.tick(go);
        app.on_judge(Event::Failed("gone".into()));
    }
    press(&mut app, KeyCode::Char('?'));
    assert!(app.hint_line().unwrap().contains("no hint"));
}

#[test]
fn a_finished_game_can_be_stepped_through_and_resumed() {
    use chess_tui::app::Judged;
    let (mut app, t0) = mated_by_the_computer();
    app.judged = ["e2e4", "e7e5", "d2d4", "d8h4", ""].map(|b| Judged { score: None, second: None, best: b.into() }).into();
    let later = t0 + std::time::Duration::from_secs(5);
    let key = |app: &mut App, code| app.on_key(KeyEvent::from(code), later);
    key(&mut app, KeyCode::Esc);
    key(&mut app, KeyCode::Right);
    assert_eq!(app.shown_ply(), 4, "already at the end");
    assert_eq!(app.review_line().unwrap(), "the best move");
    key(&mut app, KeyCode::Left);
    assert_eq!(app.shown_ply(), 3);
    assert_eq!(app.piece_at(sq("d8")).unwrap().kind, Kind::Queen);
    assert_eq!(app.last_move, Some((sq("g2"), sq("g4"))));
    assert_eq!(app.review_line().unwrap(), "best was d4");
    key(&mut app, KeyCode::Up);
    key(&mut app, KeyCode::Left);
    assert_eq!((app.shown_ply(), app.last_move, app.review_line()), (0, None, None));
    key(&mut app, KeyCode::Right);
    key(&mut app, KeyCode::Right);
    assert_eq!(app.history.len(), 4, "looking changes nothing");
    // Play on from before 2. g4.
    key(&mut app, KeyCode::Char('u'));
    assert_eq!((app.history.len(), app.over(), app.review), (2, false, None));
    assert!(app.play_uci("d2d4", later));
}

#[test]
fn the_settings_panel_changes_pieces_and_auto_flip() {
    use chess_tui::app::Preference;
    use chess_tui::terminal::Pixels;
    use ratatui::crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
    // From the home screen and in a game alike.
    for mut app in [App::new(Instant::now()), game()] {
        press(&mut app, KeyCode::Char('g'));
        assert_eq!(app.pixels, Pixels::Half, "g does nothing now");
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.settings, Some(Preference::Pieces));
        press(&mut app, KeyCode::Right);
        assert_eq!(app.pixels, Pixels::Octant);
        press(&mut app, KeyCode::Left);
        assert_eq!(app.pixels, Pixels::Half);
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Enter);
        assert!(!app.auto_flip);
        // A click on the value's right half steps it on.
        let (cols, rows) = app.size;
        let at = (0..rows).flat_map(|r| (0..cols).rev().map(move |c| (c, r)));
        let (column, row) = at.into_iter().find(|&(c, r)| chess_tui::panel::settings_hit(&app, c as i32, r as i32).is_some()).unwrap();
        let click = MouseEvent { kind: MouseEventKind::Down(MouseButton::Left), column, row, modifiers: KeyModifiers::NONE };
        app.on_mouse(click, Instant::now());
        assert_eq!((app.settings, app.pixels), (Some(Preference::Pieces), Pixels::Octant));
        let screen = app.screen;
        press(&mut app, KeyCode::Esc);
        assert_eq!((app.settings, app.screen), (None, screen));
        assert!(app.history.is_empty() && app.selected.is_none());
    }
}

#[test]
fn settings_wait_in_front_of_the_result() {
    let t0 = Instant::now();
    let mut app = mated(t0);
    let later = t0 + std::time::Duration::from_secs(5);
    app.on_key(KeyEvent::from(KeyCode::Char('s')), later);
    assert!(app.settings.is_some() && !app.end_popup(later));
    app.on_key(KeyEvent::from(KeyCode::Esc), later);
    assert!(app.end_popup(later));
}

#[test]
fn a_game_against_the_computer_can_have_no_time_limit() {
    use chess_tui::app::{COUNTDOWN, Mode};
    use chess_tui::clock::DEFAULT_PRESET;
    use chess_tui::engine::{Event, Request};
    use std::time::Duration;
    let t0 = Instant::now();
    let mut app = App::new(t0);
    app.mode = Mode::Computer;
    let key = |app: &mut App, code, at| app.on_key(KeyEvent::from(code), at);
    key(&mut app, KeyCode::Enter, t0);
    app.on_engine(Event::Ready { name: "Stockfish 19".into() }, t0);
    // It follows the last preset, and wraps round to the first.
    for _ in DEFAULT_PRESET..8 {
        key(&mut app, KeyCode::Char('t'), t0);
    }
    assert!(!app.setup.untimed);
    key(&mut app, KeyCode::Char('t'), t0);
    assert!(app.setup.untimed);
    key(&mut app, KeyCode::Right, t0);
    assert_eq!((app.setup.untimed, app.clock.preset), (false, 0));
    key(&mut app, KeyCode::Left, t0);
    key(&mut app, KeyCode::Char('8'), t0);
    key(&mut app, KeyCode::Enter, t0);
    app.tick(t0 + COUNTDOWN);
    // Days later White has not lost on time, and undo works as ever.
    let later = t0 + Duration::from_secs(3 * 24 * 3600);
    app.tick(later);
    assert!(!app.over());
    assert!(app.play_uci("e2e4", later));
    app.engine_requests.clear();
    app.tick(later + Duration::from_secs(1));
    match app.engine_requests.as_slice() {
        [Request::Think(t)] => assert_eq!(t.go(), "go wtime 300000 btime 300000 winc 0 binc 0"),
        other => panic!("{other:?}"),
    }
    key(&mut app, KeyCode::Char('u'), later);
    assert!(app.history.is_empty() && !app.over());
    // Other modes stay timed; the choice is kept for the next game here.
    key(&mut app, KeyCode::Char('r'), later);
    assert!(!app.clock.untimed && app.setup.untimed);
}
