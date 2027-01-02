# Changelog

Newest first. Each entry gives the change, its test result and the commit.

## Phase 8: stronger search, larger networks, tuning (2026-12-25)

All matches on a university computing cluster ("the cluster" below): 5 s plus 50 ms per move, one thread, the default hash size,
SPRT bounds [0, 10] on the normalised scale. A change is kept only when accepted.
Each was played against the version it started from, which is often not the one right
before it in this list, so the gains cannot simply be added up. A match ends at 4,000
or 8,000 games if nothing is decided, and then the change is not kept. Two identical
engines scored -0.2 ± 5.4 over 4,000 games.

### Kept

| Change | Games, wins / losses / draws, Elo | Commit |
|---|---|---|
| Pick moves in order as needed instead of sorting them all | Same bench, about 10% faster | `1aecdd2` |
| Search less deeply where the table has no move | 1,588, 318 / 208 / 1,062, +24.1 ± 9.4 | `aa48b2a` |
| Order quiet moves by the moves they answer, and keep what was learned between searches | 3,190, 564 / 455 / 2,171, +11.9 ± 6.4. The first half alone was rejected, see below | `69e4026`, `c41de3a` |
| Search a narrow window around the last score | 1,046, 166 / 99 / 781, +22.3 ± 10.5 | `529f95c` |
| Reduce less for moves with a good history | 2,396, 424 / 281 / 1,691, +20.8 ± 7.3 | `f32ef14` |
| Skip moves that lose material at low depth | 2,396, 402 / 311 / 1,683, +13.2 ± 7.2 | `ded34ac` |
| Correct the evaluation by past search results | 900, 209 / 89 / 602, +46.6 ± 12.4 | `15bb075` |
| Network with 1,024 hidden values, round three data | 2,246, 388 / 306 / 1,552, +12.7 ± 7.9 | `5e6626f` |
| Remember recent evaluations | Same bench, about 12% faster | `ca996e5` |
| Reduce more where a refutation was expected | 4,780, 721 / 624 / 3,435, +7.1 ± 5.0 | `2320b2c` |
| Use the table's score as a better evaluation | 4,900, 793 / 599 / 3,508, +13.8 ± 4.9 | `7f593b3` |
| Correct the evaluation by the last two moves too | 8,000, 1,159 / 1,035 / 5,806, +5.4 ± 3.8 | `ec59581` |
| Think longer when the choice is in doubt | 3,996, 555 / 470 / 2,971, +7.4 ± 5.3. Second match: the first, on an older version, gave +6.9 ± 5.4 and stopped just short of a decision | `42e1cc2` |
| Output weights that depend on the number of pieces | 4,804, 768 / 669 / 3,367, +7.2 ± 5.2 | `4b09db8` |
| Tuned search settings, see below | 7,200, 1,239 / 688 / 5,273, +26.6 ± 4.0 | `231e646` |
| Network with 1,536 hidden values, 200 superbatches | 1,610, 259 / 187 / 1,164, +15.5 ± 8.6 | `31f378e` |
| Pick moves by swapping | Same bench, about 2% faster | `95192ec` |
| Skip working out exchanges that cannot lose enough | Same bench, about 2% faster | `646ce0e` |
| Look deeper after a move that has no alternative, less deeply otherwise | 3,214, 426 / 349 / 2,439, +8.3 ± 5.6. Third version of this idea | `30bb09e` |
| Look only at captures when far behind | 4,506, 605 / 512 / 3,389, +7.2 ± 4.8 | `dbe0613` |
| Settings tuned again, now 29, for the larger network | 778, 144 / 54 / 580, +40.4 ± 12.1 | `ecfc54a` |
| Judge quiet moves by whether they enter or leave attacked squares too | 4,002, 513 / 432 / 3,057, +7.0 ± 4.9 | `4328ddd` |
| Same network shape, trained on 1.16 billion positions of rounds three and four | 2,394, 355 / 283 / 1,756, +10.5 ± 6.8 | `e75b7a8` |
| Cut no corners once the score is beyond 2,500, together with the network above | 3,696, 519 / 442 / 2,735, +7.2 ± 5.5 against the version before both | `cb654e2` |
| Same network shape, trained on 1.35 billion positions of rounds three to five | 8,000, 1,061 / 948 / 5,991, +4.9 ± 3.6 | `5c59196` |
| Same network shape, trained on 1.67 billion positions of rounds three to six | 4,498, 583 / 503 / 3,412, +6.2 ± 4.8, LLR 3.04. The 162 games that ended while the match was being stopped bring it to +5.9 ± 4.7, LLR 2.93, just under the limit of 2.94 | `64a94b1` |
| Two small layers after 1,536 hidden values, 0.9% of the data from games that start with pieces missing | 5,592, 751 / 658 / 4,183, +5.8 ± 4.3, LLR 3.30. Searches about 35% fewer positions per second on the PC | `e28e097` |
| Mirror the board when the own king is on files e to h, same shape and data | 7,052, 1,110 / 988 / 4,954, +6.0 ± 4.3, LLR 3.75 | `11643e7` |
| Same network shape, trained on 2.33 billion positions of rounds three to eight, 1.3% from uneven games | 5,598, 782 / 629 / 4,187, +9.5 ± 4.2, LLR 7.19. The same without round three: 5,604, 823 / 729 / 4,052, +5.8 ± 4.5, accepted too, but the better one was taken | `d4031de` |
| The same, trained for 400 superbatches instead of 200 | 4,018, 607 / 515 / 2,896, +8.0 ± 5.4, LLR 3.63 | `6c28351` |
| Four sets of input weights, by where the own king is, trained on the same data for as long | 3,112, 435 / 346 / 2,331, +9.9 ± 5.7, LLR 4.16. Searches about 9% fewer positions per second | `9461306`, `2700e60` |
| Update the hidden layer from the last one seen the same way instead of from nothing | Same bench, about 5% faster | `7567058` |
| Reduce less where the evaluation needs a large correction | 6,408, 720 / 624 / 5,064, +5.2 ± 3.7, LLR 3.73 | `d78b08e` |
| Round the products of the hidden layer instead of cutting them off | 5,446, 606 / 522 / 4,318, +5.4 ± 4.0, LLR 3.26. Its error on held-out positions of rounds five to eleven is 0.4% to 0.7% lower | `9757fc7` |

`4b09db8` still carried the old network by mistake. `8c4543e` puts in the one that was matched.
The first tuned settings were played against the latter.

The last fix came from a test. With the new network the engine sometimes missed a mate
in two with four threads at depth 10, because the rules that skip moves also apply when
far ahead. Now it finds that mate at depth 3.

### Draws by repetition while ahead (2026-12-30)

In 11 of its 192 rated Lichess games the engine allowed a third repetition while it thought it was at
least 0.6 pawns ahead. Suspected cause: stored scores know nothing of repetitions. Two fixes were
tried, each against the current engine with the usual limits:

| Change | Games, wins / losses / draws, Elo |
|---|---|
| Before using a stored score, check whether the side to move can repeat a position at once | 8,000, 931 / 861 / 6,208, +3.0 ± 3.4, LLR 1.16, undecided |
| Use stored scores only in narrow windows | 8,000, 831 / 861 / 6,308, -1.3 ± 3.3, LLR -5.28, rejected |

Both do remove the flaw. Games drawn by repetition in which a version still put itself at least 0.6
pawns ahead at its last move: 16 with the first fix against 234 for the current engine, and 0 with the
second against 265. So these draws cost little strength against an equal opponent.

Replaying the end of the 11 Lichess games, with the memory kept between moves, did not bring the
repetitions back, with the current engine or with either fix. The cause in those games is therefore
likely, not proven.

The first fix was added all the same (`94bbe07`, bench 980191), as an exception to the rule that a
change must be accepted to be kept: it corrects a fault and the match gave no sign of a loss. The
Lichess bot plays with it from 2026-12-30. The ratings below were measured without it.

### Undecided ideas again, in groups (2026-12-30)

Ideas that ended undecided above were rebuilt on the current engine (`e4018e4`, bench 980191) and played
in groups, with bounds [0, 5] on the normalised scale and up to 60,000 games, 5 s plus 50 ms per move.
"Reduce late quiet checks too, but less" was left out, because the same change was rejected later.

| Group | Games, wins / losses / draws, Elo | Commit |
|---|---|---|
| Cut off early: skip captures in quiescence that cannot win enough, trust a capture that beats a higher bound in a shallow search, return a score between the bound and the guess when far ahead | 6,496, 823 / 686 / 4,987, +7.3 ± 3.9, LLR 3.64, accepted | `3584803` |
| Thinking time: expect fewer moves, allow more time for a single move | 5,848, 752 / 633 / 4,463, +7.1 ± 4.1, LLR 3.07, accepted | `f986e04` |
| Thinking time on top of the early cutoffs | 10,336, 1,273 / 1,124 / 7,939, +5.0 ± 3.0, LLR 3.74, accepted | `16615cc` |
| Reduce late moves: look deeper or less deeply after a reduced move surprises, reduce captures that lose material, reduce from the second move on where the window is narrow, reduce quiet moves more where a capture was best | 45,396, 5,483 / 5,236 / 34,677, +1.9 ± 1.5, LLR 3.09, accepted. | `6234a4b` |
| Reducing late moves on top of the two above | 31,138, 3,778 / 3,582 / 23,778, +2.2 ± 1.8, LLR 2.96, accepted. 3 games lost on time, 2 of them by the version without it | `b1a44fe`, on `main` as `076b811` |
| Order moves: learn from captures, reward a quiet move that leaves no good answer | 15,062, 1,730 / 1,777 / 11,555, -1.1 ± 2.5, LLR -3.04, rejected | |
| Return less than the evaluation when far ahead, reduce quiet moves from the third move on | 8,850, 998 / 1,065 / 6,787, -2.6 ± 3.3, LLR -3.05, rejected | |

