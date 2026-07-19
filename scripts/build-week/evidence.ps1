param(
    [string]$Baseline = "0bbb906"
)

$ErrorActionPreference = "Stop"
$Root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
Set-Location $Root

& git rev-parse --verify "$Baseline`^{commit}" | Out-Null
if ($LASTEXITCODE -ne 0) { throw "Unknown baseline: $Baseline" }

$HeadFull = (& git rev-parse HEAD).Trim()
$HeadShort = (& git rev-parse --short=8 HEAD).Trim()
$CommitCount = (& git rev-list --count "$Baseline..HEAD").Trim()
$ShortStat = (& git diff --shortstat "$Baseline..HEAD").Trim()

@(
    "FVision Build Week Evidence",
    "===========================",
    "",
    "Baseline:  $Baseline",
    "Candidate: $HeadFull ($HeadShort)",
    "Commits after baseline: $CommitCount",
    "Range diff: $ShortStat",
    "",
    "Eligible commit range",
    "---------------------"
)
& git log --reverse --format="%h  %aI  %s" "$Baseline..HEAD"
