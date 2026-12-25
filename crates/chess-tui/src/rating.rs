//! Marks for remarkable moves, in the manner of chess.com: by how much of
//! the mover's winning chances a move gave away, `!!` for a sound
//! sacrifice and `!` for the only good move.

use chess_core::{Kind, Move, Position, Square};

use crate::canvas::{Rgb, rgb};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rating {
    Brilliant,
    Great,
    Inaccuracy,
    Mistake,
    Blunder,
}

impl Rating {
    pub fn symbol(self) -> &'static str {
        match self {
            Rating::Brilliant => "!!",
            Rating::Great => "!",
            Rating::Inaccuracy => "?!",
            Rating::Mistake => "?",
            Rating::Blunder => "??",
        }
    }

    pub fn colour(self) -> Rgb {
        match self {
            Rating::Brilliant => rgb(0.15, 0.80, 0.76),
            Rating::Great => rgb(0.48, 0.68, 1.0),
            Rating::Inaccuracy => rgb(0.96, 0.80, 0.30),
            Rating::Mistake => rgb(1.0, 0.58, 0.25),
            Rating::Blunder => rgb(0.98, 0.32, 0.30),
        }
    }
}

/// Rates `mv`, played in `before`, from the mover's winning chances (0 to 1):
/// `was` before it, `now` after it, and `other` with the best move besides it,
/// if known. `best`: it was the engine's own choice. `replies`: it takes the
/// piece the opponent just moved.
pub fn rate(before: &Position, mv: Move, best: bool, replies: bool, was: f32, now: f32, other: Option<f32>) -> Option<Rating> {
    // A forced move is nobody's fault, or merit.
    if before.legal_moves().len() < 2 {
        return None;
    }
    let lost = if best { 0.0 } else { was - now };
    match lost {
        l if l >= 0.20 => return Some(Rating::Blunder),
        l if l >= 0.10 => return Some(Rating::Mistake),
        l if l >= 0.05 => return Some(Rating::Inaccuracy),
        l if l > 0.02 => return None,
        _ => {}
    }
    // Not when winning easily without it, nor in a position still bad after.
    if now >= 0.5 && other.is_none_or(|o| o < 0.95) && sacrifices(before, mv) {
        return Some(Rating::Brilliant);
    }
    // The only good move, unless it is plain to see: taking back, taking
    // what hangs, or giving mate.
    let only = best && other.is_some_and(|o| was - o >= 0.10);
    let mates = before.play(mv).is_some_and(|p| p.in_check() && p.legal_moves().is_empty());
    (only && !replies && !mates && exchange(before, mv.to) == 0).then_some(Rating::Great)
}

/// Whether `mv` lets the opponent win a piece (or the exchange) that was not
/// already hanging, for less than it is worth (a knight for two pawns, say).
fn sacrifices(before: &Position, mv: Move) -> bool {
    let Some(after) = before.play(mv) else { return false };
    if mv.promotion.is_some() {
        return false;
    }
    let gained = before.captured(mv).map_or(0, |(p, _)| p.kind.value());
    // The same position with the opponent to move, to see what already hung.
    // There is none when the mover was in check.
    let fen = before.fen();
    let mut f: Vec<&str> = fen.split(' ').collect();
    f[1] = if f[1] == "w" { "b" } else { "w" };
    f[3] = "-";
    let passed = Position::from_fen(&f.join(" ")).ok();
    (0..64).any(|sq| {
        let own = after.piece_at(sq).is_some_and(|p| p.color == before.turn() && !matches!(p.kind, Kind::Pawn | Kind::King));
        let was_at = if sq == mv.to { mv.from } else { sq };
        own && exchange(&after, sq) > gained && passed.as_ref().is_none_or(|p| exchange(p, was_at) == 0)
    })
}

