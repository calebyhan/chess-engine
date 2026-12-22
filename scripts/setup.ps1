# Downloads the match runner and opening book into tools\, checking each against
# a pinned SHA-256. Safe to run again: it skips what is already there.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue' # the progress bar slows downloads badly
$tools = Join-Path (Split-Path $PSScriptRoot) 'tools'

$downloads = @(
    @{
        # MIT licence, https://github.com/Disservin/fastchess
        Folder = 'fastchess'
        Url    = 'https://github.com/Disservin/fastchess/releases/download/v1.8.3-alpha/fastchess-windows-x86-64.zip'
        Sha256 = 'e4c66cceec4122d0638022da55e6841487a1dd9a4819685893749dbd7c645033'
    },
    @{
        # CC0 licence, https://github.com/official-stockfish/books
        Folder = 'books'
        Url    = 'https://raw.githubusercontent.com/official-stockfish/books/37751b08db745aa02babfa74056dd1168b9da803/8moves_v3.pgn.zip'
        Sha256 = '7e1e9dd118b4bb97d8a8b5b8a790c86e21f8509d59a27d2883767d94477be02e'
    }
)

foreach ($d in $downloads) {
    $folder = Join-Path $tools $d.Folder
    if (Test-Path $folder) {
        Write-Host "$($d.Folder): already present"
        continue
    }
    New-Item -ItemType Directory -Force $tools | Out-Null
    $zip = Join-Path $tools "$($d.Folder).zip"
    Invoke-WebRequest -UseBasicParsing -Uri $d.Url -OutFile $zip
    $actual = (Get-FileHash -Algorithm SHA256 $zip).Hash
    if ($actual -ne $d.Sha256) {
        Remove-Item $zip
        throw "$($d.Folder): checksum mismatch, got $actual"
    }
    Expand-Archive $zip $folder
    Remove-Item $zip
    Write-Host "$($d.Folder): installed"
}
