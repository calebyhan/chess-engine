#!/bin/bash
#SBATCH -J chess-rescore
#SBATCH -p l40-gpu
#SBATCH --qos=gpu_access
#SBATCH --gres=gpu:nvidia_l40s:1
#SBATCH --cpus-per-task=4
#SBATCH --mem=24g
#SBATCH --no-requeue
#SBATCH --output=%x-%A_%a.log
# Gives the positions of the training runs the teacher's scores, one share for each task:
# sbatch --array=0-1 -t 360 --export=ALL,TEACHER=name,OUT=../chess-data/rescored rescore.sbatch
set -euo pipefail
module load python/3.12.4
source ./runs.sh
set -f
venv/bin/python teacher.py rescore "$TEACHER" --out "$OUT" \
  --share "$SLURM_ARRAY_TASK_ID" --shares "$SLURM_ARRAY_TASK_COUNT" --data $(printf "$D/%s " $R)
