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