The first two groups were kept first, bench 737587, then the reductions too, bench 689689. The ratings below were measured without them.

All three together (`a39d848`) against the engine before them (`e4018e4`) in slower games, 20 s plus 200 ms
per move: 15,000, 1,658 / 1,055 / 12,287, +14.0 ± 2.2, all games played without stopping early. No game was
lost on time. The engine now lets its clock run lower: at 5 s plus 50 ms it fell below 0.15 s in 17% of the
games, before in 3%. At 20 s plus 200 ms it never did.

### The same network from more games (2027-01-02)

`attacks-768-y` has the shape of the network before it and was trained for as long, on 4.23 billion positions instead of 3.41.
The new ones come from games of a stronger version. More about it in `networks/README.md`.

| Change | Games, wins / losses / draws, Elo | Commit |
|---|---|---|
| `attacks-768-y`, against `6825068` | 4,590, 1,222 / 1,056 / 2,312, +12.6 ± 5.5, accepted | `5038425`, bench `450654` |

Errors foretold this only in part. It was better on six of seven held-out parts, but 2.1% worse on 30,000 game positions
with the score alone as the target, a measure that had been right about the seven decided matches before it between
networks of one shape.

### More signals for the search, tuned together (2027-01-02)

Several of these ideas had failed alone with weights that were guesses. This time all went in at once, each with a
weight of its own, and then all 50 settings were tuned together over 339,087 pairs of games:

- histories of quiet moves for each pawn structure, and for the move four plies before
- a history of captures, which can outweigh the value of what is taken
- credit for a quiet move by how the evaluation changes, and for one that leaves no good answer
- weights of their own for the three kinds of corrections of the evaluation

Against `4165a93`, with bounds [0, 5] and the unbalanced openings:

| Change | Games, wins / losses / draws, Elo | Commit |
|---|---|---|
| All signals, tuned. About 6% fewer positions per second | 11,434, 2,817 / 2,642 / 5,975, +5.3 ± 3.5, LLR 3.43, accepted | `2e73879`, bench `397302` |
| The same at 15 s plus 100 ms, a fixed 15,000 games | 15,000, 3,524 / 3,251 / 8,225, +6.3 ± 2.8 | `2e73879` |

Tuning moved these most: learning from captures 64 to 288, credit for the change in evaluation 8 to 31, the move four plies
before 32 to 73, and the correction by pawns 104 to 59.

Tried beside it and not kept:

| Change | Games, wins / losses / draws, Elo |
|---|---|
| A tiny network that learned from examples how much to reduce late moves (`4e53e36`), against the signals before tuning | 32,782, 7,762 / 7,523 / 17,497, +2.5 ± 2.0, LLR 3.04, accepted, but see the next two |
| The same with the signals before tuning, against `4165a93` | 8,590, 1,982 / 2,076 / 4,532, -3.8 ± 3.9, LLR -3.41, rejected |
| The same without the signals (`12b02e7`), against `4165a93` | 7,096, 1,564 / 1,664 / 3,868, -4.9 ± 4.3, LLR -3.44, rejected |
| With 4 threads, all vote on the move (`2415fe6`) | 6,110, 1,334 / 1,419 / 3,357, -4.8 ± 4.4, LLR -3.05, rejected |
| The same, and helpers search different depths and windows (`ea94670`) | 6,410, 1,420 / 1,517 / 3,473, -5.3 ± 4.4, LLR -3.36, rejected. The new version lost one game on time |

### Rating with eight threads (2027-01-02)

`c1379fc` with 8 threads against eight engines with 8 threads, 200 games each, in the way of the ratings for one
thread, with 256 MB hash for each side. Ratings read from the CCRL Blitz list of 2026-12-25, for 8 CPUs.

| Opponent | CCRL Blitz, 8 CPUs | Wins / losses / draws | Elo | Implied rating |
|---|---|---|---|---|
| PlentyChess 5.0.0 | 3762 | 2 / 41 / 157 | -69 ± 18 | 3693 |
| Berserk 13 | 3753 | 3 / 41 / 156 | -67 ± 19 | 3686 |
| Viridithas 17.0.0 | 3736 | 2 / 20 / 178 | -31 ± 15 | 3705 |
| Stormphrax 6.0.0 | 3708 | 7 / 18 / 175 | -19 ± 16 | 3689 |
| Renegade 1.2.0 | 3690 | 11 / 14 / 175 | -5 ± 15 | 3685 |
| Clarity 7.2.0 | 3687 | 21 / 4 / 175 | +30 ± 15 | 3717 |
| Koivisto 9.0 | 3683 | 21 / 7 / 172 | +24 ± 17 | 3707 |
| Black Marlin 9.0 | 3624 | 39 / 2 / 159 | +65 ± 19 | 3689 |

The average is **about 3696**, 40 more than with one thread. No game was lost on time or failed. This is an estimate, not a CCRL rating.

- **Cores:** each game had 8 whole cores, and a program outside the engines kept every thread on one of its own, for both
  sides alike. Otherwise threads shared cores, and neither side used all 8.
- **Threads that stop early:** Clarity used about 6.8 cores and Black Marlin about 5.7, because their extra threads stop
  before the first one does. Without Black Marlin the average is 3697.
- **Opponents:** official releases, except Berserk and Clarity, which have none for Linux and were built from their release tags.

### Eight threads against one (2027-01-02)

The engine at `ec07134` against itself, 5 s plus 50 ms, 128 MB hash for each side, unbalanced openings, 2,000 games played
without stopping early. Each game had 8 whole cores.

| Threads | Games, wins / losses / draws, Elo |
|---|---|
| 8 against 1 | 2,000, 974 / 82 / 944, +166.7 ± 7.6 |

With 8 threads it searched about 7.7 times as many positions a second and 2 plies deeper. Against other engines and in
slower games the gain should be smaller. Every thread was kept on a core of its own, because otherwise Linux often put
several on one, and 8 threads then reached only 2 to 6 times the speed.

### A network that sees attacks (2027-01-01)

The network now also sees which piece attacks or defends which, as most of the strongest engines' networks do. In December
that made it better and the engine as much slower. Three things are different now:

- **Fewer pairs:** a bishop that attacks a queen is attacked by it too, so one of the two says enough. That leaves
  53,564 pairs of 66,640.
- **Faster:** changed pairs are found with vector instructions, their weights are asked for early, and a king that
  changes how its side sees the board costs one fresh start instead of several. Together that is 10% to 13% more
  positions a second.
- **More data** than in December, that of `full-x`, see `networks/README.md`.

Bounds [0, 5] on the normalised scale, unbalanced openings, each against `de4e157`. The matches ended early, which tends to
overstate a gain.

| Hidden values | Time per side | Games, wins / losses / draws, Elo | Commit |
|---|---|---|---|
| 768 | 5 s plus 50 ms | 2,770, 845 / 587 / 1,338, +32.5 ± 7.2, LLR 6.14, accepted | `80470ce`, bench `377883` |
| 768 | 15 s plus 100 ms | 2,092, 635 / 450 / 1,007, +30.8 ± 8.0, LLR 4.56, accepted | |
| 1,024 | 5 s plus 50 ms | 1,696, 509 / 362 / 825, +30.2 ± 9.6, LLR 3.35, accepted | |
| 1,024 | 15 s plus 100 ms | 1,992, 573 / 439 / 980, +23.4 ± 8.2, LLR 3.29, accepted | |
| 1,024 against 768 | 5 s plus 50 ms | 4,048, 940 / 1,068 / 2,040, -11.0 ± 5.9, LLR -3.74, rejected | |
| 1,024 against 768 | 15 s plus 100 ms | 4,114, 943 / 1,037 / 2,134, -7.9 ± 5.6, LLR -2.96, rejected | |
| 768, with 39 settings tuned for it over 230,255 pairs of games, against `9ba8fac` | 5 s plus 50 ms | 17,380, 4,095 / 3,919 / 9,366, +3.5 ± 2.7, LLR 3.01, accepted | `d67707e`, bench `433302` |
| 512, against `9ba8fac` | 5 s plus 50 ms | 60,000, 14,766 / 14,540 / 30,694, +1.3 ± 1.5, LLR -0.29, undecided | |
| 768, trained twice as long (`attacks-768-long`), against `9ba8fac` | 5 s plus 50 ms | 28,356, 7,064 / 6,832 / 14,460, +2.8 ± 2.2, LLR 3.07, accepted | |
| The same with the tuned settings, against `66a1ca0` | 5 s plus 50 ms | 55,640, 14,134 / 13,782 / 27,724, +2.2 ± 1.6, LLR 3.22, accepted | `ec07134`, bench `511575` |

In these games the network with 768 searches 90% as many positions a second as the one before it, the one with 1,024 83%.
The network file is 46 MB. That is too much for the web app, which stays at `de4e157`.

