# Changelog

Newest first. Each entry gives the change, its test result and the commit.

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
