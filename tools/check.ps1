# Makes saves with the journals of tests\journals inside a copy of a game, and checks after loading them that the game and Questie still have the same.
#   tools\check.ps1 -Game C:\path\to\a\copy [-Base 10] [-Ini GothicGame.ini]
# -Base: slot of a save to begin with, 0 = a new game. Its journal is emptied first. -Ini: what the game is started with (-game:...)
# Two starts of the game. Saves of the copy are put back afterwards, the new ones are kept in results\check-<game>\saves. Ends with 1 when something is wrong.
param([Parameter(Mandatory)][string]$Game, [int]$Base = 0, [string]$Ini = "", [int]$Seconds = 90)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$Game = (Resolve-Path $Game).Path.TrimEnd('\')
if ($Game -match '\\steamapps\\') { throw "only in a copy, not in the game itself: $Game" }
$system = "$Game\System"
$name = if (-not (Test-Path "$system\Gothic2.exe")) { "g1" } elseif (Get-ChildItem "$Game\Data" -Filter 'KM_*' -ErrorAction SilentlyContinue) { "archolos" } else { "g2" }
$journal = "$root\tests\journals\$name.txt"; $edge = "$root\tests\journals\edge.txt"
$early, $late, $other = 12, 13, 14
$out = "$root\results\check-$name"
if (Test-Path $out) { Remove-Item $out -Recurse -Force }
$original = New-Item -ItemType Directory -Force "$out\original"
$saves = @(Get-ChildItem $Game -Directory -Filter 'saves*')
foreach ($d in $saves) { Copy-Item $d.FullName $original -Recurse }
if (Test-Path "$system\Questie") { Copy-Item "$system\Questie" $original -Recurse; Remove-Item "$system\Questie" -Recurse -Force }
$start = if ($Base) { "load $Base" } else { "new" }
$first = @($start, "wait 200", "clear",
  "fill 30 $journal", "expect 30 $journal", "hero keep first", "save $early",
  "more 30 $journal", "expect 9999 $journal", "hero is first", "save $late",
  "clear", "fill 9999 $edge", "expect 9999 $edge", "hero not first", "hero keep second", "save $other",
  "load $early", "expect 30 $journal", "hero is first",
  "load $other", "expect 9999 $edge", "hero is second", "memory", "quit")
# The other save has lost its number by now: its hero has to be found by the journal
$second = @("load $late", "wait 200", "expect 9999 $journal", "hero is first", "spoil 0", "journal", "wait 60", "state",
  "press 0x02", "wait 60", "shot late-web", "press 0x03", "wait 60", "shot late-grid", "press 0x04", "wait 60", "shot late-list", "press 0x01", "wait 30",
  "load $other", "expect 9999 $edge", "hero is second", "journal", "wait 60", "press 0x04", "wait 60", "shot edge-list",
  # a load while the window is open
  "load $early", "expect 30 $journal", "hero is first", "journal", "wait 60", "press 0x04", "wait 60", "shot early-list", "press 0x01", "wait 30", "memory", "quit")
$bad = @()
function Run($number, $steps) {
  & "$PSScriptRoot\test.ps1" -Game $Game -Name "check-$name-$number" -Steps $steps -Seconds $Seconds -KeepSaves -Ini $Ini | Out-Null
  $log = @(Get-Content "$root\results\check-$name-$number\zQuestie.log" -ErrorAction SilentlyContinue)
  $wanted = @($steps | Where-Object { $_ -match '^(expect|hero (is|not)) ' }).Count
  $good = @($log | Where-Object { $_ -match 'TEST ok ' }).Count
  $wrong = @($log | Where-Object { $_ -match '!!!' })
  Write-Host "start ${number}: $good of $wanted checks are right"
  $wrong | ForEach-Object { Write-Host "  $_" }
  if ($wrong) { "$number" }
  elseif ($good -ne $wanted -or -not ($log -match 'TEST done')) { Write-Host "  it did not get to the end, the last line: $($log | Select-Object -Last 1)"; "$number" }
}
try {
  $bad += @(Run 1 $first)
  if (-not $bad) {
    $numbers = @(Get-ChildItem $Game -Directory -Filter 'saves*' | ForEach-Object { Get-ChildItem $_.FullName -Directory -Filter "savegame$other" } | ForEach-Object { Join-Path $_.FullName "QUESTIE.SAV" } | Where-Object { Test-Path $_ })
    if (-not $numbers) { Write-Host "  save $other has no QUESTIE.SAV"; $bad += "saves" }
    $numbers | Remove-Item -Force
    $bad += @(Run 2 $second)
  }
}
finally {
  foreach ($d in Get-ChildItem $Game -Directory -Filter 'saves*') {
    foreach ($n in $early, $late, $other) {
      $s = Join-Path $d.FullName "savegame$n"
      if (Test-Path $s) { Copy-Item $s (New-Item -ItemType Directory -Force "$out\saves\$($d.Name)") -Recurse -Force }
    }
    Remove-Item $d.FullName -Recurse -Force
  }
  foreach ($d in $saves) { Copy-Item "$original\$($d.Name)" $Game -Recurse }
  Remove-Item "$system\Questie" -Recurse -Force -ErrorAction SilentlyContinue
  if (Test-Path "$original\Questie") { Copy-Item "$original\Questie" $system -Recurse }
  Remove-Item "$Game\zQuestie-hero-*.txt", "$system\zQuestie-hero-*.txt" -ErrorAction SilentlyContinue
}
if ($bad) { "NOT RIGHT, see results\check-$name-*"; exit 1 }
"everything is right, pictures in results\check-$name-2"
