#!/bin/bash
#SBATCH --job-name=chess-shuffle
#SBATCH --cpus-per-task=4
#SBATCH --mem=40g
#SBATCH --time=60
#SBATCH --output=shuffle-%j.log
# Joins and shuffles data: sbatch --export=ALL,RUN=run-1,NAME=r1,TASKS="001 002" shuffle.sbatch
set -euo pipefail
mkdir -p data
for t in $TASKS; do cat ../chess-data/$RUN/task-$t/part-*.bin; done > data/$NAME.joined
size=$(stat -c %s data/$NAME.joined); ((size % 32 == 0)) || { echo "cut off"; exit 1; }
[[ -x bin/bullet-utils ]] || { echo "no bullet-utils"; exit 1; }
bin/bullet-utils shuffle --input data/$NAME.joined --output data/$NAME.shuffled --mem-used-mb 30000
[[ $(stat -c %s data/$NAME.shuffled) == "$size" ]] || { echo "lost positions"; exit 1; }
rm data/$NAME.joined
echo "$((size / 32)) positions"; echo finished
