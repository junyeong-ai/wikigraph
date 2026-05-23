# wikigraph installer (Windows / PowerShell)
# Usage:
#   irm https://raw.githubusercontent.com/junyeong-ai/wikigraph/main/scripts/install.ps1 | iex
#   .\scripts\install.ps1 [-Version v0.2.0] [-InstallDir C:\tools] [-Skill user|project|none]
#                         [-FromSource] [-Force] [-Yes] [-DryRun]
[CmdletBinding()]
param(
    [string]$Version,
    [string]$InstallDir,
    [ValidateSet('user', 'project', 'none')]
    [string]$Skill,
    [switch]$FromSource,
    [switch]$Force,
    [switch]$Yes,
    [switch]$DryRun
)

$ErrorActionPreference = 'Stop'

$Repo        = 'junyeong-ai/wikigraph'
$BinaryName  = 'wikigraph'
$SkillName   = 'wikigraph'
$LatestUrl   = "https://github.com/$Repo/releases/latest"
$ReleaseBase = "https://github.com/$Repo/releases/download"

# ── settings (param > env > default) ─────────────────────────────────────
if (-not $Version)     { $Version     = $env:WIKIGRAPH_VERSION }
if (-not $InstallDir)  { $InstallDir  = $env:WIKIGRAPH_INSTALL_DIR }
if (-not $Skill)       { $Skill       = $env:WIKIGRAPH_SKILL_LEVEL }
if (-not $FromSource -and $env:WIKIGRAPH_FROM_SOURCE -eq '1') { $FromSource = $true }
if (-not $Force       -and $env:WIKIGRAPH_FORCE       -eq '1') { $Force      = $true }
if (-not $Yes         -and $env:WIKIGRAPH_YES         -eq '1') { $Yes        = $true }
if (-not $DryRun      -and $env:WIKIGRAPH_DRY_RUN     -eq '1') { $DryRun     = $true }

if (-not $InstallDir) { $InstallDir = Join-Path $env:USERPROFILE '.local\bin' }

$TmpDir = $null

# ═════════════════════════════ UTIL ═══════════════════════════════════════

function Write-Step($msg) { Write-Host "▸  $msg" -ForegroundColor Blue }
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

function Confirm-Choice($title, $defaultIdx, $options) {
    if ($Yes) { return $options[$defaultIdx - 1] }
    Write-Host "`n$title" -ForegroundColor White
    for ($i = 0; $i -lt $options.Count; $i++) {
        Write-Host ("  {0}) {1}" -f ($i + 1), $options[$i]) -ForegroundColor DarkGray
    }
    for ($attempt = 0; $attempt -lt 3; $attempt++) {
        $answer = Read-Host "❯ [$defaultIdx]"
        if ([string]::IsNullOrWhiteSpace($answer)) { $answer = $defaultIdx }
        if ($answer -match '^\d+$' -and [int]$answer -ge 1 -and [int]$answer -le $options.Count) {
            return $options[[int]$answer - 1]
        }
        Write-Warn "Invalid choice: $answer"
    }
    Die "Too many invalid responses"
}

# ═════════════════════════════ DETECT ═════════════════════════════════════

function Get-Platform {
    $arch = $env:PROCESSOR_ARCHITECTURE
    switch ($arch) {
        'AMD64' { return 'x86_64-pc-windows-msvc' }
        default { Die "Unsupported architecture: $arch (use --from-source)" }
    }
}

function Get-LatestVersion {
    try {
        $resp = Invoke-WebRequest -Uri $LatestUrl -MaximumRedirection 0 -ErrorAction SilentlyContinue
    } catch {
        $resp = $_.Exception.Response
    }
    if ($resp -and $resp.Headers.Location) {
        $loc = $resp.Headers.Location
        if ($loc -is [array]) { $loc = $loc[0] }
        $locStr = $loc.ToString()
        if ($locStr -match '/tag/v(.+)$') { return $Matches[1] }
    }
    Die "Cannot fetch latest version (network issue or no release exists yet)"
}

function Resolve-Version {
    if ($Version) { return $Version.TrimStart('v') }
    return (Get-LatestVersion)
}

