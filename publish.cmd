@echo off
rem Sends an update to everyone: builds, then puts it on the GitHub releases page, where
rem every copy of the launcher looks when it starts. PUBLIC: anyone can download it.
setlocal
cd /d "%~dp0"
for /f %%t in ('powershell -NoProfile -Command "Get-Date -Format yyyy.MM.dd-HHmmss"') do set "TAG=v%%t"
if "%DIST%"=="" set "DIST=dist"
call "%~dp0package.cmd" %TAG% || exit /b 1
gh release create %TAG% "%DIST%\release\pack.bin" "%DIST%\release\manifest.txt" --repo vixworksinc/st-agnes --latest --title "St. Agnes %TAG%" --notes "Open the St. Agnes launcher and it updates itself." || exit /b 1
echo Published %TAG%. Everyone gets it the next time they start the game.
