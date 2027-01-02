# Networks

`net.bin` is the network built into the engine. Each network made so far:

## first (2026-12-23)

- SHA-256: `C3659ABF394FF5901207240E5C64D21EF6C80FA9AB2305B92BB6C7012053089F`
- Shape: (768 inputs, 128 hidden) for each side, one output, squared clipped ReLU
- Data: `run-1`, 100,945,574 positions from 1,283,566 self-play games
  - Played by the engine with the hand-written evaluation, bench 2137211
  - 5,000 nodes per move, 8 or 9 random opening plies, seed 1001, 14 threads, 8 hours
  - White won 417,750, Black won 437,714, drawn 428,102
  - Kept only positions not in check, whose best move was no capture or
    promotion and whose score was no mate
- Training: `scripts\train.ps1 -Name first -Data data\run-1 -Superbatches 40`,
  4 minutes on an RTX 3060, final loss 0.008910
  - 40 superbatches of 6,104 batches of 16,384 positions, AdamW
  - Target: 70% search score, 30% game result
  - Learning rate from 0.001 down to 0.00001 along a cosine
  - Trainer: bullet at `d8a6bee2654fa47c2ac826a5562d72287d703016`

## ll-h128, ll-h256, ll-h512 (2026-12-23)

- SHA-256:
  - `ll-h128`: `9E622B0E4F0DA389C3ABEE6A84B3FB3860C157AAEC8DF79D82740ED4095A5E84`
  - `ll-h256`: `B441026C6BB5826CD78520804284A1557A09B7A29B19AAA598F8D79BAD03DC2B`
  - `ll-h512`: `D81F07550ED5C12F65F5E6E9103E02ACEB9D635CDD668435EBF9495F91BFBC85`
- Shape: as `first`, with 128, 256 and 512 hidden values
- Data: Longleaf runs `14247419` and `14247420`, 441,408,578 positions from
  5,163,822 self-play games
  - Played by the engine at `2958bc9` with the network `first`, bench 1189841
  - Same settings as `run-1`, but 50 tasks of 8 threads for 1 hour, each task
    with seed job number times 1000 plus task number
  - White won 1,529,252, Black won 1,582,771, drawn 2,051,799
- Training: `scripts\train.ps1 -Data <both runs> -Superbatches 40 -Hidden <size>`,
  otherwise as `first`
- Error on 12,030,001 unseen positions (`run-2`, 44 minutes on the PC, seed 2001,
  same engine): 0.008522, 0.008323 and 0.008171. For `first` it is 0.010258.

## Not in the engine: ll-h1024, ll-h512-o8, ll-h512-k4 (2026-12-24)

- SHA-256:
  - `ll-h1024`: `A907FBDA73E87612F861191687ACE5AF4007ABF6CB035C1593E42C8E45B3B3CB`
  - `ll-h512-o8`: `345E1D1BD3CC56E727C7405B2D88517CEE62E6FC4E33FC3920360CBE1E4C93D0`
  - `ll-h512-k4`: `E82996D0967366743FB5A575DE960D42FC66F136773FF1649E45F0DF113D9F79`
- Shape: 1024 hidden values; 512 with 8 output buckets by piece count; 512 with
  4 king buckets and mirrored files
- Data and training: as `ll-h512`. The bucket networks need the trainer on the
  branches `not-kept/output-buckets` and `not-kept/king-buckets`
- Error on `run-2`: 0.008069, 0.008109 and 0.008141. All three lost their matches.

## r2-h512 and r12-h512 (2026-12-24)

- SHA-256:
  - `r2-h512`: `0FDAF28EA22DEF640C882C0CE26F40A63639397244AFA630FBF788BAAB900AD9`
  - `r12-h512`: `D4ED6ABB94141F16E63F7056F558B90167402AFAC56CAC4B86667C9DCF7AF264`
- Shape: 512 hidden values
- Data: Longleaf run `14311991`, 254,123,980 positions from 2,999,863 self-play games
  - Played by the engine at `ebcfb75` with the network `ll-h512`, bench 1401542
  - Same settings as `run-1`, but 50 tasks of 8 threads for 1 hour, each task
    with seed job number times 1000 plus task number
  - White won 928,315, Black won 941,175, drawn 1,130,373
  - Task 50, 5,289,481 positions, was held out for measuring error
