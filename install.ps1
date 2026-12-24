# Installs the mod for the current user. -Remove takes it out again.
param([switch]$Remove, [string]$Game = "${env:ProgramFiles(x86)}\Steam\steamapps\common\Crusader Kings III")
$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$dll = Join-Path $Game 'binaries\winhttp.dll'
$mods = Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'Paradox Interactive\Crusader Kings III\mod'
if (Get-Process ck3 -ErrorAction SilentlyContinue) { throw 'Close Crusader Kings III first.' }
if ((Test-Path $dll) -and -not [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($dll)).Contains('zone_of_control')) {
    throw "$dll belongs to something else; not touching it."
}
if ($Remove) {
    Remove-Item $dll, "$mods\zone_of_control.mod" -ErrorAction SilentlyContinue
    Remove-Item "$mods\zone_of_control" -Recurse -ErrorAction SilentlyContinue
    'Removed.'; return
}
Copy-Item "$here\target\release\zone_of_control.dll" $dll -Force
$ini = "$mods\zone_of_control\zone_of_control.ini"
$keep = if (Test-Path $ini) { [IO.File]::ReadAllText($ini) }
New-Item -ItemType Directory -Force $mods | Out-Null
Copy-Item "$here\mod\zone_of_control" $mods -Recurse -Force
if ($keep) { [IO.File]::WriteAllText($ini, $keep) }
$path = "$mods\zone_of_control".Replace('\', '/')
$text = [IO.File]::ReadAllText("$here\mod\zone_of_control.mod").Replace('path="mod/zone_of_control"', "path=`"$path`"")
[IO.File]::WriteAllText("$mods\zone_of_control.mod", $text)
'Installed. Add "Zone of Control" to your playset in the launcher.'
