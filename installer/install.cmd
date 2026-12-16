@echo off
rem Installs the wingosen test build for the current user. install.ps1 asks
rem for administrator rights itself, only for the part that is the computer's.
rem Exits with install.ps1's code: 0 done, 3010 sign-in needed, 2 refused, 1 failed.
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0install.ps1"
exit /b %errorlevel%
