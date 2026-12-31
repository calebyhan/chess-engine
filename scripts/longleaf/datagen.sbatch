#!/bin/bash
#SBATCH --job-name=chess-data
#SBATCH --nodes=1
#SBATCH --ntasks=1
#SBATCH --cpus-per-task=8
#SBATCH --mem=2g
#SBATCH --no-requeue
#SBATCH --output=logs/%A_%a.txt
# One task of the self-play data run. Start it with submit.sh.
#
# No partition is named, because Longleaf asks for that on ordinary CPU jobs.
set -euo pipefail

echo "node $(hostname), $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2-)"
# The program is built for x86-64-v3 and would crash without these.
for flag in avx2 bmi2 fma; do
    grep -qw "$flag" /proc/cpuinfo || { echo "This CPU lacks $flag."; exit 1; }
done
# The same search must visit the same nodes as on the PC, or the build is bad.
expected=$(tr -d '\r\n' < bench.txt)
bench=$(./chess-engine bench)
echo "bench $bench"
[[ ${bench%% *} == "$expected" ]] || { echo "Expected bench $expected."; exit 1; }

# The job number makes the random games differ between submissions.
seed=$((SLURM_ARRAY_JOB_ID * 1000 + SLURM_ARRAY_TASK_ID))
run=results/run-$SLURM_ARRAY_JOB_ID
mkdir -p "$run"
out=$run/task-$(printf '%03d' "$SLURM_ARRAY_TASK_ID")
./datagen "$out" "$HOURS" "$SLURM_CPUS_PER_TASK" "$seed" "${NODES:-5000}" "${HANDICAP:-0}" "${STRAY:-0}" | tail -n 1

for file in "$out"/part-*.bin; do
    (($(stat -c %s "$file") % 32 == 0)) || { echo "$file is cut off."; exit 1; }
done
echo finished
