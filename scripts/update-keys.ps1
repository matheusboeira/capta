$ErrorActionPreference = 'Stop'

$KeyFolder = Join-Path $env:USERPROFILE '.capta'
$PrivateKeyFile = Join-Path $KeyFolder 'update-key.bin'
$PublicKeyFile = Join-Path (Resolve-Path (Join-Path $PSScriptRoot '..\assets')) 'update-key.pub'

if (Test-Path $PrivateKeyFile) {
    Write-Error "The update key already exists in ${KeyFolder}: keep it, a new one strands every installed capta."
}

Add-Type -AssemblyName System.Core

$parameters = New-Object System.Security.Cryptography.CngKeyCreationParameters
$parameters.ExportPolicy = [System.Security.Cryptography.CngExportPolicies]::AllowPlaintextExport
$key = [System.Security.Cryptography.CngKey]::Create([System.Security.Cryptography.CngAlgorithm]::ECDsaP256, $null, $parameters)

New-Item -ItemType Directory -Force $KeyFolder | Out-Null
[System.IO.File]::WriteAllBytes($PrivateKeyFile, $key.Export([System.Security.Cryptography.CngKeyBlobFormat]::EccPrivateBlob))
[System.IO.File]::WriteAllBytes($PublicKeyFile, $key.Export([System.Security.Cryptography.CngKeyBlobFormat]::EccPublicBlob))
icacls $PrivateKeyFile /inheritance:r /grant:r "${env:USERNAME}:F" | Out-Null

Write-Output "Private key written to $PrivateKeyFile (keep a copy); public key to assets\update-key.pub."
