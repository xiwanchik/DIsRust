# Windows qualification: disposable GitHub runner only, no real accounts.
[CmdletBinding()]
param([string]$Evidence = 'runtime-evidence')
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or -not $env:RUNNER_TEMP) {
    throw 'This destructive fixture test is restricted to a disposable GitHub Actions runner.'
}
$root = Join-Path $env:RUNNER_TEMP ('DIsRust-runtime-' + [guid]::NewGuid().ToString('N'))
$install = Join-Path $root 'install'
$evidence = [IO.Path]::GetFullPath($Evidence)
New-Item -ItemType Directory -Force $evidence,$root | Out-Null
$upReg = 'HKCU:\Software\RustCord'
$ourReg = 'HKCU:\Software\DIsRust'
$upUninstall = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\RustCord'
$ourUninstall = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\DIsRust'
$upDirs = @((Join-Path $env:APPDATA 'RustCord'),(Join-Path $env:LOCALAPPDATA 'RustCord')) | Select-Object -Unique
$ourDirs = @((Join-Path $env:APPDATA 'DIsRust'),(Join-Path $env:LOCALAPPDATA 'DIsRust')) | Select-Object -Unique
# Never overwrite pre-existing application profiles or registry entries.
foreach ($p in @($upReg,$ourReg,$upUninstall,$ourUninstall) + @($upDirs) + @($ourDirs)) {
    if (Test-Path -LiteralPath $p) { throw "Nonempty fixture environment: $p" }
}
$setup = @(Get-ChildItem dist\DIsRustSetup-*.exe)
if ($setup.Count -ne 1) { throw 'Expected exactly one installer' }
$report = [ordered]@{
    commit = $env:GITHUB_SHA
    source_parent = '80f611cf4e30137b01a2f82893b7720bd4b30f05'
    install = 'NOT_RUN'; preserve_upstream = 'NOT_RUN'; payload_match = 'NOT_RUN'
    demo = 'NOT_RUN'; uninstall_keep = 'NOT_RUN'; uninstall_delete = 'NOT_RUN'
    defender = 'NOT_RUN'; authenticode = @(); samples = @(); observed_tcp = @()
}
$fixture = 'synthetic-only-' + [guid]::NewGuid().ToString('N')
$created = @()
$demo = $null
function Assert-True([bool]$Condition,[string]$Message) {
    if (-not $Condition) { throw $Message }
}
function Assert-Upstream {
    foreach ($d in $upDirs) {
        Assert-True ((Get-Content -Raw -LiteralPath (Join-Path $d 'sentinel')) -eq $fixture) "Upstream file changed: $d"
    }
    foreach ($p in @($upReg,$upUninstall)) {
        Assert-True ((Get-ItemPropertyValue -Path $p -Name Fixture) -eq $fixture) "Upstream registry changed: $p"
    }
}
function Invoke-Install {
    $proc = Start-Process -FilePath $setup[0].FullName -ArgumentList @('/S','--dir',('"' + $install + '"'),'--no-desktop','--no-launch') -PassThru -Wait
    Assert-True ($proc.ExitCode -eq 0) "Installer exit $($proc.ExitCode)"
    Assert-True (Test-Path -LiteralPath (Join-Path $install 'disrust.exe')) 'Missing application'
    Assert-True (Test-Path -LiteralPath (Join-Path $install 'disrust-uninstall.exe')) 'Missing uninstaller'
    Assert-True (Test-Path $ourUninstall) 'Missing Installed apps registration'
}
function Invoke-Uninstall([bool]$DeleteData) {
    $args = @('/S')
    if ($DeleteData) { $args += '--delete-data' }
    # The first-stage process spawns a second-stage copy and exits.
    $proc = Start-Process -FilePath (Join-Path $install 'disrust-uninstall.exe') -ArgumentList $args -PassThru -Wait
    Assert-True ($proc.ExitCode -eq 0) "Uninstaller handoff exit $($proc.ExitCode)"
    $deadline = [DateTime]::UtcNow.AddSeconds(35)
    while ((Test-Path (Join-Path $install 'disrust.exe')) -or
           (Test-Path (Join-Path $install 'disrust-uninstall.exe')) -or
           (Test-Path $ourUninstall) -or
           ($DeleteData -and @($ourDirs | Where-Object { Test-Path $_ }).Count -gt 0)) {
        if ([DateTime]::UtcNow -gt $deadline) { throw 'Uninstall did not finish in time' }
        Start-Sleep -Milliseconds 250
    }
    Assert-True ((Get-Content -Raw -LiteralPath (Join-Path $install 'unrelated.txt')) -eq $fixture) 'Uninstaller removed unrelated file'
    Assert-Upstream
}
try {
    foreach ($d in $upDirs) {
        New-Item -ItemType Directory -Path $d | Out-Null
        $created += $d
        Set-Content -NoNewline -LiteralPath (Join-Path $d 'sentinel') -Value $fixture
    }
    foreach ($p in @($upReg,$upUninstall)) {
        # Fresh runner profiles may not contain the Uninstall parent key.
        # CreateSubKey creates missing parents; cleanup owns only the leaf.
        $subkey = $p.Substring('HKCU:\'.Length)
        $key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey($subkey)
        if ($null -eq $key) { throw "Cannot create fixture registry key: $p" }
        $created += $p
        try {
            $key.SetValue('Fixture', $fixture, [Microsoft.Win32.RegistryValueKind]::String)
        } finally {
            $key.Dispose()
        }
    }
    Invoke-Install
    $report.install = 'PASS'
    Assert-Upstream
    $report.preserve_upstream = 'PASS'
    foreach ($name in @('disrust.exe','disrust-uninstall.exe')) {
        $built = Join-Path 'target\release' $name
        $installed = Join-Path $install $name
        Assert-True ((Get-FileHash $built).Hash -eq (Get-FileHash $installed).Hash) "Payload mismatch: $name"
    }
    $report.payload_match = 'PASS'
    foreach ($file in @($setup[0].FullName,(Join-Path $install 'disrust.exe'),(Join-Path $install 'disrust-uninstall.exe'))) {
        $sig = Get-AuthenticodeSignature -FilePath $file
        $report.authenticode += [ordered]@{ name = [IO.Path]::GetFileName($file); status = "$($sig.Status)"; sha256 = (Get-FileHash $file -Algorithm SHA256).Hash }
    }
    # A missing or disabled scanner is BLOCKED, not a clean result.
    if (Get-Command Get-MpComputerStatus -ErrorAction SilentlyContinue) {
        try {
            $mp = Get-MpComputerStatus
            $report.defender_signature = $mp.AntivirusSignatureVersion
            if ($mp.AntivirusEnabled -and (Get-Command Start-MpScan -ErrorAction SilentlyContinue)) {
                Start-MpScan -ScanType CustomScan -ScanPath $setup[0].FullName
                Start-MpScan -ScanType CustomScan -ScanPath $install
                $paths = @($setup[0].FullName,$install)
                $detections = @(Get-MpThreatDetection -ErrorAction Stop | Where-Object {
                    $resources = $_.Resources -join ' '
                    @($paths | Where-Object { $resources.IndexOf($_,[StringComparison]::OrdinalIgnoreCase) -ge 0 }).Count -gt 0
                })
                if ($detections.Count -gt 0) {
                    $report.defender = 'DETECTION'
                    throw 'Defender reported detection involving candidate paths'
                }
                $report.defender = 'SCAN_RETURNED_NO_MATCHING_DETECTIONS'
            } else { $report.defender = 'BLOCKED_DISABLED' }
        } catch {
            if ($report.defender -eq 'DETECTION') { throw }
            $report.defender = 'BLOCKED_SCAN_ERROR'
            $report.defender_error = $_.Exception.Message
        }
    } else { $report.defender = 'BLOCKED_UNAVAILABLE' }

    # Demo backend uses synthetic data and does not load saved credentials.
    # This is a startup smoke test, not a proof of network isolation.
    $env:RUSTCORD_KEEP_OTHERS = '1'
    $report.demo = 'RUNNING'
    try {
    $demo = Start-Process -FilePath (Join-Path $install 'disrust.exe') -ArgumentList '--demo' -WorkingDirectory $install -PassThru `
        -RedirectStandardOutput (Join-Path $root 'demo-stdout.txt') -RedirectStandardError (Join-Path $root 'demo-stderr.txt')
    $report.demo_session = $demo.SessionId
    $report.runner_session = [Diagnostics.Process]::GetCurrentProcess().SessionId
    $report.user_interactive = [Environment]::UserInteractive
    for ($i=0; $i -lt 20; $i++) {
        Start-Sleep -Seconds 1
        $demo.Refresh()
        if ($demo.HasExited) { throw "Demo exited early: $($demo.ExitCode)" }
        $report.samples += [ordered]@{
            second = $i+1
            working_set_bytes = $demo.WorkingSet64
            private_bytes = $demo.PrivateMemorySize64
            cpu_seconds = $demo.TotalProcessorTime.TotalSeconds
            handles = $demo.HandleCount
        }
        if (Get-Command Get-NetTCPConnection -ErrorAction SilentlyContinue) {
            $report.observed_tcp += @(Get-NetTCPConnection -OwningProcess $demo.Id -ErrorAction SilentlyContinue |
                Where-Object { $_.RemotePort -gt 0 } |
                Select-Object RemoteAddress,RemotePort,State)
        }
    }
    $demo.Refresh()
    Assert-True ($demo.MainWindowHandle -ne 0) 'No demo window visible to runner'
    $report.demo = 'PASS'
    } catch {
        $report.demo = 'FAIL'
        $report.demo_error = $_.Exception.Message
        if ($demo -and $demo.HasExited) { $report.demo_exit_code = $demo.ExitCode }
    } finally {
        # Capture diagnostics before delete-data uninstall, also on startup failure.
        if ($demo -and -not $demo.HasExited) {
            Stop-Process -Id $demo.Id -Force -ErrorAction SilentlyContinue
            $demo.WaitForExit()
        }
        $demo = $null
        foreach ($name in @('demo-stdout.txt','demo-stderr.txt')) {
            $source = Join-Path $root $name
            if (Test-Path -LiteralPath $source) {
                Get-Content -LiteralPath $source -Tail 200 | Set-Content -Encoding utf8 (Join-Path $evidence $name)
            }
        }
        $index = 0
        foreach ($d in $ourDirs) {
            foreach ($rel in @('config\rustcord-test.log','rustcord-test.log','config\rustcord.log','rustcord.log')) {
                $source = Join-Path $d $rel
                if (Test-Path -LiteralPath $source -PathType Leaf) {
                    $index++
                    Get-Content -LiteralPath $source -Tail 200 | Set-Content -Encoding utf8 (Join-Path $evidence "demo-app-$index.log")
                }
            }
        }
    }
    # Uninstall tests are independent of whether the synthetic GUI starts.
    foreach ($d in $ourDirs) {
        New-Item -ItemType Directory -Force -Path $d | Out-Null
        Set-Content -NoNewline -LiteralPath (Join-Path $d 'sentinel') -Value $fixture
    }
    Set-Content -NoNewline -LiteralPath (Join-Path $install 'unrelated.txt') -Value $fixture
    Invoke-Uninstall $false
    foreach ($d in $ourDirs) {
        Assert-True ((Get-Content -Raw -LiteralPath (Join-Path $d 'sentinel')) -eq $fixture) 'Keep-data uninstall erased settings'
    }
    $report.uninstall_keep = 'PASS'
    Invoke-Install
    Invoke-Uninstall $true
    foreach ($d in $ourDirs) { Assert-True (-not (Test-Path $d)) 'Delete-data uninstall retained settings' }
    Assert-True (-not (Test-Path $ourReg)) 'DIsRust settings registry retained'
    $report.uninstall_delete = 'PASS'
} catch {
    $report.error = $_.Exception.Message
    throw
} finally {
    if ($demo -and -not $demo.HasExited) { Stop-Process -Id $demo.Id -Force -ErrorAction SilentlyContinue }
    $report | ConvertTo-Json -Depth 8 | Set-Content -Encoding utf8 (Join-Path $evidence 'windows-runtime.json')
    # Only fixture paths known to have been absent at the start are removed.
    foreach ($p in @($created) + @($ourDirs) + @($ourReg,$ourUninstall,$root)) {
        if (Test-Path -LiteralPath $p) { Remove-Item -LiteralPath $p -Recurse -Force -ErrorAction SilentlyContinue }
    }
}
if ($report.demo -ne 'PASS') {
    throw "Runtime GUI qualification failed: $($report.demo_error). See captured logs; uninstall results are recorded separately."
}
if ($report.defender -ne 'SCAN_RETURNED_NO_MATCHING_DETECTIONS') {
    throw "Runtime tests completed but antivirus qualification is incomplete: $($report.defender)"
}