/// What the side to move wins by taking on `sq`, each side taking with its
/// cheapest piece and stopping when that is better. A king can only take
/// last, so its value of 0 does no harm.
fn exchange(pos: &Position, sq: Square) -> i32 {
    let value = |sq| pos.piece_at(sq).map_or(0, |p| p.kind.value());
    let takes = pos.legal_moves().into_iter().filter(|m| m.to == sq && pos.piece_at(sq).is_some());
    let Some(next) = takes.min_by_key(|m| value(m.from)).and_then(|m| pos.play(m)) else { return 0 };
    (value(sq) - exchange(&next, sq)).max(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(moves: &str, uci: &str) -> (Position, Move) {
        let pos = moves.split_whitespace().fold(Position::starting(), |p, m| p.play(Move::parse_uci(m).unwrap()).expect(m));
        (pos, Move::parse_uci(uci).unwrap())
    }

    #[test]
    fn chances_given_away() {
        let (pos, mv) = after("", "g2g4");
        let lose = |l: f32| rate(&pos, mv, false, false, 0.6, 0.6 - l, Some(0.6));
        assert_eq!(lose(0.03), None);
        assert_eq!(lose(0.07), Some(Rating::Inaccuracy));
        assert_eq!(lose(0.15), Some(Rating::Mistake));
        assert_eq!(lose(0.3), Some(Rating::Blunder));
        // The engine's own choice is never marked down.
        assert_eq!(rate(&pos, mv, true, false, 0.6, 0.3, None), None);
    }

    #[test]
    fn the_only_good_move_is_great() {
        let (pos, mv) = after("", "g1f3");
        let great = |best, replies, other| rate(&pos, mv, best, replies, 0.6, 0.6, other) == Some(Rating::Great);
        assert!(great(true, false, Some(0.45)));
        assert!(!great(true, false, Some(0.55)), "another move is as good");
        assert!(!great(true, true, Some(0.45)), "taking back");
        assert!(!great(false, false, Some(0.6)) && !great(true, false, None));
        // Taking a hanging queen is no feat.
        let (pos, mv) = after("e2e4 e7e5 g1f3 d8h4", "f3h4");
        assert_eq!(rate(&pos, mv, true, false, 0.6, 0.6, Some(0.45)), None);
    }

    #[test]
    fn sound_sacrifices_are_brilliant() {
        // Légal's mate: the knight takes on e5 and leaves the queen to the bishop.
        let (pos, mv) = after("e2e4 e7e5 g1f3 d7d6 f1c4 c8g4 b1c3 g7g6", "f3e5");
        assert_eq!(rate(&pos, mv, true, false, 0.8, 0.8, Some(0.6)), Some(Rating::Brilliant));
        assert_eq!(rate(&pos, mv, true, false, 0.99, 0.99, Some(0.97)), None, "winning anyway");
        assert_eq!(rate(&pos, mv, false, false, 0.8, 0.4, Some(0.8)), Some(Rating::Blunder), "unsound");
        // Morphy's queen sacrifice at the Opera.
        let opera = "e2e4 e7e5 g1f3 d7d6 d2d4 c8g4 d4e5 g4f3 d1f3 d6e5 f1c4 g8f6 f3b3 d8e7 b1c3 c7c6 c1g5 b7b5 c3b5 c6b5 \
            c4b5 b8d7 e1c1 a8d8 d1d7 d8d7 h1d1 e7e6 b5d7 f6d7";
        let (pos, mv) = after(opera, "b3b8");
        assert_eq!(rate(&pos, mv, true, false, 1.0, 1.0, Some(0.6)), Some(Rating::Brilliant));
        let (pos, mv) = after("e2e4 e7e5 g1f3 d7d6 d2d4 c8g4 d4e5 g4f3 d1f3 d6e5 f1c4 g8f6 f3b3 d8e7 b1c3 c7c6 c1g5 b7b5", "c3b5");
        assert!(sacrifices(&pos, mv), "a knight for two pawns");
        // An even trade, a retreat and a quiet move give nothing up.
        let ruy = "e2e4 e7e5 g1f3 b8c6 f1b5 a7a6";
        for quiet in ["b5c6", "b5a4", "e1g1"] {
            let (pos, mv) = after(ruy, quiet);
            assert!(!sacrifices(&pos, mv), "{quiet}");
        }
    }
}
