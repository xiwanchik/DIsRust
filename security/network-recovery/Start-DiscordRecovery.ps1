# Optional, explicitly launched Windows pilot. Never run from an automatic updater.
[CmdletBinding()]
param([string]$ArchivePath, [switch]$VerifyOnly, [switch]$Voice, [int]$ParentPid = 0, [switch]$AllowSystemWidePilot)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$release = 'https://github.com/Flowseal/zapret-discord-youtube/releases/download/2.0.0/zapret-discord-youtube-2.0.0.zip'
$sha256 = 'D684DD566FF286A4C4FC5615E06455058859F01E98142E2853468A9509AC3D70'
$domains = 'discord.com,discord.gg,discord.media,discordapp.com,discordapp.net,discordcdn.com,discord-attachments-uploads-prd.storage.googleapis.com'

function Test-DirectDiscord {
    Add-Type -AssemblyName System.Net.Http
    $handler = [System.Net.Http.HttpClientHandler]::new()
    $handler.AllowAutoRedirect = $false
    $handler.UseCookies = $false
    $client = [System.Net.Http.HttpClient]::new($handler)
    $client.Timeout = [TimeSpan]::FromSeconds(6)
    try {
        try {
            $r = $client.GetAsync('https://discord.com/api/v10/gateway').GetAwaiter().GetResult()
        } catch { return 'unreachable' }
        try {
            if (-not $r.IsSuccessStatusCode) { return 'inconclusive' }
        } finally { $r.Dispose() }
    } finally { $client.Dispose() }
    $ws = [System.Net.WebSockets.ClientWebSocket]::new()
    $cts = [System.Threading.CancellationTokenSource]::new(6000)
    try {
        try {
            $ws.ConnectAsync([Uri]'wss://gateway.discord.gg/?v=10&encoding=json', $cts.Token).GetAwaiter().GetResult()
            return 'reachable'
        } catch { return 'unreachable' }
    } finally { $ws.Dispose(); $cts.Dispose() }
}

