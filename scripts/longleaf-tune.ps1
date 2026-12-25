# Tunes the numbers in src\tune.rs on UNC's Longleaf cluster: builds the tuner
# from the current commit, uploads it and submits the run.
#
#   scripts\longleaf-tune.ps1 -Hours 1
#   scripts\longleaf-tune.ps1 -Show <run name printed above>
#
# Needs tools\longleaf-ssh.config, see scripts\longleaf\README.md.
param(
    [double] $Hours = 1,
    # Each task takes 16 CPUs and plays 16 games at once.
    [int] $Tasks = 16,
    # Per move. The number is fixed, so nothing here can tune the use of time.
    [int] $Nodes = 40000,
    [string] $Show
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$config = Join-Path $root 'tools\longleaf-ssh.config'
if (-not (Test-Path $config)) { throw 'tools\longleaf-ssh.config is missing.' }
$place = 'cd $(readlink chess-data/results)/.. && mkdir -p chess-tune && cd chess-tune'

if ($Show) {
    ssh -F $config longleaf "$place && cd $Show && tail -n 60 task-1.log"
    exit
}
if ($Tasks * 16 -gt 512) { throw 'At most 32 tasks (512 CPUs).' }
if (git -C $root status --porcelain -- src Cargo.toml networks) { throw 'Commit first, so that the run can be traced.' }
$commit = git -C $root rev-parse --short=10 HEAD
$triple = 'x86_64-unknown-linux-musl'
$oldFlags = $env:RUSTFLAGS
Push-Location $root
try {
    $env:RUSTFLAGS = '-Ctarget-cpu=x86-64-v3 -Clinker=rust-lld -Clinker-flavor=ld.lld -Cstrip=symbols'
    cargo build --release --quiet --features tune --bin tune --target $triple --target-dir target\linux
    if ($LASTEXITCODE) { throw 'Could not build for Linux.' }
}
finally {
    $env:RUSTFLAGS = $oldFlags
    Pop-Location
}
$name = "$(Get-Date -Format yyyyMMdd-HHmmss)-$commit"
$folder = Join-Path $root "builds\tune-$name"
New-Item -ItemType Directory $folder, "$folder\rounds" | Out-Null
Copy-Item "$root\target\linux\$triple\release\tune", "$root\scripts\longleaf\tune.sbatch" $folder
scp -q -r -F $config $folder "longleaf:tune-upload-$name"
if ($LASTEXITCODE) { throw 'Could not upload.' }
# Time to write the last round comes on top.
$minutes = [int][Math]::Ceiling($Hours * 60) + 6
ssh -F $config longleaf "$place && mv ~/tune-upload-$name $name && cd $name && mkdir -p rounds && chmod +x tune && sed -i 's/\r`$//' tune.sbatch && sbatch --array=1-$Tasks --time=$minutes --export=ALL,HOURS=$Hours,NODES=$Nodes tune.sbatch"
if ($LASTEXITCODE) { throw 'Could not submit.' }
Remove-Item -Recurse $folder
"run: $name"
