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
Keep rating matches against other engines on the PC, to compare with earlier ones.

It needs two things that are not in this repository:

- `tools\fastchess-linux`: `fastchess-linux-x86-64.tar` of release v1.8.3-alpha,
  unpacked, SHA-256 `7ab4879eda78de88f210d87c04c65f9ea274d20e18d4f1745c6a3ddd8ef35d7e`
- `tools\longleaf-ssh.config`: an SSH configuration with the hosts `longleaf`
  (longleaf.unc.edu) and `rc-dm` (rc-dm.its.unc.edu), your user name and your key