# ═════════════════════════════ DOWNLOAD/INSTALL ═══════════════════════════

function Get-Archive($version, $archiveName) {
    $url = "$ReleaseBase/v$version/$archiveName"
    Write-Step "Downloading $archiveName"
    $dest = Join-Path $TmpDir $archiveName
    Invoke-WebRequest -Uri $url -OutFile $dest
    Invoke-WebRequest -Uri "$url.sha256" -OutFile "$dest.sha256"
    Write-Ok "Downloaded"
}

function Test-Checksum($archive) {
    Write-Step "Verifying SHA256"
    $archivePath  = Join-Path $TmpDir $archive
    $checksumPath = "$archivePath.sha256"
    $expectedLine = (Get-Content $checksumPath -First 1).Trim()
    $expected     = ($expectedLine -split '\s+')[0]
    $actual       = (Get-FileHash $archivePath -Algorithm SHA256).Hash.ToLower()
    if ($expected.ToLower() -ne $actual) {
        Die "Checksum mismatch for $archive (expected $expected, got $actual)"
    }
    Write-Ok "Checksum match"
}

function Expand-Archive-Tmp($archive) {
    Write-Step "Extracting"
    $archivePath = Join-Path $TmpDir $archive
    if ($archive -like '*.zip') {
        Expand-Archive -Path $archivePath -DestinationPath $TmpDir -Force
    } else {
        tar -xzf $archivePath -C $TmpDir
        if ($LASTEXITCODE -ne 0) { Die "tar extraction failed" }
    }
    Write-Ok "Extracted"
}

function Install-Binary($src, $destDir) {
    $dest = Join-Path $destDir "$BinaryName.exe"
    Write-Step "Installing binary to $dest"
    New-Item -ItemType Directory -Path $destDir -Force | Out-Null
    Copy-Item -Path $src -Destination "$dest.tmp" -Force
    if (Test-Path $dest) { Remove-Item -Path $dest -Force }
    Move-Item -Path "$dest.tmp" -Destination $dest
    Write-Ok $dest
}

function Build-FromSource($repoDir) {
    Write-Step "Building from source (cargo build --release)"
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        Die "cargo not found — install Rust from https://rustup.rs"
    }
    Push-Location $repoDir
    try {
        & cargo build --release --locked --quiet
        if ($LASTEXITCODE -ne 0) { Die "cargo build failed" }
    } finally { Pop-Location }
    return (Join-Path $repoDir "target\release\$BinaryName.exe")
}

# ═════════════════════════════ SKILL ══════════════════════════════════════

function Compare-Versions($a, $b) {
    $a = $a.TrimStart('v'); $b = $b.TrimStart('v')
    if ([string]::IsNullOrEmpty($a) -or [string]::IsNullOrEmpty($b)) { return 'unknown' }
    if ($a -eq $b) { return 'equal' }
    try {
        $va = [version]$a; $vb = [version]$b
        if ($va -lt $vb) { return 'older' } else { return 'newer' }
    } catch { return 'unknown' }
}

function Get-SkillHash($skillMd) {
    if (-not (Test-Path $skillMd)) { return $null }
    return (Get-FileHash $skillMd -Algorithm SHA256).Hash
}

function Backup-Path($target) {
    if (-not (Test-Path $target)) { return }
    $ts = Get-Date -Format 'yyyyMMdd_HHmmss'
    $backup = "${target}.backup_${ts}_$PID"
    Copy-Item -Path $target -Destination $backup -Recurse
    Write-Info "Backup: $backup"
}

function Get-SkillTarball($version) {
    $archive = "$BinaryName-skill-v$version.tar.gz"
    $url = "$ReleaseBase/v$version/$archive"
    $dest = Join-Path $TmpDir $archive
    Write-Step "Downloading skill $archive"
    try {
        Invoke-WebRequest -Uri $url -OutFile $dest -ErrorAction Stop
        Invoke-WebRequest -Uri "$url.sha256" -OutFile "$dest.sha256" -ErrorAction Stop
    } catch {
        Write-Warn "Skill archive unavailable at $url; skipping skill install"
        return $null
    }
    $expectedLine = (Get-Content "$dest.sha256" -First 1).Trim()
    $expected = ($expectedLine -split '\s+')[0]
    $actual = (Get-FileHash $dest -Algorithm SHA256).Hash.ToLower()
    if ($expected.ToLower() -ne $actual) {
        Write-Warn "Skill checksum mismatch; skipping skill install"
        return $null
    }
    tar -xzf $dest -C $TmpDir
    if ($LASTEXITCODE -ne 0) {
        Write-Warn "Skill tar extraction failed; skipping skill install"
        return $null
    }
    return (Join-Path $TmpDir $SkillName)
}

