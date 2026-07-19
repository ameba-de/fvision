param(
    [string]$Target = "x86_64-pc-windows-msvc",
    [switch]$SmokeTested,
    [switch]$AllowDirty
)

$ErrorActionPreference = "Stop"

if ($Target -notin @("x86_64-pc-windows-msvc", "x86_64-pc-windows-gnu")) {
    throw "Unsupported Windows evaluation target: $Target"
}

$Root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
Set-Location $Root

$Dirty = (& git status --porcelain) -join "`n"
if ($Dirty -and -not $AllowDirty) {
    throw "Refusing to package a dirty tree; commit first or use -AllowDirty for local verification"
}

$Revision = (& git rev-parse --short=8 HEAD).Trim()
$PackageName = "fvision-showcase-$Target-$Revision"
$Dist = Join-Path $Root "dist"
$PackageDir = Join-Path $Dist $PackageName
$Archive = Join-Path $Dist "$PackageName.zip"

if ((Test-Path $PackageDir) -or (Test-Path $Archive)) {
    throw "Output already exists: $PackageName"
}

& cargo build --release -p fvision-fvui-showcase --target $Target
if ($LASTEXITCODE -ne 0) { throw "Cargo build failed" }

New-Item -ItemType Directory -Path $PackageDir -Force | Out-Null
Copy-Item "target\$Target\release\fvision-fvui-showcase.exe" "$PackageDir\fvision-showcase.exe"
Copy-Item "docs\build-week\PACKAGE_README.txt" "$PackageDir\README.txt"
Copy-Item "LICENSE" "$PackageDir\LICENSE"
Copy-Item "COMMERCIAL-LICENSE.md" "$PackageDir\COMMERCIAL-LICENSE.md"
Copy-Item "THIRD-PARTY-NOTICES.md" "$PackageDir\THIRD-PARTY-NOTICES.md"
& "scripts\build-week\evidence.ps1" | Set-Content -Encoding utf8 "$PackageDir\BUILD-WEEK-EVIDENCE.txt"

$TreeState = if ($Dirty) { "dirty" } else { "clean" }
$SmokeState = if ($SmokeTested) { "yes" } else { "no" }
$RustVersion = (& rustc -Vv) -join "`n"
$BuildInfo = @"
FVision .fvui Inspector Build Information
=========================================

Source commit: $((& git rev-parse HEAD).Trim())
Source tree: $TreeState
Target triple: $Target
Build command: cargo build --release -p fvision-fvui-showcase --target $Target
Packaging host: $([System.Environment]::OSVersion.VersionString)
Smoke-tested on target host: $SmokeState

Rust compiler
-------------
$RustVersion
"@
$BuildInfo | Set-Content -Encoding utf8 "$PackageDir\BUILD-INFO.txt"

$Files = @(
    "fvision-showcase.exe",
    "README.txt",
    "BUILD-INFO.txt",
    "BUILD-WEEK-EVIDENCE.txt",
    "LICENSE",
    "COMMERCIAL-LICENSE.md",
    "THIRD-PARTY-NOTICES.md"
)
$Hashes = foreach ($File in $Files) {
    $Hash = Get-FileHash -Algorithm SHA256 (Join-Path $PackageDir $File)
    "$($Hash.Hash.ToLowerInvariant())  $File"
}
$Hashes | Set-Content -Encoding ascii "$PackageDir\SHA256SUMS.txt"

Compress-Archive -Path $PackageDir -DestinationPath $Archive
$ArchiveHash = Get-FileHash -Algorithm SHA256 $Archive
"$($ArchiveHash.Hash.ToLowerInvariant())  $([System.IO.Path]::GetFileName($Archive))" |
    Set-Content -Encoding ascii "$Archive.sha256"

Write-Host "Created $Archive"
Write-Host "Created $Archive.sha256"