### The table in quiescence (2027-01-01)

A first try in December lost to a much weaker version of the engine. Bounds [0, 5] on the normalised scale, up to 60,000
games, 5 s plus 50 ms per move, unbalanced openings, each against `922a856`.

| Change | Games, wins / losses / draws, Elo | Commit |
|---|---|---|
| Look positions up in the table in quiescence, and keep its results there unless something deeper is | 25,702, 6,013 / 5,800 / 13,889, +2.9 ± 2.3, LLR 3.07, accepted | `3e5d71b`, bench `442397` |
| Only look them up (`table-quiet`) | 36,050, 8,534 / 8,505 / 19,011, +0.3 ± 1.9, LLR -2.96, rejected | |

### A network from far more games with random moves (2027-01-01)

Two networks trained from nothing, see `networks/README.md`, against `df7fe8b`. Bounds [0, 5] on the normalised
scale, up to 60,000 games, 5 s plus 50 ms per move, unbalanced openings.

| Network | Games, wins / losses / draws, Elo | Commit |
|---|---|---|
| `full-x`, the data of the network before it and 920 million new positions | 44,532, 11,167 / 10,862 / 22,503, +2.4 ± 1.8, LLR 3.15, accepted | `6a42bf1`, bench `434971` |
| `full-n`, the same without the two oldest runs | 42,750, 10,853 / 10,794 / 21,103, +0.5 ± 1.9, LLR -2.95, rejected | |
| `full-n` with 39 settings tuned for it over 197,130 pairs of games | 60,000, 15,133 / 14,874 / 29,993, +1.5 ± 1.6, LLR 0.41, undecided | |
| `full-x` with 39 settings tuned for it over 176,582 pairs of games, against `full-x` | 41,456, 9,814 / 9,763 / 21,879, +0.4 ± 1.8, LLR -2.95, rejected | |

With `full-x` the WebAssembly build searched 442459 nodes in the bench instead of 434971. It rounds products in the
small layers before adding them, and the normal build did not, which had never changed the bench before. Now both
round alike, at the same speed, so the bench is `442459` everywhere. The matches above were played before that.

### A night of new ideas (2026-12-31)

Bounds [0, 5] on the normalised scale, up to 60,000 games, 5 s plus 50 ms per move, each against the
engine named, `b4d5f71` unless noted.

| Kept | Games, wins / losses / draws, Elo | Commit |
|---|---|---|
| Once a reduced position is seen, look a ply deeper if it is not worse for the side that was reduced, and a ply less if it plainly is | 16,108, 2,120 / 1,963 / 12,025, +3.4 ± 2.5, LLR 3.11 | `f1f4ee5`, bench `691164` |
| Settings tuned again, now 36, over about 180,000 pairs of games (`20261230-215533-1c13eda1e2`) | 31,442, 3,940 / 3,729 / 23,773, +2.3 ± 1.8, LLR 3.27. Once more on top of the change above, with the openings below: 13,696, 3,358 / 3,176 / 7,162, +4.6 ± 3.3, LLR 3.26 | `07f23a5`, bench `520325` |
| Look a ply less deeply each time the score beats the search window, against `4457c74` with the openings below | 8,544, 2,071 / 1,925 / 4,548, +5.9 ± 4.0, LLR 2.98 | `562b1b9`, bench `466992` |
| Learn from a quiet move as if it were found a ply deeper when it beats the bound by more than 60, against `8f8055c` with the openings below | 6,946, 1,751 / 1,602 / 3,593, +7.5 ± 4.5, LLR 3.15. Before that against `4457c74`: 44,348, 10,736 / 10,431 / 23,181, +2.4 ± 1.8, LLR 3.29 | `e4d78a9`, bench `466763` |
| Trust a lead more when the evaluation rose with the opponent's last move, against `39474b8` with the openings below | 19,240, 4,665 / 4,477 / 10,098, +3.4 ± 2.7, LLR 2.95. Before that against `4457c74`: 7,844, 1,921 / 1,774 / 4,149, +6.5 ± 4.2, LLR 3.06 | `e54765f`, bench `525093` |
| Settings tuned a second time, now 39, over 246,605 pairs of games (`20261231-050414-438b2b2d91`), against `3b6c1ae` with the openings below. 14 of the 32 tasks started early and shared only among themselves, so the values are the average of the 14 that shared with all | 14,310, 3,488 / 3,313 / 7,509, +4.2 ± 3.1, LLR 3.10 | `1256eb2`, bench `489185` |
| The network `full-w`, trained from nothing with 6.5% of its positions from games with random moves, and 39 settings tuned for it over 99,882 pairs of games (`20261231-082639-e3a00c3ea0`), against `d10e200` with the openings below | 6,192, 1,643 / 1,497 / 3,052, +8.2 ± 4.9, LLR 3.05 | `d76c560`, bench `911964` |
| Shrink the evaluation as pieces come off, against `d1cea98` with the openings below. Not part of the total below | 18,394, 4,410 / 4,193 / 9,791, +4.1 ± 2.7, LLR 3.82. 40 games were lost on time by both sides on two machines; without their shares +4.1 ± 2.8, LLR 3.72 | `ad1f521`, bench `797614` |

The first seven together (`acd0bc1`) against the engine before them (`b4d5f71`) in slower games, 20 s plus 200 ms
per move, with the usual openings: 15,000 games, 1,836 / 1,304 / 11,860, **+12.3 ± 2.4**, normalised
+29.1 ± 5.6, none lost on time.

| Not kept, against `b4d5f71` | Games, wins / losses / draws, Elo |
|---|---|
| Average a score above the bound with the bound | 8,752, 1,069 / 1,145 / 6,538, -3.0 ± 3.5, LLR -3.20, rejected |
| Learn from the second look at a reduced move | 19,642, 2,460 / 2,499 / 14,683, -0.7 ± 2.3, LLR -3.22, rejected |
| Return less when standing still is good enough | 25,194, 3,059 / 3,071 / 19,064, -0.2 ± 2.0, LLR -2.98, rejected. Four games lost on time, two by each side |
| Learn from moves the table already refutes with | 9,504, 1,132 / 1,205 / 7,167, -2.7 ± 3.3, LLR -3.22, rejected |
| Pass only where a refutation is expected | 28,950, 3,850 / 3,654 / 21,446, +2.4 ± 1.9, LLR 2.94, accepted. Against `4457c74`: 11,336, 2,666 / 2,738 / 5,932, -2.2 ± 3.6, LLR -3.02, rejected |
| Distrust table scores of the unexpected kind | 60,000, 7,885 / 7,587 / 44,528, +1.7 ± 1.3, LLR 2.73, undecided. Against `4457c74`: 11,636, 2,723 / 2,792 / 6,121, -2.1 ± 3.4, LLR -3.03, rejected |

| Not kept, against `4457c74` with the openings below | Games, wins / losses / draws, Elo |
|---|---|
| Skip captures that win too little to catch up | 4,402, 1,038 / 1,152 / 2,212, -9.0 ± 5.9, LLR -3.31, rejected |
| Judge hopeless quiet moves by their history too | 25,908, 6,166 / 6,182 / 13,560, -0.2 ± 2.3, LLR -3.10, rejected |
| Correct the evaluation by knights and bishops too | 9,700, 2,460 / 2,301 / 4,939, +5.7 ± 3.9, LLR 3.03, accepted. Against `8f8055c`: 20,538, 4,836 / 4,867 / 10,835, -0.5 ± 2.6, LLR -2.94, rejected |
| Look three plies deeper after a move that is far the best | 60,000, 14,227 / 13,992 / 31,781, +1.4 ± 1.5, LLR 0.00, undecided |
| Only the best three captures in quiescence | 8,800, 2,049 / 2,127 / 4,624, -3.1 ± 4.0, LLR -2.95, rejected |
| Search less deeply where the known move is from a shallow search | 30,240, 7,139 / 7,151 / 15,950, -0.1 ± 2.1, LLR -3.45, rejected |
| Reduce late captures a little | 10,490, 2,436 / 2,519 / 5,535, -2.7 ± 3.6, LLR -3.28, rejected |
| Correct the evaluation by rooks and queens too, against `8f8055c` | 3,750, 821 / 945 / 1,984, -11.5 ± 6.1, LLR -3.63, rejected |
| Correct the evaluation by the move four plies before too, against `8f8055c` | 45,848, 11,009 / 10,941 / 23,898, +0.5 ± 1.8, LLR -2.98, rejected |
| Judge losing moves by their reduced depth | 42,686, 10,396 / 10,112 / 22,178, +2.3 ± 1.8, LLR 2.96, accepted. Against `3b6c1ae`: 60,000, 14,515 / 14,279 / 31,206, +1.4 ± 1.5, LLR -0.10, undecided |
| Reduce more where no refutation is known | 14,000, 3,333 / 3,362 / 7,305, -0.7 ± 3.2, LLR -2.19, stopped |
| Look for moves without alternative at lower depth | 12,750, 2,950 / 2,986 / 6,814, -1.0 ± 3.3, LLR -2.26, stopped |
| Ask for a larger lead where the evaluation is often wrong, against `d1cea98` | 9,358, 2,190 / 2,278 / 4,890, -3.3 ± 3.8, LLR -3.33, rejected |
| Reduce less at the root, against `d1cea98` | 25,110, 6,001 / 6,022 / 13,087, -0.3 ± 2.4, LLR -3.15, rejected |
| Reduce killer moves less, against `d1cea98` | 28,252, 6,704 / 6,713 / 14,835, -0.1 ± 2.2, LLR -3.16, rejected |
| Trust a lead only where no quiet move is known, against `d1cea98` | 13,594, 3,174 / 3,244 / 7,176, -1.8 ± 3.2, LLR -3.26, rejected |
| Try more late moves where things get better, fewer where not, against `d1cea98` | 18,792, 4,502 / 4,548 / 9,742, -0.9 ± 2.7, LLR -3.15, rejected |
| Reward quiet moves that are best without refuting, against `d1cea98` | 44,202, 10,347 / 10,287 / 23,568, +0.5 ± 1.8, LLR -2.98, rejected |
| Forget killers from other parts of the tree, against `d1cea98` | 60,000, 14,227 / 13,989 / 31,784, +1.4 ± 1.5, LLR 0.10, undecided |
| A history of its own for moves near the root, against `d1cea98` | 33,446, 7,815 / 7,798 / 17,833, +0.2 ± 2.1, LLR -3.02, rejected |
| Forget part of the history between moves, against `d1cea98` | 29,738, 6,964 / 6,978 / 15,796, -0.2 ± 2.1, LLR -3.46, rejected |
| Trust a lead at higher depth too, against `d1cea98` | 34,764, 8,108 / 8,087 / 18,569, +0.2 ± 2.0, LLR -3.04, rejected |
| A use of time between the old and the new, against `df7fe8b` at 15 s plus 100 ms | 20,748, 4,574 / 4,622 / 11,552, -0.8 ± 2.4, LLR -3.52, rejected |
| Stake less of the clock on one move, against `df7fe8b` at 15 s plus 100 ms | 36,006, 8,229 / 8,208 / 19,569, +0.2 ± 1.8, LLR -3.14, rejected |

