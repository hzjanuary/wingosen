@echo off
rem Removes wingosen for the current user, then from the computer (uninstall.ps1
rem asks for administrator rights for that part), then what was learned. Nothing
rem is forgotten when the removal failed; 3010 (files go at the next restart)
rem is a removal that worked.
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0uninstall.ps1"
set rc=%errorlevel%
if not "%rc%"=="0" if not "%rc%"=="3010" exit /b %rc%
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0forget-learned.ps1"
if errorlevel 1 exit /b 1
exit /b %rc%
