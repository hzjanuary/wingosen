@echo off
rem Removes wingosen (asks for administrator rights), then, as the user, what
rem was learned. Nothing is forgotten when the rights are refused.
powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "Start-Process powershell.exe -Verb RunAs -Wait -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','\"%~dp0uninstall.ps1\"'; if (-not $?) { exit 1 }"
if errorlevel 1 exit /b 1
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0forget-learned.ps1"
