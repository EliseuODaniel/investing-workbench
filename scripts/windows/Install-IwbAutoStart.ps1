#Requires -Version 5.1
<#
.SYNOPSIS
    Manage the Investing Workbench v2 Windows Task Scheduler auto-start task.
.DESCRIPTION
    Installs, uninstalls, starts, stops, or inspects a per-user Windows Task Scheduler
    task (`InvestingWorkbenchV2`) that launches `Invoke-IwbSupervisor.ps1` at user logon.
    Zero Docker, zero elevated admin privileges required for current-user logon task.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [ValidateSet("Install", "Uninstall", "Start", "Stop", "Status")]
    [string]$Action,

    [string]$TaskName = "InvestingWorkbenchV2",
    [string]$BindHost = "127.0.0.1",
    [int]$Port = 8774,
    [string]$BinaryPath = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$SupervisorScript = Join-Path $PSScriptRoot "Invoke-IwbSupervisor.ps1"
if ([string]::IsNullOrWhiteSpace($BinaryPath)) {
    $BinaryPath = Join-Path $RepoRoot "target\release\iwb.exe"
}

switch ($Action) {
    "Install" {
        if (-not (Test-Path -LiteralPath $SupervisorScript)) {
            throw "Supervisor script not found: $SupervisorScript"
        }
        $pwsh = (Get-Command pwsh -ErrorAction SilentlyContinue)
        $shellExe = if ($pwsh) { $pwsh.Source } else { "powershell.exe" }

        $argList = @(
            "-NoProfile",
            "-WindowStyle", "Hidden",
            "-ExecutionPolicy", "Bypass",
            "-File", "`"$SupervisorScript`"",
            "-BinaryPath", "`"$BinaryPath`"",
            "-WorkingDirectory", "`"$RepoRoot`"",
            "-BindHost", $BindHost,
            "-Port", "$Port"
        ) -join " "

        $taskAction = New-ScheduledTaskAction -Execute $shellExe -Argument $argList -WorkingDirectory $RepoRoot
        $trigger = New-ScheduledTaskTrigger -AtLogOn -User $env:USERNAME
        $settings = New-ScheduledTaskSettingsSet `
            -AllowStartIfOnBatteries `
            -DontStopIfGoingOnBatteries `
            -RestartCount 3 `
            -RestartInterval (New-TimeSpan -Minutes 1) `
            -ExecutionTimeLimit ([TimeSpan]::Zero)

        Register-ScheduledTask `
            -TaskName $TaskName `
            -Action $taskAction `
            -Trigger $trigger `
            -Settings $settings `
            -Description "Investing Workbench v2 native Rust server supervisor (http://${BindHost}:${Port})" `
            -Force | Out-Null

        Write-Output "Installed scheduled task '$TaskName' (http://${BindHost}:${Port})."
        Write-Output "Run with: .\scripts\windows\Install-IwbAutoStart.ps1 -Action Start"
    }

    "Uninstall" {
        if (Get-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue) {
            Stop-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue
            Unregister-ScheduledTask -TaskName $TaskName -Confirm:$false
            Write-Output "Uninstalled scheduled task '$TaskName'."
        } else {
            Write-Output "Scheduled task '$TaskName' is not installed."
        }
    }

    "Start" {
        Start-ScheduledTask -TaskName $TaskName
        Write-Output "Started scheduled task '$TaskName'."
    }

    "Stop" {
        Stop-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue
        Get-Process -Name "iwb" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
        Write-Output "Stopped '$TaskName' and any running iwb.exe process."
    }

    "Status" {
        $task = Get-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue
        $procs = @(Get-Process -Name "iwb" -ErrorAction SilentlyContinue)
        $health = "offline"
        try {
            $resp = Invoke-RestMethod -Uri "http://${BindHost}:${Port}/api/v1/health/live" -TimeoutSec 2
            if ($resp.status -eq "ok") { $health = "online (v$($resp.version))" }
        } catch {
            $health = "offline"
        }

        [PSCustomObject]@{
            TaskName      = $TaskName
            TaskInstalled = [bool]$task
            TaskState     = if ($task) { $task.State.ToString() } else { "NotInstalled" }
            RunningPids   = ($procs | ForEach-Object { $_.Id }) -join ","
            Health        = $health
            Endpoint      = "http://${BindHost}:${Port}"
        } | Format-List
    }
}
