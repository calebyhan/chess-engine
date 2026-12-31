# Queues matches between versions of the engine on the cluster, where they are
# built and played without this PC. See scripts\longleaf\README.md.
#
#   scripts\longleaf-queue.ps1 -Setup              once, and after changing the scripts
#   scripts\longleaf-queue.ps1 -New my-branch -Base main
#   scripts\longleaf-queue.ps1 -Status
#   scripts\longleaf-queue.ps1 -Stop <test name printed by the second>
#
# -Mode gain looks for a gain of 0 against 5 normalised Elo, about 0 to 2.4 Elo.
# -Mode large does so for 0 against 10, for changes that promise much.
# -Mode keep accepts what costs less than 5, for code that is to be removed.
# -Mode measure plays 15,000 games without deciding anything.
# -TimeControl 20+0.2 plays four times slower than usual.
param(
    [string] $New,
    [string] $Base = 'main',
    [ValidateSet('gain', 'large', 'keep', 'measure')] [string] $Mode = 'gain',
    # Seconds for a game and for each move.
    [ValidatePattern('^\d+(\.\d+)?(\+\d+(\.\d+)?)?$')] [string] $TimeControl = '5+0.05',
    # A file of openings in the folder tools of the matches.
    [ValidatePattern('^[\w.-]+\.(pgn|epd)$')] [string] $Book = '8moves_v3.pgn',
    # Do not run the engine's tests before the match.
    [switch] $SkipTests,
    [switch] $Setup,
    [switch] $Status,
    [string] $Stop
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$config = Join-Path $root 'tools\longleaf-ssh.config'
if (-not (Test-Path $config)) { throw 'tools\longleaf-ssh.config is missing.' }
# On the fast storage, next to the data and the matches of longleaf-match.ps1.
$place = 'cd $(readlink chess-data/results)/../chess-queue'

function Invoke-Cluster([string] $command) {
    $lines = ssh -F $config longleaf $command
    if ($LASTEXITCODE) { throw "Failed on the cluster: $command`n$($lines -join "`n")" }
    $lines
}

if ($Status) { Invoke-Cluster "$place && python3 queue.py status"; exit }
if ($Stop) {
    if ($Stop -notmatch '^[\w.-]+$') { throw 'That is not the name of a test.' }
    Invoke-Cluster "$place && python3 queue.py stop $Stop"
    exit
}
if ($Setup) {
    $path = @(Invoke-Cluster ('cd $(readlink chess-data/results)/.. && mkdir -p chess-queue/builds chess-queue/tests && ' +
        'cd chess-queue && ln -sfn ../chess-match/tools tools && ls tools/fastchess tools/8moves_v3.pgn > /dev/null && ' +
        '(test -d repo.git || git init -q --bare repo.git) && pwd'))[-1]
    # With the line ends of Linux, whatever this checkout has.
    $folder = Join-Path ([IO.Path]::GetTempPath()) "chess-queue-$PID"
    New-Item -ItemType Directory $folder | Out-Null
    try {
        foreach ($name in 'queue.py', 'queue.sbatch', 'build.sbatch', 'share.sbatch') {
            $text = [IO.File]::ReadAllText((Join-Path $PSScriptRoot "longleaf\queue\$name"))
            [IO.File]::WriteAllText((Join-Path $folder $name), $text.Replace("`r`n", "`n"))
        }
        scp -q -F $config (Get-ChildItem $folder).FullName "rc-dm:$path/"
        if ($LASTEXITCODE) { throw 'Could not upload.' }
    }
    finally { Remove-Item -Recurse $folder }
    "ready in $path"
    exit
}
if (-not $New) { throw 'Give -New and -Base, or -Setup, -Status or -Stop.' }

$commits = foreach ($revision in $New, $Base) {
    $commit = git -C $root rev-parse --verify "$revision^{commit}"
    if ($LASTEXITCODE) { throw "Unknown revision '$revision'." }
    $commit
}
$path = @(Invoke-Cluster "$place && pwd")[-1]
# Straight to the cluster, so that a branch that fails need not be published.
$oldCommand = $env:GIT_SSH_COMMAND
try {
    $env:GIT_SSH_COMMAND = "ssh -F '$($config.Replace('\', '/'))'"
    git -C $root push -q "longleaf:$path/repo.git" @($commits | Select-Object -Unique | ForEach-Object { "${_}:refs/heads/test-$_" })
    if ($LASTEXITCODE) { throw 'Could not send the versions.' }
}
finally { $env:GIT_SSH_COMMAND = $oldCommand }
$label = $New -replace '[^A-Za-z0-9.-]+', '-'
$more = if ($SkipTests) { ' --skip-tests' }
Invoke-Cluster "$place && python3 queue.py add $($commits[0]) $($commits[1]) --mode $Mode --tc $TimeControl --book $Book --name=$label$more"
