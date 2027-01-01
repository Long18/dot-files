# Runs `dot` the way most people do on Windows: not as an administrator.
# The runner is one, and for administrators links always work, so the real case stays hidden.
$ErrorActionPreference = 'Stop'
$base = 'C:\plain'
$key = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock'

New-Item -ItemType Directory -Force "$base\home" | Out-Null
Copy-Item target\debug\dot.exe $base
git clone -q . "$base\repo"
$word = -join ((48..57) + (65..90) + (97..122) | Get-Random -Count 24 | ForEach-Object { [char]$_ }) + 'aA1!'
$password = ConvertTo-SecureString $word -AsPlainText -Force
New-LocalUser plain -Password $password | Out-Null
Add-LocalGroupMember -Group Users -Member plain -ErrorAction SilentlyContinue
icacls $base /grant 'plain:(OI)(CI)F' /T /Q | Out-Null
$who = New-Object PSCredential('plain', $password)

function Invoke-Plain([string]$arguments) {
    Set-Content "$base\run.cmd" "@echo off`r`nset DOTFILES_HOME=$base\home`r`nset DOTFILES=$base\repo`r`ngit config --global --add safe.directory * 2>nul`r`n$base\dot.exe $arguments < nul > $base\out.txt 2>&1`r`nexit /b %errorlevel%"
    $p = Start-Process cmd -ArgumentList '/c', "$base\run.cmd" -Credential $who -LoadUserProfile -WorkingDirectory $base -Wait -PassThru
    Get-Content "$base\out.txt" | Out-Host
    $script:code = $p.ExitCode
}

function Set-DeveloperMode([int]$on) {
    New-Item -Force $key | Out-Null
    Set-ItemProperty $key AllowDevelopmentWithoutDevLicense $on -Type DWord
}

function Assert([bool]$ok, [string]$what) {
    if (-not $ok) { throw "Failed: $what" }
    "ok: $what"
}

Set-DeveloperMode 0
Invoke-Plain 'apply'
Assert ($code -ne 0) 'apply refuses while Windows allows no links'
Assert (-not (Test-Path "$base\home\.claude")) 'and it changed nothing'

# What a Yes does. The question itself is tested in system.rs, because it needs an administrator.
Set-DeveloperMode 1

Invoke-Plain 'system'
Assert (-not (Select-String -Quiet 'allow-links' "$base\out.txt")) 'links are allowed'
Invoke-Plain 'apply'
Assert ($code -eq 0) 'apply works'
Invoke-Plain 'check'
Assert ($code -eq 0) 'everything matches'
