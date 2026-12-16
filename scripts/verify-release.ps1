$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot/.."
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'Use an isolated GitHub-hosted Windows runner for install tests.'
}
$lines = @(Get-Content dist/SHA256SUMS.txt)
if ($lines.Count -lt 6) { throw 'Missing release checksums' }
foreach ($line in $lines) {
    if ($line -notmatch '^([A-Fa-f0-9]{64})  ([a-zA-Z0-9_.-]+)$