function Install-Skill($level, $src) {
    if ($level -eq 'none') { Write-Info "Skill install skipped"; return }
    if (-not (Test-Path $src -PathType Container)) {
        Write-Warn "Skill source not found: $src (skipping)"
        return
    }
    $target = switch ($level) {
        'user'    { Join-Path $env:USERPROFILE ".claude\skills\$SkillName" }
        'project' { Join-Path (Get-Location).Path ".claude\skills\$SkillName" }
        default   { Die "Invalid skill level: $level" }
    }
    Write-Step "Installing skill → $target"
    if (Test-Path $target) {
        $existing = Get-SkillHash (Join-Path $target 'SKILL.md')
        $new = Get-SkillHash (Join-Path $src 'SKILL.md')
        if ($existing -and $existing -eq $new) {
            if (-not $Force -and -not (Confirm-YesNo "Skill is already current. Reinstall?" 'N')) {
                Write-Info "Skill kept"; return
            }
        }
        Backup-Path $target
        Remove-Item -Path $target -Recurse -Force
    }
    $parent = Split-Path $target -Parent
    if ($parent) { New-Item -ItemType Directory -Path $parent -Force | Out-Null }
    Copy-Item -Path $src -Destination $target -Recurse
    Write-Ok "Skill installed"
}

# ═════════════════════════════ ORCHESTRATION ══════════════════════════════

function Test-InPath($dir) {
    $sep = [IO.Path]::PathSeparator
    return ($env:PATH -split [regex]::Escape($sep)) -contains $dir
}

