# Chess engine

A UCI chess engine in Rust with its own search and its own neural network, trained only on games it
played against itself. The engine itself uses no outside crates.

**Strength:** about 3633 on the CCRL Blitz scale, from 4,000 games against ten engines that CCRL rates.
This is our own estimate, not an official CCRL rating. [CHANGELOG.md](CHANGELOG.md) has the conditions and all results.

[Play it in your browser](https://chess-engine.calebhantech.workers.dev), or on Lichess as [calebhan_bot](https://lichess.org/@/calebhan_bot).
[How it was made](https://calebyhan.github.io/chess-engine/) tells the story, with every change that was tested.

## Build and run

You need a recent [Rust](https://rustup.rs). It was built with 1.100.1, and older versions are untested. The network is part of the repository and gets built
into the program, so there is nothing else to download.

    cargo build --release

The program is then `target/release/chess-engine`, with `.exe` on Windows. Add it to any chess program that
supports UCI, such as Cute Chess, En Croissant or Arena. It is built for the processor of your computer and may not
run on an older one. It is fastest with AVX2, which most PCs since about 2015 have.

On Windows, `scripts\build.ps1 -Out builds\mine.exe` makes a faster version by measuring the engine first. It
needs `rustup component add llvm-tools`.

| UCI option | Meaning |
|---|---|
| `Hash` | Memory for positions already searched, in MB |
| `Threads` | Search threads |
| `Move Overhead` | Time kept back on each move for delays, in ms |

Other commands:

    chess-engine bench              search a fixed set of positions; prints 450654 nodes
    chess-engine perft 6            count the positions six moves deep
    cargo test --release            run all tests, in about a minute

## How it works

- **Moves:** bitboards with magic lookups, checked against known position counts.
- **Search:** alpha-beta with iterative deepening, a transposition table, null move pruning, late move reductions,
  futility pruning, static exchange evaluation, several move histories, corrections to the evaluation, and
  several threads that share the table.
- **Evaluation:** a network that sees which piece stands where, in 4 king areas, and which piece attacks or defends which,
  as 53,564 more inputs. It has 768 hidden values for each side, then layers of 16 and 32, in 8 sets by the number of
  pieces. It is updated move by move, with integers and AVX2.
- **Training:** the engine plays itself, and the positions, scores and results train the next network.
  [networks/README.md](networks/README.md) lists the data and settings behind each one.

A change to playing strength was kept only if it passed a match against the version before it. Changes that
failed are listed in the changelog too. It names branches such as `not-kept/...`, which are not published here.

## Folders

| Folder | Contents |
|---|---|
| `src` | The engine, and the tools that make training games, tune settings and measure networks |
| `tests` | Tests of move generation, search, clocks and UCI |
| `networks` | The network and the record of each one trained |
| `trainer` | Network training, with [bullet](https://github.com/jw1912/bullet) on an NVIDIA GPU |
| `teacher` | A larger network that was meant to improve the training data, and did not |
| `scripts` | Builds, matches, training, and jobs for a Slurm cluster |
| `lichess` | Playing on Lichess through [lichess-bot](https://github.com/lichess-bot-devs/lichess-bot) |
| `web` | A web page to play the engine and analyse with it, all in the browser |
| `site` | The site about how the engine was made, in plain HTML. `node site/check.mjs` checks its numbers against the changelog |

## License

MIT, see [LICENSE](LICENSE).
