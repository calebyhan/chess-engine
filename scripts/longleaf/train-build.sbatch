#!/bin/bash
#SBATCH --job-name=chess-train-build
#SBATCH --cpus-per-task=8
#SBATCH --mem=16g
#SBATCH --time=40
#SBATCH --output=build-%j.log
# Builds the trainers and bullet's shuffler. Rust goes into this folder only.
set -euo pipefail
hostname
module load cuda/13.0
echo "CUDA at ${CUDA_HOME:-none} ${CUDA_PATH:-none}"
export CUDA_PATH=${CUDA_PATH:-${CUDA_HOME:-$(dirname "$(dirname "$(command -v nvcc)")")}}
export LIBRARY_PATH=$CUDA_PATH/lib64/stubs:$CUDA_PATH/lib64
export RUSTUP_HOME=$PWD/rust/rustup CARGO_HOME=$PWD/rust/cargo
export PATH=$CARGO_HOME/bin:$PATH
if [[ ! -x $CARGO_HOME/bin/cargo ]]; then
    curl -sSfL -o rustup-init https://static.rust-lang.org/rustup/dist/x86_64-unknown-linux-gnu/rustup-init
    curl -sSfL https://static.rust-lang.org/rustup/dist/x86_64-unknown-linux-gnu/rustup-init.sha256 | awk '{print $1"  rustup-init"}' | sha256sum -c
    chmod +x rustup-init
    ./rustup-init -y -q --no-modify-path --profile minimal --default-toolchain 1.100.1
fi
[[ -d bullet ]] || git clone -q https://github.com/jw1912/bullet bullet
git -C bullet checkout -q d8a6bee2654fa47c2ac826a5562d72287d703016
mkdir -p bin
(cd bullet && cargo build --release --package bullet-utils --target-dir ../target-utils 2>&1 | tail -5)
cp target-utils/release/bullet-utils bin/
for v in main output-buckets king-buckets; do
    # One folder for all, so the libraries are built once. Touched, because
    # cargo would otherwise take the variants for the same program.
    touch "trainers/$v/src/main.rs"
    (cd "trainers/$v" && cargo build --release --target-dir ../../target 2>&1 | tail -5)
    cp target/release/trainer "bin/trainer-$v"
done
sha256sum bin/*
ldd bin/trainer-main
echo finished
