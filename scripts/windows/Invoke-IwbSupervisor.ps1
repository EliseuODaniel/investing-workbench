#Requires -Version 5.1
<#
.SYNOPSIS
    Lightweight native Windows supervisor for Investing Workbench v2 (`iwb.exe`).
.DESCRIPTION
    Keeps `iwb.exe serve --host 127.0.0.1 --port 8774` alive with bounded exponential
    backoff and rotating daily logs under `%LOCALAPPDATA%\InvestingWorkbench\logs`.
    Zero Docker, zero WSL, zero background bloat.
#>
[CmdletBinding()]
param(
    [string]$BinaryPath = "",
    [string]$WorkingDirectory = "",
    [string]$BindHost = "127.0.0.1",
    [int]$Port = 8774,
    [string]$DbPath = "",
    [int]$MaxBackoffSeconds = 60
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..\..")
if ([string]::IsNullOrWhiteSpace($WorkingDirectory)) {
    $WorkingDirectory = $RepoRoot.Path
}
if ([string]::IsNullOrWhiteSpace($BinaryPath)) {
    $BinaryPath = Join-Path $WorkingDirectory "target\release\iwb.exe"
}

$AppDataRoot = Join-Path $env:LOCALAPPDATA "InvestingWorkbench"
$LogsDir = Join-Path $AppDataRoot "logs"
New-Item -ItemType Directory -Path $LogsDir -Force | Out-Null

if ([string]::IsNullOrWhiteSpace($DbPath)) {
    $DbPath = Join-Path $AppDataRoot "iwb.sqlite3"
}

$LogFile = Join-Path $LogsDir ("iwb-supervisor-{0}.log" -f (Get-Date -Format "yyyy-MM-dd"))

function Write-SupervisorLog {
    param([string]$Message)
    $ts = (Get-Date).ToString("yyyy-MM-ddTHH:mm:ssK")
    $line = "[$ts] $Message"
    Add-Content -Path $LogFile -Value $line
    Write-Output $line
}

if (-not (Test-Path -LiteralPath $BinaryPath)) {
    Write-SupervisorLog "ERROR: Binary not found at '$BinaryPath'. Build with: cargo build --release -p iwb-server"
    exit 1
}

Write-SupervisorLog "Starting supervisor for '$BinaryPath' on http://${BindHost}:${Port} (db='$DbPath')"

$backoffSeconds = 2
while ($true) {
    $startedAt = Get-Date
    $stdoutLog = Join-Path $LogsDir "iwb-stdout.log"
    $stderrLog = Join-Path $LogsDir "iwb-stderr.log"

    $args = @(
        "--db-path", $DbPath,
        "serve",
        "--host", $BindHost,
        "--port", "$Port"
    )

    Write-SupervisorLog "Launching: $BinaryPath $($args -join ' ')"
    $proc = Start-Process -FilePath $BinaryPath `
        -ArgumentList $args `
        -WorkingDirectory $WorkingDirectory `
        -NoNewWindow `
        -PassThru `
        -RedirectStandardOutput $stdoutLog `
        -RedirectStandardError $stderrLog

    $proc.WaitForExit()
    $exitCode = $proc.ExitCode
    $ranSeconds = [math]::Round(((Get-Date) - $startedAt).TotalSeconds, 1)

    Write-SupervisorLog "iwb.exe exited with code $exitCode after ${ranSeconds}s."

    if ($ranSeconds -ge 30) {
        $backoffSeconds = 2
    } else {
        $backoffSeconds = [math]::Min($backoffSeconds * 2, $MaxBackoffSeconds)
    }

    Write-SupervisorLog "Restarting in ${backoffSeconds}s..."
    Start-Sleep -Seconds $backoffSeconds
}
