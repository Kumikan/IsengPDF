@echo off
setlocal
pwsh.exe -NoProfile -File "%~dp0build_desktop.ps1"
exit /b %errorlevel%
