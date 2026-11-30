# Memory snapshot for Test 5. Run in PowerShell WHILE the app is open.
# Usage: .\BENCHMARK.ps1 -Label "2 sessions, idle 60s"
param([string]$Label = "snapshot", [string]$Identifier = "dev.aihub.poc")

$app = Get-Process -Name "ai-hub-poc" -ErrorAction SilentlyContinue
$wvIds = Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" |
  Where-Object { $_.CommandLine -like "*$Identifier*" } | Select-Object -ExpandProperty ProcessId
$wv = if ($wvIds) { Get-Process -Id $wvIds -ErrorAction SilentlyContinue } else { @() }

function MB($b) { [math]::Round($b / 1MB, 1) }
$appPriv = ($app | Measure-Object PrivateMemorySize64 -Sum).Sum
$wvPriv  = ($wv  | Measure-Object PrivateMemorySize64 -Sum).Sum
$wvWs    = ($wv  | Measure-Object WorkingSet64 -Sum).Sum
$cpu1 = ($wv + $app | Measure-Object CPU -Sum).Sum; Start-Sleep 10
$cpu2 = ((Get-Process -Id (($wv + $app).Id) -ErrorAction SilentlyContinue) | Measure-Object CPU -Sum).Sum

[pscustomobject]@{
  Label = $Label
  WebView2Procs = @($wv).Count
  App_PrivateMB = MB $appPriv
  WebView2_PrivateMB = MB $wvPriv
  WebView2_WorkingSetMB = MB $wvWs
  Total_PrivateMB = MB ($appPriv + $wvPriv)
  CPU_sec_over_10s = [math]::Round($cpu2 - $cpu1, 2)
} | Format-List
