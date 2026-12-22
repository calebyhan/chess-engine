# Changelog

Newest first. Each entry gives the change, its test result and the commit.

## Phase 2: a playing engine (2026-12-21)

| Change | Test result | Commit |
|---|---|---|
| Self-play runner that checks legality and clocks | Reports time losses with 1 ms clocks, and a killed engine as a crash | `7ac6b61` |
| Search, evaluation, draw detection, time management, UCI, `bench` | All 34 tests pass in release. Perft counts unchanged | `0b15d13` |

### 1,000 self-play games at `7ac6b61`

1 s per side plus 10 ms per move, 7 games at once, 8 random opening plies, seed
2026. No crashes, hangs, illegal moves, illegal reported lines or time losses.
It took 427 s. Reproduce with
`cargo run --release --bin selfplay -- 1000 7 1000 10 2026` after
`cargo build --release`.

| Result | Games |
|---|---|
| White mates | 521 |
| Black mates | 350 |
| Draw by repetition | 80 |
| Draw by insufficient material | 30 |
| Draw by the fifty-move rule | 19 |

Average length 119 plies. The lowest clock after any move was 4.7 ms, so clocks
faster than this may need a larger `Move Overhead`.

### Bench

`chess-engine bench` (depth 4, 12 positions): **20484750 nodes**, about 4.2 M
nodes/s on the i7-10700F.

### Departure from the plan

Quiescence orders captures by victim and attacker, which the plan lists under
Phase 4. Without it, the Kiwipete position did not finish depth 1 in 3 s. The
main search still has no capture ordering.

## Phase 1: move generation (2026-12-21)

| Change | Test result | Commit |
|---|---|---|
| Speed up the magic search at startup; optimise debug builds lightly | All tests pass. Whole-program start fell from about 0.40 s to 0.17 s | `5fedf54` |
| Legal move generation, perft, command-line tool | All three plan perft counts match exactly. Unmake and hash checks pass at every node visited | `ee0a9e2` |
| Position with make and unmake, FEN parsing | FEN tests pass | `6e0baf3` |
| Bitboards, attack tables, Zobrist keys | Slider lookups match ray walking on 2,000 random boards | `3604d95` |
| Project plan and `.gitignore` | None needed | `8a1ff16` |

### Perft at `5fedf54`

Single thread on the i7-10700F, release build, median of three runs. "Counted"
counts the moves at the last ply without playing them. "Played" makes and
unmakes every move.

| Position | Depth | Nodes (expected and measured) | Counted, nodes/s | Played, nodes/s |
|---|---|---|---|---|
| Start position | 6 | 119,060,324 | 207.6 M | 51.6 M |
| Kiwipete | 5 | 193,690,690 | 276.7 M | 54.6 M |
| Endgame | 6 | 11,030,083 | 138.7 M | 45.0 M |

Reproduce with `cargo test --release`, or time one position with
`cargo run --release -- perft 6` (`full` in place of `perft` plays every move).
