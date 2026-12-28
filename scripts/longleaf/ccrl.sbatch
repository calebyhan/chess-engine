#!/bin/bash
#SBATCH --job-name=chess-ccrl
#SBATCH --nodes=1
#SBATCH --ntasks=1
#SBATCH --cpus-per-task=16
#SBATCH --mem=8g
#SBATCH --time=4:00:00
#SBATCH --no-requeue
#SBATCH --output=task-%a.log
# One share of a match under conditions close to those of the CCRL Blitz list: 2 minutes
# plus 1 second on an i7-4770K, which Stockfish 10 searches at 1,917,886 nodes a second in its
# bench. So this first measures the machine with as many at once as there will be games.
# Set OPPONENT to a program in ../tools and ROUNDS to pairs of games. No tablebases.
# The programs run in an Ubuntu image, because some need newer libraries than Longleaf has.
set -euo pipefail
command -v apptainer > /dev/null || module load apptainer
run="apptainer exec --no-home --bind $(realpath ..) --env LD_LIBRARY_PATH=$(realpath ../tools/lib) --pwd $PWD ../tools/ubuntu.sif"
nps=$(for i in 1 2 3; do
    for game in 1 2 3 4 5 6 7 8; do $run ../tools/sf10-src/src/stockfish bench 2>&1 | grep Nodes/second & done
    wait
done | awk '{ s += $3; n++ } END { printf "%d", s / n }')
tc=$(awk -v n="$nps" 'BEGIN { f = 1917886 / n; printf "%.1f+%.2f", 120 * f, f }')
echo "node $(hostname), $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2-), Stockfish 10 at $nps, so $tc"
echo "engine $(./new bench), $(sha256sum ./new "../tools/$OPPONENT")"
$run ../tools/fastchess -engine cmd=./new name=new -engine cmd="../tools/$OPPONENT" name=opponent \
    -each tc="$tc" timemargin=100 option.Hash=128 option.Threads=1 \
    -openings file=../tools/8moves_v3.pgn format=pgn order=random \
    -srand "$((SLURM_ARRAY_JOB_ID * 1000 + SLURM_ARRAY_TASK_ID))" \
    -rounds "$ROUNDS" -repeat -concurrency 8 -recover -ratinginterval 25 \
    -pgnout file="games-$SLURM_ARRAY_TASK_ID.pgn" nodes=true timeleft=true \
    -config outname="config-$SLURM_ARRAY_TASK_ID.json"
echo finished