- Training: as `ll-h512`. `r2-h512` used tasks 1 to 49, 248,834,499 positions.
  `r12-h512` used those and all the data of `ll-h512`, 690,243,077 positions
- Error on task 50: 0.009278 and 0.009625. For `ll-h512` it is 0.010345.

## r3-h512 (2026-12-24)

- SHA-256: `1F6DA1BAC6CB33C73F38079C3ED3B26590F6DDB0271002BC0BBC2EF3768A0AB5`
- Shape: 512 hidden values
- Data: Longleaf run `14336014`, 747,319,915 positions from 8,914,616 self-play games
  - Played by the engine at `0531296` with the network `r2-h512`, bench 1044447
  - Same settings as run `14311991`, but 2 hours for each task
  - White won 2,682,956, Black won 2,681,523, drawn 3,550,137
  - Task 50, 17,509,427 positions, was held out for measuring error
- Training: as `r2-h512`, on tasks 1 to 49, 729,810,488 positions
- Error on task 50: 0.009796. For `r2-h512` it is 0.010319.

Trained later than `r3-h512` on the same data, tasks 1 to 49 of run `14336014`
(2026-12-25). All use the settings of `r2-h512` except as given. "8 output buckets"
means one set of output weights for each range of the number of pieces.

| Name | Hidden values | Superbatches | Trained on | SHA-256 | In the engine |
|---|---|---|---|---|---|
| `r3-h1024` | 1,024 | 40 | PC | `9dcbe63b85076f1ddde15258adb6dcc89977865f29e5fc0ba6ca3be833160ca7` | From `5e6626f` |
| `r3-h1024-o8` | 1,024, 8 output buckets | 60 | Longleaf | `4f555075ddc4412df5e171f8942d1b36e25dd27eaab5a879d5e972b7883d77c1` | From `8c4543e` |
| `r3-h1536-o8-200` | 1,536, 8 output buckets | 200 | Longleaf | `5bf48014140dce134823b9a024eb61e98c8a3bb355fb3638747d66b54d4c2354` | From `31f378e` |
| `r3-h1024-120` | 1,024 | 120 | Longleaf | `af9fbfddb96b5705f01271188cf82c3f5df8f01989ff4e9aa7291476dd50c2e3` | No, replaced before use |
| `r3-h1536` | 1,536 | 60 | Longleaf | `eac295b4573a3d42b2fbcfe87a2c7651ccf215ac7f6428ef32665e35b2144643` | No, replaced before use |
| `r3-h512-o8` | 512, 8 output buckets | 40 | PC | `6c55573ad9668e66f218fe5b9adc1dadfaa14711eb8d19edd3774e9df4246a51` | No, not matched |
| `r3-h1024-k4` | 1,024, 4 king buckets | 60 | Longleaf | `c982c49b3bd451dd8f10073e14dd7ac6ab3a7e81623b1fb280f3bc4c0089235f` | No, lost its match |
| `r3-h2048-o8-200` | 2,048, 8 output buckets | 200 | Longleaf | `db6da4edf6843723982ecbcbae3e44db8b19e66642501d22b926f56162b84abc` | No, lost its match |

## r34-h1536-o8-200 (2026-12-25)

- SHA-256: `65353d5705ed69a9f3c2cff67f53d602e438601d5a91174aa865cf832358c149`
- Shape: 1,536 hidden values, 8 output buckets, as `r3-h1536-o8-200`
- Data: tasks 1 to 49 of run `14336014` and tasks 1 to 31 of run `14373707`, shuffled
  together, 1,156,483,263 positions
  - Run `14373707` has 440,327,175 positions from 4,771,397 self-play games, 32 tasks of
    8 threads for 3 hours, played by the engine at `231e646` with the network
    `r3-h1024-o8`, bench 276502, 5,000 nodes per move
  - White won 1,183,905, Black won 1,166,592, drawn 2,420,900
  - Its task 32 was held out
- Training: on Longleaf, 200 superbatches, otherwise as `r3-h1536-o8-200`

Trained with the trainer on the branch `not-kept/layers-r34`, which adds layers of 16 and
32 values, and not in the engine. The engine uses such networks after `arrange` has put
their hidden values in a faster order.

