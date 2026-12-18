@echo off
rem Builds the game and puts a ready-to-share copy in dist\St. Agnes\ (the exe
rem and its assets folder, nothing else), plus dist\St. Agnes.zip.
cd /d "%~dp0"
cargo build --release || exit /b 1
if exist "dist\St. Agnes" rmdir /s /q "dist\St. Agnes"
mkdir "dist\St. Agnes"
copy /y "target\release\sandbox.exe" "dist\St. Agnes\St. Agnes.exe" >nul
robocopy assets "dist\St. Agnes\assets" /e /xf icon_source.jpg icon_source.png /xd .backups /nfl /ndl /njh /njs >nul
if exist "dist\St. Agnes.zip" del "dist\St. Agnes.zip"
powershell -NoProfile -Command "Compress-Archive -Path 'dist\St. Agnes' -DestinationPath 'dist\St. Agnes.zip'"
echo Done: dist\St. Agnes.zip
