# Measures fettle's memory against the budget in docs/perf.md.
# Usage: powershell -File scripts/measure-memory.ps1 [-Exe target\release\fettle.exe]
param(
  [string]$Exe = "target\release\fettle.exe",
  [int]$SettleSeconds = 8
)

function Get-Tree([int]$RootId) {
  $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name
  $ids = @($RootId)
  $queue = @($RootId)
  while ($queue.Count -gt 0) {
    $parent = $queue[0]
    $queue = $queue[1..($queue.Count)]
    foreach ($p in $all | Where-Object { $_.ParentProcessId -eq $parent }) {
      $ids += $p.ProcessId
      $queue += $p.ProcessId
    }
  }
  $ids
}

function Get-PrivateWs([int[]]$Ids) {
  $total = 0
  foreach ($id in $Ids) {
    $p = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess = $id" -ErrorAction SilentlyContinue
    if ($p) { $total += [int64]$p.WorkingSetPrivate }
  }
  [math]::Round($total / 1MB, 1)
}

function Get-Cpu([int]$Id) {
  $p = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess = $Id" -ErrorAction SilentlyContinue
  if ($p) { $p.PercentProcessorTime } else { 0 }
}

Get-Process fettle -ErrorAction SilentlyContinue | Stop-Process -Force
$proc = Start-Process -FilePath $Exe -ArgumentList "--tray" -PassThru
Start-Sleep -Seconds $SettleSeconds

$idle = Get-PrivateWs @($proc.Id)
$idleTree = (Get-Tree $proc.Id).Count
$cpu = Get-Cpu $proc.Id
"idle (tray only): $idle MB private working set, $idleTree process(es), cpu $cpu%"

# Second launch hits single-instance, which opens the main window in the first process.
Start-Process -FilePath $Exe | Out-Null
Start-Sleep -Seconds $SettleSeconds
$tree = Get-Tree $proc.Id
$open = Get-PrivateWs $tree
"window open: $open MB private working set across $($tree.Count) process(es)"

# Close the window the way the close button does, then check memory falls back.
Add-Type -Namespace Fettle -Name User32 -MemberDefinition '[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr h, uint m, System.IntPtr w, System.IntPtr l);'
$hwnd = (Get-Process -Id $proc.Id).MainWindowHandle
if ($hwnd -ne 0) { [Fettle.User32]::PostMessage($hwnd, 0x10, 0, 0) | Out-Null }
Start-Sleep -Seconds ($SettleSeconds * 2)
$after = Get-PrivateWs @(Get-Tree $proc.Id)
"after closing the window: $after MB, $((Get-Tree $proc.Id).Count) process(es)"

$proc | Stop-Process -Force
Get-Process msedgewebview2 -ErrorAction SilentlyContinue | Where-Object { $tree -contains $_.Id } | Stop-Process -Force
