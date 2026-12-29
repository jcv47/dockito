try { Set-DisplayResolution -Width 1920 -Height 1080 -Force } catch { & $log "resolucion: $_" }
Start-Sleep 3; & $log "ahora $((Get-CimInstance Win32_VideoController).CurrentHorizontalResolution)"
$d = [Environment]::GetFolderPath('Desktop'); 1..46 | % { "x" > "$d\ico$('{0:d2}' -f $_).txt" }
Start-Sleep 3
$ico = { param($n, $a) & $log "== $n"; & $log ((./target/release/examples/iconos.exe $a) -join "`n") }
& $ico 'normal'; & $ico 'suelto' 'suelto'
$pon = { param($auto) Set-Content "$cfg\config.ini" "app = C:\Windows\explorer.exe`ntema = oscuro`nauto_ocultar = $auto`nreservar_espacio = si" -Encoding utf8 }
& $pon 'si'
$p = Start-Process ./target/release/dockito.exe '--inicio' -PassThru
foreach ($t in 300,700,2000) { Start-Sleep -Milliseconds $t; & $ico "abre +$t" }
[T]::Save('1-oculto')
& $pon 'no'; foreach ($t in 1500,1000,2500) { Start-Sleep -Milliseconds $t; & $ico "reserva +$t" }
[T]::Save('2-reserva')
& $pon 'si'; foreach ($t in 1500,1000,2500) { Start-Sleep -Milliseconds $t; & $ico "oculta otra vez +$t" }
[T]::Save('3-oculto')
