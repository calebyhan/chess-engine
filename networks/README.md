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
