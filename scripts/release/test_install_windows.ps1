[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$ArchivePath,
    [Parameter(Mandatory = $true)]
    [string]$ChecksumPath,
    [Parameter(Mandatory = $true)]
    [string]$ExpectedVersion,
    [string]$Compiler = ""
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

function Invoke-Checked {
    param(
        [string]$Program,
        [string[]]$Arguments
    )
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "'$Program $($Arguments -join ' ')' failed with exit code $LASTEXITCODE."
    }
}

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$tempRoot = Join-Path ([IO.Path]::GetTempPath()) "skadi-dist-smoke-$PID-$([guid]::NewGuid().ToString('N'))"
$installDir = Join-Path $tempRoot "bin"
$manifestPath = Join-Path $tempRoot "state\install-manifest.json"
$projectParent = Join-Path $tempRoot "workspace"
$testHome = Join-Path $tempRoot "home"
$originalHome = $env:HOME
$originalUserProfile = $env:USERPROFILE
$originalPath = $env:PATH
New-Item -ItemType Directory -Path $projectParent -Force | Out-Null
New-Item -ItemType Directory -Path $testHome -Force | Out-Null

try {
    $env:HOME = $testHome
    $env:USERPROFILE = $testHome

    $badChecksums = Join-Path $tempRoot "BAD_SHA256SUMS"
    ("0" * 64) + "  " + (Split-Path -Leaf $ArchivePath) |
        Set-Content -LiteralPath $badChecksums -Encoding ascii
    $checksumRejected = $false
    try {
        & (Join-Path $repoRoot "install\install.ps1") `
            -Version $ExpectedVersion `
            -ArchivePath $ArchivePath `
            -ChecksumPath $badChecksums `
            -InstallDir $installDir `
            -ManifestPath $manifestPath `
            -NoModifyPath
    } catch {
        $checksumRejected = $true
    }
    if (-not $checksumRejected) {
        throw "Installer accepted an invalid checksum."
    }

    & (Join-Path $repoRoot "install\install.ps1") `
        -Version $ExpectedVersion `
        -ArchivePath $ArchivePath `
        -ChecksumPath $ChecksumPath `
        -InstallDir $installDir `
        -ManifestPath $manifestPath `
        -NoModifyPath

    # Reinstall through the batch launcher; this also exercises the
    # process-scoped execution-policy bypass.
    & (Join-Path $repoRoot "install\install.bat") `
        -Version $ExpectedVersion `
        -ArchivePath $ArchivePath `
        -ChecksumPath $ChecksumPath `
        -InstallDir $installDir `
        -ManifestPath $manifestPath `
        -NoModifyPath

    $binary = Join-Path $installDir "skadi.exe"
    $env:PATH = "$installDir;$originalPath"
    $actualVersion = (& skadi --version | Out-String).Trim()
    $alias = Join-Path $installDir "skadi-cli.exe"
    if (-not (Test-Path -LiteralPath $alias) -or (& $alias --version | Out-String).Trim() -ne $actualVersion) {
        throw "Compatibility binary is missing or reports a different version."
    }
    if ($actualVersion -ne "skadi $ExpectedVersion") {
        throw "Unexpected installed version '$actualVersion'."
    }

    Push-Location $projectParent
    try {
        if ($Compiler) {
            $quickSource = Join-Path $projectParent "quick_smoke.skd"
            [System.IO.File]::WriteAllText(
                $quickSource,
                "output(`"installed quick-run ok`")`n",
                [System.Text.UTF8Encoding]::new($false)
            )
            Invoke-Checked "skadi" @("quick-run", $quickSource, "--cc", $Compiler)
        }
        Invoke-Checked "skadi" @("new", "distribution_smoke")
        Set-Location (Join-Path $projectParent "distribution_smoke")
        Invoke-Checked "skadi" @("check")
        Invoke-Checked "skadi" @("format")
        Invoke-Checked "skadi" @("format", "--check")
        Invoke-Checked "skadi" @("doctor")
        Invoke-Checked "skadi" @("target", "list")
        if ($Compiler) {
            Invoke-Checked "skadi" @("build", "--target", "host", "--cc", $Compiler)
            Invoke-Checked "skadi" @("run", "--target", "host", "--cc", $Compiler)

            $canvasSource = Join-Path $repoRoot "examples\canvas-input"
            $canvasProject = Join-Path $projectParent "canvas_input"
            New-Item -ItemType Directory -Path (Join-Path $canvasProject "src") -Force | Out-Null
            Copy-Item -LiteralPath (Join-Path $canvasSource "Skadi.toml") -Destination $canvasProject
            Copy-Item -LiteralPath (Join-Path $canvasSource "src\main.skd") -Destination (Join-Path $canvasProject "src")
            Set-Location $canvasProject
            Invoke-Checked "skadi" @("check")
            Invoke-Checked "skadi" @("format", "--check")
            Invoke-Checked "skadi" @("build", "--target", "host", "--cc", $Compiler)
            if (-not (Test-Path -LiteralPath (Join-Path $canvasProject "build\canvas_input.exe"))) {
                throw "Installed CLI did not build the Canvas input showcase."
            }
        }
    } finally {
        Pop-Location
    }

    & (Join-Path $repoRoot "install\uninstall.ps1") -ManifestPath $manifestPath
    if (Test-Path -LiteralPath $binary) {
        throw "Uninstaller did not remove $binary."
    }
    if (Test-Path -LiteralPath $alias) { throw "Uninstaller left the compatibility binary." }
    if (Test-Path -LiteralPath $manifestPath) {
        throw "Uninstaller did not remove $manifestPath."
    }
} finally {
    $env:PATH = $originalPath
    $env:USERPROFILE = $originalUserProfile
    if ($null -eq $originalHome) {
        Remove-Item Env:HOME -ErrorAction SilentlyContinue
    } else {
        $env:HOME = $originalHome
    }
    Remove-Item -LiteralPath $tempRoot -Recurse -Force -ErrorAction SilentlyContinue
}
