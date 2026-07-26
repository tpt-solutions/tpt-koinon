# One-command development startup for tpt-koinon (PowerShell).
# Builds the Go control-plane, starts the API server and the dashboard dev server.

$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$ApiPort = if ($env:API_PORT) { $env:API_PORT } else { "8080" }
$DashboardPort = if ($env:DASHBOARD_PORT) { $env:DASHBOARD_PORT } else { "3000" }

Write-Host "Building Go control-plane..." -ForegroundColor Cyan
Push-Location "$Root\control-plane"
go build -o api.exe .\cmd\api
Pop-Location

Write-Host "Starting Go API server on port $ApiPort..." -ForegroundColor Cyan
$apiProcess = Start-Process -FilePath "$Root\control-plane\api.exe" -PassThru -NoNewWindow
Start-Sleep -Seconds 1

if ($apiProcess.HasExited) {
    Write-Host "ERROR: Go API server failed to start." -ForegroundColor Red
    exit 1
}

Write-Host "Installing dashboard dependencies..." -ForegroundColor Cyan
Push-Location "$Root\dashboard"
npm install --silent
Pop-Location

Write-Host "Starting dashboard dev server on port $DashboardPort..." -ForegroundColor Cyan
$dashProcess = Start-Process -FilePath "npx" -ArgumentList "vite --port $DashboardPort" -WorkingDirectory "$Root\dashboard" -PassThru -NoNewWindow

Write-Host ""
Write-Host "========================================" -ForegroundColor Green
Write-Host "  tpt-koinon dev environment" -ForegroundColor Green
Write-Host "========================================" -ForegroundColor Green
Write-Host "  Go API:      http://localhost:$ApiPort"
Write-Host "  Dashboard:   http://localhost:$DashboardPort"
Write-Host "  Health:      http://localhost:$ApiPort/health"
Write-Host "========================================" -ForegroundColor Green
Write-Host ""
Write-Host "Press Ctrl+C to stop all servers."

try {
    # Wait for either process to exit
    while (!$apiProcess.HasExited -and !$dashProcess.HasExited) {
        Start-Sleep -Seconds 1
    }
} finally {
    Write-Host ""
    Write-Host "Shutting down..." -ForegroundColor Yellow
    if (!$apiProcess.HasExited) { Stop-Process -Id $apiProcess.Id -Force -ErrorAction SilentlyContinue }
    if (!$dashProcess.HasExited) { Stop-Process -Id $dashProcess.Id -Force -ErrorAction SilentlyContinue }
    Write-Host "Stopped." -ForegroundColor Yellow
}
