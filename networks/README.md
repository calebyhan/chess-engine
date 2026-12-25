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

## r3-h512, in the engine (2026-12-24)

- SHA-256: `1F6DA1BAC6CB33C73F38079C3ED3B26590F6DDB0271002BC0BBC2EF3768A0AB5`
- Shape: 512 hidden values
- Data: Longleaf run `14336014`, 747,319,915 positions from 8,914,616 self-play games
  - Played by the engine at `0531296` with the network `r2-h512`, bench 1044447
  - Same settings as run `14311991`, but 2 hours for each task
  - White won 2,682,956, Black won 2,681,523, drawn 3,550,137
  - Task 50, 17,509,427 positions, was held out for measuring error
- Training: as `r2-h512`, on tasks 1 to 49, 729,810,488 positions
- Error on task 50: 0.009796. For `r2-h512` it is 0.010319.
