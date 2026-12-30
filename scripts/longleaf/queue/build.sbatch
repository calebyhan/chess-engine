#!/bin/bash
#SBATCH --job-name=chess-build
#SBATCH --cpus-per-task=8
#SBATCH --mem=8g
#SBATCH --time=30
#SBATCH --no-requeue
#SBATCH --output=builds/build-%j.log
# Builds COMMIT from repo.git into builds/COMMIT, and runs the tests if CHECK is 1.
# bench.txt is written last and says that the program is good. Otherwise `failed`
# says why it is not. Rust is the one that train-build.sbatch installed.
set -uo pipefail
out=$PWD/builds/$COMMIT
fail() { echo "$1, see builds/build-$SLURM_JOB_ID.log" > "$out/failed"; exit 1; }
rust=${QUEUE_RUST:-$PWD/../chess-train/rust}
if [[ -d $rust ]]; then
    export RUSTUP_HOME=$rust/rustup CARGO_HOME=$rust/cargo PATH=$rust/cargo/bin:$PATH
fi
source=$(mktemp -d) || fail "no room for the source"
trap 'rm -rf "$source"' EXIT
git --git-dir=repo.git archive "$COMMIT" | tar -x -C "$source" || fail "could not read the commit"
cd "$source"
# Every ordinary node has AVX2, but not every one has AVX-512.
export RUSTFLAGS='-Ctarget-cpu=x86-64-v3'
if [[ $CHECK == 1 ]]; then
    cargo test --release --no-fail-fast || fail "tests failed"
fi
cargo build --release --bin chess-engine || fail "did not build"
cp target/release/chess-engine "$out/chess-engine" || fail "could not copy"
bench=$("$out/chess-engine" bench) || fail "bench failed"
sha256sum "$out/chess-engine" > "$out/sha256.txt"
echo "${bench%% *}" > "$out/bench.txt"
echo "bench $bench"
echo finished
