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
& $abre ./viejo.exe; & $ico '0.7.0 reservando'; & $cierra; & $ico '0.7.0 cerrado'
& $abre ./target/release/dockito.exe; & $ico 'NUEVO reservando'; [T]::Save('1-reserva')
& $pon 'si'; & $ico 'ocultando'; & $pon 'no'; & $ico 'reservando 2'
& $pon 'si' 'completa' 1300; & $pon 'no' 'completa' 1300; & $pon 'si' 'completa' 1300; & $pon 'no'; & $ico 'cambios rapidos'
./target/release/examples/iconos.exe mover ico20 15 3; Start-Sleep 1; & $ico 'movido a mano en 15,3'
& $pon 'si'; & $ico 'ocultando tras mover'; & $pon 'no'; & $ico 'reservando tras mover'
& $pon 'no' 'no'; & $ico 'sin barra de arriba'; & $pon 'no'; & $ico 'con barra de arriba'
"x" > "$d\nuevo.txt"; Start-Sleep 1; & $pon 'si'; & $pon 'no'; & $ico 'con uno nuevo'
& $cierra; & $ico 'cerrado'; & $abre ./target/release/dockito.exe; & $ico 'abierto otra vez'
Set-DisplayResolution -Width 1280 -Height 720 -Force; Start-Sleep 5; & $ico 'a 720'; Set-DisplayResolution -Width 1920 -Height 1080 -Force; Start-Sleep 6; & $ico 'de vuelta a 1080'
[T]::Save('2-final'); $c0 = $p.TotalProcessorTime.TotalMilliseconds; Start-Sleep 8; $p.Refresh(); & $log "CPU en 8 s: $($p.TotalProcessorTime.TotalMilliseconds - $c0) ms, privada $([int]($p.PrivateMemorySize64/1MB)) MB"
