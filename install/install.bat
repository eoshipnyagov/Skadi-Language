@echo off
setlocal
set "SCRIPT=%~dp0install.ps1"
if not exist "%SCRIPT%" (
    echo error: install.ps1 was not found next to this file. 1>&2
    echo Download both install.bat and install.ps1 from the same release. 1>&2
    if "%~1"=="" pause
    exit /b 1
)

echo Running the Skadi installer (PowerShell execution policy is bypassed for this process only)...
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%SCRIPT%" %*
set "CODE=%ERRORLEVEL%"
if "%~1"=="" pause
exit /b %CODE%
