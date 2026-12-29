$mid = [int]($b.Width/2)
$csc = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
$g = "$env:SystemDrive\XboxGames\Prueba\Content"; mkdir $g -Force | Out-Null
& $csc /nologo /target:winexe "/out:$g\juego.exe" juego.cs | Out-Null; $otro = "$env:SystemDrive\otro"; mkdir $otro -Force | Out-Null; Copy-Item "$g\juego.exe" "$otro\video.exe"
Set-Content "$cfg\config.ini" "app = C:\Windows\explorer.exe`napp = C:\Windows\System32\notepad.exe`ndesenfoque = si`ntema = oscuro" -Encoding utf8
$p = Start-Process ./target/release/dockito.exe '--inicio' -PassThru; Start-Sleep 5; [T]::Save('01-sin-musica')
$area = { $w = [System.Windows.Forms.SystemInformation]::WorkingArea; "arriba libre desde $($w.Top)" }
function Cpu($n) { $p.Refresh(); $c0 = $p.TotalProcessorTime.TotalSeconds; Start-Sleep 5; $p.Refresh(); & $log "CPU $n $([Math]::Round(($p.TotalProcessorTime.TotalSeconds-$c0)/5*100,2)) % de un nucleo, RAM $([int]($p.PrivateMemorySize64/1MB)) MB" }
Cpu 'reposo'
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
Start-Process $edge "--no-first-run --autoplay-policy=no-user-gesture-required --user-data-dir=$env:TEMP\e --app=file:///$((Get-Location).Path -replace '\\','/')/musica.html --window-size=600,400 --window-position=60,250"
Start-Sleep 9; [T]::Save('02-musica')
[T]::Top('03-onda', 500, 340, 34, 5, $null)
Cpu 'musica recogido'
[T]::Top('04-abre', 700, 470, 190, 5, { [T]::Move($mid, 10) }); Start-Sleep 1; [T]::Save('05-abierto')
Cpu 'musica abierto'
[T]::Move($mid, 142); [T]::Click(); Start-Sleep 2; [T]::Save('06-pausa')
[T]::Top('07-siguiente', 900, 470, 190, 5, { [T]::Move($mid+66, 142); [T]::Click() }); Start-Sleep 1
[T]::Move($mid, 142); [T]::Click(); Start-Sleep 1; [T]::Move($mid+60, 107); [T]::Click(); Start-Sleep 2; [T]::Save('08-salto')
[T]::Top('09-cierra', 700, 470, 190, 5, { [T]::Move($mid, 500) })
& $log "antes: $(& $area)"
$j = Start-Process "$g\juego.exe" 'ventana' -PassThru; Start-Sleep 4; [T]::Save('10-juego-ventana'); & $log "juego en ventana: $(& $area)"
Stop-Process $j; Start-Sleep 3; [T]::Save('11-juego-cerrado'); & $log "cerrado: $(& $area)"
$j = Start-Process "$g\juego.exe" -PassThru; Start-Sleep 4; [T]::Save('12-juego-completo'); & $log "juego completo: $(& $area)"; Cpu 'con juego'
Stop-Process $j; Start-Sleep 3; & $log "cerrado: $(& $area)"
$j = Start-Process "$otro\video.exe" -PassThru; Start-Sleep 4; [T]::Save('13-otro-completo'); & $log "otra app completa: $(& $area)"
Stop-Process $j; Start-Sleep 3; [T]::Save('14-final')
