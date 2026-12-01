param(
    [Parameter(Mandatory)][string]$LegacySetup,
    [Parameter(Mandatory)][string]$NewSetup,
    [Parameter(Mandatory)][string]$ExpectedExe
)

$ErrorActionPreference = 'Stop'
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:GITHUB_ACTIONS -ne 'true') {
    throw 'This install/upgrade test requires a disposable GitHub-hosted Windows runner.'
}

function Install-Into([string]$Installer, [string]$Folder, [string]$Tasks) {
    $log = "$Folder-install.log"
    $arguments = @(
        '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/LANG=english',
        "/DIR=`"$Folder`"", "/LOG=`"$log`""
    )
    if ($Tasks) { $arguments += "/TASKS=$Tasks" }
    $setup = Start-Process -FilePath $Installer -ArgumentList $arguments -Wait -PassThru
    if ($setup.ExitCode -ne 0) {
        Get-Content -Tail 35 -LiteralPath $log
        throw "Setup failed: $($setup.ExitCode)"
    }
}

function Uninstall-From([string]$Folder) {
    $log = "$Folder-uninstall.log"
    $registration = @(Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' |
        Where-Object { $_.DisplayName -eq 'Resource Monitoring' -and $_.InstallLocation.TrimEnd('\') -eq $Folder })
    if ($registration.Count -ne 1) { throw "Expected one uninstaller registered for $Folder" }
    $path = $registration[0].UninstallString.Trim('"')
    try {
        $uninstaller = Start-Process -FilePath $path -ArgumentList @(
            '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$log`""
        ) -PassThru -Wait
        if ($uninstaller.ExitCode -ne 0) { throw "Uninstaller $path returned $($uninstaller.ExitCode)" }
        Wait-Check 12 {
            !(Test-Path -LiteralPath (Join-Path $Folder 'ResourceMonitoring.exe'))
        } "Uninstall left the executable in $Folder"
        if (Select-String -LiteralPath $log -Pattern 'schtasks|ResourceMonitoring-TempSvc') {
            throw 'Uninstaller attempted to change a scheduled collector task'
        }
    }
    catch {
        if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log -Tail 50 }
        Get-ChildItem -LiteralPath $Folder -ErrorAction SilentlyContinue | Select-Object Name,Length | Out-Host
        throw
    }
}

function Wait-Check([int]$Seconds, [scriptblock]$Condition, [string]$Detail) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    do {
        if (& $Condition) { return }
        Start-Sleep -Milliseconds 500
    } while ($clock.Elapsed.TotalSeconds -lt $Seconds)
    throw $Detail
}

function Assert-Installed([string]$Folder) {
    $exe = Join-Path $Folder 'ResourceMonitoring.exe'
    if ((Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -ne '2.0.0' -or
        (Get-FileHash -LiteralPath $exe).Hash -ne (Get-FileHash -LiteralPath $ExpectedExe).Hash) {
        throw 'Installed executable differs from the build.'
    }
}

$fresh = Join-Path $env:RUNNER_TEMP 'resmon-clean-install'
Install-Into $NewSetup $fresh
Assert-Installed $fresh
Uninstall-From $fresh
Write-Host 'PASS clean install'

$upgrade = Join-Path $env:RUNNER_TEMP 'resmon-upgrade'
Install-Into $LegacySetup $upgrade 'desktopicon,autostart'
$appExe = Join-Path $upgrade 'ResourceMonitoring.exe'
$oldHash = (Get-FileHash -LiteralPath $appExe).Hash
New-Item -ItemType Directory -Path "$upgrade\history" | Out-Null
$preferences = @{
    'lang.txt' = 'en'
    'theme.txt' = 'terminal'
    'mode.txt' = 'tray'
    'autopause.txt' = '1'
    'history\history-2026-01.csv' = "waktu;temp_avg`n2026-01-01;57.6"
}
foreach ($name in $preferences.Keys) { Set-Content -NoNewline -LiteralPath (Join-Path $upgrade $name) $preferences[$name] }
Install-Into $NewSetup $upgrade
Assert-Installed $upgrade
if ($oldHash -eq (Get-FileHash -LiteralPath $appExe).Hash) { throw 'Upgrade did not replace the executable' }
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$shortcut = Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'Resource Monitoring.lnk'
if ((Get-ItemPropertyValue -LiteralPath $runKey -Name ResourceMonitoring) -ne "`"$appExe`"" -or
    !(Test-Path -LiteralPath $shortcut)) {
    throw 'Upgrade did not preserve the startup and shortcut choices'
}
foreach ($name in $preferences.Keys) {
    if ((Get-Content -Raw -LiteralPath (Join-Path $upgrade $name)) -ne $preferences[$name]) {
        throw "Upgrade altered $name"
    }
}
Write-Host 'PASS v1.4.0 upgrade preserved language, theme, mode and CSV'

$taskName = 'ResourceMonitoring-TempSvc'
$taskOwner = [Security.Principal.WindowsIdentity]::GetCurrent().Name
$principal = New-ScheduledTaskPrincipal -UserId $taskOwner -LogonType Interactive
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries
$wrongPath = Join-Path $env:RUNNER_TEMP 'not-this-install.exe'
$wrongAction = New-ScheduledTaskAction -Execute $wrongPath -Argument '--tempsvc'
Register-ScheduledTask -TaskName $taskName -Action $wrongAction -Principal $principal -Settings $settings | Out-Null

$sensor = @(
    @{ kind='cpu'; name='Test CPU · CPU Package'; c=95 },
    @{ kind='cpu'; name='Test CPU · Distance to TjMax'; c=5 },
    @{ kind='storage'; name='Test SSD'; c=40 },
    @{ kind='kipas'; name='Test fan'; c=2400 }
)
$cache = Join-Path $upgrade 'temps.json'
$alerts = Join-Path $upgrade 'history\alerts.log'
$app = $null
$env:RESOURCEMON_DEBUG = '1'
try {
    $app = Start-Process -FilePath $appExe -WorkingDirectory $upgrade -PassThru
    Wait-Check 35 { !$app.HasExited -and (Test-Path -LiteralPath (Join-Path $upgrade 'dbg.log')) } 'Dashboard did not start'
    $clock = [Diagnostics.Stopwatch]::StartNew()
    do {
        if ($app.HasExited) { throw "Dashboard ended before reading the live cache: $($app.ExitCode)" }
        $json = [ordered]@{epoch=[DateTime]::UtcNow.Ticks; pembaruan=(Get-Date -Format 'yyyy-MM-dd HH:mm:ss'); avg=57.6; sensor=$sensor} |
            ConvertTo-Json -Depth 6 -Compress
        [IO.File]::WriteAllText("$cache.fixture", $json)
        [IO.File]::Move("$cache.fixture", $cache, $true)
        Start-Sleep -Seconds 3
        $foundThermalAlert = (Test-Path -LiteralPath $alerts) -and
            [bool](Select-String -LiteralPath $alerts -Pattern '\[SUHU\].*CPU Package: 95')
    } until ($foundThermalAlert -or $clock.Elapsed.TotalSeconds -gt 40)
    if (!$foundThermalAlert) { throw 'The installed dashboard did not warn on CPU Package 95°C from a legacy cache.' }

    $wrongRun = Get-ScheduledTaskInfo -TaskName $taskName
    if ($wrongRun.LastRunTime.Year -ge 2000) { throw 'Dashboard ran a collector registered for another installation' }
    $action = New-ScheduledTaskAction -Execute $appExe -Argument '--tempsvc'
    Set-ScheduledTask -TaskName $taskName -Action $action | Out-Null
    $rows = @(Select-String -LiteralPath $alerts -Pattern '\[SUHU\]')
    if ($rows.Count -ne 1) { throw 'A single heat episode produced duplicate alerts' }
    Remove-Item -LiteralPath $cache
    Wait-Check 90 {
        (Test-Path -LiteralPath $cache) -and (Get-ScheduledTask -TaskName $taskName).State -eq 'Running'
    } 'The scheduled collector did not recover after the cache disappeared'
    Wait-Check 30 {
        @(Get-ChildItem -LiteralPath "$upgrade\history" -Filter 'history-v2-*.csv' -ErrorAction SilentlyContinue).Count -eq 1
    } 'The installed dashboard did not write its v2 history'
    Write-Host 'PASS installed thermal alert, scheduled collector retry, and v2 history'
    $stop = Start-Process -FilePath $appExe -ArgumentList '--shutdown' -Wait -PassThru
    if ($stop.ExitCode -ne 0 -or !$app.WaitForExit(20000)) { throw 'Dashboard did not shut down gracefully' }
    Wait-Check 30 {
        (Get-ScheduledTask -TaskName $taskName).State -ne 'Running'
    } 'Collector remained active after dashboard exit'
    Write-Host 'PASS collector followed dashboard lifecycle'

    Set-ScheduledTask -TaskName $taskName -Action $wrongAction | Out-Null
    Uninstall-From $upgrade
    $remaining = Get-ScheduledTask -TaskName $taskName
    if ($remaining.Actions.Execute -ne $wrongPath -or $remaining.Actions.Arguments -ne '--tempsvc') {
        throw "Uninstall changed another installation's collector"
    }
    if (!(Test-Path -LiteralPath (Join-Path $upgrade 'history\history-2026-01.csv'))) {
        throw 'Uninstall removed the legacy history'
    }
    $remainingStartup = Get-ItemProperty -LiteralPath $runKey -ErrorAction SilentlyContinue
    if (($remainingStartup -and $remainingStartup.PSObject.Properties['ResourceMonitoring']) -or
        (Test-Path -LiteralPath $shortcut)) {
        throw 'Uninstall left an autostart entry or desktop shortcut'
    }
    Write-Host 'PASS uninstall after v1.4.0 upgrade preserved history and the other installation task'
}
catch {
    foreach ($log in "$upgrade\dbg.log",$alerts) {
        if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log -Tail 35 }
    }
    if (Test-Path -LiteralPath $cache) { Get-Content -LiteralPath $cache -Raw | Write-Host }
    Get-ScheduledTaskInfo -TaskName $taskName -ErrorAction SilentlyContinue | Select-Object LastRunTime,LastTaskResult | Out-Host
    throw
}
finally {
    if ($app -and !$app.HasExited) { Start-Process -FilePath $appExe -ArgumentList '--shutdown' -Wait }
    Unregister-ScheduledTask -TaskName $taskName -Confirm:$false -ErrorAction SilentlyContinue
}
