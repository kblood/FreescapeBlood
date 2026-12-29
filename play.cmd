@echo off
rem Plays the game with the data in ..\CastMa. Options: see play.cmd --help
cd /d "%~dp0"
if not exist target\freescape.exe (
    echo Not built yet. In Git Bash: . tools/env.sh, then "$BLOOD" build --release -o target/freescape.exe
    pause
    exit /b 1
)
target\freescape.exe ..\CastMa %*
if errorlevel 1 pause
