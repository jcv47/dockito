# Arma store\out\ (la app suelta) y Dockito.msix, sin firmar: la firma la pone la Store.
$ErrorActionPreference = 'Stop'
$out = "$PSScriptRoot\out"; New-Item $out -ItemType Directory -Force | Out-Null
$v = [regex]::Match((Get-Content "$PSScriptRoot\..\Cargo.toml" -Raw), '(?m)^version = "(.+?)"').Groups[1].Value
Copy-Item "$PSScriptRoot\..\target\release\dockito.exe" $out
# La Store no acepta versiones que empiecen por 0: la 0.33.0 va como 1.33.0.
$v = $v -replace '^0\.', '1.'
(Get-Content "$PSScriptRoot\AppxManifest.xml" -Raw).Replace('Version="0.0.0.0"', "Version=`"$v.0`"") | Set-Content "$out\AppxManifest.xml" -Encoding utf8
Add-Type -AssemblyName System.Drawing
$ico = (New-Object System.Drawing.Icon "$PSScriptRoot\..\dockito.ico", 256, 256).ToBitmap()
foreach ($p in @{ StoreLogo = 50; Square44 = 44; Square150 = 150 }.GetEnumerator()) {
  (New-Object System.Drawing.Bitmap $ico, $p.Value, $p.Value).Save("$out\$($p.Key).png", [System.Drawing.Imaging.ImageFormat]::Png)
}
$sdk = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\makeappx.exe" | Select-Object -Last 1
& $sdk.FullName pack /o /d $out /p "$PSScriptRoot\Dockito.msix"
if ($LASTEXITCODE) { throw "makeappx: $LASTEXITCODE" }
