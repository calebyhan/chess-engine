#!/bin/bash
#SBATCH --job-name=chess-rating
#SBATCH --nodes=1
#SBATCH --ntasks=1
#SBATCH --cpus-per-task=16
#SBATCH --mem=6g
#SBATCH --time=2:00:00
#SBATCH --no-requeue
#SBATCH --output=task-%a.log
# One share of a match against another engine, which tells the engine's rating.
# Set ENGINE and OPPONENT to programs and ROUNDS to pairs of games. THREADS and
# OPPONENT_THREADS are 1 unless set. GAMES at once must leave a core, which is two of
# these CPUs, for every thread of the side that uses more.
set -euo pipefail
echo "node $(hostname), $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2-)"
echo "engine $("$ENGINE" bench), $(sha256sum "$ENGINE" "$OPPONENT")"
../tools/fastchess -engine cmd="$ENGINE" name=new option.Threads="${THREADS:-1}" \
    -engine cmd="$OPPONENT" name=opponent option.Threads="${OPPONENT_THREADS:-1}" \
    -each tc="${TC:-10+0.1}" option.Hash=64 \
    -openings file=../tools/8moves_v3.pgn format=pgn order=random \
    -srand "$((SLURM_ARRAY_JOB_ID * 1000 + SLURM_ARRAY_TASK_ID))" \
    -rounds "$ROUNDS" -repeat -concurrency "${GAMES:-8}" -ratinginterval 25 \
    -pgnout file="games-$SLURM_ARRAY_TASK_ID.pgn" nodes=true timeleft=true \
    -config outname="config-$SLURM_ARRAY_TASK_ID.json"
echo finished
