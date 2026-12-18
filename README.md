# Improve Chess

A desktop app for studying chess and getting better at it: import games, browse
the notation with variations and comments, and analyze with Stockfish. The
interface is inspired by ChessBase Reader, in a simpler form.

Runs on **Linux, Windows and macOS**.

The interface is available in **English** (default), **Brazilian Portuguese**
and **Spanish** — choose it in *Settings → Language*.

## Current features

- Open PGN files (multiple games, variations, comments, NAGs) and paste PGN text
- Import a FEN position; copy FEN/PGN; save the game as PGN
- Board with click or drag-and-drop moves (new variations are created automatically)
- Promotion picker (queen, knight, rook, bishop) right on the board
- ChessBase-style notation with an annotation toolbar (`!!`, `!`, `!?`, `±`, `+-`...)
- Continuous Stockfish analysis (MultiPV, evaluation, depth, best-move arrow)
- Click a move in an engine line to add that line to the game as a variation
- Evaluation bar next to the board (show/hide in *Board → Show evaluation bar*)
- Import games from Chess.com (public API): pick a period and time controls,
  with progress and cancel (*File → Import from Chess.com…*); later imports
  fetch only the new months
- Your own game database (SQLite, `games.db` in the OS data directory):
  Chess.com imports and *File → Import PGN into my database…* are stored there,
  duplicates are skipped, and edits to stored games are saved automatically.
  Opening a PGN file just shows it; *Game → Save to my database* keeps one game
- *Settings → My accounts*: your Chess.com/Lichess usernames and the names you
  use in PGN files. Your games are recognized in any game list (win/draw/loss
  column, score, "Only my games") and shown from your side of the board
- Built-in opening book (the [Lichess opening list](https://github.com/lichess-org/chess-openings),
  ~3,900 named lines): the current opening is shown above the notation and
  updates with every move, also in free analysis and transpositions
- Opening column and opening filter in the game list, grouped by family
- Engine settings window showing the detected engine's name, version and author

See the full roadmap (in Portuguese) in [`todo-list.md`](todo-list.md).

## Requirements

- Rust 1.97 or newer (`rustup update`)
- [Stockfish](https://stockfishchess.org/download/) installed. The app looks for
  it on the `PATH`, in common install locations and in an `engines/` folder next
  to the executable; you can also set the path in *Engine → Configure…*.

  | System | Suggested install |
  |---|---|
  | Linux | `sudo apt install stockfish` (or the binary from the website) |
  | macOS | `brew install stockfish` |
  | Windows | download the `.exe` from the website and set its path in *Engine → Configure…* |

## Running

```bash
cargo run --release
cargo run --release -- assets/samples/evergreen.pgn
```

## Keyboard shortcuts

| Key | Action |
|---|---|
| ← / → | previous / next move |
| Home / End | start / end of the line |
| Esc | cancel the promotion picker |
| Ctrl+O | open PGN |
| Ctrl+S | save PGN |
| Ctrl+N | new game |

## Project layout

```
crates/
  ic-core/    game model (move tree, headers, NAGs, FEN)
  ic-import/  PGN read/write, FEN and online sources (Chess.com)
  ic-db/      game database (SQLite)
  ic-engine/  UCI protocol and Stockfish integration
  app/        GUI (egui/eframe), `improve-chess` binary
assets/
  fonts/      DejaVu Sans (piece glyphs), with its license
  samples/    sample PGN files
```

## Development

```bash
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all
```

Conventions and architecture are described in [`CLAUDE.md`](CLAUDE.md).

## Credits

The [DejaVu Sans](https://dejavu-fonts.github.io/) font is distributed under its
own free license (see `assets/fonts/DejaVu-LICENSE.txt`).
