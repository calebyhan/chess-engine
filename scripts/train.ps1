# Shuffles self-play data and trains a network on it.
#
#   scripts\train.ps1 -Name first -Data data\run-1 -Superbatches 40 -Hidden 128
#
# The result is copied to data\networks\<name>.bin. To use it, copy it to
# networks\net.bin and build the engine.
param(
    [Parameter(Mandatory)] [string] $Name,
    # Folders written by datagen, wildcards allowed. Or one file ending in
    # .shuffled that an earlier run kept.
    [Parameter(Mandatory)] [string[]] $Data,
    # Keep the shuffled positions as data\networks\<name>.shuffled.
    [switch] $KeepShuffled,
    [int] $Superbatches = 40,
    # Hidden values for each side. Must match HIDDEN in src\network.rs.
    [int] $Hidden = 128
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Set-Location $root
$env:CUDA_PATH = Join-Path $root 'tools\cuda'
$env:PATH = "$env:CUDA_PATH\bin\x64;$env:PATH"
if (-not (Test-Path "$env:CUDA_PATH\lib\x64\cuda.lib")) { throw 'Run scripts\setup-training.ps1 first.' }
$out = "data\networks\$Name"
if (Test-Path "$out.bin") { throw "$out.bin already exists." }
New-Item -ItemType Directory -Force data\networks | Out-Null

# Neighbouring positions come from the same game, so they must be mixed.
$joined = "$out.joined"; $shuffled = "$out.shuffled"
if ($Data.Count -eq 1 -and $Data[0] -like '*.shuffled') {
    $shuffled = $Data[0]; $KeepShuffled = $true
}
else {
    $files = @($Data | ForEach-Object {
        $found = @(Get-ChildItem "$_\part-*.bin")
        if (-not $found) { throw "No data in $_." }
        $found
    })
    $writer = [IO.File]::Create((Join-Path $root $joined))
    try {
        foreach ($file in $files) {
            if ($file.Length % 32) { throw "$file is cut off mid-record." }
            $reader = [IO.File]::OpenRead($file.FullName)
            try { $reader.CopyTo($writer) } finally { $reader.Close() }
        }
    }
    finally { $writer.Close() }
    & target\bullet-utils\release\bullet-utils.exe shuffle --input $joined --output $shuffled --mem-used-mb 8192
    if ($LASTEXITCODE) { throw 'Shuffling failed.' }
    if ((Get-Item $shuffled).Length -ne (Get-Item $joined).Length) { throw 'Shuffling lost positions.' }
    Remove-Item $joined
}
"$((Get-Item $shuffled).Length / 32) positions"

cargo build --release --quiet --manifest-path trainer\Cargo.toml --target-dir target\trainer
if ($LASTEXITCODE) { throw 'Could not build the trainer.' }
& target\trainer\release\trainer.exe $Name $Hidden $Superbatches $shuffled
if ($LASTEXITCODE) { throw 'Training failed.' }
Copy-Item "data\networks\$Name-$Superbatches\quantised.bin" "$out.bin"
if (-not $KeepShuffled) { Remove-Item $shuffled }
"$out.bin  sha256 $((Get-FileHash "$out.bin").Hash)"