| Name | Hidden values | Data | Error on part 0 of task 50 of run `14336014` | SHA-256 |
|---|---|---|---|---|
| `r3-h1536-L-200` | 1,536 | Round three | 0.009068 | `80ef2d225489f416febf0799fdef20d48baa3ad2bff6a6bfef123f9f2f53fd29` |
| `r4-h1536-L-200` | 1,536 | Round four, tasks 1 to 31 | 0.009705 | `99fa918b6987c5a4c73d5e3babd8c530853cc103ca8f95708991f233d1d4a3c0` |
| `r34-h1536-L-200` | 1,536 | Both | 0.009090 | `555e329cd3e3be4c52dc9ca5e879e8da03ae4929fec26c18959b4f688e41bdd3` |
| `r34-h1024-L-200` | 1,024 | Both | 0.009214 | `dfa903ea8c079a3c3ba3c3e32822adb9a82f289ebd697bfbf02079dba5e254ec` |

For `r3-h1536-o8-200` this error is 0.009246.

## Data round five (2026-12-25)

Run `14385268` on Longleaf has 199,641,855 positions, 32 tasks of 8 threads for 2 hours,
played by the engine at `4328ddd` with the network `r3-h1536-o8-200`, bench 498435, 5,000
nodes per move. Task 32 is held out.

## r345-h1536-o8-200 (2026-12-25)

- SHA-256: `df63ece99b7997527aedf9f7b4a555b094da40ec936b82c232f74f3a992b27b0`
- Shape: 1,536 hidden values, 8 output buckets, as `r34-h1536-o8-200`
- Data: that of `r34-h1536-o8-200` and tasks 1 to 31 of run `14385268`, shuffled together
- Training: on Longleaf, 200 superbatches, otherwise as `r34-h1536-o8-200`

## Data round six (2026-12-25)

Run `14399703` on Longleaf has 329,418,292 positions from 3,320,942 games, 32 tasks of 8
threads for 3 hours, played by the engine at `1de2c1b` with the network
`r345-h1536-o8-200`, bench 1029538, 5,000 nodes per move. Task 32 is held out.

## r3456-h1536-o8-200 (2026-12-25)

- SHA-256: `230f743a90422ffa7a9ecff3654231bdddb3a3b5eb1c0afe4e01a7eada8d7750`
- Shape: 1,536 hidden values, 8 output buckets, as `r345-h1536-o8-200`
- Data: that of `r345-h1536-o8-200` and tasks 1 to 31 of run `14399703`, shuffled together
- Training: on Longleaf, 200 superbatches, otherwise as `r345-h1536-o8-200`

## Uneven games (2026-12-25)

Run `14413951` on Longleaf has 118,774,783 positions from 2,202,349 games, 32 tasks of 8
threads for 1 hour, played by the engine at `b5b3b9a` with the network
`r3456-h1536-o8-200`, bench 1517549, 5,000 nodes per move. In every game one side starts
with one or two pieces missing. Task 32 is held out.

Not in the engine: `r3456h-h1536-o8-200`, SHA-256 `83511d326646...`, and the layered
`r3456h-h1536-L-200`, `1d06460077f6...`. Both trained on the data of `r3456-h1536-o8-200`
and tasks 1 to 31 of this run, 1,782,863,879 positions, otherwise as before.

## r3456s-h1536-L-200 (2026-12-26)

- SHA-256: `2c925d85dd6c48aefef912d9b6cc4bd15143c2bf9a12d1693514d44cf19f8682` after
  `arrange` with part 0 of task 50 of run `14336014`, `7674814f088f...` as trained
- Shape: 1,536 hidden values, then layers of 16 and 32, all after the hidden one in 8 sets
  chosen by the number of pieces
- Data: that of `r3456-h1536-o8-200` and tasks 1 to 5 of run `14413951`, shuffled together,
  1,683,954,382 positions, 15,605,171 of them from the uneven games
- Training: on Longleaf, 200 superbatches, otherwise as `r3456-h1536-o8-200`
- Error on part 0 of task 50 of run `14336014`: 0.009145. For `r3456-h1536-o8-200` it is
  0.009358.

## Data round seven (2026-12-26)

Run `14462366` on Longleaf has 330,368,302 positions from 3,260,570 games, 32 tasks of 8
threads for 4 hours, played by the engine at `9c780f1` with the network
`r3456s-h1536-L-200`, bench 917259, 5,000 nodes per move. Task 32 is held out.

## Data round eight (2026-12-26)

Run `14475834` on Longleaf has 329,534,878 positions from 3,252,799 games, made like round
seven by the same engine. Task 32 is held out.

