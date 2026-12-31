param(
    [Parameter(Mandatory=$true)][string]$Executable,
    [int]$Seconds = 12,
    [int]$IntervalSeconds = 1,
    [switch]$Benchmark,
    [string]$SessionFile = "",
    [string]$Output = "target/perf-sample.json"
)
$ErrorActionPreference = "Stop"
Add-Type @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public static class ProcessSnapshot {
    [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)]
    struct Entry {
        public uint size, usage, pid;
        public UIntPtr heap;
        public uint module, threads, parent;
        public int priority;
        public uint flags;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst=260)] public string name;
    }
    [DllImport("kernel32.dll", SetLastError=true)] static extern IntPtr CreateToolhelp32Snapshot(uint flags, uint pid);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode)] static extern bool Process32FirstW(IntPtr h, ref Entry e);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode)] static extern bool Process32NextW(IntPtr h, ref Entry e);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    public static Dictionary<int,int> Parents() {
        var result = new Dictionary<int,int>();
        var h = CreateToolhelp32Snapshot(2, 0);
        if (h == new IntPtr(-1)) throw new System.ComponentModel.Win32Exception();
        try {
            var e = new Entry(); e.size = (uint)Marshal.SizeOf<Entry>();
            if (Process32FirstW(h, ref e)) do { result[(int)e.pid] = (int)e.parent; } while (Process32NextW(h, ref e));
        } finally { CloseHandle(h); }
        return result;
    }
}
'@
$executablePath = (Resolve-Path -LiteralPath $Executable).Path
$testData = Join-Path (Get-Location) ("target/perf-test-data-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $testData | Out-Null
if ($SessionFile) {
    $sessionDirectory = Join-Path $testData "EliteBrowser"
    New-Item -ItemType Directory -Force -Path $sessionDirectory | Out-Null
    Copy-Item -LiteralPath $SessionFile -Destination (Join-Path $sessionDirectory "session.txt")
}
$previousLocalAppData = $env:LOCALAPPDATA
$previousBenchmarkLog = $env:ELITE_BENCHMARK_LOG
try {
    $env:LOCALAPPDATA = $testData
    if ($Benchmark) { $env:ELITE_BENCHMARK_LOG = (Join-Path $testData "marks.txt") }
    $started = [DateTime]::UtcNow
    $browser = Start-Process -FilePath $executablePath -PassThru
} finally {
    $env:LOCALAPPDATA = $previousLocalAppData
    $env:ELITE_BENCHMARK_LOG = $previousBenchmarkLog
}
try {
    $samples = @()
    $previousCpu = @{}
    $previousTime = [DateTime]::UtcNow
    for ($i = 0; $i -lt [math]::Ceiling($Seconds / $IntervalSeconds); $i++) {
        Start-Sleep -Seconds $IntervalSeconds
        if ($browser.HasExited) { break }
        $all = [ProcessSnapshot]::Parents()
        $ids = [System.Collections.Generic.HashSet[int]]::new()
        [void]$ids.Add($browser.Id)
        do {
            $oldCount = $ids.Count
            foreach ($entry in $all.GetEnumerator()) {
                if ($ids.Contains($entry.Value)) { [void]$ids.Add($entry.Key) }
            }
        } while ($ids.Count -ne $oldCount)
        $now = [DateTime]::UtcNow
        $elapsed = ($now - $previousTime).TotalSeconds
        $cpu = 0.0
        $currentCpu = @{}
        $working = 0L
        $private = 0L
        $rootWorking = 0L
        $rootPrivate = 0L
        $count = 0
        foreach ($id in $ids) {
            $process = Get-Process -Id $id -ErrorAction SilentlyContinue
            if (!$process) { continue }
            try {
                $working += $process.WorkingSet64
                $private += $process.PrivateMemorySize64
                $currentCpu[$id] = $process.TotalProcessorTime.TotalSeconds
                if ($previousCpu.ContainsKey($id)) { $cpu += [math]::Max(0, $currentCpu[$id] - $previousCpu[$id]) }
                if ($id -eq $browser.Id) {
                    $rootWorking = $process.WorkingSet64
                    $rootPrivate = $process.PrivateMemorySize64
                }
                $count++
            } catch {}
        }
        $samples += [pscustomobject]@{
            Seconds = [math]::Round(($now - $started).TotalSeconds, 2)
            Processes = $count
            RootWorkingMB = [math]::Round($rootWorking / 1MB, 1)
            RootPrivateMB = [math]::Round($rootPrivate / 1MB, 1)
            TreeWorkingMB = [math]::Round($working / 1MB, 1)
            TreePrivateMB = [math]::Round($private / 1MB, 1)
            CpuPercent = if ($i -gt 0) { [math]::Round(100 * $cpu / $elapsed / [Environment]::ProcessorCount, 2) } else { $null }
        }
        $previousCpu = $currentCpu
        $previousTime = $now
    }
    $samples | ConvertTo-Json | Set-Content -LiteralPath $Output
    if ($Benchmark) { Write-Output "Benchmark marks: $testData/marks.txt" }
    $samples | Select-Object -Last 4 | Format-Table
} finally {
    if (!$browser.HasExited) {
        [void]$browser.CloseMainWindow()
        if (!$browser.WaitForExit(5000)) { Stop-Process -Id $browser.Id }
    }
}
