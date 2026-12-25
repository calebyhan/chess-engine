# Plays on Lichess through the bot account.
#
#   scripts\lichess.ps1 -SaveToken   asks for the token and stores it
#   scripts\lichess.ps1 -Check       shows the account the token belongs to
#   scripts\lichess.ps1 -Upgrade     makes it a bot account. Cannot be undone
#   scripts\lichess.ps1 -Build       builds the engine it plays with
#   scripts\lichess.ps1              plays until Ctrl+C
#
# The token is kept in lichess.token, which Git ignores.
param([switch] $SaveToken, [switch] $Check, [switch] $Upgrade, [switch] $Build)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Set-Location $root
$tokenFile = Join-Path $root 'lichess.token'
$engine = Join-Path $root 'builds\lichess.exe'

if ($Build) {
    New-Item -ItemType Directory -Force (Split-Path $engine) | Out-Null
    & "$PSScriptRoot\build.ps1" -Out $engine
    & $engine bench
    exit
}
if ($SaveToken) {
    $secret = Read-Host -AsSecureString 'Paste the Lichess token and press Enter'
    $text = [Net.NetworkCredential]::new('', $secret).Password.Trim()
    if ($text -notmatch '^\w{16,}$') { throw 'That does not look like a token. Nothing was saved.' }
    [IO.File]::WriteAllText($tokenFile, $text)
    'Saved.'
    exit
}

if (-not (Test-Path $tokenFile)) { throw 'No token yet. Run scripts\lichess.ps1 -SaveToken first.' }
$token = [IO.File]::ReadAllText($tokenFile).Trim()
$headers = @{ Authorization = "Bearer $token" }
$account = Invoke-RestMethod -Headers $headers -Uri 'https://lichess.org/api/account'
$games = $account.count.all
"Account $($account.username), title '$($account.title)', $games games played"
if ($Check) { exit }

if ($Upgrade) {
    if ($account.title -eq 'BOT') { 'It is a bot account already.'; exit }
    if ($games) { throw 'This account has played games, so it cannot become a bot account.' }
    Invoke-RestMethod -Method Post -Headers $headers -Uri 'https://lichess.org/api/bot/account/upgrade'
    exit
}

# The engine may only play through a bot account.
if ($account.title -ne 'BOT') { throw 'This is not a bot account.' }
if (-not (Test-Path $engine)) { throw 'Run scripts\lichess.ps1 -Build first.' }
New-Item -ItemType Directory -Force 'data\lichess' | Out-Null
$env:LICHESS_BOT_TOKEN = $token
try {
    & 'tools\lichess-bot\venv\Scripts\python.exe' 'tools\lichess-bot\lichess-bot.py' `
        --config 'lichess\config.yml' --logfile 'data\lichess\bot.log' --disable_auto_logging
}
finally { Remove-Item Env:LICHESS_BOT_TOKEN }