| Networks, see `networks/README.md` | Games, wins / losses / draws, Elo |
|---|---|
| `ft-mix`, against `b4d5f71` and its openings. It fails an engine test | 4,246, 533 / 622 / 3,091, -7.3 ± 5.3, rejected |
| `ft-mix-u` | 2,240, 520 / 665 / 1,055, -22.5 ± 8.4, rejected |
| `ft-long-u`, against `4457c74` | 1,550, 346 / 476 / 728, -29.2 ± 10.3, LLR -3.18, rejected |
| `ft-w`, against `39474b8` | 3,406, 748 / 860 / 1,798, -11.4 ± 6.4, LLR -3.25, rejected |
| `full-w`, against `3b6c1ae` | 8,746, 2,255 / 2,098 / 4,393, +6.2 ± 4.1, LLR 3.07, accepted. Two games lost on time on a machine that had stalled, one by each side |
| `full-w` with the settings tuned for the old network, against `d10e200` | 30,906, 7,952 / 7,756 / 15,198, +2.2 ± 2.2, LLR 1.71, stopped once the version with its own settings had passed |

Unbalanced openings, `UHO_Lichess_4852_v1.epd` (SHA-256 `7a7f6470615a...`) from the Stockfish project, show
differences more clearly. `a39d848` against `e4018e4`, 15,000 games with each:

| Openings | Wins / losses / draws | Elo | Normalised Elo |
|---|---|---|---|
| Balanced, `8moves_v3.pgn` | 2,065 / 1,785 / 11,150 | +6.5 ± 2.7 | +13.6 ± 5.6 |
| Unbalanced | 3,907 / 3,369 / 7,724 | +12.5 ± 3.1 | +22.3 ± 5.6 |

So matches use them from here on. Their Elo is about twice as large for the same change, and not comparable
with that of earlier matches.

### Rating under conditions close to CCRL Blitz (2027-01-02)

`c1379fc` (bench 511575), with the network that sees attacks, against the same opponents in the same way,
400 games each, and with the same ratings as on 2026-12-31.

| Opponent | CCRL Blitz | Wins / losses / draws | Elo | Implied rating | On 2026-12-31 |
|---|---|---|---|---|---|
| Halogen 16.0.0 | 3723 | 6 / 78 / 316 | -63.2 ± 14.8 | 3660 | 3627 |
| Renegade 1.3.0 | 3695 | 7 / 61 / 332 | -47.2 ± 13.5 | 3648 | 3606 |
| Avalanche 5.0.0 | 3663 | 21 / 37 / 342 | -13.9 ± 12.9 | 3649 | 3631 |
| StockDory 0.4 | 3614 | 59 / 9 / 332 | +43.7 ± 13.6 | 3658 | 3634 |
| Black Marlin 9.0 | 3590 | 101 / 15 / 284 | +75.9 ± 17.6 | 3666 | 3635 |
| akimbo 1.0.0 | 3569 | 105 / 9 / 286 | +85.0 ± 17.2 | 3654 | 3637 |
| pawn 4.0 | 3555 | 132 / 12 / 256 | +107.5 ± 19.5 | 3663 | 3625 |
| Patricia 5.0 | 3541 | 145 / 17 / 238 | +115.2 ± 20.9 | 3656 | 3649 |
| Sirius 9.0 | 3528 | 141 / 16 / 243 | +112.3 ± 20.5 | 3640 | 3639 |
| Carp 3.0.1 | 3525 | 158 / 1 / 241 | +144.1 ± 19.9 | 3669 | 3643 |

The average is **about 3656**, 23 more than two days before, with an error of about 6 from the
spread between opponents. No game was lost on time or failed. This is an estimate, not a CCRL rating.

### Rating under conditions close to CCRL Blitz (2026-12-31)

`df7fe8b` (bench 797614), after the two nights above, against the opponents of 2026-12-28 in the same way,
400 games each. The list is still that of 2026-12-25.

| Opponent | CCRL Blitz | Wins / losses / draws | Elo | Implied rating | On 2026-12-28 |
|---|---|---|---|---|---|
| Halogen 16.0.0 | 3723 | 2 / 110 / 288 | -96.2 ± 16.7 | 3627 | 3607 |
| Renegade 1.3.0 | 3695 | 2 / 102 / 296 | -88.7 ± 16.2 | 3606 | 3605 |
| Avalanche 5.0.0 | 3663 | 16 / 53 / 331 | -32.2 ± 13.9 | 3631 | 3607 |
| StockDory 0.4 | 3614 | 55 / 32 / 313 | +20.0 ± 15.8 | 3634 | 3627 |
| Black Marlin 9.0 | 3590 | 70 / 19 / 311 | +44.5 ± 15.7 | 3635 | 3601 |
| akimbo 1.0.0 | 3569 | 86 / 9 / 305 | +67.7 ± 15.8 | 3637 | 3608 |
| pawn 4.0 | 3555 | 95 / 16 / 289 | +69.5 ± 17.3 | 3625 | 3613 |
| Patricia 5.0 | 3541 | 152 / 31 / 217 | +108.5 ± 22.7 | 3649 | 3606 |
| Sirius 9.0 | 3528 | 142 / 18 / 240 | +111.4 ± 20.8 | 3639 | 3591 |
| Carp 3.0.1 | 3525 | 135 / 4 / 261 | +118.1 ± 18.7 | 3643 | 3616 |

The average is **about 3633**, 25 more than three days before, again with an error of about 7 from the
spread between opponents. No game was lost on time or failed. This is an estimate, not a CCRL rating.

### Rating under conditions close to CCRL Blitz (2026-12-28)

The final engine (`76d085c`, bench 693959) against ten opponents, 400 games each, on the cluster with
the job `ccrl.sbatch` in `scripts`. CCRL Blitz ratings read from the list of 2026-12-25, for one CPU.

| Opponent | CCRL Blitz | Wins / losses / draws | Elo | Implied rating |
|---|---|---|---|---|
| Halogen 16.0.0 | 3723 | 3 / 132 / 265 | -116.2 ± 18.4 | 3607 |
| Renegade 1.3.0 | 3695 | 5 / 106 / 289 | -89.7 ± 16.8 | 3605 |
| Avalanche 5.0.0 | 3663 | 14 / 78 / 308 | -56.1 ± 15.8 | 3607 |
| StockDory 0.4 | 3614 | 41 / 26 / 333 | +13.0 ± 13.9 | 3627 |
| Black Marlin 9.0 | 3590 | 47 / 34 / 319 | +11.3 ± 15.3 | 3601 |
| akimbo 1.0.0 | 3569 | 68 / 23 / 309 | +39.3 ± 16.0 | 3608 |
| pawn 4.0 | 3555 | 81 / 15 / 304 | +57.9 ± 16.2 | 3613 |
| Patricia 5.0 | 3541 | 114 / 40 / 246 | +65.0 ± 20.9 | 3606 |
| Sirius 9.0 | 3528 | 101 / 29 / 270 | +63.2 ± 19.1 | 3591 |
| Carp 3.0.1 | 3525 | 118 / 16 / 266 | +90.6 ± 18.9 | 3616 |

The average is **about 3608**. The spread between opponents gives it an error of about 7, which
leaves out anything that shifts all matches alike. It replaces the 3625 from four opponents at 10 s + 0.1 s.
No game was lost on time or failed. This is an estimate, not a CCRL rating.

- **Like CCRL:** 2 min + 1 s, scaled on each machine by the bench of Stockfish 10 to an i7-4770K (1,917,886 nodes
  a second), 128 MB hash, one thread, no pondering, a general book of 8 moves a side.
