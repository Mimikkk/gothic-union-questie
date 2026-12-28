# Runs steps (src\Test.cpp) inside the real game and collects log and pictures in results\<name>.
#   tools\test.ps1 -Game C:\path\to\a\copy -Name first -Steps 'load 1','wait 100','open','shot window','quit'
# Saves and Gothic.ini are kept before and put back afterwards.
param([Parameter(Mandatory)][string]$Game, [string]$Name = "test", [string[]]$Steps, [int]$Seconds = 120, [switch]$KeepSaves, [switch]$Windowed, [string]$Ini = "")
$root = Split-Path $PSScriptRoot -Parent
$system = Join-Path $Game "System"
$exe = if (Test-Path "$system\Gothic2.exe") { "Gothic2.exe" } else { "GothicMod.exe" }
$build = if ($exe -eq "Gothic2.exe") { "build" } else { "build-g1" }
if (Get-Process Gothic2, GothicMod, Gothic -ErrorAction SilentlyContinue) { throw "a game is running" }
$out = Join-Path $root "results\$Name"
if (Test-Path $out) { Remove-Item $out -Recurse -Force }
$keep = New-Item -ItemType Directory -Force (Join-Path $out "keep")
$saves = Get-ChildItem $Game -Directory -Filter 'saves*'
foreach ($d in $saves) { Copy-Item $d.FullName $keep -Recurse }
Copy-Item "$system\Gothic.ini" $keep
if ($Windowed) { (Get-Content "$system\Gothic.ini") -replace '^zStartupWindowed=0', 'zStartupWindowed=1' | Set-Content "$system\Gothic.ini" }
$renderer = "$system\legacyaltrenderer.ini"
if (Test-Path $renderer) {
  Copy-Item $renderer $keep
  # it waits for a click otherwise
  (Get-Content $renderer) -replace '^(\s*SkipLauncher\s*=\s*).*', '${1}True' | Set-Content $renderer
}
$dll = "$system\Autorun\zQuestie.dll"
$had = Test-Path $dll
Copy-Item "$root\$build\zQuestie.dll" $dll -Force
Remove-Item "$Game\zQuestie-*.bmp", "$system\zQuestie-*.bmp", "$system\zQuestie.log" -ErrorAction SilentlyContinue
$file = Join-Path $out "steps.txt"
Set-Content $file $Steps
try {
  $env:ZQUESTIE_TEST = $file
  $how = @{ FilePath = "$system\$exe"; WorkingDirectory = $system; PassThru = $true }
  if ($Ini) { $how.ArgumentList = "-game:$Ini" }
  $p = Start-Process @how
  $env:ZQUESTIE_TEST = $null
  if (-not $p.WaitForExit($Seconds * 1000)) { "TIME IS OVER"; Stop-Process -Id $p.Id -Force; $p.WaitForExit(5000) | Out-Null }
}
finally {
  $env:ZQUESTIE_TEST = $null
  Copy-Item "$system\zQuestie.log" $out -ErrorAction SilentlyContinue
  Add-Type -AssemblyName System.Drawing
  foreach ($b in Get-ChildItem "$Game\zQuestie-*.bmp", "$system\zQuestie-*.bmp" -ErrorAction SilentlyContinue) {
    $i = [Drawing.Image]::FromFile($b.FullName); $i.Save((Join-Path $out ($b.BaseName -replace '^zQuestie-', '')) + ".png", [Drawing.Imaging.ImageFormat]::Png); $i.Dispose()
    Remove-Item $b.FullName
  }
  if (Test-Path "$system\Questie") { Copy-Item "$system\Questie" $out -Recurse -Force }
  if (-not $KeepSaves) {
    foreach ($d in $saves) { Copy-Item $d.FullName (New-Item -ItemType Directory -Force (Join-Path $out "after")) -Recurse; Remove-Item $d.FullName -Recurse -Force; Copy-Item (Join-Path $keep $d.Name) $Game -Recurse }
    Remove-Item "$system\Questie" -Recurse -Force -ErrorAction SilentlyContinue
  }
  Copy-Item (Join-Path $keep "Gothic.ini") $system -Force
  if (Test-Path $renderer) { Copy-Item (Join-Path $keep "legacyaltrenderer.ini") $system -Force }
  if (-not $had) { Remove-Item $dll -ErrorAction SilentlyContinue }
}
Get-Content (Join-Path $out "zQuestie.log") -ErrorAction SilentlyContinue
