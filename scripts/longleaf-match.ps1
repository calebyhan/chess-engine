# Tests one version of the engine against another on UNC's Longleaf cluster, many
# games at once. Builds both, uploads them and submits the match.
#
#   scripts\longleaf-match.ps1 -New my-branch -Base main
#   scripts\longleaf-match.ps1 -Score <match name printed above>
#
# Unlike scripts\sprt.ps1 it always plays every game, then applies the same SPRT
# bounds once. Needs tools\longleaf-ssh.config, see scripts\longleaf\README.md.
param(
    [string] $New,
    [string] $Base,
    [string] $Score,
    # Its cores are less than half as fast as the PC's, so 2+0.02 there is about
    # 5+0.05 here.
    [string] $Tc = '5+0.05',
    # Each share takes 16 CPUs, which are 8 cores, and one game a core.
    [int] $Shares = 16,
    [int] $Games = 8,
    # Two games per round. 125 rounds in 16 shares are 4,000 games.
    [int] $Rounds = 125
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$config = Join-Path $root 'tools\longleaf-ssh.config'
if (-not (Test-Path $config)) { throw 'tools\longleaf-ssh.config is missing.' }
# The folder that submit.sh made for data is on the fast storage, so use the same.
$place = 'cd $(readlink chess-data/results)/.. && mkdir -p chess-match/tools && cd chess-match'

function Invoke-Cluster([string] $command) {
    $lines = ssh -F $config longleaf $command
    if ($LASTEXITCODE) { throw "Failed on the cluster: $command`n$($lines -join "`n")" }
    $lines
}

if ($Score) {
    Invoke-Cluster "$place && bash tools/score.sh $Score && squeue --me --name=chess-match"
    exit
}
if (-not $New -or -not $Base) { throw 'Give -New and -Base, or -Score.' }
if ($Shares * 16 -gt 512) { throw 'At most 32 shares (512 CPUs).' }

# Builds a revision for Linux and Windows. The bench must be the same on both.
function Build-Engine([string] $revision, [string] $out) {
    $commit = git -C $root rev-parse --short=10 --verify "$revision^{commit}"
    if ($LASTEXITCODE) { throw "Unknown revision '$revision'." }
    $source = Join-Path $root "builds\src-linux-$commit"
    New-Item -ItemType Directory -Force $source | Out-Null
    git -C $root archive --format=zip -o "$source.zip" $commit
    if ($LASTEXITCODE) { throw "Could not export $commit." }
    Expand-Archive -Force "$source.zip" $source
    $triple = 'x86_64-unknown-linux-musl'
    $oldFlags = $env:RUSTFLAGS
    Push-Location $source
    try {
        $env:RUSTFLAGS = '-Ctarget-cpu=x86-64-v3 -Clinker=rust-lld -Clinker-flavor=ld.lld -Cstrip=symbols'
        cargo build --release --quiet --bin chess-engine --target $triple --target-dir target\linux
        if ($LASTEXITCODE) { throw "Could not build $commit for Linux." }
        $env:RUSTFLAGS = $oldFlags
        cargo build --release --quiet --bin chess-engine
        if ($LASTEXITCODE) { throw "Could not build $commit for Windows." }
        Copy-Item "target\linux\$triple\release\chess-engine" $out
        $bench = ("$(& target\release\chess-engine.exe bench)" -split ' ')[0]
    }
    finally {
        $env:RUSTFLAGS = $oldFlags
        Pop-Location
    }
    Remove-Item "$source.zip"
    Remove-Item -Recurse $source
    @{ Commit = $commit; Bench = $bench }
}

$folder = Join-Path $root 'builds\longleaf-match'
if (Test-Path $folder) { Remove-Item -Recurse $folder }
New-Item -ItemType Directory $folder | Out-Null
$a = Build-Engine $New "$folder\new"
$b = Build-Engine $Base "$folder\base"
if ($a.Commit -eq $b.Commit) { throw 'Both versions are the same.' }
$name = "$(Get-Date -Format yyyyMMdd-HHmmss)-$($a.Commit)-vs-$($b.Commit)"
[IO.File]::WriteAllText("$folder\settings.sh", (@(
    "# $New against $Base"
    "NEW_BENCH=$($a.Bench)", "BASE_BENCH=$($b.Bench)"
    "ROUNDS=$Rounds", "TC=$Tc", "GAMES=$Games"
) -join "`n") + "`n")
Copy-Item "$PSScriptRoot\longleaf\match.sbatch" $folder

$there = @(Invoke-Cluster "$place && mkdir $name && pwd && ls tools")
$path = $there[0]
$tools = @("$PSScriptRoot\longleaf\score.sh")
if ($there -notcontains 'fastchess') { $tools += "$root\tools\fastchess-linux\fastchess-linux-x86-64\fastchess" }
if ($there -notcontains '8moves_v3.pgn') { $tools += "$root\tools\books\8moves_v3.pgn" }
scp -q -F $config @tools "rc-dm:$path/tools/"
if ($LASTEXITCODE) { throw 'Could not upload the tools.' }
scp -q -F $config (Get-ChildItem $folder).FullName "rc-dm:$path/$name/"
if ($LASTEXITCODE) { throw 'Could not upload the engines.' }
Invoke-Cluster "$place && chmod +x tools/fastchess $name/new $name/base && cd $name && sbatch --array=1-$Shares match.sbatch"
"match: $name"
