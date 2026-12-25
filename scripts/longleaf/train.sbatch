#!/bin/bash
#SBATCH --job-name=chess-train
#SBATCH --cpus-per-task=8
#SBATCH --mem=24g
#SBATCH --gres=gpu:1
#SBATCH --no-requeue
#SBATCH --output=train-%x-%j.log
# Trains one network: trainer VARIANT, network NAME, HIDDEN, BATCHES, DATA
set -euo pipefail
module load cuda/13.0
hostname; nvidia-smi --query-gpu=name,memory.total --format=csv,noheader
mkdir -p data/networks
"bin/trainer-$VARIANT" "$NAME" "$HIDDEN" "$BATCHES" "$DATA" | tr '\r' '\n' | grep -vE 'Estimated|^$' | awk 'NR<60 || NR%500==0'
cp "data/networks/$NAME-$BATCHES/quantised.bin" "data/networks/$NAME.bin"
sha256sum "data/networks/$NAME.bin"; echo finished