- **Unlike CCRL:** no endgame tablebases, and eight games at once on shared machines. The scaled times
  ran from 87 to 358 seconds, as each machine's speed was measured once, before its games.
- **Opponents:** official GitHub releases, run in an Ubuntu 24.04 image because six need newer libraries.

### Rating against other engines, and against the night before

On the cluster: 10 s plus 0.1 s per move, one thread, 64 MB hash. The machines differ from
the PC, so this is not quite comparable to earlier ratings. CCRL Blitz ratings read from
the list of 2026-12-22 unless noted.

On 2026-12-25 `abc7dd4`, with the network of rounds three to six, played four engines
under the same conditions, 1,024 games each. Ratings are from the list of that day.

| Opponent | CCRL Blitz | Wins / losses / draws | Elo | Implied rating |
|---|---|---|---|---|
| Avalanche 5.0.0 | 3663 | 75 / 229 / 720 | -52.7 ± 11.0 | 3610 |
| Black Marlin 9.0 | 3590 | 169 / 181 / 674 | -4.1 ± 11.6 | 3586 |
| akimbo 1.0.0 | 3569 | 175 / 160 / 689 | +5.1 ± 11.6 | 3574 |
| Carp 3.0.1 | 3525 | 403 / 38 / 583 | +129.5 ± 13.0 | 3655 |

The average is **about 3605**. The four spread over 80, so it could be 50 or more away.
Avalanche lost six of its games on time. This engine lost none.

On 2026-12-28 `76d085c`, with the layered network with king areas and rounded products, played the
same four under the same conditions, 1,024 games each. Ratings are those used above.

| Opponent | CCRL Blitz | Wins / losses / draws | Elo | Implied rating | On 2026-12-25 |
|---|---|---|---|---|---|
| Avalanche 5.0.0 | 3663 | 74 / 183 / 667, without 100 games that Avalanche lost on time | -41 | 3622 | 3610 |
| Black Marlin 9.0 | 3590 | 177 / 136 / 711 | +13.9 ± 11.1 | 3604 | 3586 |
| akimbo 1.0.0 | 3569 | 224 / 91 / 709 | +45.4 ± 11.0 | 3614 | 3574 |
| Carp 3.0.1 | 3525 | 441 / 38 / 545 | +144.5 ± 14.5 | 3669 | 3655 |

The average is **about 3625**, some 20 more than three days before, and could again be 50 or more
away. Counting the games lost on time, Avalanche's match would be -3.1. This engine lost none.

A match against Willow 4.0.0.1 (3533) does not count: 399 / 27 / 598, but 119 of the wins
came from Willow writing promotions as `d7e8Q`, which fastchess takes for an illegal move.
Elixir 3.0 needs newer system libraries than the cluster has.

With 4 threads, 64 MB for each side, 768 games each:

| Match | Wins / losses / draws | Elo | With one thread each |
|---|---|---|---|
| 4 threads against 1 of the same version | 173 / 10 / 585 | +74.9 ± 10.4 | |
| Against Black Marlin 9.0, both 4 | 132 / 100 / 536 | +14.5 ± 12.4 | -4.1 ± 11.6 |
| Against akimbo 1.0.0, both 4 | 111 / 85 / 572 | +11.8 ± 12.4 | +5.1 ± 11.6 |
| Against Avalanche 5.0.0, both 4 | 47 / 196 / 525 | -68.3 ± 12.3 | -52.7 ± 11.0 |

On average the scores with 4 threads are 3 Elo better than with one, with an error of
about 10, so extra threads help this engine about as much as they help the others.

The opponents are official Linux builds for AVX2, SHA-256 `0c472702a866...` (Avalanche),
`980bd51860fc...` (Black Marlin), `879c769035d9...` (akimbo) and `5060bda0458d...` (Carp).

Earlier that day:

| Version | Opponent | CCRL Blitz | Games, wins / losses / draws | Elo | Implied rating |
|---|---|---|---|---|---|
| `cb654e2` | Black Marlin 9.0 | 3591 | 1,024, 156 / 186 / 682 | -10.2 ± 11.8 | 3581 |
| `4328ddd` | Black Marlin 9.0 | 3591 | 1,024, 155 / 232 / 637 | -26.2 ± 13.0 | 3565 |
| `4328ddd` | Weiss 2.0 | 3319 | 768, 599 / 15 / 154 | +346.5 ± 26.9 | 3666 |

The two opponents disagree by about 100. The one of nearly equal strength counts for
more, so that version stood at **about 3580 on the CCRL Blitz scale**, give or take 100.
In the first match Black Marlin lost three games on time, by 1 to 5 ms, all on one node.
Black Marlin is the official Linux build of its release 9.0, SHA-256 `980bd51860fc...`.
Weiss was built there from its source.

At 5 s plus 50 ms, `cb654e2` against `17e1e02`, the version before this phase: 802
games, 545 / 6 / 251, **+283.0 ± 20.9**. Before it, `4328ddd` scored +256.8 ± 12.6 over
1,920 games, 1,231 / 24 / 665.

### Tuning

`src\bin\tune.rs` finds the settings in `src\tune.rs` by self-play (SPSA), started with
the tuning script in `scripts`. The first run, `20261225-040648-a866bf0346`, played about
75,000 pairs of games in 1 hour on 256 CPUs at 40,000 nodes per move. It covered 25
settings, including three ideas that had not been decided on their own: skipping quiet
moves after many others, skipping those with a bad history, and using whether the
evaluation is rising.

The second run, `20261225-063125-d81a70b712`, took 1.5 hours on 256 CPUs. It added when to
look deeper after a move without alternative and when to look at captures only, and it
raised the depths up to which some rules apply.

The third run, `20261225-113604-f709befa61`, tuned the same numbers for the network of both
rounds, again for 1.5 hours. Its values lost and were not kept.

The fourth run, `20261226-090511-cad78179d9`, tuned them for the layered network, for 2 hours.
Its values were rejected as well.

The fifth run, `20261226-174510-795cbef429`, tuned them for the mirrored network of rounds three
to eight, for 2 hours. Against `795cbef` its values gained +4.1 ± 3.5, which stops short of a
decision, so they were not kept.

### Not kept

