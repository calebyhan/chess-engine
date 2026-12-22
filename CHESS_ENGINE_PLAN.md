# Chess engine project: plan for the coding agent

## Goal

Build a chess engine that is as strong as possible on one home PC: our own move generator, search and NNUE evaluation. The project is open-ended.

## Decisions already made

- **Scope:** own engine and own network. Do not copy code from other engines. Reading about published techniques is fine.
- **Language:** Rust for the engine. Python or a Rust trainer for training.
- **Roles:** the agent writes the code. The owner reviews at the end of each phase.

## Hardware

| Part | Spec |
|---|---|
| CPU | Intel i7-10700F, 8 cores, 16 threads |
| GPU | NVIDIA RTX 3060, 12 GB VRAM |
| RAM | 32 GB |
| C: (SSD) | 500 GB (465 GB usable), about 160 GB free |
| D: (HDD) | 1 TB, about 928 GB free |
| OS | Windows 11 Home (no Linux dual boot) |

Free space measured 2026-12-21. Check free space and tool versions before starting. Keep code and active training data on C:. Keep archived data, old networks and match logs on D:.

## Environment

- **Project folder:** `C:\Coding\chess-engine`.
- **Build natively on Windows** for now. Installed 2026-12-21: Git 2.56.1, Rust 1.100.1 (MSVC), Visual Studio 2022 C++ Build Tools. Python is not installed yet (needed in Phase 5).
- **Docker (later):** the owner wants to set up Docker eventually so that work does not depend on the Windows command line. On Windows 11 Home it needs WSL2, which uses space on C:. Ask before installing either. Before trusting match results from a container, check that timing is stable there.

## Rules for the agent

1. Work one phase at a time. Stop at the end of each phase, report results and wait for review.
2. Every change to playing strength must pass a match test before it is kept.
3. Change one thing per test.
4. Report test results as measured, including failures. Never weaken or skip a test to make it pass.
5. Ask before deleting data or networks, installing system-wide software, or running a job longer than 12 hours.
6. Verify that third-party tools are still maintained before adopting them.
7. Keep a `CHANGELOG.md` with each change, its test result and the commit.

## Phases

### Phase 1: correct move generation
- Board representation using bitboards, FEN parsing, legal move generation, make and unmake, Zobrist hashing.
- **Done when** these perft counts match exactly:

| Position (FEN) | Depth | Nodes |
|---|---|---|
| `rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1` | 6 | 119,060,324 |
| `r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1` | 5 | 193,690,690 |
| `8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1` | 6 | 11,030,083 |

### Phase 2: a playing engine
- UCI protocol, alpha-beta with iterative deepening, quiescence search, time management, draw detection.
- Simple evaluation: material and piece-square tables.
- A fixed-depth `bench` command that prints a node count, to catch unintended changes.
- **Done when** it plays 1,000 fast games with no crashes, illegal moves or time losses.

### Phase 3: testing setup
- Match runner such as `fastchess`, with a balanced opening book and games run in parallel.
- Sequential probability ratio test (SPRT) to accept or reject changes. Record the settings used.
- Start with 6 games at once and adjust after checking that timing stays stable.
- **Done when** a test of the engine against itself shows no significant difference, and a deliberately weakened version is rejected.

### Phase 4: search improvements
Add one at a time, each tested with SPRT:
1. Transposition table
2. Move ordering: captures by victim and attacker, killer moves, history
3. Principal variation search and aspiration windows
4. Null move pruning
5. Late move reductions
6. Futility and reverse futility pruning
7. Static exchange evaluation
8. Multithreading (Lazy SMP)

### Phase 5: first NNUE
- Generate training data from the engine's own self-play games, storing position, search score and game result.
- Start small: 768 inputs, one hidden layer of 128 per side, one output.
- Evaluate a trainer such as `bullet` (Rust) against a small PyTorch trainer, and explain the choice.
- Use incremental updates and quantized integer inference. Add SIMD.
- **Done when** the network beats the hand-written evaluation in SPRT.

### Phase 6: grow the network
- Repeat: generate data with the best engine, train, test, keep the winner.
- Try larger hidden layers, king-position input buckets and output buckets.
- Retune search settings after each major network change.

### Phase 7: play on Lichess
- Connect with `lichess-bot`.
- The owner creates a new account and API token. It must not have played any games, and upgrading it to a bot account cannot be undone. Ask before upgrading.
- Never commit the token.
- The engine must only play through the bot account.

## Data and storage

- Use a compact binary format. At about 32 bytes per position, 100 million positions take about 3.2 GB.
- Keep a record of which engine version and settings produced each dataset and network.

## Measuring progress

- **Main measure:** Elo gained against the previous version, from SPRT matches.
- **At milestones:** matches against a few fixed open-source engines of known rating.
- **After Phase 7:** Lichess bot rating. This is not comparable to human or engine-list ratings.

## First task

Check the hardware and tools, propose a repository layout, then build Phase 1. Stop for review when the perft counts match.