function Test-Cleanup {
    if ($TmpDir -and (Test-Path $TmpDir)) {
        Remove-Item -Path $TmpDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}

try {
    $TmpDir = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) "wikigraph-install-$PID") -Force | Select-Object -ExpandProperty FullName

    $platform = Get-Platform

    $repoDir = $null
    $scriptCargo = Join-Path (Split-Path $PSScriptRoot -Parent) 'Cargo.toml'
    if (Test-Path $scriptCargo) {
        $repoDir = Split-Path $PSScriptRoot -Parent
    }

    # Resolve method
    if ($FromSource -or $Yes) {
        $method = if ($FromSource) { 'source' } else { 'prebuilt' }
    } else {
        $pick = Confirm-Choice 'Install method' 1 @(
            'Prebuilt binary        (recommended)'
            'Build from source      (requires Rust)'
        )
        $method = if ($pick -like 'Prebuilt*') { 'prebuilt' } else { 'source' }
    }

    if ($method -eq 'prebuilt') {
        $version = Resolve-Version
    } else {
        if ($repoDir) {
            $cargoLine = (Get-Content (Join-Path $repoDir 'Cargo.toml') | Where-Object { $_ -match '^version' } | Select-Object -First 1)
            if ($cargoLine -match 'version\s*=\s*"([^"]+)"') { $version = $Matches[1] } else { $version = 'dev' }
        } else { $version = 'dev' }
    }

    Write-Host "`n+------------------------------------------+" -ForegroundColor White
    Write-Host "  wikigraph installer" -ForegroundColor White
    Write-Host "  v$version • $platform" -ForegroundColor DarkGray
    Write-Host "+------------------------------------------+" -ForegroundColor White

    if (-not $Yes -and -not $env:WIKIGRAPH_INSTALL_DIR -and -not $PSBoundParameters.ContainsKey('InstallDir')) {
        $loc = Confirm-Choice 'Install location' 1 @(
            "$env:USERPROFILE\.local\bin   (recommended)"
            "$env:USERPROFILE\bin           (alternative)"
            'Custom path…'
        )
        if ($loc -like '*\.local\bin*')   { $InstallDir = Join-Path $env:USERPROFILE '.local\bin' }
        elseif ($loc -like '*\bin*')      { $InstallDir = Join-Path $env:USERPROFILE 'bin' }
        else {
            $custom = Read-Host "Install path [$InstallDir]"
            if (-not [string]::IsNullOrWhiteSpace($custom)) { $InstallDir = $custom }
        }
    }
    $dest = Join-Path $InstallDir "$BinaryName.exe"

    # Resolve skill level
    if (-not $Skill) {
        if ($Yes) {
            $Skill = 'user'
        } else {
            $pick = Confirm-Choice 'Claude Code skill' 1 @(
                "User-level            ~\.claude\skills\$SkillName"
                "Project-level         .\.claude\skills\$SkillName"
                'Skip'
            )
            $Skill = switch -Wildcard ($pick) {
                'User-level*'    { 'user' }
                'Project-level*' { 'project' }
                default          { 'none' }
            }
        }
    }

    Write-Host "`nReview" -ForegroundColor White
    Write-Host "  binary  $dest (v$version, $method)" -ForegroundColor DarkGray
    switch ($Skill) {
        'user'    { Write-Host "  skill   ~\.claude\skills\$SkillName" -ForegroundColor DarkGray }
        'project' { Write-Host "  skill   .\.claude\skills\$SkillName" -ForegroundColor DarkGray }
        'none'    { Write-Host "  skill   (skipped)" -ForegroundColor DarkGray }
    }

    if ($DryRun) {
        Write-Host "`n(dry-run) Not executing" -ForegroundColor Yellow
        exit 0
    }

    if (-not $Yes -and -not (Confirm-YesNo 'Proceed?' 'Y')) {
        Write-Info "Aborted by user"; exit 0
    }

    $skipBinary = $false
    if ((Test-Path $dest) -and -not $Force) {
        $existing = (& $dest --version 2>$null) -replace '^\S+\s+', ''
        $cmp = Compare-Versions $existing $version
        switch ($cmp) {
            'equal' {
                if (-not (Confirm-YesNo "wikigraph v$existing already installed. Reinstall?" 'N')) {
                    Write-Info "Kept existing install"; $skipBinary = $true
                }
            }
            'newer' {
                if (-not (Confirm-YesNo "Installed v$existing is newer than v$version. Downgrade?" 'N')) {
                    Write-Info "Kept existing install"; $skipBinary = $true
                }
            }
        }
    }

    Write-Host ''

    if (-not $skipBinary) {
        New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
        switch ($method) {
            'prebuilt' {
                $archive = "$BinaryName-v$version-$platform.zip"
                Get-Archive $version $archive
                Test-Checksum $archive
                Expand-Archive-Tmp $archive
                $binarySrc = Join-Path $TmpDir "$BinaryName.exe"
            }
            'source' {
                if (-not $repoDir) { Die "--from-source requires running from a cloned repo" }
                $binarySrc = Build-FromSource $repoDir
            }
        }
        Install-Binary $binarySrc $InstallDir
    }

    if ($Skill -ne 'none') {
        $skillSrc = $null
        if ($repoDir -and (Test-Path (Join-Path $repoDir ".claude\skills\$SkillName"))) {
            $skillSrc = Join-Path $repoDir ".claude\skills\$SkillName"
        } else {
            $skillSrc = Get-SkillTarball $version
        }
        if ($skillSrc) { Install-Skill $Skill $skillSrc }
    }

    Write-Host ''
    if (Test-InPath $InstallDir) {
        Write-Ok "$InstallDir is in PATH"
    } else {
        Write-Warn "$InstallDir is not in PATH"
        Write-Host "   Add it via System Properties → Environment Variables"
    }

    Write-Host "`n✅ Installation complete" -ForegroundColor Green
    Write-Host ''
    Write-Host 'Next steps:'
    Write-Host "  $BinaryName --root <vault> build       Confirm vault parses cleanly"
    Write-Host "  $BinaryName --root <vault> lint        Run all checks"
    Write-Host "  /wikigraph                             Use as Claude Code skill"
}
finally {
    Test-Cleanup
}
