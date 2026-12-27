# Puts pictures of a test on one sheet: tools\sheet.ps1 out.png a.png b.png ...
param([string]$Out, [Parameter(ValueFromRemainingArguments)][string[]]$In)
Add-Type -AssemblyName System.Drawing
$rows = [Math]::Ceiling($In.Count / 2)
$s = New-Object Drawing.Bitmap 1920, (540 * $rows)
$g = [Drawing.Graphics]::FromImage($s); $g.InterpolationMode = 'HighQualityBicubic'
for ($k = 0; $k -lt $In.Count; $k++) { $i = [Drawing.Image]::FromFile((Resolve-Path $In[$k])); $g.DrawImage($i, ($k % 2) * 960, [Math]::Floor($k / 2) * 540, 960, 540); $i.Dispose() }
$s.Save($Out)
