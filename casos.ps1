$mid = [int]($b.Width/2)
Set-Content "$cfg\config.ini" "app = C:\Windows\explorer.exe`napp = C:\Windows\System32\notepad.exe`ndesenfoque = si`nopacidad = 0.4" -Encoding utf8
Start-Process ./target/release/dockito.exe '--inicio'; Start-Sleep 5
$n = Start-Process notepad -PassThru; Start-Sleep 4
$h = [T]::GetForegroundWindow(); & $log "ventana $h"
[T]::MoveWindow($h, 100, 60, 700, 450, $true) | Out-Null; Start-Sleep 2
[T]::Save('01-barra')
$min = { [T]::PostMessage($h, 0x112, [IntPtr]0xF020, [IntPtr]::Zero) | Out-Null }
[T]::Rec('02-minimizar-boton', 700, 6, 0.25, $min)
[T]::ShowWindow($h, 9) | Out-Null; [T]::SetForegroundWindow($h) | Out-Null; Start-Sleep 2
# Clic en el icono del dock: minimiza y luego restaura
[T]::Move(472, $b.Height-36); Start-Sleep 1; [T]::Save('03-encima')
[T]::Rec('04-clic-minimiza', 700, 6, 0.25, { [T]::Click() }); & $log "iconica $([T]::IsIconic($h))"; Start-Sleep 1
[T]::Rec('05-clic-restaura', 900, 6, 0.25, { [T]::Click() }); & $log "iconica $([T]::IsIconic($h))"
[T]::Move($mid, 300)
Add-Content "$cfg\config.ini" "`nauto_ocultar = si"; Start-Sleep 3
[T]::ShowWindow($h, 3) | Out-Null; [T]::SetForegroundWindow($h) | Out-Null; Start-Sleep 2; [T]::Save('06-autohide-max')
[T]::Rec('07-autohide-minimizar', 700, 6, 0.25, $min)
[T]::ShowWindow($h, 3) | Out-Null; [T]::SetForegroundWindow($h) | Out-Null; Start-Sleep 2
[T]::Rec('08-aparece', 400, 6, 0.25, { [T]::Move($mid, $b.Height-1) })
[T]::Rec('09-se-va', 600, 6, 0.25, { [T]::Move($mid, 300) })
& $log "abajo $([T]::At($mid,$b.Height-1)) arriba de eso $([T]::At($mid,$b.Height-5)) esquina $([T]::At($b.Width-1,$b.Height-1)) $([T]::At($b.Width-6,$b.Height-6))"
# X de la ventana, con el mouse
$r = New-Object T+R; [T]::GetWindowRect($h, [ref]$r) | Out-Null; & $log "max $($r.L),$($r.T) $($r.Rr),$($r.B)"
[T]::Move($b.Width-20, [Math]::Max($r.T,0)+16); Start-Sleep 1
[T]::Rec('10-cerrar-x', 700, 6, 0.25, { [T]::Click() })
# Música
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
Start-Process $edge "--no-first-run --autoplay-policy=no-user-gesture-required --user-data-dir=$env:TEMP\e --app=file:///$((Get-Location).Path -replace '\\','/')/musica.html --window-size=600,400 --window-position=60,250"
Start-Sleep 9; [T]::Save('11-musica')
[T]::Rec('12-notch-abre', 700, 6, 0.25, { [T]::Move($mid, 10) }); [T]::Save('13-notch')
[T]::Move($mid, 126); [T]::Click(); Start-Sleep 2; [T]::Save('14-pausa')
[T]::Move($mid+64, 126); [T]::Click(); Start-Sleep 2; [T]::Save('15-siguiente')
[T]::Move($mid, 126); [T]::Click(); Start-Sleep 1; [T]::Move($mid+60, 96); [T]::Click(); Start-Sleep 2; [T]::Save('16-salto')
[T]::Rec('17-notch-cierra', 600, 6, 0.25, { [T]::Move($mid, 400) })
$p = Get-Process dockito; $c0 = $p.CPU; Start-Sleep 5; $p.Refresh(); & $log "RAM privada $([int]($p.PrivateMemorySize64/1MB)) MB, en uso $([int]($p.WorkingSet64/1MB)) MB, CPU con música $([Math]::Round(($p.CPU-$c0)/5*100,2)) %"
Get-Process msedge | Stop-Process -Force; Start-Sleep 3; [T]::Save('18-sin-musica')
$c0 = $p.CPU; Start-Sleep 5; $p.Refresh(); & $log "CPU en reposo $([Math]::Round(($p.CPU-$c0)/5*100,2)) %"
