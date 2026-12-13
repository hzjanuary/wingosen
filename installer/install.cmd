@echo off
rem Installs the wingosen test build for the current user (asks for administrator rights).
rem Exits with install.ps1's code: 0 done, 3010 sign-in needed, 2 refused, 1 failed.
powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "Start-Process powershell.exe -Verb RunAs -Wait -PassThru -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','\"%~dp0install.ps1\"' | ForEach-Object { exit $_.ExitCode }; exit 1"
exit /b %errorlevel%
