#!/bin/bash
#SBATCH --job-name=chess-queue
#SBATCH --cpus-per-task=1
#SBATCH --mem=1g
#SBATCH --time=10-00:00:00
#SBATCH --dependency=singleton
#SBATCH --no-requeue
#SBATCH --output=controller-%j.log
# The controller of the match queue. queue.py submits it when it is needed.
# Singleton: another one waits until this one has ended.
set -euo pipefail
exec python3 -u queue.py run
