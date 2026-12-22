# Tests one version of the engine against another with a sequential probability
# ratio test. Accepts the change if it gains Elo and rejects it if it does not.
#
#   scripts\sprt.ps1 -New my-branch -Base main
#
# -New and -Base are Git revisions, built from committed files only, or paths to
# engine programs. The match log, games and exact settings go to -LogDir.
param(
    [Parameter(Mandatory)] [string] $New,
    [Parameter(Mandatory)] [string] $Base,
    # Normalised Elo bounds: H0 is a gain of Elo0, H1 a gain of Elo1.
    [double] $Elo0 = 0,
    [double] $Elo1 = 10,
    [double] $Alpha = 0.05,
    [double] $Beta = 0.05,
    # Seconds plus increment, for each side.
    [string] $Tc = '2+0.02',
    # Eight games on the eight cores caused a loss on time, so leave two free.
    [int] $Concurrency = 6,
    # Two games per round, one with each colour. The match stops here if the
    # SPRT has not decided.
    [int] $MaxRounds = 20000,
    [int] $Seed = (Get-Random -Maximum 1000000),
    [string] $LogDir = 'D:\chess-engine\matches'
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$fastchess = Join-Path $root 'tools\fastchess\fastchess-windows-x86-64\fastchess.exe'
$book = Join-Path $root 'tools\books\8moves_v3.pgn'
if (-not (Test-Path $fastchess) -or -not (Test-Path $book)) { throw 'Run scripts\setup.ps1 first.' }

# Returns the program and a short name for a revision, building it if needed.
function Get-Engine([string] $version) {
    if ($version -like '*.exe') {
        $file = Get-Item $version
        return @{ Path = $file.FullName; Name = $file.BaseName }
    }
    $commit = git -C $root rev-parse --short=10 --verify "$version^{commit}"
    if ($LASTEXITCODE) { throw "Unknown revision '$version'." }
    $builds = Join-Path $root 'builds'
    $program = Join-Path $builds "$commit.exe"
    if (-not (Test-Path $program)) {
        # A separate checkout, so uncommitted work can neither leak in nor be lost.
        $source = Join-Path $builds "src-$commit"
        New-Item -ItemType Directory -Force $source | Out-Null
        $archive = "$source.zip"
        git -C $root archive --format=zip -o $archive $commit
        if ($LASTEXITCODE) { throw "Could not export $commit." }
        Expand-Archive -Force $archive $source
        Push-Location $source
        try { cargo build --release --quiet --bin chess-engine --target-dir (Join-Path $builds 'target') }
        finally { Pop-Location }
        if ($LASTEXITCODE) { throw "Could not build $commit." }
        Copy-Item (Join-Path $builds 'target\release\chess-engine.exe') $program
        Remove-Item $archive
        Remove-Item -Recurse $source
    }
    return @{ Path = $program; Name = $commit }
}

$a = Get-Engine $New
$b = Get-Engine $Base
foreach ($engine in $a, $b) {
    $engine.Bench = & $engine.Path bench
    if ($LASTEXITCODE -or -not $engine.Bench) { throw "$($engine.Path) does not run." }
}

$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$folder = Join-Path $LogDir "$stamp-$($a.Name)-vs-$($b.Name)"
New-Item -ItemType Directory -Force $folder | Out-Null

$options = @(
    '-engine', "cmd=$($a.Path)", 'name=new'
    '-engine', "cmd=$($b.Path)", 'name=base'
    '-each', "tc=$Tc"
    '-openings', "file=$book", 'format=pgn', 'order=random'
    '-srand', $Seed
    '-rounds', $MaxRounds, '-repeat'
    # Pinned to cores, or Windows puts two engines on one core and slows both.
    '-concurrency', $Concurrency, '-use-affinity'
    '-sprt', "elo0=$Elo0", "elo1=$Elo1", "alpha=$Alpha", "beta=$Beta"
    '-ratinginterval', 50
    '-pgnout', "file=$folder\games.pgn", 'nodes=true', 'timeleft=true'
    '-config', "outname=$folder\config.json"
)
@(
    "new:  $($a.Name)  bench $($a.Bench)  sha256 $((Get-FileHash $a.Path).Hash)"
    "base: $($b.Name)  bench $($b.Bench)  sha256 $((Get-FileHash $b.Path).Hash)"
    "fastchess $($options -join ' ')"
) | Set-Content -Encoding utf8 (Join-Path $folder 'settings.txt')
Get-Content (Join-Path $folder 'settings.txt')

$log = Join-Path $folder 'match.log'
$writer = New-Object IO.StreamWriter $log # Tee-Object would write UTF-16
try {
    & $fastchess @options | ForEach-Object {
        $writer.WriteLine($_)
        if ($_ -match '^(Elo|LLR|LOS|Games|Ptnml|SPRT)') { $_ }
    }
    $status = $LASTEXITCODE
}
finally { $writer.Close() }

# A single failed game can hide a bug, so report them rather than only the score.
$bad = Select-String -Path $log -Pattern 'loses on time|illegal move|disconnect|stall|crash'
"failed games: $(@($bad).Count)"
$bad | Select-Object -First 5 | ForEach-Object Line
"logs: $folder"
exit $status
