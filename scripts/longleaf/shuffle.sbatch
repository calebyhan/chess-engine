#!/bin/bash
#SBATCH --job-name=chess-shuffle
#SBATCH --cpus-per-task=4
#SBATCH --mem=40g
#SBATCH --time=60
#SBATCH --output=shuffle-%j.log
# Joins and shuffles data, from folders in chess-data:
# sbatch --export=ALL,NAME=r1,FOLDERS="run-1/task-0[0-2]? run-2/task-001" shuffle.sbatch
set -euo pipefail
mkdir -p data
(cd ../chess-data; for f in $FOLDERS; do cat $f/part-*.bin; done) > data/$NAME.joined
size=$(stat -c %s data/$NAME.joined); ((size % 32 == 0)) || { echo "cut off"; exit 1; }
[[ -x bin/bullet-utils ]] || { echo "no bullet-utils"; exit 1; }
bin/bullet-utils shuffle --input data/$NAME.joined --output data/$NAME.shuffled --mem-used-mb 30000
[[ $(stat -c %s data/$NAME.shuffled) == "$size" ]] || { echo "lost positions"; exit 1; }
rm data/$NAME.joined
echo "$((size / 32)) positions"; echo finished
