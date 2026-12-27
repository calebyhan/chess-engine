#!/bin/bash
#SBATCH -p l40-gpu
#SBATCH --qos=gpu_access
#SBATCH --gres=gpu:nvidia_l40s:1
#SBATCH --cpus-per-task=8
#SBATCH --mem=24g
#SBATCH --no-requeue
#SBATCH --output=%x-%j.log
# sbatch -J NAME -t MINUTES+20 --export=ALL,MINUTES=60,OPTIONS="--dim 256" teacher.sbatch
set -euo pipefail
module load python/3.12.4
hostname; nvidia-smi --query-gpu=name,memory.total --format=csv,noheader
D=../chess-data
R="run-14336014/task-0[0-4]?"
for r in 14373707 14385268 14399703 14462366 14475834 14500409 14511645 14520098; do
  R="$R run-$r/task-0[0-2]? run-$r/task-030 run-$r/task-031"; done
R="$R run-14413951/task-00? run-14413951/task-01[0-3]"
H="run-14336014/task-050"
for r in 14399703 14462366 14500409 14511645 14520098; do H="$H run-$r/task-032"; done
# Ends together with the shell's own patterns: Python expands them.
set -f
venv/bin/python teacher.py train "$SLURM_JOB_NAME" --minutes "$MINUTES" $OPTIONS \
  --data $(printf "$D/%s " $R) --held $(printf "$D/%s/part-00.bin " $H)
