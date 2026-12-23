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
