Get-Process -Name "ajaira-fm", "soundboard" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300
Write-Output "Ensured Ajaira FM is closed."
