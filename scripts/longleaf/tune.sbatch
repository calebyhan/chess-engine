#!/bin/bash
#SBATCH --job-name=chess-tune
#SBATCH --nodes=1
#SBATCH --ntasks=1
#SBATCH --cpus-per-task=16
#SBATCH --mem=4g
#SBATCH --no-requeue
#SBATCH --output=task-%a.log
# One task of a tuning run, started by scripts\longleaf-tune.ps1. The tasks share
# this folder and agree on new settings every few minutes.
#
# No partition is named, because Longleaf asks for that on ordinary CPU jobs.
set -euo pipefail

echo "node $(hostname), $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2-)"
for flag in avx2 bmi2 fma; do
    grep -qw "$flag" /proc/cpuinfo || { echo "This CPU lacks $flag."; exit 1; }
done
./tune rounds "$SLURM_ARRAY_TASK_ID" "$SLURM_ARRAY_TASK_COUNT" "$SLURM_CPUS_PER_TASK" \
    "$HOURS" "$NODES" "$SLURM_ARRAY_JOB_ID"
