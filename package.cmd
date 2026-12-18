@echo off
rem Builds the game and puts a ready-to-share copy in dist\St. Agnes\ (the exe
rem and its assets folder, nothing else), plus dist\St. Agnes.zip.
cd /d "%~dp0"
cargo build --release || exit /b 1
if exist "dist\St. Agnes" rmdir /s /q "dist\St. Agnes"
mkdir "dist\St. Agnes"
copy /y "target\release\sandbox.exe" "dist\St. Agnes\St. Agnes.exe" >nul
robocopy assets "dist\St. Agnes\assets" /e /xf icon_source.jpg icon_source.png /xd .backups /nfl /ndl /njh /njs >nul
(
echo 1. Right-click St. Agnes.zip and choose Extract All. Do not run the game from inside the zip.
echo 2. Open the extracted St. Agnes folder and run St. Agnes.exe.
echo    It needs the assets folder right next to it.
echo 3. Updating? Delete the old St. Agnes folder first, then extract the new zip into an empty place.
) > "dist\St. Agnes\HOW TO PLAY.txt"
if exist "dist\St. Agnes.zip" del "dist\St. Agnes.zip"
rem tar writes the zip with forward slashes, as the format wants (PowerShell 5 writes
rem backslashes, which some unzip tools flatten into one folder).
pushd dist
tar -a -c -f "St. Agnes.zip" "St. Agnes"
popd
echo Done: dist\St. Agnes.zip
