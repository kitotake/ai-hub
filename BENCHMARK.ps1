<#
.SYNOPSIS
  Measurements for the AI Hub POC (Test 5 and latency evidence). Windows PowerShell 5.1 or PowerShell 7.

.DESCRIPTION
  Memory/CPU snapshot (default): finds the app process, walks its WebView2 process tree
  (browser, GPU, renderers, utilities) and reports private memory and CPU averaged over several samples.
  -Latency  : summarises switch / page-load timings written by the app to metrics.log.
  -DiskUsage: sizes of the WebView2 data folders (shows profiles being created / deleted).
  -Report   : prints the accumulated CSV.

  Nothing here modifies the app or its data. Numbers are only as good as the scenario you ran:
  note the scenario in -Label and wait for the page to settle (-SettleSec) before sampling.

.EXAMPLE
  .\BENCHMARK.ps1 -Label "1 session, idle" -SettleSec 60
  .\BENCHMARK.ps1 -Label "2 sessions keep-alive" -SettleSec 60
  .\BENCHMARK.ps1 -Latency
  .\BENCHMARK.ps1 -Report
#>
[CmdletBinding()]
param(
    [string]$Label = "snapshot",
    [string]$ProcessName = "ai-hub-poc",
    [string]$Identifier = "dev.aihub.poc",
    [ValidateRange(2, 60)][int]$Samples = 5,
    [ValidateRange(1, 30)][int]$IntervalSec = 2,
    [ValidateRange(0, 3600)][int]$SettleSec = 0,
    [string]$OutCsv = "",
    [switch]$NoAppend,
    [switch]$Latency,
    [switch]$DiskUsage,
    [switch]$Report
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$baseDir = if ($PSScriptRoot) { $PSScriptRoot } else { (Get-Location).Path }
if (-not $OutCsv) { $OutCsv = Join-Path $baseDir "benchmark-results.csv" }
$inv = [System.Globalization.CultureInfo]::InvariantCulture
function Fmt([double]$v) { return $v.ToString("0.0", $inv) }
function MB([double]$bytes) { return [math]::Round($bytes / 1MB, 1) }

# ---------------------------------------------------------------- -Report
if ($Report) {
    if (-not (Test-Path $OutCsv)) { throw "No results yet: $OutCsv does not exist." }
    Import-Csv $OutCsv | Format-Table -AutoSize
    return
}

# ---------------------------------------------------------------- -DiskUsage
if ($DiskUsage) {
    $root = Join-Path $env:LOCALAPPDATA "$Identifier\EBWebView"
    if (-not (Test-Path $root)) { Write-Warning "Not found: $root (run the app once)."; return }
    Get-ChildItem $root -Directory | ForEach-Object {
        $bytes = (Get-ChildItem $_.FullName -Recurse -Force -File -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum
        if ($null -eq $bytes) { $bytes = 0 }
        [pscustomobject]@{ Folder = $_.Name; SizeMB = MB $bytes; LastWrite = $_.LastWriteTime }
    } | Sort-Object Folder | Format-Table -AutoSize
    Write-Host "Root: $root"
    return
}

# ---------------------------------------------------------------- -Latency
if ($Latency) {
    $log = Join-Path $env:APPDATA "$Identifier\metrics.log"
    if (-not (Test-Path $log)) { throw "No metrics log at $log. Use the app first." }

    function Summarise($name, [double[]]$values) {
        if ($values.Count -eq 0) { return [pscustomobject]@{ Metric = $name; Count = 0; MinMs = ""; MedianMs = ""; P95Ms = ""; MaxMs = "" } }
        $s = @($values | Sort-Object)
        $p95 = $s[[math]::Max(0, [math]::Ceiling(0.95 * $s.Count) - 1)]
        $mid = if ($s.Count % 2) { $s[($s.Count - 1) / 2] } else { ($s[$s.Count / 2 - 1] + $s[$s.Count / 2]) / 2 }
        [pscustomobject]@{ Metric = $name; Count = $s.Count; MinMs = $s[0]; MedianMs = $mid; P95Ms = $p95; MaxMs = $s[-1] }
    }

    $switch = New-Object System.Collections.Generic.List[double]
    $load   = New-Object System.Collections.Generic.List[double]
    foreach ($line in Get-Content $log) {
        $f = $line -split "`t"
        # <ts> switch <id> <ms> | <ts> load <id> <ms> <host> <state>
        if ($f.Count -ge 4 -and $f[1] -eq "switch") { $switch.Add([double]$f[3]) }
        if ($f.Count -ge 4 -and $f[1] -eq "load")   { $load.Add([double]$f[3]) }
    }
    @( (Summarise "switch (show/hide + create, excludes page load)" $switch.ToArray()),
       (Summarise "page load (Started to Finished)" $load.ToArray()) ) | Format-Table -AutoSize
    Write-Host "Source: $log  (a first switch that creates the webview is slower than a switch to a hidden one: compare after warm-up)"
    return
}

# ---------------------------------------------------------------- memory / CPU snapshot
function Get-ProcessTable { Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name, CommandLine }

function Get-Tree([int[]]$RootIds, $Table) {
    $children = @{}
    foreach ($p in $Table) {
        $k = [string]$p.ParentProcessId
        if (-not $children.ContainsKey($k)) { $children[$k] = New-Object System.Collections.Generic.List[object] }
        $children[$k].Add($p)
    }
    $byId = @{}
    foreach ($p in $Table) { $byId[[string]$p.ProcessId] = $p }
    $seen = New-Object System.Collections.Generic.HashSet[int]
    $queue = New-Object System.Collections.Generic.Queue[int]
    $out = New-Object System.Collections.Generic.List[object]
    foreach ($r in $RootIds) { $queue.Enqueue($r) }
    while ($queue.Count -gt 0) {
        $id = $queue.Dequeue()
        if (-not $seen.Add($id)) { continue }
        if ($byId.ContainsKey([string]$id)) { $out.Add($byId[[string]$id]) }
        if ($children.ContainsKey([string]$id)) { foreach ($c in $children[[string]$id]) { $queue.Enqueue([int]$c.ProcessId) } }
    }
    return $out.ToArray()
}

function Get-Kind($proc) {
    if ($proc.Name -like "$ProcessName*") { return "app" }
    $cl = [string]$proc.CommandLine
    if ($cl -match "--type=renderer") { return "renderer" }
    if ($cl -match "--type=gpu-process") { return "gpu" }
    if ($cl -match "--type=utility") { return "utility" }
    if ($cl -match "--type=crashpad-handler") { return "crashpad" }
    if ($proc.Name -like "msedgewebview2*") { return "webview2-browser" }
    return "other"
}

function Get-PrivateBytes([int[]]$Ids) {
    # Private working set = the "Memory" column of Task Manager. Falls back to commit size.
    $map = @{}
    try {
        $idSet = New-Object System.Collections.Generic.HashSet[int]
        foreach ($i in $Ids) { [void]$idSet.Add($i) }
        Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | Where-Object { $idSet.Contains([int]$_.IDProcess) } |
            ForEach-Object { $map[[int]$_.IDProcess] = [double]$_.WorkingSetPrivate }
    } catch { $map = @{} }
    if ($map.Count -eq 0) {
        foreach ($i in $Ids) {
            $p = Get-Process -Id $i -ErrorAction SilentlyContinue
            if ($p) { $map[$i] = [double]$p.PrivateMemorySize64 }
        }
        $script:memMetric = "commit (fallback)"
    }
    return $map
}

function Get-CpuSeconds([int[]]$Ids) {
    $map = @{}
    foreach ($i in $Ids) {
        try { $p = Get-Process -Id $i -ErrorAction Stop; $map[$i] = $p.TotalProcessorTime.TotalSeconds } catch { }
    }
    return $map
}

$script:memMetric = "private working set"

$appProcs = @(Get-Process -Name $ProcessName -ErrorAction SilentlyContinue)
if ($appProcs.Count -eq 0) { throw "Process '$ProcessName' is not running. Launch the app first (or pass -ProcessName)." }
$appIds = @($appProcs | ForEach-Object { $_.Id })

if ($SettleSec -gt 0) {
    Write-Host "Settling for $SettleSec s ..."
    Start-Sleep -Seconds $SettleSec
}

$cores = [Environment]::ProcessorCount
$memTotals = New-Object System.Collections.Generic.List[double]
$memApp = New-Object System.Collections.Generic.List[double]
$memWv = New-Object System.Collections.Generic.List[double]
$cpuPct = New-Object System.Collections.Generic.List[double]
$counts = @{ renderer = 0; gpu = 0; utility = 0; total = 0 }
$prevCpu = $null
$prevT = $null

for ($s = 1; $s -le $Samples; $s++) {
    $table = Get-ProcessTable
    $tree = @(Get-Tree $appIds $table)
    $ids = @($tree | ForEach-Object { [int]$_.ProcessId })
    $priv = Get-PrivateBytes $ids

    $app = 0.0; $wv = 0.0; $r = 0; $g = 0; $u = 0
    foreach ($p in $tree) {
        $b = if ($priv.ContainsKey([int]$p.ProcessId)) { $priv[[int]$p.ProcessId] } else { 0.0 }
        $kind = Get-Kind $p
        if ($kind -eq "app") { $app += $b } else { $wv += $b }
        if ($kind -eq "renderer") { $r++ }
        if ($kind -eq "gpu") { $g++ }
        if ($kind -eq "utility") { $u++ }
    }
    $memApp.Add($app); $memWv.Add($wv); $memTotals.Add($app + $wv)
    $counts.renderer = $r; $counts.gpu = $g; $counts.utility = $u; $counts.total = $tree.Count

    $cpu = Get-CpuSeconds $ids
    $t = Get-Date
    if ($null -ne $prevCpu) {
        $delta = 0.0
        foreach ($k in $cpu.Keys) { if ($prevCpu.ContainsKey($k)) { $delta += [math]::Max(0.0, $cpu[$k] - $prevCpu[$k]) } }
        $wall = ($t - $prevT).TotalSeconds
        if ($wall -gt 0) { $cpuPct.Add(100.0 * $delta / $wall / $cores) }
    }
    $prevCpu = $cpu; $prevT = $t

    if ($s -lt $Samples) { Start-Sleep -Seconds $IntervalSec }
}

function Avg($list) {
    if ($list.Count -eq 0) { return 0.0 }
    return ($list | Measure-Object -Average).Average
}

$row = [pscustomobject][ordered]@{
    Timestamp          = (Get-Date).ToString("s")
    Label              = $Label
    Samples            = $Samples
    Processes          = $counts.total
    Renderers          = $counts.renderer
    Gpu                = $counts.gpu
    Utility            = $counts.utility
    AppMB              = Fmt (MB (Avg $memApp))
    WebView2MB         = Fmt (MB (Avg $memWv))
    TotalMB            = Fmt (MB (Avg $memTotals))
    CpuPercentAllCores = Fmt (Avg $cpuPct)
    MemMetric          = $script:memMetric
}

$row | Format-List
if (-not $NoAppend) {
    $row | Export-Csv -Path $OutCsv -Append -NoTypeInformation -Encoding UTF8
    Write-Host "Appended to $OutCsv"
}
if ($row.Renderers -eq 0) { Write-Warning "No renderer process was found under the app. Is an instance loaded?" }