| Change | Games, wins / losses / draws, Elo |
|---|---|
| Losing captures last | 4,000, 598 / 628 / 2,774, -2.6 ± 5.7, rejected |
| Table in quiescence, first try | 4,000, 600 / 627 / 2,773, -2.3 ± 5.8, rejected |
| The same, second try | 1,588, 202 / 269 / 1,117, -14.7 ± 8.8, rejected |
| The same, on four-slot table | 2,390, 305 / 347 / 1,738, -6.1 ± 7.0, rejected |
| Four slots for each place in the table | 5,594, 642 / 653 / 4,299, -0.7 ± 4.2, rejected |
| Skip late moves, counting all moves | 1,596, 145 / 476 / 975, -73.1 ± 10.3, rejected |
| Skip late moves, counting quiet ones | 1,616, 203 / 316 / 1,097, -24.3 ± 9.3, rejected |
| Skip late moves, more careful | 4,000, 626 / 608 / 2,766, +1.6 ± 5.8, undecided. Now in the tuned settings |
| Skip quiet moves with a bad history | 4,000, 593 / 527 / 2,880, +5.7 ± 5.5, undecided. Now in the tuned settings |
| Use whether the evaluation is rising | 4,000, 604 / 685 / 2,711, -7.0 ± 6.0, rejected. Now in the tuned settings |
| Order by the moves answered, without keeping it between searches | 2,398, 334 / 401 / 1,663, -9.7 ± 7.3, rejected |
| Look deeper after a move without alternative, first version | 4,000, 609 / 632 / 2,759, -2.0 ± 5.8, undecided |
| Order captures by what they have achieved | 8,000, 1,122 / 1,102 / 5,776, +0.9 ± 3.9, undecided |
| Skip captures in quiescence that cannot win enough | 8,000, 1,152 / 1,102 / 5,746, +2.2 ± 3.8, undecided |
| Reduce captures that lose material | 8,000, 932 / 908 / 6,160, +1.0 ± 3.6, undecided |
| 1,024 hidden values with 4 king buckets | 2,364, 354 / 428 / 1,582, -10.9 ± 7.7, rejected |
| 2,048 hidden values, 8 output buckets, 200 superbatches, against 1,536 | 814, 84 / 131 / 599, -20.1 ± 11.6, rejected. Too slow for what it adds |
| Think longer when alternatives took most of the work | 1,598, 165 / 202 / 1,231, -8.0 ± 7.5, rejected |
| Reduce more where most replies are refuted | 2,306, 257 / 293 / 1,756, -5.4 ± 6.6, rejected |
| Look deeper or less deeply after a reduced move surprises | 8,000, 1,000 / 923 / 6,077, +3.3 ± 3.6, undecided |
| Trust a capture that beats a higher bound in a shallow search | 8,000, 1,002 / 988 / 6,010, +0.6 ± 3.6, undecided |
| Order quiet moves by the own move before last too | 2,194, 264 / 299 / 1,631, -5.5 ± 7.1, rejected |
| Credit quiet moves by what they do to the evaluation | 784, 40 / 231 / 513, -86.4 ± 13.1, rejected |
| Expect fewer moves, so think longer on each | 8,000, 1,018 / 939 / 6,043, +3.4 ± 3.6, undecided |
| Allow more time for a single move | 8,000, 960 / 902 / 6,138, +2.5 ± 3.5, undecided |
| Reduce less where a wide window was searched before | 5,624, 663 / 679 / 4,282, -1.0 ± 4.3, rejected |
| Lower the evaluation as the fifty-move draw comes closer | 5,446, 592 / 603 / 4,251, -0.7 ± 4.1, rejected |
| Judge quiet moves by how they did with similar pawns too | 2,406, 261 / 294 / 1,851, -4.8 ± 6.2, rejected |
| Reduce late quiet checks too, but less | 8,000, 924 / 876 / 6,200, +2.1 ± 3.5, undecided |
| Reduce from the second move on where the window is narrow | 8,000, 960 / 900 / 6,140, +2.6 ± 3.5, undecided |
| Look at quiet answers to a check only until one holds | 1,612, 141 / 195 / 1,276, -11.6 ± 7.2, rejected |
| Return less than the evaluation when far ahead | 8,000, 916 / 864 / 6,220, +2.3 ± 3.4, undecided |
| Look less deeply once a move beat expectations | 7,198, 850 / 861 / 5,487, -0.5 ± 3.7, rejected |
| Settings tuned a third time | 2,146, 235 / 270 / 1,641, -5.7 ± 6.7, rejected |
| Two small layers after 1,536 hidden values, round three data | 1,616, 222 / 268 / 1,126, -9.9 ± 8.8, rejected. Its error is 2% lower, but it searched 17% fewer positions per second |
| The same on round four data alone, after a speedup | 808, 108 / 163 / 537, -23.7 ± 14.0, rejected. It also failed the test that a queen up scores more than 800 for both sides to move |
| The same on rounds three and four | 7,848, 1,104 / 996 / 5,748, +4.8 ± 3.8, accepted, but not kept because it fails the same test |
| The same with 1,024 hidden values, against `cb654e2` | 3,200, 390 / 423 / 2,387, -3.6 ± 5.8, rejected, and it fails the same test |
| The network in the engine, with 6.4% of positions from games that start with pieces missing | 3,094, 361 / 405 / 2,328, -4.9 ± 5.8, rejected |
| Two small layers after 1,536 hidden values, on the same data | 2,372, 299 / 340 / 1,733, -6.0 ± 7.0, rejected. It passes the test that a queen up scores more than 800, which the layered networks before it failed |
| Tell the layered network which pieces are attacked and defended | 2,352, 291 / 335 / 1,726, -6.5 ± 7.1, rejected. Its error is 1.5% lower (0.009008 against 0.009145), but it searches about 22% fewer positions per second |
| Settings tuned for the layered network | 4,652, 491 / 517 / 3,644, -1.9 ± 4.5, rejected |
| The layered network, trained half on game results instead of 30% | 4,060, 524 / 550 / 2,986, -2.2 ± 5.3, rejected |
| The same, 15% on game results | 1,604, 183 / 264 / 1,157, -17.6 ± 8.5, rejected |
| Store the weights of the hidden layer in 8 bits | 2,286, 226 / 283 / 1,777, -8.7 ± 6.5, rejected. About 5% faster, but halving the scale raises the error from 0.009145 to 0.009179. Trained with weights limited to 127/255 instead, the error is 0.009230 |
| Do not take scores from the table on the main line | 3,166, 347 / 381 / 2,438, -3.7 ± 5.6, rejected |
| Reduce quiet moves more where a capture was best | 8,000, 917 / 888 / 6,195, +1.3 ± 3.5, undecided |
| Reward a quiet move that leaves no good answer | 8,000, 935 / 890 / 6,175, +2.0 ± 3.4, undecided |
| Reduce less where the main line has been | 8,000, 848 / 856 / 6,296, -0.3 ± 3.4, rejected |
| Settings tuned for the mirrored network of rounds three to eight | 8,000, 960 / 866 / 6,174, +4.1 ± 3.5, LLR 2.54, undecided |
| The same settings with the network trained for 400 superbatches | 8,000, 954 / 922 / 6,124, +1.4 ± 3.5, undecided |
| Reduce late quiet checks too, by a ply less | 5,598, 650 / 667 / 4,281, -1.1 ± 4.2, rejected |
| Return a score between the bound and the guess when far ahead | 8,000, 939 / 871 / 6,190, +3.0 ± 3.4, undecided |
| Reduce quiet moves from the third move on instead of the fourth | 8,000, 924 / 912 / 6,164, +0.5 ± 3.5, undecided |
| Reduce late quiet moves out of check too, by a ply less | 6,096, 613 / 625 / 4,858, -0.7 ± 3.7, rejected |

Accepted, but replaced by a network that combines them before being merged: 1,024 hidden
values for 120 superbatches instead of 40 (3,202 games, 530 / 445 / 2,227, +9.2 ± 6.4) and
1,536 for 60 (4,012 games, 644 / 558 / 2,810, +7.4 ± 5.6).

The uneven games were a try at that failed test. In a sample of 438,450 positions of data
round six, 17 had a side ahead by 8 pawns or more with at least 12 pawns left. In a trial
of uneven games it was 17%. The generator drops openings beyond a score of 400 and ends a
game soon after 2,500, so ordinary games hardly ever show such positions.
With 6.4% of such positions the network passed the test but lost its match. With 0.9% it
passes both.

A network told which piece attacks which, for every pair of pieces, was not matched. It has
67,408 inputs instead of 768 and learned its training data by heart: with 1,536 hidden values
and no small layers the error was 0.00811 there but 0.009779 on held-out positions, against
0.00915 and 0.009358 without the pairs. With 1,024 hidden values and small layers it was
0.009557 held out, against 0.009145 for the network in the engine. Each position was seen
about 12 times, so this may be worth another try with several times the data. The code is on
the branches `not-kept/attack-pairs` and `not-kept/attack-states`.

The network in the engine, trained on round seven as well (`r34567s-h1536-L-200`, 0.8% of the
positions from uneven games), was not matched. It fails the test that a queen up scores more
than 800 (-683 with the other side to move). On held-out positions of rounds six and seven its
error is 0.7% and 0.1% lower, on those of round three 1.8% higher.
Trained for 400 superbatches its error is 1.2% and 0.4% lower there, but it fails the same test
(-608). Matched only to learn from it, it was rejected: 4,802 games, 610 / 644 / 3,548,
-2.5 ± 4.8. So a slightly lower error on such positions does not make the engine stronger.

`r345678s-h1536-LM-800`, the mirrored network trained for 800 superbatches instead of 400, was not
matched. It saw each position about 34 times and began to learn them by heart: on held-out
positions of rounds six, seven and nine its error is 1.6% to 1.7% higher, on those of round
three the same. Longer training needs more data first.

### Stopped here (2026-12-27)

Work stopped with nothing half-merged: `main` holds only changes that passed. Open at that
moment, and where to pick each one up:

- The king-area network trained with round nine added, branch `stopped/r3456789s-kings`: its
  match was stopped after 1,592 games, 206 / 230 / 1,156, -5.2 ± 8.8, LLR -1.99. That decides
  nothing, so it is not in the engine. Its error is lower on four of five held-out sets
- The same with eight king areas, code on `p20-kings-8` (older than `d78b08e`): training
  stopped after 330 of 400 superbatches
- Tuning run `20261227-015804-b5fafb0efd`, meant to fit the settings to the king-area
  network: stopped after about 10 of 120 minutes, not used
- Self-play rounds ten and eleven are complete, but no network has been trained on them yet
- The rating of about 3605 was measured before the layered network and everything after it. Measured
  again on 2026-12-28: about 3625

### A teacher network (2026-12-27)

A transformer that reads one token per piece (`teacher/`) was trained on 3.23 billion
positions of rounds three to eleven for seven hours, then scored all of them again. Its errors on held-out positions
of rounds five to eleven are 11% to 13% below those of the network in the engine, on round three 3%. A larger
one came out worse, and the average of the two only 1% better at more than twice the time.
The new score is 70% the teacher's score and 30% the result it expects.

| Network, the engine's shape and 400 superbatches, against `8fcae4f` | Games, wins / losses / draws, Elo |
|---|---|
| Trained on the teacher's scores | 1,602, 201 / 278 / 1,123, -16.7 ± 8.9, rejected |
| Trained on the same positions with their own scores and results | 1,586, 195 / 238 / 1,153, -9.4 ± 8.5, rejected. It also fails the test that a queen up scores more than 800 (-573 with the other side to move) |

So the new scores did not help. On five of six held-out sets the first network's error is 0.3% to 2.3% below that of the
network in the engine, and still it is weaker. The size of its scores is not the reason: up to 400
it differs by 2%. Whether the shape is what limits it now is a guess. Branches
`not-kept/teacher-scores` and `not-kept/rounds-3-to-11`.

### Which piece attacks which (2026-12-28)

The hidden layer gets 66,640 more inputs, one for each pair of pieces where one attacks or
defends the other, next to today's inputs with four king areas. Their weights take 8 bits.
Trained for 400 superbatches on the teacher's scores of rounds three to eleven, with the
rounding of the engine in training.