function Get-VerifiedArchive([string]$stage) {
    $archive = Join-Path $stage 'upstream.zip'
    if ($ArchivePath) {
        $source = Get-Item -LiteralPath $ArchivePath
        if ($source.PSIsContainer -or $source.Length -gt 4MB) { throw 'Invalid archive size.' }
        Copy-Item -LiteralPath $source.FullName -Destination $archive
    } else {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        Invoke-WebRequest -UseBasicParsing -Uri $release -OutFile $archive -TimeoutSec 45
    }
    if ((Get-Item -LiteralPath $archive).Length -gt 4MB -or
        (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ne $sha256) {
        throw 'Official archive SHA-256 mismatch. No engine was started.'
    }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [IO.Compression.ZipFile]::OpenRead($archive)
    try {
        $total = 0L
        foreach ($entry in $zip.Entries) {
            $name = $entry.FullName.Replace('\','/')
            if ($name.StartsWith('/') -or $name.Contains(':') -or ($name.Split('/') -contains '..')) { throw 'Unsafe ZIP path.' }
            $total += $entry.Length
            if ($total -gt 16MB -or $zip.Entries.Count -gt 256) { throw 'Unexpected ZIP contents.' }
        }
    } finally { $zip.Dispose() }
    $dest = Join-Path $stage 'engine'
    [IO.Compression.ZipFile]::ExtractToDirectory($archive, $dest)
    $roots = @($dest) + @(Get-ChildItem -LiteralPath $dest -Directory | ForEach-Object FullName)
    $matches = @($roots | Where-Object { Test-Path -LiteralPath (Join-Path $_ 'bin\winws2.exe') -PathType Leaf })
    if ($matches.Count -ne 1) { throw 'Unexpected release directory structure.' }
    $root = $matches[0]
    foreach ($required in @('bin\winws2.exe','bin\WinDivert.dll','bin\WinDivert64.sys','bin\cygwin1.dll','lua\blobs.lua','lua\zapret-lib.lua','lua\zapret-antidpi.lua','lists\ipset-exclude.txt')) {
        if (-not (Test-Path -LiteralPath (Join-Path $root $required) -PathType Leaf)) { throw "Required upstream file missing: $required" }
    }
    # The published ZIP omits LICENSE.txt; preserve the separately pinned source notice.
    $notice = Join-Path $PSScriptRoot 'Flowseal-LICENSE.txt'
    if (-not (Test-Path -LiteralPath $notice -PathType Leaf)) { throw 'Missing original upstream license notice.' }
    if (-not (Test-Path -LiteralPath (Join-Path $root 'LICENSE.txt'))) {
        Copy-Item -LiteralPath $notice -Destination (Join-Path $root 'LICENSE.txt')
    }
    return $root
}

function Get-EngineArguments {
    $a = @(
        '--wf-tcp-out=443,2053,2083,2087,2096,8443',
        '--lua-init=@../lua/blobs.lua',
        '--lua-init=@../lua/zapret-lib.lua',
        '--lua-init=@../lua/zapret-antidpi.lua',
        '--template=i',
        '--ipset-exclude=../lists/ipset-exclude.txt',
        '--new',
        '--name=DiscordTLS',
        '--filter-tcp=443,2053,2083,2087,2096,8443',
        "--hostlist-domains=$domains",
        '--import=i',
        '--payload=tls_client_hello',
        '--lua-desync=multisplit:pos=1:seqovl=568:seqovl_pattern=tls_4pda'
    )
    if ($Voice) {
        # Voice/STUN is opt-in: this port/protocol filter is not process-specific.
        $a = @('--wf-udp-out=19294-19344,50000-50100') + $a + @(
            '--new','--name=DiscordVoice',
            '--filter-udp=19294-19344,50000-50100',
            '--filter-l7=discord,stun','--import=i',
            '--payload=discord_ip_discovery,stun',
            '--lua-desync=fake:blob=ACTIVE_DISCORD:repeats=6'
        )
    }
    return $a
}

$child = $null
$stage = $null
$owner = $null
try {
    if (-not $VerifyOnly) {
        if (-not $AllowSystemWidePilot) { throw 'System-wide engine disabled: application-only isolation is not qualified. VerifyOnly is safe.' }
        if ($ParentPid -gt 0) {
            $owner = Get-Process -Id $ParentPid -ErrorAction Stop
            if ($owner.ProcessName -ne 'disrust' -or $owner.HasExited) { throw 'The DIsRust parent is not running.' }
            # Open the handle now, so a later PID reuse cannot become our owner.
            $null = $owner.Handle
        }
        Write-Host 'Checking the direct Discord HTTPS and WebSocket paths...'
        $first = Test-DirectDiscord
        if ($first -ne 'unreachable') { Write-Host "Direct result: $first. No bypass started."; return }
        Start-Sleep -Seconds 1
        $second = Test-DirectDiscord
        if ($second -ne 'unreachable') { Write-Host "Direct result: $second. No bypass started."; return }
        $principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
        if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { throw 'Run this optional helper as administrator after reviewing the source.' }
        Write-Host 'The optional WinDivert engine changes matching network packets system-wide.'
        Write-Host 'No game filter, general IP bypass, service installation or antivirus exclusions are used.'
        if ((Read-Host 'Start the pinned Flowseal 2.0.0 engine? Type YES to continue') -cne 'YES') { return }
        if ($owner -and $owner.HasExited) { return }
    }
    $base = if ($VerifyOnly) { [IO.Path]::GetTempPath() } else { [Environment]::GetFolderPath([Environment+SpecialFolder]::ProgramFiles) }
    if (-not $base) { throw 'No staging directory available.' }
    $stage = Join-Path $base ('DIsRust-Recovery-' + [Guid]::NewGuid().ToString('N'))
    if (Test-Path -LiteralPath $stage) { throw 'Staging path already exists.' }
    $null = New-Item -ItemType Directory -Path $stage
    $root = Get-VerifiedArchive $stage
    $argsForEngine = @(Get-EngineArguments)
    if ($VerifyOnly) {
        Write-Host "Verified Flowseal 2.0.0: SHA256 $sha256"
        Write-Host ('Strategy: ' + ($argsForEngine -join ' '))
        Get-AuthenticodeSignature -FilePath (Join-Path $root 'bin\WinDivert64.sys') | Select-Object Status,StatusMessage
        return
    }
    if ($owner -and $owner.HasExited) { return }
    $bin = Join-Path $root 'bin'
    $child = Start-Process -FilePath (Join-Path $bin 'winws2.exe') -WorkingDirectory $bin -ArgumentList $argsForEngine -NoNewWindow -PassThru
    Start-Sleep -Seconds 2
    if ($child.HasExited) { throw "Engine exited: $($child.ExitCode)" }
    $ok = $false
    for ($i = 0; $i -lt 3; $i++) {
        if ($child.HasExited -or ($owner -and $owner.HasExited)) { break }
        if ((Test-DirectDiscord) -eq 'reachable') { $ok = $true; break }
        Start-Sleep -Seconds 1
    }
    if (-not $ok) { throw 'This strategy did not restore the direct Discord probe. Stopping the owned engine.' }
    Write-Host 'Discord HTTPS and WebSocket probe succeeded. Retry the login.'
    if ($owner) {
        Write-Host 'Recovery will stop when DIsRust exits. Ctrl+C also stops the helper.'
        while (-not $owner.HasExited -and -not $child.HasExited) { Start-Sleep -Seconds 1 }
    } else {
        $null = Read-Host 'Press Enter to stop the recovery engine'
    }
} finally {
    if ($child) {
        if (-not $child.HasExited) { $child.Kill(); $null = $child.WaitForExit(5000) }
        $child.Dispose()
    }
    if ($owner) { $owner.Dispose() }
    if ($stage -and (Test-Path -LiteralPath $stage)) {
        Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
    }
}
