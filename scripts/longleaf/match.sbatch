#!/bin/bash
#SBATCH --job-name=chess-match
#SBATCH --nodes=1
#SBATCH --ntasks=1
#SBATCH --cpus-per-task=16
#SBATCH --mem=4g
#SBATCH --time=2:00:00
#SBATCH --no-requeue
#SBATCH --output=task-%a.log
# One share of a match between two versions. scripts\longleaf-match.ps1 fills the
# folder this runs in and submits it.
set -euo pipefail
source settings.sh # NEW_BENCH BASE_BENCH ROUNDS TC GAMES
echo "node $(hostname), $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2-), CPUs $(taskset -cp $$ | cut -d: -f2)"
for side in new base; do
    want=${side^^}_BENCH
    got=$(./$side bench)
    echo "$side $got"
    [[ ${got%% *} == "${!want}" ]] || { echo "Expected bench ${!want}."; exit 1; }
done
# Every share gets other openings. Two engines take turns, so a game needs one
# core, which is two of these CPUs.
../tools/fastchess -engine cmd=./new name=new -engine cmd=./base name=base \
    -each tc="$TC" -openings file=../tools/8moves_v3.pgn format=pgn order=random \
    -srand "$((SLURM_ARRAY_JOB_ID * 1000 + SLURM_ARRAY_TASK_ID))" \
    -rounds "$ROUNDS" -repeat -concurrency "$GAMES" -ratinginterval 25 \
    -pgnout file="games-$SLURM_ARRAY_TASK_ID.pgn" nodes=true timeleft=true \
    -config outname="config-$SLURM_ARRAY_TASK_ID.json"
echo finished
