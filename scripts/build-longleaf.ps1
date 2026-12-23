# Builds the data generator for UNC's Longleaf cluster and puts it in
# builds\longleaf with the job scripts, ready to upload.
#
# The programs are static and need nothing installed there. Nodes differ, so
# they are built for any CPU with AVX2 instead of this one's exact type.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$triple = 'x86_64-unknown-linux-musl'
if ((rustup target list --installed) -notcontains $triple) { throw "Run: rustup target add $triple" }
if (git -C $root status --porcelain -- src Cargo.toml networks) { throw 'Commit first, so that the build can be traced.' }
$out = Join-Path $root 'builds\longleaf'
$oldFlags = $env:RUSTFLAGS
Push-Location $root
try {
    $env:RUSTFLAGS = '-Ctarget-cpu=x86-64-v3 -Clinker=rust-lld -Clinker-flavor=ld.lld -Cstrip=symbols'
    cargo build --release --quiet --bin datagen --bin chess-engine --target $triple --target-dir target\linux
    if ($LASTEXITCODE) { throw 'Could not build for Linux.' }
    # The Windows build of the same source says what the bench must be.
    $env:RUSTFLAGS = $oldFlags
    cargo build --release --quiet --bin chess-engine
    if ($LASTEXITCODE) { throw 'Could not build for Windows.' }
    New-Item -ItemType Directory -Force $out | Out-Null
    Copy-Item "target\linux\$triple\release\datagen", "target\linux\$triple\release\chess-engine" $out
    Copy-Item scripts\longleaf\*.s* $out
    $bench = ("$(& target\release\chess-engine.exe bench)" -split ' ')[0]
    [IO.File]::WriteAllText("$out\bench.txt", "$bench`n")
    [IO.File]::WriteAllText("$out\commit.txt", "$(git rev-parse HEAD)`n")
}
finally {
    $env:RUSTFLAGS = $oldFlags
    Pop-Location
}
Get-ChildItem $out | Select-Object Name, Length
