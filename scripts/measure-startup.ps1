param([Parameter(Mandatory=$true)][string]$Executable, [int]$Runs = 3)
$ErrorActionPreference = "Stop"
$path = (Resolve-Path -LiteralPath $Executable).Path
$data = Join-Path (Get-Location) ("target/startup-data-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $data | Out-Null
$previous = $env:LOCALAPPDATA
try {
    $env:LOCALAPPDATA = $data
    for ($i = 1; $i -le $Runs; $i++) {
        $timer = [Diagnostics.Stopwatch]::StartNew()
        $process = Start-Process -FilePath $path -PassThru
        try {
            while (!$process.HasExited -and $timer.ElapsedMilliseconds -lt 15000) {
                $process.Refresh()
                if ($process.MainWindowHandle -ne 0) { break }
                Start-Sleep -Milliseconds 20
            }
            $timer.Stop()
            [pscustomobject]@{
                Run = $i
                WindowVisible = (!$process.HasExited -and $process.MainWindowHandle -ne 0)
                Milliseconds = $timer.ElapsedMilliseconds
            }
        } finally {
            if (!$process.HasExited) {
                [void]$process.CloseMainWindow()
                if (!$process.WaitForExit(5000)) { Stop-Process -Id $process.Id }
            }
        }
    }
} finally { $env:LOCALAPPDATA = $previous }