## r3456s-h1536-LM-200 (2026-12-26)

- SHA-256: `8677e030f86293a2d4599a9534a3ccb84e7c21f482d0d80b2d47e0e4bc97f710` after
  `arrange` with part 0 of task 50 of run `14336014`, `a69d6c14b32f...` as trained
- Shape: that of `r3456s-h1536-L-200`, but each side sees the board mirrored when its own
  king is on files e to h
- Data and training: as `r3456s-h1536-L-200`
- Error on part 0 of task 50 of run `14336014`: 0.009121, before 0.009145. On part 0 of task
  32 of run `14399703` 0.008436, before 0.008546, and of run `14462366` 0.008567, before
  0.008556

## r345678s-h1536-LM-200 (2026-12-26)

- SHA-256: `13ae287b31c9c9f9cff05a4ce82176d06a828e792b0c48014004d898ab101442` after
  `arrange` with part 0 of task 50 of run `14336014`, `a8bbd8cb2453...` as trained
- Shape: as `r3456s-h1536-LM-200`
- Data: that of `r3456-h1536-o8-200`, tasks 1 to 31 of runs `14462366` and `14475834`, and
  tasks 1 to 10 of run `14413951`, shuffled together, 2,333,480,497 positions, 31053139
  of them from the uneven games
- Training: on Longleaf, 200 superbatches, otherwise as before
- Error on part 0 of task 50 of run `14336014`: 0.009419, before 0.009121. On part 0 of task
  32 of run `14399703` 0.008263, before 0.008436, and of run `14462366` 0.008271, before
  0.008567

## r345678s-h1536-LM-400 (2026-12-26)

- SHA-256: `1f46716b5f15e559ff161d8524672b7b44fa0c848de8a40515267b46d24e4329` after
  `arrange` with part 0 of task 50 of run `14336014`, `9ebc1a8b0eac...` as trained
- Shape and data: those of `r345678s-h1536-LM-200`
- Training: on Longleaf, 400 superbatches, otherwise as before
- Error on part 0 of task 50 of run `14336014`: 0.009322, before 0.009419. On part 0 of task
  32 of run `14399703` 0.008253, before 0.008263, and of run `14462366` 0.008284, before
  0.008271

## Data round nine (2026-12-26)

Run `14500409` on Longleaf has 414,201,921 positions from 4,092,780 games, 32 tasks of 8
threads for 4 hours, played by the engine at `795cbef` with the network
`r345678s-h1536-LM-200`, bench 525452, 5,000 nodes per move. Task 32 is held out.

## r345678s-h1536-LMK-400, in the engine (2026-12-26)

- SHA-256: `71e81851897043c009495aea449a952485e1ad1a18dbd713e20b34f14bedf53f` after
  `arrange` with part 0 of task 50 of run `14336014`, `5407d3651d21...` as trained
- Shape: that of `r345678s-h1536-LM-400`, with four sets of input weights. Which one a side
  uses depends on its own king: on the first rank on files a, b, g and h, on the rest of the
  first rank, on the second rank, or further up. In training each set is the sum of its own
  weights and weights that all have in common
- Data and training: as `r345678s-h1536-LM-400`
- Error on part 0 of task 50 of run `14336014`: 0.009214, before 0.009322. On part 0 of task
  32 of run `14399703` 0.008118, before 0.008253, of run `14462366` 0.008105, before 0.008284,
  and of run `14500409` 0.008620, before 0.008786

## Data rounds ten and eleven (2026-12-27)

Both on Longleaf, 32 tasks of 8 threads, 5,000 nodes per move, task 32 held out. No network
has been trained on them yet.

- Run `14511645`: 362,460,623 positions from 3,563,382 games in 4 hours, played by the engine
  at `9e877c8` with the network `r345678s-h1536-LM-400`, bench 975579
- Run `14520098`: 142,137,850 positions from 1,396,243 games in 1.5 hours, played by the engine
  at `b5fafb0` with the network `r345678s-h1536-LMK-400`, bench 1206699

## r3456789s-h1536-LMK-400, not in the engine (2026-12-27)

- SHA-256: `8c89a6af61dfe264174dd503490855996f1addbb0e1c77678e99622392216204` after
  `arrange` with part 0 of task 50 of run `14336014`, `1e52689f29b9...` as trained