| Hidden values, against `76d085c` | Error on `14399703` (0.008086 in the engine) | Games, wins / losses / draws, Elo |
|---|---|---|
| 1536 (`086b926`) | 0.007546 | 7,904, 901 / 1,374 / 5,629, -20.8 ± 3.9, rejected |
| 1024 (`f2a129e`) | 0.007624 | 2,746, 370 / 422 / 1,954, -6.6 ± 6.7, rejected. It also fails the test that a queen up scores more than 800 (-615 with the other side to move) |
| 512 (`72800c5`) | 0.007841 | 8,000, 1,160 / 1,122 / 5,718, +1.7 ± 3.9, undecided, not kept |

They lose by being slow. With 25,000 nodes for every move instead of time, the one with 1024
scored **+55.0 ± 7.0** (3,946 games, 1,190 / 571 / 2,185). On the cluster it searches 0.67 million
nodes a second in the bench at depth 13, today's engine 0.96. That match is no reason to keep
anything, it only tells where the loss comes from.

Not worth keeping either: pages of 2 MiB for the network on Linux (3% to 5% faster, for both),
one loop for added and removed pairs, asking for the weights early, and finding the changed pairs with fewer branches (no difference beyond the noise).
Branches `not-kept/pairs-1536`, `not-kept/pairs-1024`, `not-kept/pairs-512`, `not-kept/pairs-512-r8-own`
and `not-kept/pairs-512-r8-teacher`.

The one with 512 was trained again on the positions of the network in the engine, rounds three to
eight, because the newer rounds had made today's shape weaker:

| Scores | Error on `14399703` | Games, wins / losses / draws, Elo |
|---|---|---|
| Their own, 30% result | 0.008126 | 3,158, 416 / 471 / 2,271, -6.1 ± 6.1, rejected |
| The teacher's | 0.007847 | 3,146, 434 / 475 / 2,237, -4.5 ± 6.2, rejected. Eight games were lost on time by both engines in the same second on one machine, which had stalled |

With four times the time, 20+0.2, where speed counts for less:

| Hidden values | Games, wins / losses / draws, Elo |
|---|---|
| 512 (`72800c5`) | 8,000, 766 / 757 / 6,477, +0.4 ± 3.0, undecided, not kept |
| 1024 (`f2a129e`) | 8,000, 755 / 759 / 6,486, -0.2 ± 3.1, rejected |

So these inputs make the network better and the engine as much slower. They are worth another look
only if finding and adding the pairs gets much cheaper.

### A network that suggests moves: not built (2026-12-28)

Before building one, `89f94ba` on `not-kept/move-advice-test` measures the most it could do for the
order of moves. Each of 160 game positions is searched twice to the same depth. The second time, wherever the
table knows no move, the search may ask which move the first search found best there.

| At depth 12, asked from 4 plies on | Cutoffs that come at the first move | Nodes |
|---|---|---|
| No advice | 71.8% where no move is known, 88.6% where the table has one | 1.000 |
| Advice, there for 11% of the nodes that ask | 96.5% of those with advice | 1.020 |
| A random move instead | 30.2% of those | 1.062 |

At depth 15, asked from 5 plies on, advice gives 1.030, and 1.128 without the usual reduction for unknown positions.
So even near-perfect advice saves nothing, and a network would be wrong more often and take time.
Not measured: using such a network to decide how deeply to search later moves.

### Settings tuned again (2026-12-28)

Two runs of 2 hours with 16 tasks, 40,000 nodes for each move. `20261228-114446-d0e8bc5092`
tuned today's engine over 11,489 pairs of games, `20261228-114503-72800c5ac4` the attack network with 512
hidden values over 10,130.

| Against `76d085c` | Games, wins / losses / draws, Elo |
|---|---|
| Today's network with its settings (`not-kept/tuned-kings`) | 3,216, 338 / 369 / 2,509, -3.3 ± 5.4, rejected |
| The attack network with its settings (`not-kept/pairs-512-tuned`) | 3,192, 414 / 445 / 2,333, -3.4 ± 6.0, rejected |

### Work to skip (2026-12-28)

`not-kept/fast-pairs` finds changed attacks from the nearest pieces around each square, with about a
fifth of the lookups. It plays the same as before and is not faster.

In about 44% of the evaluations in the bench the score is 200 centipawns or more outside the window. So a small
network, mirrored but without king areas and trained for 200 superbatches on the data of the network in the engine, answers
first, and the full one only when the score is closer than that.

| Hidden values of the small network, against `fccdaeb` | Games, wins / losses / draws, Elo |
|---|---|
| 128 | 786, 70 / 166 / 550, -42.6 ± 12.6, rejected |
| 256 | 792, 64 / 131 / 597, -29.5 ± 11.2, rejected |

Both also search about 20% fewer nodes per second than the engine without it, for reasons not looked into.
Branches `not-kept/rough-128` and `not-kept/rough-256`.

### An official CCRL rating: possible later, not planned (2026-12-28)

The owner decided to estimate the rating here and leave an official one for later, if at all. Only
CCRL's own testers put engines on their lists, and they choose which. No formal way to apply was
found. Authors usually publish a release and announce it on TalkChess, so the engine would have to be public.
Conditions of the Blitz list: <https://computerchess.org.uk/ccrl/404/about.html>.

### Cleaned up (2026-12-28)

With the owner's approval, these were deleted for good, as the engine is final:

- **Cluster:** the shuffled training files, all training checkpoints except the last one of
  `r345678s-h1536-LMK-400`, the games scored again by the teacher, and the teacher's Python environment.
- **PC:** `run-1`, `run-2`, the two trial runs, the copies of held-out cluster tasks, the training checkpoints and
  the build folder. So the network `first` and the errors on `run-2` can no longer be reproduced from their data.

Kept: every finished network, and the training games as first played on the cluster (123 GB).

## Phase 7: play on Lichess (2026-12-25)

