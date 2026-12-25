# Generating data on Longleaf

CPUs only. Check first that UNC Research Computing allows this use. Off campus,
connect to the UNC VPN. Replace `ONYEN` with your own. The password and any
second factor are typed by you and stored nowhere.

On the PC, build and upload (about 2 MB):

    scripts\build-longleaf.ps1
    scp -r builds\longleaf ONYEN@rc-dm.its.unc.edu:chess-data

This puts only the programs and small logs in the home folder. `submit.sh` sends
the data to `/work/users/<o>/<n>/<onyen>` if you have it, otherwise to
`/hickory/users` or `/users`, as the storage rules ask, and links it as `results`.

On the cluster (`ssh ONYEN@longleaf.unc.edu`), try one short task first:

    cd ~/chess-data
    bash submit.sh test
    squeue --me
    cat logs/*_1.txt

The log must end with `finished`. Its speed, times 3600 and 25, is what the full
run will give:

    bash submit.sh full

To stop everything of this kind: `scancel --me --name=chess-data`.

Back on the PC, with the job number in place of `JOB`:

    mkdir data\longleaf
    scp -r ONYEN@rc-dm.its.unc.edu:chess-data/results/run-JOB data\longleaf

Then train with `-Data data\longleaf\run-JOB\task-*`, next to other folders.
Each task's settings are in its `settings.txt`, and the source in `commit.txt`.

# Playing matches on Longleaf

    scripts\longleaf-match.ps1 -New my-branch -Base main
    scripts\longleaf-match.ps1 -Score MATCH

The first command builds both versions, uploads them and submits 4,000 games in 16
shares of 16 CPUs. It prints the name of the match for the second, which adds up
the results. Everything lands in `chess-match`, next to the data folder.

Each share takes 8 cores and plays 8 games at once at 5 s + 0.05 s. Every share
first checks that both engines give the same bench as on the PC. The engines are
built without a profile, so speed changes that come from the profile do not show.
Two scripts add to this:

- `rating.sbatch` plays against another engine that was built there. Its result is not
  quite comparable to rating matches on the PC, because the machines differ.
- `scripts\longleaf-tune.ps1 -Hours 1` tunes the settings in `src\tune.rs` on 256 CPUs,
  and `-Show RUN` prints the latest values. Copy them into `src\tune.rs` on a branch
  and match it before keeping them.

It needs two things that are not in this repository:

- `tools\fastchess-linux`: `fastchess-linux-x86-64.tar` of release v1.8.3-alpha,
  unpacked, SHA-256 `7ab4879eda78de88f210d87c04c65f9ea274d20e18d4f1745c6a3ddd8ef35d7e`
- `tools\longleaf-ssh.config`: an SSH configuration with the hosts `longleaf`
  (longleaf.unc.edu) and `rc-dm` (rc-dm.its.unc.edu), your user name and your key

# Training on Longleaf

A GPU there trains five to seven times as fast as the PC's RTX 3060, and the data
need not be downloaded. Work in a folder `chess-train` next to the data folder:

- `trainers/output-buckets/` holds the `trainer` folder of this repository. The others,
  `trainers/main/` with one output bucket and `trainers/king-buckets/`, hold that of
  commit `c778f69` and of the branch `not-kept/king-buckets`. `layers` is on
  the branch `not-kept/layers`.
- `sbatch train-build.sbatch` downloads Rust and bullet into the folder and builds
  the trainers in `bin/`. It needs a CPU only.
- `sbatch --export=ALL,NAME=r3,FOLDERS="run-JOB/task-0[0-4]?" shuffle.sbatch` joins and
  shuffles data, of several runs too. Leave out one task, to measure the networks on.
- Then train. Variant, name, hidden values, superbatches and data:

      sbatch -p rtx6k_gpu --qos=gpu_rtx6k -t 60 -J r3-h1024 \
        --export=ALL,VARIANT=main,NAME=r3-h1024,HIDDEN=1024,BATCHES=60,DATA=data/r3.shuffled \
        train.sbatch

The result is `data/networks/<name>.bin`. Other GPUs are in the partitions
`l40-gpu` and `a100-gpu`, with `--qos=gpu_access`, and have longer queues. When a
job could start: `sbatch --test-only` with the same options.
