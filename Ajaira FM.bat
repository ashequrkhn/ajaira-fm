@echo off
cd /d "%~dp0"
if exist "target\release\soundboard.exe" (
    start "" "target\release\soundboard.exe"
) else (
    echo soundboard.exe not found. Building release binary...
    cargo build --release
    if exist "target\release\soundboard.exe" (
        start "" "target\release\soundboard.exe"
    ) else (
        echo Build failed.
        pause
    )
)
