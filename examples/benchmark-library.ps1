param(
    [Parameter(Mandatory = $true)][string]$Fixture,
    [ValidateRange(0, 100000)][int]$Count = 100,
    [string]$Report = 'output/unified-library-benchmark.json'
)
$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent $PSScriptRoot
$fixturePath = (Resolve-Path -LiteralPath $Fixture).Path
$reportPath = [System.IO.Path]::GetFullPath($Report)
$executable = Join-Path $repoRoot 'target/release/examples/benchmark_library.exe'
if (-not (Test-Path -LiteralPath $executable)) { throw 'Build with cargo build --release --example benchmark_library first.' }
New-Item -ItemType Directory -Path (Split-Path -Parent $reportPath) -Force | Out-Null
$arguments = @(('"' + $fixturePath + '"'), [string]$Count, ('"' + $reportPath + '"'))
$benchmark = Start-Process -FilePath $executable -ArgumentList $arguments -WorkingDirectory $repoRoot -WindowStyle Hidden -RedirectStandardOutput ($reportPath + '.log') -RedirectStandardError ($reportPath + '.err') -PassThru
# Cache the handle before polling: Windows PowerShell otherwise loses ExitCode after Refresh.
$processHandle = $benchmark.Handle
$peakBytes = [long]0
while (-not $benchmark.HasExited) {
    $benchmark.Refresh()
    $peakBytes = [Math]::Max($peakBytes, $benchmark.PeakWorkingSet64)
    Start-Sleep -Milliseconds 250
}
$benchmark.WaitForExit()
$memory = @{ peak_working_set_bytes_observed = $peakBytes; sample_interval_ms = 250; note = 'Windows process peak observed while running; includes fixture generation and both scans.' }
$memory | ConvertTo-Json | Set-Content -LiteralPath ($reportPath + '.memory.json') -Encoding UTF8
if ($benchmark.ExitCode -ne 0) { throw "Benchmark failed ($($benchmark.ExitCode)); inspect $reportPath.err" }
Get-Content -LiteralPath $reportPath
Get-Content -LiteralPath ($reportPath + '.memory.json')
