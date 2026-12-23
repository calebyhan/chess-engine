# Builds the engine, optimised with a profile of its own bench run.
#
#   scripts\build.ps1 -Out builds\mine.exe
#
# The compiler first makes a version that counts which code runs, then uses the
# counts to lay out and inline the real one. Play is the same, only faster.
param(
    [Parameter(Mandatory)] [string] $Out,
    # The source to build, by default this checkout.
    [string] $Source = (Split-Path $PSScriptRoot),
    [string] $Bin = 'chess-engine'
)
$ErrorActionPreference = 'Stop'
$Out = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Out)
$profdata = Join-Path (rustc --print sysroot) 'lib\rustlib\x86_64-pc-windows-msvc\bin\llvm-profdata.exe'
if (-not (Test-Path $profdata)) { throw 'Run: rustup component add llvm-tools' }
$oldFlags = $env:RUSTFLAGS
Push-Location $Source
try {
    $target = Join-Path (Get-Location) 'target\pgo'
    $counts = Join-Path $target 'counts'
    if (Test-Path $counts) { Remove-Item -Recurse $counts }
    # RUSTFLAGS replaces the flags in .cargo\config.toml, so repeat them.
    $flags = '-Ctarget-cpu=native'
    $env:RUSTFLAGS = "$flags -Cprofile-generate=$counts"
    cargo build --release --quiet --bin chess-engine --target-dir "$target\counting"
    if ($LASTEXITCODE) { throw 'Could not build the counting version.' }
    $bench = & "$target\counting\release\chess-engine.exe" bench
    if ($LASTEXITCODE -or -not $bench) { throw 'The counting version does not run.' }
    & $profdata merge -o "$target\engine.profdata" $counts
    if ($LASTEXITCODE) { throw 'Could not read the counts.' }
    $env:RUSTFLAGS = "$flags -Cprofile-use=$target\engine.profdata"
    # Cargo does not notice a changed profile, so start this part afresh.
    if (Test-Path "$target\final") { Remove-Item -Recurse "$target\final" }
    cargo build --release --quiet --bin $Bin --target-dir "$target\final"
    if ($LASTEXITCODE) { throw 'Could not build the final version.' }
    Copy-Item "$target\final\release\$Bin.exe" $Out
}
finally {
    $env:RUSTFLAGS = $oldFlags
    Pop-Location
}
