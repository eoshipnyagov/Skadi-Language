[CmdletBinding()]
param(
    [string]$Version = "latest",
    [string]$InstallDir = "",
    [string]$ManifestPath = "",
    [string]$Repository = "eoshipnyagov/Skadi-Language",
    [string]$ArchivePath = "",
    [string]$ChecksumPath = "",
    [switch]$NoModifyPath
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

function Get-LatestReleaseTag {
    param([string]$Repo)

    $headers = @{
        "Accept" = "application/vnd.github+json"
        "User-Agent" = "skadi-installer"
    }
    try {
        $release = Invoke-RestMethod `
            -Uri "https://api.github.com/repos/$Repo/releases/latest" `
            -Headers $headers
    } catch {
        # GitHub excludes prereleases from /releases/latest. A preview-only
        # repository therefore needs an explicit fallback to the newest
        # published release.
        $releaseList = Invoke-RestMethod `
            -Uri "https://api.github.com/repos/$Repo/releases?per_page=20" `
            -Headers $headers
        $releases = @($releaseList)
        $release = $releases |
            Where-Object { -not $_.draft -and -not $_.prerelease } |
            Select-Object -First 1
        if (-not $release) {
            $release = $releases |
                Where-Object { -not $_.draft } |
                Select-Object -First 1
        }
    }
    if (-not $release) {
        throw "No published Skadi release was found for '$Repo'."
    }
    if (-not $release.tag_name) {
        throw "GitHub latest release response does not contain tag_name."
    }
    return [string]$release.tag_name
}

function Normalize-ReleaseVersion {
    param([string]$RawVersion)

    $tag = if ($RawVersion.StartsWith("v")) { $RawVersion } else { "v$RawVersion" }
    $clean = $tag.Substring(1)
    if ($clean -notmatch '^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$') {
        throw "Invalid Skadi release version '$RawVersion'."
    }
    return @{
        Tag = $tag
        Version = $clean
    }
}

function Save-RemoteFile {
    param(
        [string]$Uri,
        [string]$Destination
    )

    $headers = @{ "User-Agent" = "skadi-installer" }
    Invoke-WebRequest -Uri $Uri -Headers $headers -OutFile $Destination -UseBasicParsing
}

function Assert-Checksum {
    param(
        [string]$File,
        [string]$Manifest
    )

    $name = Split-Path -Leaf $File
    $escapedName = [regex]::Escape($name)
    $line = Get-Content -LiteralPath $Manifest |
        Where-Object { $_.Trim() -match "^([0-9A-Fa-f]{64})\s+\*?$escapedName$" } |
        Select-Object -First 1
    if (-not $line) {
        throw "Checksum manifest does not contain '$name'."
    }
    $expected = ($line.Trim() -split '\s+')[0].ToLowerInvariant()
    $actual = (Get-FileHash -LiteralPath $File -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $expected) {
        throw "Checksum mismatch for '$name': expected $expected, got $actual."
    }
}

function Normalize-PathEntry {
    param([string]$Value)

    return ($Value -replace '\\\\+', '\').TrimEnd('\').ToUpperInvariant()
}

function Add-UserPathEntry {
    param([string]$Directory)

    $current = [Environment]::GetEnvironmentVariable("Path", "User")
    $entries = @()
    if ($current) {
        $entries = @($current.Split(';') | Where-Object { $_.Trim().Length -gt 0 })
    }
    $alreadyPresent = $entries | Where-Object {
        (Normalize-PathEntry $_) -eq (Normalize-PathEntry $Directory)
    }
    if ($alreadyPresent) {
        return $false
    }
    $updated = (@($entries) + $Directory) -join ';'
    [Environment]::SetEnvironmentVariable("Path", $updated, "User")
    if (-not (($env:Path -split ';') | Where-Object {
        (Normalize-PathEntry $_) -eq (Normalize-PathEntry $Directory)
    })) {
        $env:Path = "$Directory;$env:Path"
    }
    return $true
}

function Remove-UserPathEntry {
    param([string]$Directory)

    $current = [Environment]::GetEnvironmentVariable("Path", "User")
    if (-not $current) {
        return $false
    }
    $entries = @($current.Split(';') | Where-Object {
        $_.Trim().Length -gt 0
    })
    $updated = @($entries | Where-Object {
        (Normalize-PathEntry $_) -ne (Normalize-PathEntry $Directory)
    }) -join ';'
    if ($updated -eq $current) {
        return $false
    }
    [Environment]::SetEnvironmentVariable("Path", $updated, "User")
    $env:Path = (@($env:Path.Split(';') | Where-Object {
        $_.Trim().Length -gt 0 -and (Normalize-PathEntry $_) -ne (Normalize-PathEntry $Directory)
    }) -join ';')
    return $true
}

function Install-BinaryAtomically {
    param(
        [string]$StagedPath,
        [string]$BinaryPath,
        [string]$InstallDir
    )

    if (-not (Test-Path -LiteralPath $BinaryPath)) {
        Move-Item -LiteralPath $StagedPath -Destination $BinaryPath
        return
    }

    $backupPath = Join-Path $InstallDir ".skadi.backup.$PID.exe"
    for ($attempt = 1; $attempt -le 10; $attempt++) {
        try {
            [IO.File]::Replace($StagedPath, $BinaryPath, $backupPath, $true)
            Remove-Item -LiteralPath $backupPath -Force -ErrorAction SilentlyContinue
            return
        } catch [IO.IOException] {
            if ($attempt -eq 10) {
                throw
            }
            Start-Sleep -Milliseconds 200
        }
    }
}

if ([Environment]::OSVersion.Platform -ne [PlatformID]::Win32NT) {
    throw "install.ps1 supports Windows only. Use install/install.sh on Unix."
}

if (-not $InstallDir) {
    $localAppData = [Environment]::GetFolderPath("LocalApplicationData")
    if (-not $localAppData) {
        throw "Unable to determine LocalApplicationData."
    }
    $InstallDir = Join-Path $localAppData "Programs\Skadi\bin"
}
if (-not $ManifestPath) {
    $localAppData = [Environment]::GetFolderPath("LocalApplicationData")
    $ManifestPath = Join-Path $localAppData "Skadi\install-manifest.json"
}

$localAppData = [Environment]::GetFolderPath("LocalApplicationData")
$legacyInstallDir = Join-Path $localAppData "Skadi\bin"
$defaultInstallDir = Join-Path $localAppData "Programs\Skadi\bin"
$previousManifest = $null
if (Test-Path -LiteralPath $ManifestPath) {
    $previousManifest = Get-Content -LiteralPath $ManifestPath -Raw | ConvertFrom-Json
    $previousInstallDir = [string]$previousManifest.install_dir
    if ($previousInstallDir -and (Normalize-PathEntry $previousInstallDir) -ne (Normalize-PathEntry $InstallDir)) {
        $legacyMigration = (Normalize-PathEntry $previousInstallDir) -eq (Normalize-PathEntry $legacyInstallDir) -and
            (Normalize-PathEntry $InstallDir) -eq (Normalize-PathEntry $defaultInstallDir)
        if (-not $legacyMigration) {
            throw "Skadi is already managed at '$previousInstallDir'. Uninstall it before changing -InstallDir."
        }
        $previousManifest = $null
    }
}

# Prefer the environment variables over RuntimeInformation: Windows PowerShell
# 5.1 can run on .NET Framework builds where the latter type is unavailable,
# and a 32-bit PowerShell process must still recognize a 64-bit OS.
$architecture = if ($env:PROCESSOR_ARCHITEW6432) {
    $env:PROCESSOR_ARCHITEW6432
} else {
    $env:PROCESSOR_ARCHITECTURE
}
$architecture = if ($architecture) { $architecture.ToUpperInvariant() } else { "" }
$x64Compatible = $architecture -in @("AMD64", "X64")
if (-not $x64Compatible) {
    if ($architecture -eq "ARM64" -and [Environment]::OSVersion.Version.Build -ge 22000) {
        Write-Warning "ARM64 Windows detected; installing the x86-64 preview for Windows 11 x64 emulation."
    } else {
        throw "Unsupported Windows architecture '$architecture'. This preview provides x86-64 Windows binaries for x64 and Windows 11 on Arm."
    }
}

$resolvedVersion = if ($Version -eq "latest") {
    Normalize-ReleaseVersion (Get-LatestReleaseTag $Repository)
} else {
    Normalize-ReleaseVersion $Version
}
$tag = $resolvedVersion.Tag
$cleanVersion = $resolvedVersion.Version
$target = "x86_64-pc-windows-msvc"
$archiveName = "skadi-v$cleanVersion-$target.zip"
$legacyArchiveName = "skadi-cli-v$cleanVersion-$target.zip"

$tempRoot = Join-Path ([IO.Path]::GetTempPath()) "skadi-install-$PID-$([guid]::NewGuid().ToString('N'))"
New-Item -ItemType Directory -Path $tempRoot -Force | Out-Null

try {
    if ($ArchivePath) {
        if (-not $ChecksumPath) {
            throw "-ChecksumPath is required with -ArchivePath."
        }
        $archive = (Resolve-Path -LiteralPath $ArchivePath).Path
        $checksums = (Resolve-Path -LiteralPath $ChecksumPath).Path
        if ((Split-Path -Leaf $archive) -notin @($archiveName, $legacyArchiveName)) {
            throw "Local archive must be named '$archiveName'."
        }
    } else {
        $checksums = Join-Path $tempRoot "SHA256SUMS"
        $baseUrl = "https://github.com/$Repository/releases/download/$tag"
        Save-RemoteFile "$baseUrl/SHA256SUMS" $checksums
        $releaseFiles = @(Get-Content -LiteralPath $checksums | ForEach-Object {
            ($_.Trim() -split '\s+')[-1].TrimStart('*')
        })
        if ($archiveName -notin $releaseFiles -and $legacyArchiveName -in $releaseFiles) {
            $archiveName = $legacyArchiveName
        }
        $archive = Join-Path $tempRoot $archiveName
        Write-Host "Downloading $archiveName"
        Save-RemoteFile "$baseUrl/$archiveName" $archive
    }

    Assert-Checksum $archive $checksums

    $extractDir = Join-Path $tempRoot "extract"
    Expand-Archive -LiteralPath $archive -DestinationPath $extractDir -Force
    $sourceBinary = Get-ChildItem -LiteralPath $extractDir -Recurse -File -Filter "skadi.exe" |
        Select-Object -First 1
    if (-not $sourceBinary) {
        $sourceBinary = Get-ChildItem -LiteralPath $extractDir -Recurse -File -Filter "skadi-cli.exe" |
            Select-Object -First 1
    }
    if (-not $sourceBinary) {
        throw "Archive '$archiveName' does not contain skadi.exe."
    }

    New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
    $binaryPath = Join-Path $InstallDir "skadi.exe"
    $stagedPath = Join-Path $InstallDir ".skadi.installing.$PID.exe"
    Copy-Item -LiteralPath $sourceBinary.FullName -Destination $stagedPath -Force

    $stagedVersion = (& $stagedPath --version 2>&1 | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or $stagedVersion -notin @("skadi $cleanVersion", "skadi-cli $cleanVersion")) {
        Remove-Item -LiteralPath $stagedPath -Force -ErrorAction SilentlyContinue
        throw "Downloaded binary failed version verification: '$stagedVersion'."
    }

    Install-BinaryAtomically $stagedPath $binaryPath $InstallDir
    $aliasPath = Join-Path $InstallDir "skadi-cli.exe"
    $aliasStagedPath = Join-Path $InstallDir ".skadi-alias.installing.$PID.exe"
    Copy-Item -LiteralPath $binaryPath -Destination $aliasStagedPath -Force
    Install-BinaryAtomically $aliasStagedPath $aliasPath $InstallDir

    if (-not $NoModifyPath -and (Normalize-PathEntry $InstallDir) -ne (Normalize-PathEntry $legacyInstallDir)) {
        Remove-UserPathEntry $legacyInstallDir | Out-Null
    }

    $pathAdded = $previousManifest -and [bool]$previousManifest.path_added
    if (-not $NoModifyPath -and -not $pathAdded) {
        $pathAdded = Add-UserPathEntry $InstallDir
    }

    $manifestDir = Split-Path -Parent $ManifestPath
    New-Item -ItemType Directory -Path $manifestDir -Force | Out-Null
    $manifestTemp = "$ManifestPath.tmp.$PID"
    @{
        schema_version = 1
        version = $cleanVersion
        install_dir = $InstallDir
        binary_path = $binaryPath
        alias_path = $aliasPath
        path_added = [bool]$pathAdded
    } | ConvertTo-Json | Set-Content -LiteralPath $manifestTemp -Encoding utf8
    Move-Item -LiteralPath $manifestTemp -Destination $ManifestPath -Force

    & $binaryPath --version
    & $binaryPath doctor
    if ($LASTEXITCODE -ne 0) {
        Write-Warning "skadi doctor reported an incomplete host toolchain."
    }

    Write-Host ""
    Write-Host "Skadi CLI $cleanVersion installed to $binaryPath"
    if ($NoModifyPath) {
        Write-Host "PATH was not modified. Add '$InstallDir' to your user PATH."
    } elseif ($pathAdded) {
        Write-Host "User PATH updated. Open a new terminal before running skadi."
    }
} finally {
    Remove-Item -LiteralPath $tempRoot -Recurse -Force -ErrorAction SilentlyContinue
}
