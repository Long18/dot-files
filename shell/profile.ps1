# Shared PowerShell 7 profile, linked from the dotfiles repo.
# Machine-only lines go in ~/.config/dotfiles/local.ps1. Keys go in secrets.env next to it.

$env:EDITOR = 'nvim'
$env:VISUAL = 'nvim'
$config = Join-Path $HOME '.config/dotfiles'

function Test-Tool($name) { [bool](Get-Command $name -ErrorAction SilentlyContinue) }

if (Test-Tool oh-my-posh) {
    oh-my-posh init pwsh --config "$env:POSH_THEMES_PATH/atomic.omp.json" | Invoke-Expression
}
if (Test-Tool zoxide) {
    Invoke-Expression (& { (zoxide init powershell | Out-String) })
}
if (Test-Tool eza) {
    function ll { eza -l --git --group-directories-first @args }
    function la { eza -la --git --group-directories-first @args }
    function lt { eza --tree --level=2 @args }
}
# Suggestions need a real console, not a redirected one
if (-not [Console]::IsOutputRedirected) { Set-PSReadLineOption -PredictionSource History }

# secrets.env is a shell file: export NAME="value"
$secrets = Join-Path $config 'secrets.env'
if (Test-Path $secrets) {
    foreach ($line in Get-Content $secrets) {
        if ($line -match '^\s*(?:export\s+)?([A-Za-z_]\w*)="?([^"]*)"?\s*$') {
            Set-Item "env:$($Matches[1])" $Matches[2]
        }
    }
}
$local = Join-Path $config 'local.ps1'
if (Test-Path $local) { . $local }
