$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot

Write-Host "==> 1/3 Compilando Pulso (release)..." -ForegroundColor Cyan
Push-Location $root
try {
    cargo build --release
    Copy-Item "target\release\reproductor.exe" "Pulso.exe" -Force

    Write-Host "==> 2/3 Compilando Setup Wizard con Pulso.exe embebido..." -ForegroundColor Cyan
    cargo build --release --manifest-path "installer\Cargo.toml" --target-dir "target"

    Write-Host "==> 3/3 Copiando Pulso-Setup.exe a la raíz..." -ForegroundColor Cyan
    Copy-Item "target\release\pulso-setup.exe" "Pulso-Setup.exe" -Force

    Get-Item "Pulso.exe", "Pulso-Setup.exe" | Select-Object Name, @{Name="MB";Expression={[math]::Round($_.Length / 1MB, 2)}}, LastWriteTime
} finally {
    Pop-Location
}
