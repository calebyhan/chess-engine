# Changelog

Newest first. Each entry gives the change, its test result and the commit.

## Phase 3: testing setup (2026-12-22)

| Change | Test result | Commit |
|---|---|---|
| Build each version under test in its own folder; refuse identical programs | The two versions now differ in checksum and bench count | `67154ce` |
| Report the final line when a search is cut short | All 34 tests pass in release. Bench unchanged at 20484750 | `218503b` |
| Scripts to install fastchess and run SPRT matches | Engine passes all 40 fastchess compliance checks | `2b64c2a` |

### Settings

- **Runner:** fastchess 1.8.3-alpha. **Book:** `8moves_v3.pgn` (34,700 balanced
  openings), random order. `scripts/setup.ps1` installs both and checks their SHA-256.
- **Clock:** 2 s plus 20 ms per move. Each opening is played twice, with colours swapped.
- **SPRT:** normalised Elo bounds [0, 10], alpha and beta 0.05.
- **Games at once:** 6, each pinned to a core.
- Usage: `scripts\sprt.ps1 -New <revision> -Base <revision>`. Games, log and
  settings go to `D:\chess-engine\matches`.

### Results

| Match | Games | Wins / losses / draws | Elo | Outcome |
|---|---|---|---|---|
| `75a5972` against itself | 7,742 | 3138 / 3134 / 1470 | +0.2 ± 4.6 | No gain (H0 accepted), 2 h 13 min |
| `weakened-eval` (queen worth 600, not 950) against `218503b` | 244 | 58 / 152 / 34 | -141 ± 40 | Rejected (H0 accepted), 4 min |

An earlier weakened match was stopped after about 3,400 games and does not
count: a shared build folder had given both sides the same program.

### Timing

Median speed while thinking, and the lowest clock after any move, at 2 s plus 20 ms:

| Games at once | Pinned | Nodes/s | Lowest clock | Losses on time |
|---|---|---|---|---|
| 1 | no | 5.72 M | 51 ms | 0 |
| 6 | no | 3.73 M | 51 ms | 0 |
| 6 | yes | 5.28 M | 51 ms | 0 |
| 8 | yes | 4.59 M | 51 ms | 1 of 24 games |

These were short runs. In the matches, 18 of 7,742 games were lost on time in the
first and 1 of 244 in the second. 17 of the 18 fell in two short stretches, which
suggests other activity on the PC. The cause is not confirmed.

### Known issue

Quiescence does not check for repetition after a reply to a check, so a reported
line can run past a threefold repetition. Fixing it changes the search, so it
needs its own SPRT.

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
