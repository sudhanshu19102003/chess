# chess-tui

Chess in the terminal, peer to peer. Both players' programs check
every move themselves; a small server only introduces them and never sees the
game. Written in Rust, with pixel-art pieces, chess clocks and a retro look.

![A game in progress](docs/screenshot.png)

> **Status:** a hobby project; v0.1.0 is out. Offline play is complete.
> Online play works out of the box: the public server at
> `play.chess.thesudhanshu.dev` is live (see
> [Playing online](#playing-online)). It runs no relay, so a game whose direct
> connection fails cannot be played until you point both sides at one.

## Contents

- [Install](#install)
- [Play](#play)
- [Playing online](#playing-online)
- [Fair play online](#fair-play-online)
- [How it works](#how-it-works)
- [Development](#development)
- [Credits](#credits)

## Install

### One command

```sh
curl -fsSL https://chess.thesudhanshu.dev/install.sh | sh
```

On Windows 10 or 11, in PowerShell:

```powershell
irm https://chess.thesudhanshu.dev/install.ps1 | iex
```

`install.sh` runs on Linux (x86_64 and aarch64, any distribution: the
binaries are static) and macOS (Intel and Apple silicon). What it does:

- Detects the OS and CPU with `uname` (and spots a shell running under
  Rosetta on Apple silicon).
- Downloads `SHA256SUMS` and checks its ed25519 signature against the release
  key written into the script, using `ssh-keygen -Y verify` (OpenSSH 8.1 or
  newer, already on macOS and most Linux systems). Then it checks the
  archive's SHA-256 against that signed list. Anything that fails is refused.
  HTTPS protects the script itself; the signature protects the download.
- Installs `chess-tui` to `~/.local/bin` (no sudo) and tells you if that
  folder is not on your `PATH`. Running it again updates.

`install.ps1` does the same on Windows (x86_64 and ARM64; Windows PowerShell
5.1 or PowerShell 7). It checks the signature with the `ssh-keygen` from
Windows' OpenSSH Client, which Windows 10 and 11 install by default (if it is
missing: Settings > System > Optional features > OpenSSH Client). It
installs `chess-tui.exe` to `%LOCALAPPDATA%\Programs\chess` without
administrator rights and adds that folder to your user `PATH`
(`$env:CHESS_NO_MODIFY_PATH = '1'` leaves `PATH` alone). The binaries need no
Visual C++ runtime. Play in Windows Terminal; its default window is too
small, so zoom out (Ctrl+-) or make it bigger.

Settings: `CHESS_VERSION=v0.1.0` installs a given release,
`CHESS_INSTALL_DIR` picks another folder. For example:

```sh
curl -fsSL https://chess.thesudhanshu.dev/install.sh | CHESS_VERSION=v0.1.0 sh
```

```powershell
$env:CHESS_VERSION = 'v0.1.0'; irm https://chess.thesudhanshu.dev/install.ps1 | iex
```

Each release archive also holds `chess-rendezvous` and `chess-relay`, for
running your own servers. The public server is built in as the default, so
online play needs no setup. Maybe later: a Homebrew tap.

**Making a release** (maintainers): set the `chess-tui` version in its
`Cargo.toml`, then push a matching tag (`git tag v0.1.0 && git push origin
v0.1.0`). `.github/workflows/release.yml` tests, builds the six archives
(`.tar.gz` for Linux and macOS, `.zip` for Windows) with
`scripts/package.sh`, signs `SHA256SUMS` with the `RELEASE_SIGNING_KEY`
secret, installs from the result with `install.sh` on Linux and
`install.ps1` on Windows as a check, and publishes a GitHub release with
both scripts attached. Running the workflow by hand (Actions > release > Run
workflow) does all of that except the release, as a dry run.
`scripts/package.sh TARGET` also builds an archive locally (a Mac can build
the Linux ones too; the Windows ones need Windows). `chess.thesudhanshu.dev`
(GitHub Pages: `site/index.html`, `install.sh` and `install.ps1`) is
redeployed by `.github/workflows/pages.yml` whenever one changes on `main`,
without a release.

### Build from source

You need [Rust](https://rustup.rs) (stable) on macOS, Linux or Windows
(Windows builds in CI but has not been played on by hand yet).

```sh
git clone https://github.com/sudhanshu19102003/chess.git
cd chess
cargo install --path crates/chess-tui     # installs `chess-tui` into ~/.cargo/bin
chess-tui
```

To run your own servers for online play, also install them:

```sh
cargo install --path crates/chess-net     # chess-rendezvous, chess-relay, chess-punch
```

Or run without installing: `cargo run --release -p chess-tui`.

## Play

Make the terminal window about **146 × 50 cells**. The game is drawn at one
size; if the window is too small it asks you to zoom out, and if it is much
bigger it asks you to zoom in (Enter plays anyway).

The home screen offers **OFFLINE** (two players at one keyboard), **PEER TO
PEER**, and **VS COMPUTER**. Pick a time control, press Enter,
and the game starts after a 3-2-1 countdown.

**VS COMPUTER** plays against [Stockfish](https://stockfishchess.org). It is
not bundled: the first time you open the mode, the game downloads the official
Stockfish 19 build for your system from
[its GitHub releases](https://github.com/official-stockfish/Stockfish/releases)
(about 80 MB, once), checks it against the release's SHA-256, and keeps it in
`~/Library/Application Support/chess` (macOS), `~/.local/share/chess` (Linux,
or `$XDG_DATA_HOME/chess`) or `%LOCALAPPDATA%\chess` (Windows). This needs
`curl` (or `wget`) and `tar`, which macOS, Windows 10 and later, and most
Linux systems already have; in Termux, `pkg install curl`. Then choose a
**level** from 1 (beginner) to 8 (full strength; `1`–`8` pick one directly),
the colour you play (white, black or random) and the time control, which here
can also be **no limit**. Levels
below 8 use Stockfish's own Skill Level with a cap on how deep and how long it
looks. The computer does not take draw offers. To use an engine you already
have, set `CHESS_STOCKFISH` to its path (any UCI engine works).

**Who is winning.** Offline and against the computer, a bar beside the board
shows Stockfish's view: the light part is White's winning chances, and the
number is the lead in pawns (`+1.3` is good for White, `-1.3` for Black, `M3`
is mate in 3). Moves are marked too, on the board and in the move list: `!!`
brilliant (a sound sacrifice of a piece), `!` great (the only good move), `?!` inaccuracy, `?` mistake and `??`
blunder (5, 10 and 20 points of winning chances thrown away), about a second
after they are played. All this appears once Stockfish has been downloaded (open VS COMPUTER
once). Games online never show it, since it would be engine help.

| Keys | |
|---|---|
| arrows or `hjkl` | move the cursor |
| Enter or Space | pick up a piece, drop it, confirm a promotion |
| Esc | let go, cancel |
| `Nf3`, `e4`, `O-O`… | type a move (start with a capital letter or `O`) |
| mouse | click or drag pieces, click buttons |
| `d` | offer a draw, or accept the other player's |
| `x` twice | resign |
| `u` | against the computer: undo, back to your last turn |
| `?` | against the computer: hint, the piece to move; again: where to |
| `f` | flip the board |
| `a` | auto flip on or off (two players offline; on by default: after each move the board turns to the side to move) |
| `s` | settings (also on the home screen): how finely the pieces are drawn, and auto flip |
| `p` | pause the clock (offline, and on your own turn against the computer) |
| ←→ ↑↓ | after a game (Esc closes the result): step through the moves, or jump to the start or end; against the computer, `u` plays on from the position shown |
| `n` | after a game: play again (online, ask for a rematch) |
| `r` | back to the home screen (twice in an unfinished online game) |
| `q` | quit |

All the rules are in: castling, en passant, promotion, check, checkmate,
stalemate, threefold repetition, the 50-move rule and insufficient material.
Repetition and the 50-move rule end the game automatically.

**Pieces and colours.** The game works out what your terminal can draw when it
starts, and uses the best it knows of:

| Pieces | Terminals |
|---|---|
| full resolution (Unicode 16 "octants") | Ghostty, kitty 0.40+, foot 1.20+, GNOME Terminal, Ptyxis and others on VTE 0.78+, Rio 0.2.13+, WezTerm nightly |
| nearly as fine (Unicode 13 "sextants") | Windows Terminal, VS Code 1.108+, Alacritty, Konsole 22.04+, Zed 1.14+, WezTerm, older kitty, foot and VTE |
| smaller, drawn by hand (half blocks) | everything else, including Terminal.app, iTerm2, the old Windows console, and anything inside tmux or Herdr |

If pieces show as boxes or question marks, or could look better, press `s` and
change PIECES, or set `CHESS_PIXELS=octant|sextant|half`. To report it, include what
`chess-tui --terminal` prints. (In Windows Terminal before
1.25 the characters come from the font; its default, Cascadia Mono, has them.)
Colours are 24-bit where the terminal has them, including over SSH if it
answers the question, and 256-colour otherwise; `CHESS_COLORS=256|truecolor`
overrides.

## Playing online

An online game needs two small servers:

- **`chess-rendezvous`** pairs the two players by the number at the start of
  the game code. It never sees the rest of the code, and it never sees a move.
- **`chess-relay`** passes encrypted bytes between the players when they can't
  connect directly. It cannot read or change them.

`chess-tui` uses the public server at `play.chess.thesudhanshu.dev` (a small
Oracle Cloud machine, live now) by default, so there is nothing to set up. It
runs `chess-rendezvous` only, not the relay, so players whose direct
connection fails cannot connect through it. To use other servers, pass
`--server HOST[:PORT]` or set `CHESS_RENDEZVOUS`. The relay defaults to the
same host on port 443; `--relay HOST[:PORT]` or `CHESS_RELAY` if it lives
elsewhere.

### Try it on one machine

```sh
cargo run --release -p chess-net --bin chess-rendezvous          # terminal 1
cargo run --release -p chess-net --bin chess-relay -- --port 4443 # terminal 2
export CHESS_RENDEZVOUS=127.0.0.1 CHESS_RELAY=127.0.0.1:4443     # terminals 3 and 4
cargo run --release -p chess-tui                                  # terminal 3: host
cargo run --release -p chess-tui                                  # terminal 4: join
```

### Run your own servers

Any Linux machine with systemd and a public IPv4 address will do, such as a
small VPS. Open TCP ports 7777 and 7778 (the NAT probe) in its firewall, and
443 if it runs the relay. On Oracle Cloud, open them in both the VCN security
list and the instance's own firewall. Copy a release archive (or one from
`scripts/package.sh`) and `deploy/setup.sh` to it, and run:

```sh
sudo sh setup.sh chess-x86_64-unknown-linux-musl.tar.gz            # rendezvous only
sudo sh setup.sh --relay chess-x86_64-unknown-linux-musl.tar.gz    # and the relay
```

That installs the servers as services that start on boot, run without
privileges, and restart if they fail; running it again with a newer archive
upgrades them. The relay runs only with `--relay`: a run without it stops
and disables a relay set up earlier. With no relay, players whose direct
connection fails cannot play. `sudo chess-rendezvous stats /var/lib/chess/results.log` shows
how often players connected directly. From your own machine,
`deploy/deploy.sh [--relay] [--target TRIPLE] USER@HOST [-i KEY]` builds the
archive (for ARM by default, such as Oracle Cloud's free Ampere instance; pass
`--target x86_64-unknown-linux-musl` for an x86 machine) and does all of this
over `ssh`. Then point the players at it with `--server`.

### Play between two machines

1. **Host:** choose PEER TO PEER → HOST A GAME and a time control. You get a
   code like `7-comet-pilot`, already copied to your clipboard (`c` copies it
   again). Send it to your friend.

2. **Join:** choose PEER TO PEER → JOIN WITH A CODE and type the code.

3. The programs try to connect directly for up to 20 seconds, then fall back
   to a relay if the server runs one (the public server does not). Colours are decided by a fair coin flip that neither side can
   steer. On macOS, allow incoming connections if the firewall asks.

After the game, **REMATCH** asks to play again on the same connection, with
the colours swapped and the same time control. It starts once both players
have chosen it; no new code is needed. If the other player has left, the
button is NEW GAME and opens the lobby. Both players need a release that has
rematches; an older one ignores the request.

If the direct connection keeps failing, `--force-relay` on both sides skips
it.

## Fair play online

Neither player's program trusts the other, and there is no referee.

- **Every move is checked** by both programs: it must be legal, signed by the
  right player, and lead to the same position on both sides.
- **The clocks are agreed.** Each move carries the time the player says they
  spent on it. Both programs work out the clocks from these figures, so time
  lost on the network never counts against anyone.
- **Lag is checked.** Your program measures how long each of the opponent's
  moves really took to arrive. Some extra time is allowed for network delay,
  as a lag allowance that builds up with each move (the same idea Lichess
  uses). At 10 minutes it starts at 6 s and is capped at 14 s.
- **The game is drawn if the other player's program misbehaves:** the first
  message that fails a check, or a move that arrives later than its stated
  time by more than the lag allowance left. Your program hangs up and goes back
  to the home screen, which says why. A move that ends the game on the board
  keeps its result.
- **Running out of time:** an honest program concedes on its own when its
  clock runs out. If the opponent goes silent past their time and their lag
  allowance, you win on time on your screen.
- **No result:** leaving with `r` twice, losing the connection, or the two
  programs disagreeing about the position (a bug) ends the game with no
  result.

**Limits.** Without a referee, some things can't be prevented: engine
assistance, a player shaving a little off their stated thinking time (up to
the lag allowance), and a losing player quitting or sending a bad message to
end the game early. A finished game's signed move log can be checked by
anyone, but timing and disconnects are only seen by the two players.

## How it works

The workspace has four crates:

| Crate | What it does |
|---|---|
| `crates/chess-core` | The rules: board, legal moves, FEN, SAN, game endings. Tested with perft counts and against [`shakmaty`](https://crates.io/crates/shakmaty) at every move of random games. |
| `crates/chess-verify` | The move protocol: a strict binary message format, signatures (ed25519), the SHA-256 hash chain, the checks every message passes, and the agreed clock. |
| `crates/chess-net` | Getting connected: the rendezvous server, TCP hole punching, the relay, and the handshake (SPAKE2 from the game code, then a Noise session). |
| `crates/chess-tui` | The game you see: the home screen, lobby, board, clocks and the network task. |

How a game is set up:

1. The host asks the rendezvous server for a code. The server only knows the
   number; the two words are a password only the players know.
2. Both programs connect to each other directly if they can, or through the
   relay.
3. They prove they know the same code with SPAKE2, then open an encrypted
   Noise session keyed from it. A server that tried to sit in the middle
   would fail this step.
4. Each side makes a fresh signing key, they agree the time control, and they
   flip a coin for colours (each commits to a random number before revealing
   it).
5. Every move after that is signed and chained to the previous one, and both
   programs check it before playing it.

Both programs must run the same rules engine version; they refuse to play
otherwise.

## Development

```sh
cargo test -p chess-core -p chess-verify -p chess-net
cargo test -p chess-tui --lib --bins --tests          # examples/queens.rs is broken; skip it
cargo test --release -p chess-core -- --ignored       # deep perft runs
cargo clippy --workspace --lib --bins --tests
```

To see the screen without a terminal, render a PNG (uses macOS fonts):

```sh
cargo run --release --example snapshot -- 146 50 out.png midgame
```

Scenes include `home`, `countdown`, `start`, `midgame`, `captures`, `check`,
`mate`, `promotion`, `lobby`, `code`, `connecting`, `failed`, `online`,
`dropped` and `drawn`. Set `CHESS_PIXELS=octant|sextant` for the finer
pieces and `CHESS_COLORS=256` for the look without 24-bit colour.

`crates/chess-verify/fuzz` holds a fuzzer for the message parser (nightly
Rust and `cargo install cargo-fuzz`). `crates/chess-net/README.md` describes
the field test for measuring how often direct connections succeed.

Bump `chess_core::ENGINE_VERSION` with any change to legality, game endings,
FEN or SAN.

## Credits

A big shout-out to the [**Pixel Art Chess Set**](https://hollowsmilegames.itch.io/pixel-art-chess-set)
on itch.io ("Chess Asset 16bit pixel art" by Graciano Choc, gchoc). Every
piece on the board comes from it, and it is generously released to the
public domain (CC0). The sprite sheet and its notes are in
[`assets/pieces/`](assets/pieces/).

VS COMPUTER is played by [Stockfish](https://stockfishchess.org)
([GitHub](https://github.com/official-stockfish/Stockfish), GPL-3.0), which
the game downloads from its official releases and talks to over UCI; its
levels follow [Lichess](https://lichess.org)'s.

The lag allowance follows the design of [Lichess](https://lichess.org)'s open
source lag compensation in [scalachess](https://github.com/lichess-org/scalachess).
Game codes follow the idea behind [Magic Wormhole](https://github.com/magic-wormhole/magic-wormhole).
Built with [ratatui](https://ratatui.rs), [tokio](https://tokio.rs),
[snow](https://github.com/mcginty/snow), [spake2](https://crates.io/crates/spake2)
and [ed25519-dalek](https://crates.io/crates/ed25519-dalek).

## License

Copyright (C) 2026 Sudhanshu Suryawanshi

This game is free software, released under the GNU General Public License,
version 3 or (at your option) any later version ([`LICENSE`](LICENSE)). You
may use, study, share and change it; if you pass on a copy or a changed
version, it must carry the same licence and its source code. It comes with no
warranty. The piece art in `assets/pieces/` is CC0 and free for anyone to use.
