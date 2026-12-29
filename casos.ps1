[T]::Save('00-antes')
Set-Content "$cfg\config.ini" "app = C:\Windows\explorer.exe`napp = C:\Windows\System32\notepad.exe`ndesenfoque = si`nopacidad = 0.4" -Encoding utf8
Start-Process ./target/release/dockito.exe '--inicio'; Start-Sleep 5
$n = Start-Process notepad -PassThru; Start-Sleep 5
$h = [T]::GetForegroundWindow(); & $log "ventana $h"
[T]::MoveWindow($h, 100, 60, 700, 450, $true) | Out-Null; Start-Sleep 2
[T]::Save('01-dock')
$min = { [T]::PostMessage($h, 0x112, [IntPtr]0xF020, [IntPtr]::Zero) | Out-Null }
[T]::Rec('02-minimizar-boton', 900, 6, 0.25, $min)
& $log "iconica $([T]::IsIconic($h))"
[T]::ShowWindow($h, 9) | Out-Null; [T]::SetForegroundWindow($h) | Out-Null; Start-Sleep 2
[T]::ShowWindow($h, 3) | Out-Null; Start-Sleep 2; [T]::Save('03-maximizada')
[T]::Rec('04-minimizar-max', 900, 6, 0.25, $min)
# Ocultar solo, sin espacio reservado
Add-Content "$cfg\config.ini" "`nauto_ocultar = si"; Start-Sleep 3
[T]::ShowWindow($h, 3) | Out-Null; [T]::SetForegroundWindow($h) | Out-Null; Start-Sleep 2; [T]::Save('05-autohide-max')
$r = New-Object T+R; [T]::GetWindowRect($h, [ref]$r) | Out-Null; & $log "max $($r.L),$($r.T) $($r.Rr),$($r.B)"
[T]::Rec('06-autohide-minimizar', 900, 6, 0.25, $min)
[T]::ShowWindow($h, 3) | Out-Null; [T]::SetForegroundWindow($h) | Out-Null; Start-Sleep 2
[T]::Rec('07-aparece', 500, 6, 0.25, { [T]::Move($b.Width/2, $b.Height-1) })
[T]::Rec('08-se-va', 1200, 6, 0.25, { [T]::Move($b.Width/2, 300) })
