# wikigraph uninstaller (Windows / PowerShell)
# Usage:
#   .\scripts\uninstall.ps1 [-InstallDir C:\tools] [-RemoveSkill] [-Yes]
[CmdletBinding()]
param(
    [string]$InstallDir,
    [switch]$RemoveSkill,
    [switch]$Yes
)

$ErrorActionPreference = 'Stop'

$BinaryName = 'wikigraph'
$SkillName  = 'wikigraph'

if (-not $InstallDir) { $InstallDir = $env:WIKIGRAPH_INSTALL_DIR }
if (-not $InstallDir) { $InstallDir = Join-Path $env:USERPROFILE '.local\bin' }
if (-not $RemoveSkill -and $env:WIKIGRAPH_REMOVE_SKILL -eq '1') { $RemoveSkill = $true }
if (-not $Yes         -and $env:WIKIGRAPH_YES         -eq '1') { $Yes         = $true }

function Write-Ok($msg)   { Write-Host "✓  $msg" -ForegroundColor Green }
function Write-Warn($msg) { Write-Host "!  $msg" -ForegroundColor Yellow }
function Write-Info($msg) { Write-Host "   $msg" -ForegroundColor DarkGray }
function Die($msg) { Write-Host "✗ $msg" -ForegroundColor Red; exit 1 }

function Confirm-YesNo($question, $default) {
    if ($Yes) { return ($default -eq 'Y') }
    $hint = if ($default -eq 'Y') { '[Y/n]' } else { '[y/N]' }
    $answer = Read-Host "$question $hint"
    if ([string]::IsNullOrWhiteSpace($answer)) { $answer = $default }
    return $answer -match '^[Yy]'
}

$binary    = Join-Path $InstallDir "$BinaryName.exe"
$userSkill = Join-Path $env:USERPROFILE ".claude\skills\$SkillName"

Write-Host "`nwikigraph uninstaller" -ForegroundColor White
$binMark = if (Test-Path $binary)    { '' } else { ' (not present)' }
$skMark  = if (Test-Path $userSkill) { '' } else { ' (not present)' }
Write-Host "  binary  $binary$binMark" -ForegroundColor DarkGray
Write-Host "  skill   $userSkill$skMark" -ForegroundColor DarkGray

if (-not (Test-Path $binary) -and -not (Test-Path $userSkill)) {
    Write-Info "Nothing to uninstall"
    exit 0
}

if (Test-Path $binary) {
    if (Confirm-YesNo "Remove binary $binary?" 'Y') {
        Remove-Item -Path $binary -Force
        Write-Ok "Removed $binary"
        $dir = Split-Path $binary -Parent
        if ((Test-Path $dir) -and -not (Get-ChildItem -Path $dir -Force -ErrorAction SilentlyContinue)) {
            Remove-Item -Path $dir -Force -ErrorAction SilentlyContinue
            Write-Info "Removed empty $dir"
        }
    } else {
        Write-Info "Kept $binary"
    }
}

if (Test-Path $userSkill) {
    $shouldRemove = $false
    if ($RemoveSkill) {
        $shouldRemove = $true
    } elseif (Confirm-YesNo "Remove user skill $userSkill?" 'N') {
        $shouldRemove = $true
    }
    if ($shouldRemove) {
        $ts = Get-Date -Format 'yyyyMMdd_HHmmss'
        $backup = "${userSkill}.backup_${ts}_$PID"
        Copy-Item -Path $userSkill -Destination $backup -Recurse
        Write-Info "Backup: $backup"
        Remove-Item -Path $userSkill -Recurse -Force
        Write-Ok "Removed $userSkill"
        $parent = Split-Path $userSkill -Parent
        if ((Test-Path $parent) -and -not (Get-ChildItem -Path $parent -Force -ErrorAction SilentlyContinue)) {
            Remove-Item -Path $parent -Force -ErrorAction SilentlyContinue
        }
    } else {
        Write-Info "Kept $userSkill"
    }
}

Write-Host "`n✅ Uninstall complete" -ForegroundColor Green
Write-Info "Project-level skills (.\.claude\skills\$SkillName) are not touched — remove manually if needed."