- Shape and training: those of `r345678s-h1536-LMK-400`
- Data: 2,734,382,413 positions of rounds three to nine
- Error on part 0 of task 50 of run `14336014`: 0.009322, against 0.009214 for the network in
  the engine. On part 0 of task 32 of run `14399703` 0.008023, against 0.008118, of run
  `14462366` 0.007982, against 0.008105, of run `14500409` 0.008415, against 0.008620, and of
  run `14511645` 0.008451, against 0.008622
- Its match was stopped early, see `CHANGELOG.md`

## teacher-LMK and same-LMK, not in the engine (2026-12-27)

- SHA-256 after `arrange` with part 0 of task 50 of run `14336014`:
  - `teacher-LMK`: `c3810d010130c47f173a93237f5759aaf32e2437682019195e34c048724d1a29`,
    `add5ce0483a6...` as trained
  - `same-LMK`: `0f0f54b5511563944dfb29feb46503e6ac6adafe27ae190b24760de2854eb19c`,
    `ce74620efdde...` as trained
- Shape: that of `r345678s-h1536-LMK-400`, 400 superbatches
- Data: 3,227,879,698 positions of rounds three to eleven, the folders listed in
  `teacher/runs.sh`. `same-LMK` learnt their own scores and results. `teacher-LMK` learnt the
  scores of the teacher `p256-420` alone (`RESULT_SHARE=0`), made by `teacher/rescore.sbatch`
- Teacher `p256-420`: 256 values per piece, 8 layers, trained on the same positions for seven
  hours on one L40S by `teacher/teacher.sbatch`
- Error on part 0 of the held-out tasks, against 70% search score and 30% result:

| Run | In the engine | `teacher-LMK` | `same-LMK` | The teacher |
|---|---|---|---|---|
| `14336014` | 0.009214 | 0.009543 | 0.009628 | 0.008919 |
| `14399703` | 0.008118 | 0.008061 | 0.008175 | 0.007181 |
| `14462366` | 0.008105 | 0.008002 | 0.008151 | 0.007097 |
| `14500409` | 0.008620 | 0.008428 | 0.008566 | 0.007485 |
| `14511645` | 0.008622 | 0.008424 | 0.008563 | 0.007479 |
| `14520098` | 0.008488 | 0.008465 | 0.008582 | 0.007462 |

## Errors since the engine rounds (2026-12-27)

From `9757fc7` on, the engine rounds the products of the hidden layer instead of cutting them
off. The errors above were measured before. For the network in the engine,
`r345678s-h1536-LMK-400`, they are now 0.009244, 0.008086, 0.008069, 0.008573, 0.008577 and
0.008427 on part 0 of the held-out tasks of runs `14336014`, `14399703`, `14462366`,
`14500409`, `14511645` and `14520098`.

## Networks of the night (2026-12-31)

All have the shape of `r345678s-h1536-LMK-400` and went through `arrange` with part 0 of task 50 of
run `14336014`. A superbatch is about 100 million positions, and the learning rate falls along a cosine.

New data, made by the tip of the branch `finetune` and by `61aa41b` with the changes of the branch `wander`:

| Run | Settings | Positions | Games |
|---|---|---|---|
| `15015046` | 20,000 nodes per move instead of 5,000 | 76,708,371 | 661,703 |
| `15050344` | 5,000 nodes per move, 4% of the moves random (`STRAY=4` on the branch `wander`) | 166,093,372 | 2,166,630 |

`full-w`, in the engine from `d76c560` until `6a42bf1`:

- SHA-256: `66b4c4846f232db301cffcaba7e184b9ead41f50def44d4bcd1de670f9db7fd6`,
  `bd3556d6030d0b86eb67e78737cbc166368804abd0885318a48ecdc1292e25c3` as trained
- Data: 2,494,619,847 positions. Tasks 1 to 49 of `14336014`; 1 to 31 of `14373707`, `14385268`,
  `14399703`, `14462366` and `14475834`; 1 to 10 of `14413951`; 1 to 29 of `15050344`
- Training: from nothing, 400 superbatches, learning rate from 0.001 down to 0.00001, 30% game result,
  2 hours 10 minutes on an L40S

The others started from the network in the engine at the time, with the trainer of the branch
`finetune`, and ended at a learning rate of 0.000001. None is in the engine:

