Set-DisplayResolution -Width 1920 -Height 1080 -Force; Start-Sleep 3
$d = [Environment]::GetFolderPath('Desktop'); 1..46 | % { "x" > "$d\ico$('{0:d2}' -f $_).txt" }
Start-Sleep 3
$ico = { param($n, $a = @('ver','out\r.txt')) & $log "$n | $(./target/release/examples/iconos.exe @a)" }
$pon = { param($auto, $top = 'completa', $ms = 4500) Set-Content "$cfg\config.ini" "app = C:\Windows\explorer.exe`ntema = oscuro`nauto_ocultar = $auto`nreservar_espacio = si`nbarra_superior = $top" -Encoding utf8; Start-Sleep -Milliseconds $ms }
$abre = { param($exe) $script:p = Start-Process $exe '--inicio' -PassThru; Start-Sleep 5 }
$cierra = { [void][T]::PostMessage([T]::FindWindow('Dockito', [NullString]::Value), 0x10, [IntPtr]::Zero, [IntPtr]::Zero); Start-Sleep 3; & $log "cerrado: $($p.HasExited)" }
& $ico 'inicio' ref,'out\r.txt'
Invoke-WebRequest https://github.com/jcv47/dockito/releases/download/v0.7.0/dockito.exe -OutFile viejo.exe -UseBasicParsing
& $pon 'no' 'completa' 0
& $abre ./viejo.exe; & $ico '0.7.0 reservando'
$p = Start-Process ./target/release/dockito.exe '--actualizado' -PassThru; Start-Sleep 7; & $ico 'ACTUALIZADO encima'
& $pon 'si'; & $ico 'ocultando'; & $pon 'no'; & $ico 'reservando'; [T]::Save('1-reserva')
./target/release/examples/iconos.exe mover ico20 15 3; Start-Sleep 1; & $ico 'movido a 15,3'
& $cierra; & $ico 'cerrado'
Set-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon' AutoRestartShell 0
Stop-Process -Name explorer -Force; Start-Sleep 2
$p = Start-Process ./target/release/dockito.exe '--inicio' -PassThru; Start-Sleep 5; & $log "dock sin escritorio, vivo: $(-not $p.HasExited)"
Start-Process explorer.exe; Start-Sleep 10; & $ico 'el escritorio llega despues'; [T]::Save('2-tarde')
Stop-Process -Name explorer -Force; Start-Sleep 1; Start-Process explorer.exe; Start-Sleep 10; & $ico 'explorer reiniciado con el dock abierto'
$p.Refresh(); $c0 = $p.TotalProcessorTime.TotalMilliseconds; Start-Sleep 6; $p.Refresh(); & $log "CPU en 6 s: $($p.TotalProcessorTime.TotalMilliseconds - $c0) ms, privada $([int]($p.PrivateMemorySize64/1MB)) MB"
