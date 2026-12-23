[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$InstallerPath,
    [Parameter(Mandatory = $true)]
    [string]$ExpectedVersion,
    [switch]$WithoutLegacyPath
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$installer = (Resolve-Path -LiteralPath $InstallerPath).Path
$tempRoot = Join-Path ([IO.Path]::GetTempPath()) "skadi-setup-smoke-$PID-$([guid]::NewGuid().ToString('N'))"
$installDir = Join-Path $tempRoot "bin"
$installLog = Join-Path $tempRoot "install.log"
$originalUserPath = [Environment]::GetEnvironmentVariable("Path", "User")
$legacyPath = Join-Path ([Environment]::GetFolderPath("LocalApplicationData")) "Skadi\bin"
$normalizePathValue = {
    param([string]$Value)
    return ($Value -replace '\\\\+', '\').TrimEnd('\').ToUpperInvariant()
}
$originalEntries = @()
if ($originalUserPath) {
    $originalEntries = @($originalUserPath.Split(';') | Where-Object { $_.Trim().Length -gt 0 })
}
$expectedAfterUninstall = @($originalEntries | Where-Object {
    (& $normalizePathValue $_) -ne (& $normalizePathValue $legacyPath)
}) -join ';'
New-Item -ItemType Directory -Path $tempRoot -Force | Out-Null

try {
    # Simulate an upgrade from the 1.2 installer, or a clean PATH without
    # that legacy entry for the fresh-install case.
    [Environment]::SetEnvironmentVariable(
        "Path",
        $(if ($WithoutLegacyPath) {
            $expectedAfterUninstall
        } else {
            (@($legacyPath) + $originalEntries) -join ';'
        }),
        "User"
    )

    $installerArgs = @(
        "/VERYSILENT",
        "/SUPPRESSMSGBOXES",
        "/NORESTART",
        "/SP-",
        "/DIR=$installDir",
        "/LOG=$installLog"
    )
    $install = Start-Process -FilePath $installer -ArgumentList $installerArgs -Wait -PassThru -NoNewWindow
    if ($install.ExitCode -ne 0) {
        throw "Windows setup exited with code $($install.ExitCode)."
    }

    $binary = Join-Path $installDir "skadi.exe"
    $alias = Join-Path $installDir "skadi-cli.exe"
    if (-not (Test-Path -LiteralPath $binary)) {
        throw "Windows setup did not install skadi.exe."
    }
    if (-not (Test-Path -LiteralPath $alias)) {
        throw "Windows setup did not install skadi-cli.exe."
    }
    $version = (& $binary --version | Out-String).Trim()
    if ($version -ne "skadi $ExpectedVersion") {
        throw "Windows setup installed unexpected version '$version'."
    }
    $help = (& $binary --help | Out-String)
    if ($help -match "v1\.2" -or $help -notmatch "Skadi v$([regex]::Escape($ExpectedVersion))") {
        throw "Windows setup installed a binary with stale help text."
    }
    $path = [Environment]::GetEnvironmentVariable("Path", "User")
    if (-not $path) {
        throw "Windows setup did not update the user PATH."
    }
    $entries = @($path.Split(';') | Where-Object { $_.Trim().Length -gt 0 })
    if (-not ($entries | Where-Object { $_.TrimEnd('\') -ieq $installDir.TrimEnd('\') })) {
        throw "Windows setup did not add '$installDir' to the user PATH."
    }
    if ($entries | Where-Object {
        (& $normalizePathValue $_) -eq (& $normalizePathValue $legacyPath)
    }) {
        throw "Windows setup did not remove the legacy '$legacyPath' PATH entry."
    }

    $uninstaller = Join-Path $installDir "unins000.exe"
    if (-not (Test-Path -LiteralPath $uninstaller)) {
        throw "Windows setup did not install an uninstaller."
    }
    $uninstall = Start-Process -FilePath $uninstaller `
        -ArgumentList @("/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART") `
        -Wait -PassThru -NoNewWindow
    if ($uninstall.ExitCode -ne 0) {
        throw "Windows uninstaller exited with code $($uninstall.ExitCode)."
    }
    if (Test-Path -LiteralPath $binary) {
        throw "Windows uninstaller left skadi.exe in place."
    }
    $restoredPath = [Environment]::GetEnvironmentVariable("Path", "User")
    $normalizePath = {
        param([string]$Value)
        (@($Value.Split(';') | Where-Object { $_.Trim().Length -gt 0 }) -join ';')
    }
    if ((& $normalizePath $restoredPath) -ne (& $normalizePath $expectedAfterUninstall)) {
        throw "Windows uninstaller did not restore the user PATH. Expected='$expectedAfterUninstall' Restored='$restoredPath'"
    }
    if ($restoredPath -like "*$installDir*") {
        throw "Windows uninstaller left the setup directory in the user PATH."
    }
} finally {
    if ([Environment]::GetEnvironmentVariable("Path", "User") -ne $originalUserPath) {
        [Environment]::SetEnvironmentVariable("Path", $originalUserPath, "User")
    }
    Remove-Item -LiteralPath $tempRoot -Recurse -Force -ErrorAction SilentlyContinue
}