| Network | SHA-256 as trained, arranged | Positions | Superbatches | First learning rate | Game result |
|---|---|---|---|---|---|
| `ft-w` | `924e39e85180`, `adcf9761a5cc` | 1,224,386,715: `14336014`, `14462366`, `15050344` and 5 tasks of `14413951` | 60 | 0.0002 | 30% |
| `ft-deep` | `04c08df8cfcc`, `898e9a0b351d` | 73,779,228: tasks 1 to 29 of `15015046` | 10 | 0.00005 | 30% |
| `ft-mix` | `2e9ea71e924a`, `ddd43a2d50f5` | 658,370,115: those and tasks 1 to 29 of `14462366` and `14475834` | 30 | 0.0001 | 30% |
| `ft-mix-r1` | `52c2bba3246a`, `4a73dde51bce` | as `ft-mix` | 30 | 0.0001 | 10% |
| `ft-mixhot` | `b2868c053d1d`, `805ee2de3dc3` | as `ft-mix` | 40 | 0.0003 | 30% |
| `ft-deep78-long` | `fb2e2ded30ea`, `d522383d98e2` | as `ft-mix` | 100 | 0.0005 | 30% |
| `ft-mix-u` | `b2399c9a9dd8`, `c4db375ad40f` | 673,975,286: those and tasks 1 to 5 of `14413951` | 40 | 0.0002 | 30% |
| `ft-long-u` | `520f85c8f8ab`, `84b5c27921db` | as `ft-mix-u` | 100 | 0.0005 | 30% |

Error on part 0 of the held-out tasks (50, 32, 32, 30 and 30):

| Run | `r345678s-h1536-LMK-400` | `full-w` | `ft-w` | `ft-mix` | `ft-mix-u` | `ft-long-u` | `ft-deep78-long` |
|---|---|---|---|---|---|---|---|
| `14336014` | 0.009244 | 0.009278 | 0.009151 | 0.010736 | 0.010741 | 0.010890 | 0.010817 |
| `14399703` | 0.008086 | 0.007997 | 0.008322 | 0.008208 | 0.008258 | 0.008390 | 0.008365 |
| `14462366` | 0.008069 | 0.007994 | 0.008320 | 0.007932 | 0.007973 | 0.008103 | 0.008091 |
| `15015046` | 0.008018 | 0.007954 | 0.008404 | 0.007286 | 0.007380 | 0.007534 | 0.007561 |
| `15050344` | 0.006328 | 0.006192 | 0.006462 | | | | |

`ft-deep`, `ft-mix`, `ft-mix-r1` and `ft-mixhot` fail the test that a queen up scores more than 800.
The matches are in `CHANGELOG.md`.

## full-x and full-n (2027-01-01)

`full-x` is in the engine since `6a42bf1`. `full-n` is not.

- SHA-256 after `arrange` with part 0 of task 50 of run `14336014`:
  - `full-x`: `0c364f9c1d16fbee16ee0ade3ba8d307acdc4abf9168f4e348924d7ee5a8e24d`,
    `bc62837bd3bc4eac8afe41c2ccd6f9e0aec0a98aad6666dc4e8c0ef252989cc6` as trained
  - `full-n`: `c19a58c8a6c1581d044f09584fba16eff3fb63c3269faeec310eac2590239162`,
    `04557618cbf55ccb3bb76e63d6d74fce1980a4ce802399d04647b3dde4435b97` as trained
- New data: run `15138108`, 935,970,055 positions from 12,943,033 games by the branch `wander-again`
  (`b85f0c0`), 5,000 nodes per move, 4% of the moves random, 80 tasks of 4 hours. Task 80 was held out
- `full-x`: 3,414,164,294 positions, those of `full-w` and tasks 1 to 79 of the new run
- `full-n`: 2,257,681,031 positions, the same without runs `14336014` and `14373707`
- Shape and training: those of `full-w`, 2 hours 8 minutes each on an L40S
- Error on part 0 of the held-out tasks:

| Run | `full-w` | `full-x` | `full-n` |
|---|---|---|---|
| `14336014` | 0.009278 | 0.009698 | 0.010904 |
| `14399703` | 0.007997 | 0.007934 | 0.008110 |
| `14462366` | 0.007994 | 0.007871 | 0.007901 |
| `15015046` | 0.007954 | 0.007657 | 0.007236 |
| `15050344` | 0.006192 | 0.005799 | 0.005497 |
| `15138108` | 0.006616 | 0.006233 | 0.005851 |

## attacks-768 and attacks-1024 (2027-01-01)

