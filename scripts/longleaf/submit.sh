#!/bin/bash
# Submits data generation on Longleaf. Run on a login node, in this folder.
#
#   bash submit.sh test    one task for three minutes, to check speed and output
#   bash submit.sh full    25 tasks of 8 CPUs for one hour (200 CPUs)
#
# For another size, give tasks and hours: bash submit.sh 50 2
#
# With HANDICAP=20 before it, 20% of the games start with a piece or two missing.
# With NODES=20000 before it, each move gets four times the usual 5,000 nodes.
set -euo pipefail
cd "$(dirname "$0")"

case "${1:-}" in
    test) tasks=1 hours=0.05 ;;
    full) tasks=25 hours=1 ;;
    [1-9]*) tasks=$1 hours=${2:?give the hours too} ;;
    *) sed -n '2,10s/^# \?//p' "${0##*/}"; exit 1 ;;
esac
# The account's limit is 1000 CPUs. Stay well below it.
if ((tasks > 100)); then echo "At most 100 tasks (800 CPUs)."; exit 1; fi

# Active data belongs on the fast storage, not in the home folder.
sub="${USER:0:1}/${USER:1:1}/$USER"
store=
for base in /work/users /hickory/users /users; do
    if [[ -w $base/$sub ]]; then store=$base/$sub/chess-data; break; fi
done
: "${store:?no storage folder found for $USER}"
mkdir -p "$store" logs
# A real folder here would swallow the link.
if [[ -e results && ! -L results ]]; then echo "results is not a link."; exit 1; fi
ln -sfn "$store" results
chmod +x datagen chess-engine

# The time limit leaves a quarter of an hour for starting and finishing.
minutes=$(awk -v h="$hours" 'BEGIN { printf "%d", h * 60 + 15 }')
sbatch --array="1-$tasks" --time="$minutes" --export="ALL,HOURS=$hours" datagen.sbatch
echo "Results will be in $store"
