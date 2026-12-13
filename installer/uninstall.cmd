@echo off
rem Removes wingosen (asks for administrator rights), then, as the user, what
rem was learned. Nothing is forgotten when the rights are refused or the
rem removal failed; 3010 (files go at the next restart) is a removal that worked.
powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "Start-Process powershell.exe -Verb RunAs -Wait -PassThru -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','\"%~dp0uninstall.ps1\"' | ForEach-Object { exit $_.ExitCode }; exit 1"
set rc=%errorlevel%
if not "%rc%"=="0" if not "%rc%"=="3010" exit /b %rc%
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0forget-learned.ps1"
if errorlevel 1 exit /b 1
exit /b %rc%