`attacks-768` was in the engine from `80470ce` until `attacks-768-long` below took its place. Both tell which piece attacks or defends which, as `pairs-1024` of December did, but
without pairs that say the same twice, and on more data.

- SHA-256 after `arrange` with part 0 of task 50 of run `14336014`:
  - `attacks-768`: `dc1d4d5f808a56eefa2a7c3a45c05b928fea6e9fe8b10aff71f8b0d7b8ae8131`,
    `69bdcb78b39a...` as trained
  - `attacks-1024`: `1eff88fccd36d0aae14eee73820cedb4ccbbec5fdd85b43cb9152a8673506bcf`,
    `10c9a658bd14...` as trained
- Shape: 768 inputs for the pieces in 4 king areas and 53,564 for the pairs, whose weights take 8 bits, 768 or 1,024
  hidden values, then layers of 16 and 32 in 8 sets
- Data: that of `full-x`, 3,414,164,294 positions
- Training: on Longleaf, 400 superbatches, the next layer's weights rounded as in the engine, otherwise as `full-x`.
  2 h 22 min and 3 h 2 min on an RTX Pro 6000

| Error on part 0 of | `full-x` | `attacks-768` | `attacks-1024` |
|---|---|---|---|
| `14336014`, task 50 | 0.009698 | 0.009626 | 0.009633 |
| `14399703`, task 32 | 0.007934 | 0.007771 | 0.007736 |
| `14462366`, task 32 | 0.007871 | 0.007695 | 0.007668 |
| `15015046`, task 30 | 0.007657 | 0.007476 | 0.007409 |
| `15050344`, task 30 | 0.005799 | 0.005604 | 0.005560 |
| `15138108`, task 80 | 0.006233 | 0.005972 | 0.005942 |

## attacks-768-long and attacks-512 (2027-01-01)

`attacks-768-long` was in the engine from `ec07134` until `attacks-768-y` below took its place. `attacks-512` never was.

- SHA-256 after `arrange` with part 0 of task 50 of run `14336014`:
  - `attacks-768-long`: `0a7118e0a55bc4a8accb827e3d3700113faf235ccac27d11899ac0cad3529cdb`,
    `60296f8d41c4...` as trained
  - `attacks-512`: `d2080787ce1d12c58feef06fe4491367e9078f72ce010e310b50104482a4e8fd`,
    `fecb65f70b55...` as trained
- Shape: as `attacks-768`, the second with 512 hidden values
- Data: that of `full-x`
- Training: `attacks-768-long` for 800 superbatches, with the learning rate falling over all of them, 5 h 2 min on an RTX
  Pro 6000. `attacks-512` for 400, 3 h 11 min on an L40S. Otherwise as `attacks-768`

| Error on part 0 of | `attacks-768` | `attacks-768-long` | `attacks-512` |
|---|---|---|---|
| `14336014`, task 50 | 0.009626 | 0.009638 | 0.009691 |
| `14399703`, task 32 | 0.007771 | 0.007757 | 0.007884 |
| `14462366`, task 32 | 0.007695 | 0.007701 | 0.007830 |
| `15015046`, task 30 | 0.007476 | 0.007486 | 0.007611 |
| `15050344`, task 30 | 0.005604 | 0.005557 | 0.005740 |
| `15138108`, task 80 | 0.005972 | 0.005956 | 0.006133 |

## attacks-768-y (2027-01-02)

In the engine.

- SHA-256 after `arrange` with part 0 of task 50 of run `14336014`:
  `82d2d75b65157696d5f6f48aa05b66df7251f7242740eb53efec4290639cd3f8`
- Shape: as `attacks-768`
- Data: that of `full-x` and tasks 1 to 74 of run `15378882`, about 4.23 billion positions
- Training: as `attacks-768-long`, 800 superbatches, 8.5 hours on Longleaf

| Error on part 0 of | `attacks-768-long` | `attacks-768-y` |
|---|---|---|
| `14336014`, task 50 | 0.009638 | 0.009929 |
| `14399703`, task 32 | 0.007757 | 0.007726 |
| `14462366`, task 32 | 0.007701 | 0.007614 |
| `15015046`, task 30 | 0.007486 | 0.007218 |
| `15050344`, task 30 | 0.005557 | 0.005334 |
| `15138108`, task 80 | 0.005956 | 0.005685 |
| `15378882`, task 75 | 0.005987 | 0.005642 |
