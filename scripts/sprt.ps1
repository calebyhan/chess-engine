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
    # Search threads for each side, sent as the UCI option Threads. Only one side
    # thinks at a time, so a match keeps Concurrency times the larger of the two
    # cores busy. Lower -Concurrency to match.
    [int] $NewThreads = 1,
    [int] $BaseThreads = 1,
    # Two games per round, one with each colour. The match stops here if the
    # SPRT has not decided.
    [int] $MaxRounds = 20000,
    [int] $Seed = (Get-Random -Maximum 1000000),
    # Allow a version to play itself, to check the setup.
    [switch] $SelfTest,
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
        # Each version needs its own target folder. In a shared one, Cargo can take
        # the second version for already built and hand back the first.
        try { cargo build --release --quiet --bin chess-engine --target-dir target }
        finally { Pop-Location }
        if ($LASTEXITCODE) { throw "Could not build $commit." }
        Copy-Item (Join-Path $source 'target\release\chess-engine.exe') $program
        Remove-Item $archive
        Remove-Item -Recurse $source
    }
    return @{ Path = $program; Name = $commit }
}

$threads = [Math]::Max($NewThreads, $BaseThreads)
if ($threads * $Concurrency -gt 8) { throw "$Concurrency games with $threads threads need more than eight cores." }

$a = Get-Engine $New
$b = Get-Engine $Base
foreach ($engine in $a, $b) {
    $engine.Bench = & $engine.Path bench
    if ($LASTEXITCODE -or -not $engine.Bench) { throw "$($engine.Path) does not run." }
    $engine.Hash = (Get-FileHash $engine.Path).Hash
}
if ($a.Hash -eq $b.Hash -and $NewThreads -eq $BaseThreads) {
    if (-not $SelfTest) { throw 'Both programs are identical. Pass -SelfTest if that is intended.' }
}
elseif ($SelfTest) { throw '-SelfTest needs two identical programs.' }

$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$folder = Join-Path $LogDir "$stamp-$($a.Name)-vs-$($b.Name)"
New-Item -ItemType Directory -Force $folder | Out-Null

# Versions without the option must not be sent it.
$newOptions = if ($NewThreads -gt 1) { "option.Threads=$NewThreads" }
$baseOptions = if ($BaseThreads -gt 1) { "option.Threads=$BaseThreads" }
# Pinned to cores, or Windows puts two engines on one core and slows both. With
# several threads that would squeeze them onto the same core instead.
$affinity = if ($threads -eq 1) { '-use-affinity' }

$options = @(
    '-engine', "cmd=$($a.Path)", 'name=new', $newOptions
    '-engine', "cmd=$($b.Path)", 'name=base', $baseOptions
    '-each', "tc=$Tc"
    '-openings', "file=$book", 'format=pgn', 'order=random'
    '-srand', $Seed
    '-rounds', $MaxRounds, '-repeat'
    '-concurrency', $Concurrency, $affinity
    '-sprt', "elo0=$Elo0", "elo1=$Elo1", "alpha=$Alpha", "beta=$Beta"
    '-ratinginterval', 50
    '-pgnout', "file=$folder\games.pgn", 'nodes=true', 'timeleft=true'
    '-config', "outname=$folder\config.json"
) | Where-Object { $null -ne $_ }
@(
    "new:  $($a.Name)  threads $NewThreads  bench $($a.Bench)  sha256 $($a.Hash)"
    "base: $($b.Name)  threads $BaseThreads  bench $($b.Bench)  sha256 $($b.Hash)"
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
