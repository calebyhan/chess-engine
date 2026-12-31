#!/bin/bash
#SBATCH --job-name=chess-train-one
#SBATCH --cpus-per-task=8
#SBATCH --mem=16g
#SBATCH --time=40
#SBATCH --output=build-%j.log
# Builds the one trainer in trainers/$VARIANT, after train-build.sbatch has run.
set -euo pipefail
module load cuda/13.0
export CUDA_PATH=${CUDA_PATH:-${CUDA_HOME:-$(dirname "$(dirname "$(command -v nvcc)")")}}
export LIBRARY_PATH=$CUDA_PATH/lib64/stubs:$CUDA_PATH/lib64
export RUSTUP_HOME=$PWD/rust/rustup CARGO_HOME=$PWD/rust/cargo
export PATH=$CARGO_HOME/bin:$PATH
# Other trainers share the target folder and the name of the program.
touch "trainers/$VARIANT/src/main.rs"
(cd "trainers/$VARIANT" && cargo build --release --target-dir ../../target 2>&1 | tail -5)
cp target/release/trainer "bin/trainer-$VARIANT"
sha256sum "bin/trainer-$VARIANT"
echo finished
