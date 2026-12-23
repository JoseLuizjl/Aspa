$ErrorActionPreference = 'Stop'
$worker = (Resolve-Path "$PSScriptRoot/../bin/recognition/aspa-engine.exe").Path

# Probes stop before IAudioClient::Start, including the system-wide probe.
foreach ($flag in '--probe', '--probe-others') {
    & $worker $flag $PID
    if ($LASTEXITCODE) { throw "$flag failed with exit code $LASTEXITCODE" }
}
foreach ($value in '0', '12x', '-1', '4294967296') {
    & $worker --probe-others $value
    if ($LASTEXITCODE -ne 1) { throw "Unexpected result for invalid process ID $value" }
}

# Only the silent child is in scope when the capture stream starts.
$target = [Diagnostics.ProcessStartInfo]::new(
    (Get-Process -Id $PID).Path,
    '-NoProfile -NonInteractive -Command "[void][Console]::ReadLine()"'
)
$target.UseShellExecute = $false
$target.CreateNoWindow = $true
$target.RedirectStandardInput = $true
$quiet = [Diagnostics.Process]::Start($target)
try {
    $info = [Diagnostics.ProcessStartInfo]::new($worker, "--capture $($quiet.Id)")
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.RedirectStandardOutput = $true
    $capture = [Diagnostics.Process]::Start($info)
    $stream = [IO.MemoryStream]::new()
    try {
        $read = $capture.StandardOutput.BaseStream.CopyToAsync($stream)
        $timer = [Diagnostics.Stopwatch]::StartNew()
        while ($stream.Length -lt 16000 -and !$capture.HasExited -and $timer.ElapsedMilliseconds -lt 8000) {
            Start-Sleep -Milliseconds 100
        }
        $quiet.StandardInput.Close()
        if (!$quiet.WaitForExit(5000) -or !$capture.WaitForExit(5000)) { throw 'Capture did not stop' }
        [void]$read.GetAwaiter().GetResult()
        if ($capture.ExitCode -ne 0 -or $stream.Length -lt 16000 -or $stream.Length % 2) {
            throw "Invalid stream of $($stream.Length) bytes, exit code $($capture.ExitCode)"
        }

        # Conversion to 16-bit PCM can produce one unit of noise around zero.
        $pcm = [int16[]]::new($stream.Length / 2)
        [Buffer]::BlockCopy($stream.ToArray(), 0, $pcm, 0, $stream.Length)
        $range = $pcm | Measure-Object -Minimum -Maximum
        if ($range.Minimum -lt -1 -or $range.Maximum -gt 1) { throw 'The test stream contained audio instead of silence.' }
        Write-Output "Loopback probes, PID validation and automatic stop passed ($($pcm.Length) silent samples)"
    } finally {
        if (!$capture.HasExited) { $capture.Kill() }
        $capture.Dispose()
        $stream.Dispose()
    }
} finally {
    $quiet.StandardInput.Close()
    if (!$quiet.WaitForExit(5000)) { $quiet.Kill() }
    $quiet.Dispose()
}
