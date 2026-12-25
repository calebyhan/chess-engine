# Installs lichess-bot and a private copy of Python into tools\, all at fixed
# versions. Nothing is installed outside this folder. Safe to run again.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$root = Split-Path $PSScriptRoot
$tools = Join-Path $root 'tools'
New-Item -ItemType Directory -Force $tools | Out-Null

# uv installs Python and packages. MIT or Apache 2.0 licence.
$uv = Join-Path $tools 'uv\uv.exe'
if (-not (Test-Path $uv)) {
    $zip = Join-Path $tools 'uv.zip'
    Invoke-WebRequest -UseBasicParsing -OutFile $zip `
        -Uri 'https://github.com/astral-sh/uv/releases/download/0.14.0/uv-x86_64-pc-windows-msvc.zip'
    $actual = (Get-FileHash -Algorithm SHA256 $zip).Hash
    if ($actual -ne '4599e5fcab7f4eb1c1524c2ead0a95f825971b5d32015cdc22477193b4b7e27f') {
        Remove-Item $zip
        throw "uv: checksum mismatch, got $actual"
    }
    Expand-Archive $zip (Split-Path $uv)
    Remove-Item $zip
}
$env:UV_NO_CONFIG = '1'
$env:UV_CACHE_DIR = Join-Path $tools 'uv\cache'
$env:UV_PYTHON_INSTALL_DIR = Join-Path $tools 'python'

# lichess-bot 2026.12.22.1. AGPL 3.0 licence, used unchanged.
$bot = Join-Path $tools 'lichess-bot'
$commit = '3049dc984a70ecd98bfd0f397279279165c1da20'
if (-not (Test-Path $bot)) {
    git clone --quiet https://github.com/lichess-bot-devs/lichess-bot.git $bot
    if ($LASTEXITCODE) { throw 'Could not download lichess-bot.' }
}
git -C $bot checkout --quiet $commit
if ($LASTEXITCODE) { throw "Could not check out lichess-bot $commit." }

$python = Join-Path $bot 'venv\Scripts\python.exe'
if (-not (Test-Path $python)) {
    & $uv python install 3.13.18 --no-registry --no-bin --quiet
    if ($LASTEXITCODE) { throw 'Could not install Python.' }
    & $uv venv --quiet --managed-python --python 3.13.18 (Join-Path $bot 'venv')
    if ($LASTEXITCODE) { throw 'Could not set up Python.' }
}
& $uv pip install --quiet --python $python --require-hashes -r (Join-Path $root 'lichess\requirements.txt')
if ($LASTEXITCODE) { throw 'Could not install the packages.' }
"lichess-bot is ready in $bot"
