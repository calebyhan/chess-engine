#!/bin/bash
# Adds up the shares of a match: bash score.sh <folder>...
#
# Prints Elo with its 95% error, and the log-likelihood ratio (LLR) for the SPRT
# bounds of scripts\sprt.ps1, normalised Elo 0 against 10. At 2.94 or more the
# change is accepted, at -2.94 or less rejected.
for folder in "$@"; do
    echo "$folder: $(grep -lx finished "$folder"/task-*.log | wc -l) of $(ls "$folder"/task-*.log | wc -l) shares finished"
    for log in "$folder"/task-*.log; do
        grep '^Games:' "$log" | tail -n 1
        grep '^Ptnml' "$log" | tail -n 1
    done | awk '
        /^Games/ { gsub(/[,:]/, ""); games += $2; wins += $4; losses += $6; draws += $8 }
        /^Ptnml/ { gsub(/[][,]/, " "); for (i = 0; i < 5; i++) n[i] += $(i + 2) }
        function elo(s) { return -400 * log(1 / s - 1) / log(10) }
        END {
            for (i = 0; i < 5; i++) { pairs += n[i]; mean += n[i] * i / 4 }
            if (!pairs) { print "no games"; exit }
            mean /= pairs
            for (i = 0; i < 5; i++) var += n[i] * (i / 4 - mean) ^ 2 / pairs
            if (!var || mean <= 0 || mean >= 1) { print "too few games"; exit }
            err = 1.96 * sqrt(var / pairs)
            # A pair has half the variance of a game, and 800 / ln 10 Elo is one.
            unit = 800 / log(10)
            t = (mean - 0.5) / sqrt(2 * var); t1 = 10 / unit
            llr = pairs * log((1 + 2 * t * t) / (1 + 2 * (t - t1) ^ 2)) / 2
            printf "Games %d, wins %d, losses %d, draws %d, pairs [%d, %d, %d, %d, %d]\n", games, wins, losses, draws, n[0], n[1], n[2], n[3], n[4]
            printf "Elo %.1f +/- %.1f, LLR %.2f: %s\n", elo(mean), (elo(mean + err) - elo(mean - err)) / 2, llr, llr >= 2.94 ? "accepted" : llr <= -2.94 ? "rejected" : "undecided"
        }'
    echo "failed games: $(cat "$folder"/task-*.log | grep -cE 'loses on time|illegal move|disconnect|stall|crash')"
done
