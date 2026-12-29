$mid = [int]($b.Width/2)
$pins = "app = C:\Windows\explorer.exe`napp = C:\Windows\System32\notepad.exe`ndesenfoque = si`nopacidad = 0.6"
Invoke-WebRequest https://github.com/jcv47/dockito/releases/download/v0.3.0/dockito.exe -OutFile viejo.exe -UseBasicParsing
$n = Start-Process notepad -PassThru; Start-Sleep 4; $h = [T]::GetForegroundWindow()
$min = { [T]::PostMessage($h, 0x112, [IntPtr]0xF020, [IntPtr]::Zero) | Out-Null }
foreach ($v in @(@('viejo', './viejo.exe'), @('nuevo', './target/release/dockito.exe'))) {
  Set-Content "$cfg\config.ini" "$pins`nauto_ocultar = si`nbarra_superior = no" -Encoding utf8
  $d = Start-Process $v[1] '--inicio' -PassThru; Start-Sleep 5
  [T]::ShowWindow($h, 3) | Out-Null; [T]::SetForegroundWindow($h) | Out-Null; Start-Sleep 2
  [T]::Rec("20-max-$($v[0])", 600, 6, 0.25, $min); [T]::ShowWindow($h, 3) | Out-Null; Start-Sleep 1
  Stop-Process $d; Start-Sleep 1
}
[T]::ShowWindow($h, 9) | Out-Null
Set-Content "$cfg\config.ini" $pins -Encoding utf8
Start-Process ./target/release/dockito.exe '--inicio'; Start-Sleep 5; [T]::Save('10-sin-nada')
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

# Solo notch, y Ajustes
Set-Content "$cfg\config.ini" "$pins`nbarra_superior = notch" -Encoding utf8; Start-Sleep 3; [T]::Save('19-solo-notch')
Start-Process ./target/release/dockito.exe '--inicio'; Start-Sleep 3
$a = [T]::FindWindow('DockitoAjustes', $null); $r = New-Object T+R; [T]::GetWindowRect($a, [ref]$r) | Out-Null; & $log "ajustes $a $($r.L),$($r.T)"
[T]::Move($r.L+100, $r.T+31+126); [T]::Click(); Start-Sleep 1; [T]::Save('21-ajustes')
