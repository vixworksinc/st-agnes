@echo off
rem Builds the game and the launcher and puts a ready-to-share copy in dist\St. Agnes\
rem (the launcher, and the game and its assets in game\), plus dist\St. Agnes.zip.
rem Also dist\release\: the two files an update needs (publish.cmd puts them on GitHub).
setlocal
cd /d "%~dp0"
set "TAG=%~1"
if "%TAG%"=="" set "TAG=local"
cargo build --release || exit /b 1
cargo build --release --manifest-path launcher\Cargo.toml || exit /b 1
rem (Set DIST to build somewhere else, e.g. while the copy in dist is being played.)
if "%DIST%"=="" set "DIST=dist"
set "OUT=%DIST%\St. Agnes"
if exist "%OUT%" rmdir /s /q "%OUT%"
if exist "%DIST%\release" rmdir /s /q "%DIST%\release"
mkdir "%OUT%\game"
mkdir "%DIST%\release"
copy /y "launcher\target\release\launcher.exe" "%OUT%\St. Agnes.exe" >nul || exit /b 1
copy /y "target\release\sandbox.exe" "%OUT%\game\St. Agnes.exe" >nul || exit /b 1
robocopy assets "%OUT%\game\assets" /e /xf icon_source.jpg icon_source.png /xd .backups /nfl /ndl /njh /njs >nul
if errorlevel 8 exit /b 1

rem What the last release has doesn't need sending again. (No release yet: everything's new.)
set "LAST="
curl -fsSL -o "%DIST%\release\last.txt" "https://github.com/vixworksinc/st-agnes/releases/latest/download/manifest.txt" 2>nul && set "LAST=%DIST%\release\last.txt"
launcher\target\release\pack.exe "%OUT%\game" "%OUT%\St. Agnes.exe" "%DIST%\release" "%TAG%" %LAST% || exit /b 1

(
echo 1. Right-click St. Agnes.zip and choose Extract All. Do not run the game from inside the zip.
echo 2. Open the extracted St. Agnes folder and run St. Agnes.exe.
echo    Keep the game folder right next to it.
echo 3. That's it for good: it looks for updates every time you start it and gets them
echo    by itself. With no internet it just starts the version you have.
) > "%OUT%\HOW TO PLAY.txt"
if exist "%DIST%\St. Agnes.zip" del "%DIST%\St. Agnes.zip"
rem tar writes the zip with forward slashes, as the format wants (PowerShell 5 writes
rem backslashes, which some unzip tools flatten into one folder).
pushd "%DIST%"
"%SystemRoot%\System32\tar.exe" -a -c -f "St. Agnes.zip" "St. Agnes" || exit /b 1
popd
echo Done: %DIST%\St. Agnes.zip
