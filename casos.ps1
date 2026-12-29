$i = "$env:LOCALAPPDATA\Programs\Dockito"; mkdir $i -Force | Out-Null
Invoke-WebRequest https://github.com/jcv47/dockito/releases/download/v0.3.0/dockito.exe -OutFile "$i\dockito.exe" -UseBasicParsing
$old = (Get-FileHash "$i\dockito.exe").Hash
Set-Content "$cfg\config.ini" "app = C:\Windows\explorer.exe`ndesenfoque = si`nauto_ocultar = si`ntamano = 40" -Encoding utf8
Start-Process "$i\dockito.exe" '--inicio'; Start-Sleep 4; [T]::Save('30-antes')
for ($t = 4; $t -lt 90; $t += 2) { Start-Sleep 2; if ((Get-FileHash "$i\dockito.exe" -ErrorAction SilentlyContinue).Hash -ne $old) { break } }
& $log "archivo nuevo a los $t s"; Start-Sleep 8; [T]::Save('31-despues')
Get-ChildItem $i | % { & $log "$($_.Name) $($_.Length)" }
& $log "hash $((Get-FileHash "$i\dockito.exe").Hash)"
Get-CimInstance Win32_Process -Filter "name='dockito.exe'" | % { & $log $_.CommandLine }
& $log "version $((Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Dockito).DisplayVersion)"
& $log ((Get-Content "$cfg\config.ini") -match 'tamano|auto_ocultar|barra_superior' -join ' / ')
