@echo off
setlocal
set "SCRIPT=%~dp0uninstall.ps1"
if not exist "%SCRIPT%" (
    echo error: uninstall.ps1 was not found next to this file. 1>&2
    echo Download both uninstall.bat and uninstall.ps1 from the same release. 1>&2
    if "%~1"=="" pause
    exit /b 1
)

powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%SCRIPT%" %*
set "CODE=%ERRORLEVEL%"
if "%~1"=="" pause
exit /b %CODE%
