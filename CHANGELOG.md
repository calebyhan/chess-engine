# Changelog

Newest first. Each entry gives the change, its test result and the commit.

## Phase 4: search improvements (2026-12-22)

Each change was tested on top of everything kept before it, with the Phase 3
settings: 2 s plus 20 ms per move, SPRT bounds [0, 10]. Matches from principal
variation search on were capped at 8,000 games. Reaching the cap undecided counts
as not passing. The full release test suite passed on every kept version except
killer moves, where it first ran on the step after. The final
version also passed the debug suite.

### Kept

| Change | Games | Wins / losses / draws | Elo | Commit |
|---|---|---|---|---|
| Transposition table | 252 | 156 / 50 / 46 | +156 ± 41 | `2963b3c` |
| Captures ordered by victim and attacker | 214 | 140 / 29 / 45 | +200 ± 45 | `a898376` |
| Killer moves | 676 | 287 / 195 / 194 | +48 ± 21 | `0eb7f1c` |
| Principal variation search | 1,634 | 612 / 515 / 507 | +21 ± 13 | `7585a42` |
| Null move pruning | 524 | 230 / 133 / 161 | +65 ± 26 | `3113a5c` |
| Late move reductions | 696 | 249 / 164 / 283 | +43 ± 19 | `c2942bf` |
| Reverse futility pruning | 334 | 127 / 47 / 160 | +85 ± 26 | `59bfa43` |
| Futility pruning | 2,704 | 731 / 637 / 1336 | +12 ± 9 | `715341a` |
| Static exchange evaluation: skip losing captures in quiescence | 630 | 210 / 131 / 289 | +44 ± 19 | `337c084` |
| History ordering of quiet moves, second try | 496 | 165 / 85 / 246 | +57 ± 21 | `07f23bb` |
| Lazy SMP, 4 threads against 1 of the same version | 232 | 114 / 17 / 101 | +155 ± 30 | `fb64f43` |

The Lazy SMP match ran one game at a time, not pinned to cores. With one thread
the node counts are the same as before it.

### Not kept

| Change | Games | Wins / losses / draws | Elo | Outcome | Branch |
|---|---|---|---|---|---|
| History ordering, first try, before late move reductions | 15,522 | 5324 / 5232 / 4966 | +2 ± 4 | Rejected (H0 accepted), 4 h 21 min | `not-kept/history-first-try` |
| Aspiration windows | 8,000 | 2781 / 2659 / 2560 | +5 ± 5 | Undecided at the cap | `not-kept/aspiration` |
| Static exchange evaluation: try losing captures last | 850 | 180 / 244 / 426 | -26 ± 16 | Rejected (H0 accepted) | `not-kept/losing-captures-last` |
| Notice repetitions in quiescence, bounds [-10, 0] | 8,000 | 2069 / 2120 / 3811 | -2 ± 5 | Undecided at the cap | `not-kept/quiescence-repetition` |

History was tried again because late move reductions depend on move order. An
earlier run of the repetition match was cut off after about 735 games by an app
update. It does not count, and the match was rerun from the start.

### Whole phase

`fb64f43` against Phase 3 (`5899f3f`), one thread each, a fixed 300 games:
278 wins, 1 loss, 21 draws, **+560 ± 79 Elo**. The single steps add up to more, about
730, and gains against other engines are usually smaller again.

### Rating against other engines (2026-12-23)

`fb64f43` with one thread, 10 s plus 0.1 s per move, 64 MB hash, 6 games at once:

| Opponent | CCRL Blitz rating | Games | Wins / losses / draws | Elo difference | Rating implied |
|---|---|---|---|---|---|
| Loki 3.0.0 | 2426 | 400 | 165 / 128 / 107 | +32 ± 29 | 2458 |
| Zahak 6.2 | 2825 | 400 | 27 / 330 / 43 | -344 ± 45 | 2481 |

Estimate: **about 2465 on the CCRL Blitz scale**. The clock and hardware differ from
CCRL and there are only two opponents, so the true list rating could be 100 away.
No game was lost on time. Opponents are the official GitHub releases, SHA-256
`438111dec2f5...` (Loki3.0.0-x64.exe) and `889017a451ed...`
(zahak-windows-amd64-6.2.exe), with ratings read from the list on 2026-12-23.

### Losses on time

4 of 15,522 games in the first history match and 3 of 8,000 in the aspiration
match, by 3 to 28 ms where checked. None in any other match.

### Other changes

| Change | Test result | Commit |
|---|---|---|
| Default bench depth 11, was 4 | **2137211 nodes** | `881dc3c` |
| Several threads per side in `scripts/sprt.ps1` | Used for the Lazy SMP match | `b0ec87d` |

The test that compares scores with plain minimax now turns off the pruning and
reductions with `Limits::full_width`, because they trade exactness for depth.

### Known issues

- Quiescence still does not check for repetition after a reply to a check, so a
  reported line can run past a threefold repetition.
- With several threads, `nodes` and `nps` count only the first thread.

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