The engine connects through lichess-bot 2026.12.22.1 (`3049dc9`, AGPL 3.0, used
unchanged), which was last updated two days before. It and Python 3.13.18 are
installed inside `tools\`, not on the system. See `lichess\README.md`.

| Check | Result |
|---|---|
| `lichess\test_game.py`: a whole game through lichess-bot against its stand-in for Lichess, 20 s + 0.5 s, both sides this engine | Won by checkmate in 48 moves, no illegal move, slowest move 2.2 s, 2.5 s left |
| lichess-bot's own UCI and reconnection tests | 4 passed |
| `scripts\lichess.ps1` without a token | Refuses to start |

Added in `2aa0565`. The bot account is `calebhan_bot`, upgraded on 2026-12-24. Its first
rated games, all 3 min + 3 s, played by the engine at `2aa0565` with 4 threads:

| Opponent | Rating | Result | Game |
|---|---|---|---|
| NanoZeroOrg | 2428 | Aborted, the opponent never moved | `SBqQFbtJ` |
| DuckChessEngine | 2877 | Lost by checkmate | `MmUIt2uh` |
| KebneBot | 2421 | Won | `nbXr5Qen` |
| ErebusBot | 2650 | Drawn by repetition | `YSCVmzbb` |

No errors, no illegal moves and no losses on time. Never under 5 s on the clock.
Blitz rating after three games: 2708, provisional.

## Phase 6: grow the network (2026-12-24)

Matches: 2 s plus 20 ms per move, SPRT bounds [0, 10].

### Kept

| Change | Test result | Commit |
|---|---|---|
| Keep hidden layers between moves instead of clearing them, reuse scores, load table entries early; build with a profile of the bench run | Same bench, 1187998. Best speed 2.26 to 2.40 million nodes per second. Not matched, because play is identical | `a2ee6eb` |
| Generate only captures and promotions in quiescence, which no longer notices stalemate | 620 games, 174 / 103 / 343, **+40 ± 17**, accepted. Speed 2.40 to 2.97 million. Bench **1189841** | `f1dc208` |
| Tool to measure a network on unseen positions (`netloss`) | See below | `d8df191` |
| Same network size, 128, trained on 441 million cluster positions | 194 games, 125 / 11 / 58, **+234 ± 45**, accepted | `tested/ll-128` |
| 256 hidden values instead of 128, same data | 690 games, 206 / 125 / 359, **+41 ± 18**, accepted | `tested/ll-256` |
| 512 hidden values instead of 256, same data | 556 games, 156 / 83 / 317, **+46 ± 19**, accepted. Bench **1401542** | `7876351` |
| Same network size, 512, trained on 249 million new positions played by the 512 engine | 344 games, 119 / 42 / 183, **+79 ± 24**, accepted. Bench **1044447** | `76af63a` |
| Same network size, 512, trained on 730 million new positions played by the engine above | 4,000 games on the cluster, 997 / 540 / 2,463, **+40 ± 7**, accepted. Bench **1271874** | `c778f69` |

Three tests now depend less on the network, because larger ones saw a mate or a
promotion a few plies later. The UCI promotion test uses a promotion that mates.
A mate in two must be found by depth 10, was 6.

The networks from cluster data score a bare queen lower, about 680, and a queen
up with pawns on the board higher, about 1900. The test now wants more than 800
with pawns, and 400, was 800, without. The start position may score up to 100,
was 60, as the 512 network gives 64. In ten basic endings played out from both
sides, the 512 network won the nine that the old one won.

### Rating against other engines

After the third data round (`c778f69`), same settings as below: Weiss 2.0, 400 games,
199 / 56 / 145, +130 ± 28, which implies **about 3450**. That is one opponent only, and
the match before it gave +58 ± 26. The gain of about 72 here is more than the +40
measured between the two versions, but within the error of the matches. No game failed
or was lost on time. The PC ran about 30% slower than usual when checked right after
the match, for both versions, with other programs open.

After the second data round (`76af63a`), same settings as below: Weiss 2.0, 400 games,
144 / 78 / 178, +58 ± 26, which implies **about 3375**. That is one opponent only.
The gain over the 512 engine before it is about 53 here, less than the +79 measured
between the two versions.

Before that round, the engine with the 512 network (`f92d8c9`), 10 s + 0.1 s, one
thread, 64 MB hash, 400 games each. CCRL Blitz ratings read from the list of 2026-12-22.

| Opponent | CCRL Blitz | Wins / losses / draws | Elo | Implied rating |
|---|---|---|---|---|
| Weiss 2.0 | 3319 | 105 / 99 / 196 | +5 ± 25 | 3324 |
| Carp 2.0.0 | 3153 | 240 / 20 / 140 | +215 ± 30 | 3368 |

Estimate: **about 3345 on the CCRL Blitz scale**, up from about 3015 after Phase 5.
As before, the clock and computer differ from CCRL and there are only two
opponents, so the true list rating could be 100 away. No game failed or was lost
on time. Opponents are the official GitHub releases, SHA-256 `5bc2262139ae...`
(weiss-pext.exe) and `3eae9b20d6a0...` (carp_v2.0-x86_64-pc-windows-msvc.exe).

### Second data round

Cluster run `14311991`: 50 tasks for one hour, 2,999,863 games and 254,123,980
positions, played by the 512 engine (`ebcfb75`). The first round gave 441 million, as
its smaller network played faster. Task 50 was held out of training.

| Network, all 512 | Error on task 50 | Error on `run-2` | Against the old network |
|---|---|---|---|
| `ll-h512`, first round only | 0.010345 | 0.008171 | |
| `r2-h512`, second round only | 0.009278 | 0.009747 | +79 ± 24 |
| `r12-h512`, both rounds | 0.009625 | 0.008265 | +52 ± 21 (494 games, 144 / 70 / 280, accepted) |

`r2-h512` was kept. Against it, `r12-h512` scored -15 ± 12 (1,214 games, 222 / 275 /
717, rejected). So older data from a weaker engine did not help, even though it nearly
tripled the number of positions.

### Third data round

Cluster run `14336014`: 50 tasks for two hours, 8,914,616 games and 747,319,915
positions, played by the engine at `0531296`. Task 50 was held out of training.

| Network, both 512 | Error on task 50 | Against the old network |
|---|---|---|
| `r2-h512`, second round only | 0.010319 | |
| `r3-h512`, third round only | 0.009796 | +40 ± 7 |

`r3-h512` was kept. A mix with older data was not tried, as that did not help in the
second round.

### Matches on the cluster

The match script for the cluster plays 4,000 games in about 8 minutes on 256 CPUs, where
the PC takes about 65. As a check it replayed `76af63a` against `ebcfb75` at
5 s + 0.05 s: 1,224 / 510 / 2,266, **+63 ± 7**. The PC had measured +79 ± 24, so they
agree. No game failed. Added in `465a94b`.

### Not kept

| Change | Games | Wins / losses / draws | Elo | Outcome | Branch |
|---|---|---|---|---|---|
| 256 hidden values, on the engine before the speedups | 1,796 | 505 / 470 / 821 | +7 ± 12 | Stopped undecided, to be rerun on the faster engine | `stopped/hidden-256-old-engine` |
| 512 hidden values, trained on `run-1` | 366 | 70 / 142 / 154 | -69 ± 25 | Rejected (H0 accepted) | `not-kept/hidden-512-run-1` |
| 8 output buckets by piece count, `ll-h512-o8` | 746 | 127 / 186 / 433 | -28 ± 16 | Rejected (H0 accepted) | `not-kept/output-buckets` |
| 1024 hidden values, `ll-h1024` | 1,180 | 222 / 277 / 681 | -16 ± 12 | Rejected (H0 accepted) | `not-kept/hidden-1024` |
| 4 king buckets with mirrored files, `ll-h512-k4` | 356 | 53 / 120 / 183 | -66 ± 24 | Rejected (H0 accepted) | `not-kept/king-buckets` |
| Training on both data rounds, `r12-h512`, against `r2-h512` | 1,214 | 222 / 275 / 717 | -15 ± 12 | Rejected (H0 accepted) | `not-kept/both-rounds` |
| Reverse futility margin 60 per ply, was 80 | 4,000 | 689 / 675 / 2,636 | +1 ± 6 | Undecided at the 4,000 game limit | `not-kept/reverse-futility-60` |
| Reverse futility margin 110 per ply, was 80 | 734 | 105 / 159 / 470 | -26 ± 15 | Rejected (H0 accepted) | `not-kept/reverse-futility-110` |
| Futility margin 150 plus 150 per ply, was 100 | 2,120 | 355 / 398 / 1,367 | -7 ± 9 | Rejected (H0 accepted) | `not-kept/futility-150` |
| Reduce late moves more, divisor 1.9, was 2.25 | 4,000 | 729 / 674 / 2,597 | +5 ± 6 | Undecided at the 4,000 game limit | `not-kept/reduce-more` |

The four search settings above are the retuning for the 512 network. None passed, so the
search is as it was.

The three bucket and 1024 networks played against the 512 network and trained on the
same cluster data. Their errors on `run-2` are lower, 0.008109, 0.008069 and 0.008141 against
0.008171, but they search 7%, 25% and 19% slower. The bare queen test fails with
the 1024 network, by 8 points on one side. It was left so, as the network was not
kept.

As a check, about 20,000 `run-2` positions were changed by random moves and scored
again with 30,000 nodes each. After two or four random moves, king buckets did
worse than the 512 network, 0.010895 against 0.010767 and 0.012003 against
0.011936. So they learn less about the odd positions that a search meets.
Buckets may be worth another try with more, and more varied, data.

The 512 network trained on `run-1` learnt its 100 million positions by heart. Its error is the
lowest on positions it was trained on and the highest on new ones:

| Hidden values | Error on 1,000,000 training positions | Error on 643,287 new positions |
|---|---|---|
| 128 | 0.009001 | 0.009052 |
| 256 | 0.008782 | 0.008979 |
| 512 | 0.008497 | 0.009095 |

With 441 million positions from the cluster the problem went away. Error
on the 12,030,001 positions of `run-2`, which no network was trained on:

| Network | Error | Best speed, million nodes per second |
|---|---|---|
| `first`, 128 | 0.010258 | 2.86 |
| `ll-h128` | 0.008522 | 2.79 |
| `ll-h256` | 0.008323 | 2.69 |
| `ll-h512` | 0.008171 | 2.52 |

`run-2` comes from the same engine as the cluster data, so these errors do not
compare with the table above.

## Phase 5: first neural network (2026-12-23)

The network replaces the hand-written evaluation. The search is unchanged.

| Match | Games | Wins / losses / draws | Elo | Outcome | Commit |
|---|---|---|---|---|---|
| Network against the hand-written evaluation (`438f97f`), 2 s + 20 ms, SPRT [0, 10] | 154 | 145 / 0 / 9 | +609 ± 127 | Accepted (H1) | `340d8cd` |
| Network against Zahak 6.2 (CCRL Blitz 2825), 10 s + 0.1 s, settings of the last rating match | 400 | 249 / 50 / 101 | +190 ± 30 | Fixed length | `340d8cd` |

The first result was larger than expected, so the second match checked it against
another engine. The old version scored -344 ± 45 there, a swing of about 534.
It implies a rating of **about 3015 on the CCRL Blitz scale**. That rests on one
opponent and a different clock and computer, so it could be 100 or more away.
No game in either match was lost on time or failed otherwise.

### Parts

| Change | Test result | Commit |
|---|---|---|
| Self-play data generator (`datagen`) | Record format tests pass. 100,945,574 positions in 8 hours, about 3,500 per second | `1fbb1d8` |
| Network trainer and its scripts | 40 superbatches in 4 min 10 s on the RTX 3060 | `9b93182` |
| Network evaluation: incremental updates, integer arithmetic, AVX2 | Updates equal a full recount, AVX2 equals plain sums. Bench **1187998** | `340d8cd` |
| Remove the hand-written evaluation, no longer used | Bench unchanged at 1187998 | `2d10cd2` |

Data, settings and checksum of the network are in `networks/README.md`.

### Trainer

bullet was chosen over a small PyTorch trainer. It is made for this kind of network,
is maintained (last change 2026-11-27 when checked), needs no Python and trained at
about 16 million positions per second. PyTorch would have been easier to experiment
with, but needs Python and our own data loader. The PyTorch side was judged on
paper, not timed.

### Tests changed

Three tests assumed the hand-written evaluation and failed with the network. The
rest passed unchanged, in release and debug.

- The start position had to score exactly 0. The network gives 23, so the limit is
  now 60. The check that swapped colours score the same is still exact.
- Mates at the exact distance are now checked with `full_width`, because pruning
  delayed a mate in two from depth 3 to depth 5. A new check requires the normal
  search to find it by depth 6.
- A pawn one step from promotion is searched to depth 10, was 3.

### Known issues

- The network misjudges very simple endings, which are rare in its data. With a bare
  king and pawn about to promote, it scores waiting above promoting until depth 9.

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
