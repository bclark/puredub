param([string]$Driver = 'Focusrite USB ASIO')
$ErrorActionPreference = 'Stop'
# Optional hardware integration check. Captures the current input, which may be
# silence. Does not play the tape, change gain, or touch a user recording.
$root = Join-Path ([IO.Path]::GetTempPath()) ('puredub-capture-check-' + [guid]::NewGuid())
New-Item -ItemType Directory -Path $root | Out-Null
Copy-Item (Join-Path $PSScriptRoot '../capture/host.ps1'),(Join-Path $PSScriptRoot '../capture/Capture.cs'),(Join-Path $PSScriptRoot '../capture/vendor/*.dll') -Destination $root
$info = [Diagnostics.ProcessStartInfo]::new((Join-Path $env:SystemRoot 'System32/WindowsPowerShell/v1.0/powershell.exe'))
foreach ($arg in @('-NoLogo','-NoProfile','-NonInteractive','-File',(Join-Path $root 'host.ps1'))) { $info.ArgumentList.Add($arg) }
$info.UseShellExecute = $false
$info.CreateNoWindow = $true
$info.RedirectStandardInput = $true
$info.RedirectStandardOutput = $true
$proc = [Diagnostics.Process]::Start($info)
function Send($command) { $proc.StandardInput.WriteLine(($command | ConvertTo-Json -Compress)); $proc.StandardInput.Flush() }
function Await-Kind($kind, $timeout = 20) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    while ($timer.Elapsed.TotalSeconds -lt $timeout) {
        $task = $proc.StandardOutput.ReadLineAsync()
        if (-not $task.Wait([TimeSpan]::FromSeconds($timeout))) { throw "Timed out waiting for $kind" }
        $line = $task.Result
        if ($null -eq $line) { throw 'Audio helper exited unexpectedly' }
        $update = $line | ConvertFrom-Json
        if ($update.kind -eq 'error') { throw $update.message }
        if ($update.kind -eq $kind) { return $update }
    }
    throw "Timed out waiting for $kind"
}
try {
    $drivers = Await-Kind drivers
    if ($Driver -notin $drivers.drivers) { throw "Driver not found: $Driver" }
    Send @{kind='connect';driver=$Driver}
    $connected = Await-Kind connected
    if ($connected.channels.Count -ne 2) { throw 'Expected stereo inputs' }
    $null = Await-Kind levels
    Send @{kind='reset'}
    $sample = Join-Path $root 'hardware-test-sample.wav'
    Send @{kind='sample';path=$sample}
    $null = Await-Kind writing
    $saved = Await-Kind saved
    if ($saved.mode -ne 'sample' -or $saved.frames -ne 480000) { throw 'Incorrect 10-second sample length' }
    $take = Join-Path $root 'hardware-test-take.wav'
    Send @{kind='record';path=$take}
    $null = Await-Kind writing
    Start-Sleep -Milliseconds 1100
    Send @{kind='stop'}
    $saved = Await-Kind saved
    if ($saved.mode -ne 'record' -or $saved.frames -lt 48000) { throw 'Manual recording stop failed' }
    $before = (Get-FileHash -LiteralPath $sample).Hash
    Send @{kind='sample';path=$sample}
    $foundError = $false
    while ($null -ne ($line = $proc.StandardOutput.ReadLine())) {
        $update = $line | ConvertFrom-Json
        if ($update.kind -eq 'error') { $foundError = $true; break }
    }
    if (-not $foundError -or (Get-FileHash -LiteralPath $sample).Hash -ne $before) { throw 'Existing sample was not protected' }
    $proc.WaitForExit(5000) | Out-Null
    Add-Type -Path (Join-Path $root 'NAudio.dll')
    foreach ($file in @($sample,$take)) {
        $reader = [NAudio.Wave.WaveFileReader]::new($file)
        try {
            if ($reader.WaveFormat.Channels -ne 2 -or $reader.WaveFormat.SampleRate -ne 48000 -or $reader.WaveFormat.BitsPerSample -ne 24) { throw 'Incorrect WAV format' }
            if ($reader.Length -le 0) { throw 'Empty WAV data' }
        } finally { $reader.Dispose() }
    }
    Write-Output "PASS: driver discovery, stereo meters, 10-second sample, manual take/stop, finalized 24-bit/48 kHz WAVs, overwrite protection. Test files: $root"
} finally {
    $proc.StandardInput.Close()
    if (-not $proc.WaitForExit(5000)) { $proc.Kill(); $proc.WaitForExit() }
    $proc.Dispose()
}
