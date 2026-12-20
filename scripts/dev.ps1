$Root = Resolve-Path (Join-Path $PSScriptRoot '..')
$Executable = Join-Path $Root 'target\test-build\capta.exe'

$running = Get-Process capta -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $Executable }

if ($running) {
    $running | Stop-Process -Force
    $running | Wait-Process
}

cargo build --manifest-path (Join-Path $Root 'Cargo.toml') --profile test-build --features test-build
$built = $LASTEXITCODE -eq 0

Start-Process $Executable

if (-not $built) {
    Write-Warning 'Build failed: the previous capta was opened again.'
    exit 1
}
