@echo off
cd /d "%~dp0"
if exist "src-tauri\target\release\ajaira-fm.exe" (
    start "" "src-tauri\target\release\ajaira-fm.exe"
) else (
    echo Building Ajaira FM...
    npm run build
    cargo build --release --manifest-path "src-tauri\Cargo.toml" --features tauri/custom-protocol
    if exist "src-tauri\target\release\ajaira-fm.exe" (
        start "" "src-tauri\target\release\ajaira-fm.exe"
    ) else (
        echo Build failed.
        pause
    )
)
