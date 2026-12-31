#!/bin/bash
#SBATCH --job-name=chess-share
#SBATCH --nodes=1
#SBATCH --ntasks=1
#SBATCH --cpus-per-task=16
#SBATCH --mem=4g
#SBATCH --time=1:00:00
#SBATCH --no-requeue
# One share of a test. queue.py submits it from the folder of the test.
# Set by queue.py: NEW BASE ROUNDS SEED, and FIRST, how many shares came before.
set -euo pipefail
top=$(realpath ../..)
tools=$(realpath "$top/tools")
echo "node $(hostname), $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2-)"
for side in "$NEW" "$BASE"; do
    got=$("$top/builds/$side/chess-engine" bench)
    echo "$side $got"
    [[ ${got%% *} == "$(< "$top/builds/$side/bench.txt")" ]] || { echo "Wrong bench."; exit 1; }
done
share=$((FIRST + SLURM_ARRAY_TASK_ID - 1))
# Two engines take turns, so a game needs one core, which is two of these CPUs.
# A game ends when both agree: one side is 6 pawns up for 3 moves each, or after
# move 34 the score is within 0.2 for 8 moves.
"$tools/fastchess" -engine cmd="$top/builds/$NEW/chess-engine" name=new \
    -engine cmd="$top/builds/$BASE/chess-engine" name=base \
    -each tc="${TC:-5+0.05}" -openings file="$tools/${BOOK:=8moves_v3.pgn}" format="${BOOK##*.}" order=random \
    start=$((share * ROUNDS + 1)) -srand "$SEED" \
    -resign movecount=3 score=600 twosided=true -draw movenumber=34 movecount=8 score=20 \
    -rounds "$ROUNDS" -repeat -concurrency "${GAMES:-8}" -ratinginterval 25 \
    -pgnout file="games-$share.pgn" nodes=true timeleft=true \
    -config outname="config-$share.json"
echo finished
