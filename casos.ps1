Add-Type -AssemblyName System.Windows.Forms
Add-Type -MemberDefinition @'
[DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
public static void AltEspacio(){ keybd_event(0x12,0,0,IntPtr.Zero); keybd_event(0x20,0,0,IntPtr.Zero); System.Threading.Thread.Sleep(40); keybd_event(0x20,0,2,IntPtr.Zero); keybd_event(0x12,0,2,IntPtr.Zero); }
'@ -Name K -Namespace X
$docs = [Environment]::GetFolderPath('MyDocuments'); mkdir "$docs\Trabajo" -Force | Out-Null
'a' > "$docs\Trabajo\Informe musica 2024.txt"; 'b' > "$docs\Informe final.txt"; 'c' > "$docs\Música favorita.txt"
$fg = { $s = New-Object Text.StringBuilder 99; [void][T]::GetClassName([T]::GetForegroundWindow(), $s, 99); $s.ToString() }
$k = { param($t, $ms = 700) [System.Windows.Forms.SendKeys]::SendWait($t); Start-Sleep -Milliseconds $ms }
Set-Content "$cfg\config.ini" "app = C:\Windows\explorer.exe`ntema = oscuro" -Encoding utf8
$note = Start-Process notepad -PassThru; Start-Sleep 2
$p = Start-Process ./target/release/dockito.exe '--inicio' -PassThru; Start-Sleep 4
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$lupa = $null
# La lupa queda a la izquierda de los ajustes rapidos: se busca probando.
for ($x = $b.Width - 290; $x -lt $b.Width - 170 -and -not $lupa; $x += 14) { [T]::Move($x, 14); [T]::Click(); Start-Sleep -Milliseconds 350; if ((& $fg) -eq 'DockitoBuscar') { $lupa = $x } elseif ((& $fg) -notmatch 'Notepad') { & $k '{ESC}' 300 } }
& $log "lupa en x=$lupa de $($b.Width), foco: $(& $fg)"
Start-Sleep -Milliseconds 500; [T]::Save('01-abierta')
& $k '{ESC}'; & $log "tras Esc foco: $(& $fg)"
[X.K]::AltEspacio(); Start-Sleep -Milliseconds 600; & $log "Alt+Espacio foco: $(& $fg)"
[T]::Rec('02-escribe', 900, 5, 0.6, { [System.Windows.Forms.SendKeys]::SendWait('p') })
& $k 'aint' 1500; [T]::Save('03-paint')
& $k '^a' 200; [T]::Save('04-todo'); & $k 'informe' 1800; [T]::Save('05-archivos-sin-indice')
& $k '^a' 100; & $k 'musica' 1800; & $k '{DOWN}' 300; [T]::Save('06-musica-abajo')
& $k '^a' 100; & $k '12,5*{(}3{+}1{)}' 900; [T]::Save('07-cuenta'); & $k '{ENTER}' 600
& $log "copiado: $(Get-Clipboard) foco: $(& $fg)"
[X.K]::AltEspacio(); Start-Sleep -Milliseconds 400
& $k 'una frase muy larga que no cabe en el campo de busqueda porque sigue y sigue hasta el final' 1300; [T]::Save('08-largo')
& $k '^a' 100; & $k 'zzzqqq' 1500; [T]::Save('09-nada')
& $k '^a' 100; & $k 'paint{ENTER}' 4500; & $log "tras paint+Enter foco: $(& $fg)"; [T]::Save('10-abre')
$p.Refresh(); $c0 = $p.TotalProcessorTime.TotalSeconds; Start-Sleep 4; $p.Refresh(); & $log "CPU despues $([Math]::Round(($p.TotalProcessorTime.TotalSeconds-$c0)/4*100,2)) %, RAM $([int]($p.PrivateMemorySize64/1MB)) MB"
[X.K]::AltEspacio(); Start-Sleep -Milliseconds 500; [T]::Move(200, 500); [T]::Click(); Start-Sleep -Milliseconds 400; & $log "clic fuera foco: $(& $fg)"
# Con el indice de Windows
& $log "WSearch: $((Get-Service WSearch -ErrorAction SilentlyContinue).Status)"
Set-Service WSearch -StartupType Manual -ErrorAction SilentlyContinue; Start-Service WSearch -ErrorAction SilentlyContinue
for ($t = 0; $t -lt 40; $t += 4) { Start-Sleep 4; try { $c = New-Object -ComObject ADODB.Connection; $c.Open("Provider=Search.CollatorDSO;Extended Properties='Application=Windows';"); $r = $c.Execute("SELECT TOP 3 System.ItemUrl FROM SYSTEMINDEX WHERE SCOPE='file:' AND CONTAINS(System.FileName, '`"informe*`"')"); $u = $r.GetString(2, -1, '', "`n", ''); & $log "indice a los $t s: $u"; break } catch { $e = "$_" } }
& $log "WSearch: $((Get-Service WSearch -ErrorAction SilentlyContinue).Status) $e"
Set-Content "$cfg\config.ini" "app = C:\Windows\explorer.exe`ntema = claro`ndesenfoque = si" -Encoding utf8; Start-Sleep 3
[X.K]::AltEspacio(); Start-Sleep -Milliseconds 500; & $k 'paint' 1500; & $k '^a' 100; & $k 'i' 2000; [T]::Save('12-letra-i'); & $k '^a' 100; & $k 'informe' 2000; [T]::Save('11-claro-indice'); & $k '{ESC}'
Set-Content "$cfg\config.ini" "app = C:\Windows\explorer.exe`natajo_buscar = no" -Encoding utf8; Start-Sleep 3; [X.K]::AltEspacio(); Start-Sleep -Milliseconds 500; & $log "atajo apagado foco: $(& $fg)"
