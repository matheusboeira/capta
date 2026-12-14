$ErrorActionPreference = 'Stop'

$Repository = 'matheusboeira/capta'
$Root = Resolve-Path (Join-Path $PSScriptRoot '..')
$Executable = Join-Path $Root 'target\release\capta.exe'
$Manifest = Join-Path $Root 'target\release\latest.txt'
$Notes = Join-Path $Root 'target\release\notes.md'
$PublicKeyFile = Join-Path $Root 'assets\update-key.pub'

Add-Type -AssemblyName System.Core

function Get-Version {
    $match = Select-String -Path (Join-Path $Root 'Cargo.toml') -Pattern '^version = "(.+)"' | Select-Object -First 1

    $match.Matches[0].Groups[1].Value
}

function Get-PrivateKey {
    if (-not $env:UPDATE_KEY) {
        throw 'UPDATE_KEY is empty: the release environment has no update key secret'
    }

    [Convert]::FromBase64String($env:UPDATE_KEY)
}

function Get-Signature([byte[]] $Bytes) {
    $key = [System.Security.Cryptography.CngKey]::Import((Get-PrivateKey), [System.Security.Cryptography.CngKeyBlobFormat]::EccPrivateBlob)
    $signer = New-Object System.Security.Cryptography.ECDsaCng($key)
    $signer.HashAlgorithm = [System.Security.Cryptography.CngAlgorithm]::Sha256

    $signer.SignData($Bytes)
}

function Join-Bytes([byte[]] $First, [byte[]] $Second) {
    $joined = New-Object byte[] ($First.Length + $Second.Length)
    [Array]::Copy($First, $joined, $First.Length)
    [Array]::Copy($Second, 0, $joined, $First.Length, $Second.Length)

    return ,$joined
}

function ConvertTo-Hex([byte[]] $Bytes) {
    -join ($Bytes | ForEach-Object { $_.ToString('x2') })
}

function Test-Signature([byte[]] $Bytes, [byte[]] $Signature) {
    $key = [System.Security.Cryptography.CngKey]::Import([System.IO.File]::ReadAllBytes($PublicKeyFile), [System.Security.Cryptography.CngKeyBlobFormat]::EccPublicBlob)
    $verifier = New-Object System.Security.Cryptography.ECDsaCng($key)
    $verifier.HashAlgorithm = [System.Security.Cryptography.CngAlgorithm]::Sha256

    $verifier.VerifyData($Bytes, $Signature)
}

function Get-ChangelogEntry([string] $Version) {
    $lines = Get-Content (Join-Path $Root 'CHANGELOG.md') -Encoding UTF8
    $start = [array]::FindIndex($lines, [Predicate[string]] { param($line) $line -match "^## (\S+-)?$([regex]::Escape($Version)) " })

    if ($start -lt 0) {
        throw "CHANGELOG.md has no entry for $Version"
    }

    $end = [array]::FindIndex($lines, $start + 1, [Predicate[string]] { param($line) $line -match '^## ' })

    if ($end -lt 0) {
        $end = $lines.Length
    }

    ($lines[($start + 1)..($end - 1)] -join "`n").Trim()
}

function Get-CommitsSince([string] $Tag) {
    $commits = git log --format='- %s' "$Tag..HEAD"

    "<details><summary>Commits since $Tag</summary>`n`n$($commits -join "`n")`n`n</details>"
}

function Get-ReleaseNotes([string] $Version, [string] $Tag) {
    $entry = Get-ChangelogEntry $Version
    $previous = git tag --list 'v*' --sort=-v:refname | Where-Object { $_ -ne $Tag } | Select-Object -First 1

    if (-not $previous) {
        return $entry
    }

    "$entry`n`n$(Get-CommitsSince $previous)"
}

$version = Get-Version
$tag = "v$version"

if ($env:GITHUB_REF_NAME -ne $tag) {
    throw "The tag $env:GITHUB_REF_NAME does not match version $version in Cargo.toml"
}

$bytes = [System.IO.File]::ReadAllBytes($Executable)
$released = Join-Bytes ([System.Text.Encoding]::ASCII.GetBytes("version=$version`n")) $bytes
$signature = Get-Signature $bytes
$releaseSignature = Get-Signature $released

if (-not ((Test-Signature $bytes $signature) -and (Test-Signature $released $releaseSignature))) {
    throw 'The signature does not match assets\update-key.pub: UPDATE_KEY is not the key the app checks with'
}

$url = "https://github.com/$Repository/releases/download/$tag/capta.exe"
$lines = "version=$version", "url=$url", "signature=$(ConvertTo-Hex $signature)", "release_signature=$(ConvertTo-Hex $releaseSignature)"
[System.IO.File]::WriteAllText($Manifest, ($lines -join "`n") + "`n")
[System.IO.File]::WriteAllText($Notes, (Get-ReleaseNotes $version $tag))
Write-Output "Signed capta $version"
