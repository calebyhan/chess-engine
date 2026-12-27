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
source ./runs.sh
# Python expands the patterns.
set -f
venv/bin/python teacher.py train "${NAME:-$SLURM_JOB_NAME}" --minutes "$MINUTES" $OPTIONS \
  --data $(printf "$D/%s " $R) --held $(printf "$D/%s/part-00.bin " $H)
