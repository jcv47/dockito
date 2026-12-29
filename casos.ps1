Add-Type -AssemblyName System.Windows.Forms
Add-Type -MemberDefinition @'
[DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
[DllImport("user32.dll")] static extern void mouse_event(uint f,int x,int y,int d,IntPtr e);
public static void Right(){ mouse_event(8,0,0,0,IntPtr.Zero); System.Threading.Thread.Sleep(60); mouse_event(16,0,0,0,IntPtr.Zero); }
public static void Wheel(int d){ mouse_event(0x800,0,0,d,IntPtr.Zero); }
public static void AltEspacio(){ keybd_event(0x12,0,0,IntPtr.Zero); keybd_event(0x20,0,0,IntPtr.Zero); System.Threading.Thread.Sleep(40); keybd_event(0x20,0,2,IntPtr.Zero); keybd_event(0x12,0,2,IntPtr.Zero); }
'@ -Name K -Namespace X
$k = { param($t, $ms = 700) [System.Windows.Forms.SendKeys]::SendWait($t); Start-Sleep -Milliseconds $ms }
$busca = { param($q, $n, $ms = 1500) [X.K]::AltEspacio(); Start-Sleep -Milliseconds 500; & $k $q $ms; [T]::Save($n) }
$docs = [Environment]::GetFolderPath('MyDocuments'); $desc = "$env:USERPROFILE\Downloads"
mkdir "$docs\Trabajo", $desc -Force | Out-Null
$f = { param($p, $kb, $dias = 0) $b = New-Object byte[] ($kb * 1024); [IO.File]::WriteAllBytes($p, $b); (Get-Item $p).LastWriteTime = (Get-Date).AddDays(-$dias) }
& $f "$desc\informe ayer.pdf" 30 1; & $f "$desc\informe viejo.pdf" 40 90; & $f "$desc\pelicula.mp4" 30000; & $f "$desc\clip.mp4" 900 3
& $f "$desc\programa.exe" 50; & $f "$desc\datos.zip" 200; & $f "$desc\raro.xyz" 5; & $f "$desc\a medias.crdownload" 5
1..14 | % { & $f "$desc\lista $_.csv" $_ }
$bmp = New-Object Drawing.Bitmap 200,150; $g = [Drawing.Graphics]::FromImage($bmp); $g.Clear('OrangeRed'); $bmp.Save("$desc\foto playa.png"); $bmp.Save("$docs\foto casa.jpg", [Drawing.Imaging.ImageFormat]::Jpeg)
'Esta es la factura de la luz del apartamento' > "$docs\Trabajo\recibo.txt"
$lista = { param($n) & $log "$n : $((Get-ChildItem $desc -Recurse -File | % { $_.FullName.Substring($desc.Length + 1) + ' ' + $_.Length }) -join ' | ')" }
Set-Content "$cfg\config.ini" "app = C:\Windows\explorer.exe`ntema = oscuro" -Encoding utf8

$p = Start-Process ./target/release/dockito.exe '--inicio' -PassThru; Start-Sleep 4
[T]::Save('00-barra')
& $busca 'pdf de ayer' '01-pdf-ayer'; & $k '{ESC}'
& $busca 'videos mas grandes en descargas' '02-videos'; & $k '{ESC}'
& $busca 'cuantas fotos tengo' '03-cuantas'; & $k '{ESC}'
& $busca 'cuanto espacio me queda' '04-espacio'; & $k '{ESC}'
& $busca 'excel' '05-excel'; & $k '{DOWN 10}' 400; [T]::Save('06-excel-abajo')
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
[T]::Move([int]($b.Width / 2), 400); [X.K]::Wheel(120); [X.K]::Wheel(120); Start-Sleep -Milliseconds 400; [T]::Save('07-rueda')
[X.K]::Right(); Start-Sleep 2; [T]::Save('08-menu'); & $k '{ESC}'; & $k '{ESC}'
Start-Service WSearch -ErrorAction SilentlyContinue; Set-Service WSearch -StartupType Manual; Start-Service WSearch
$con = { param($w) $c = New-Object -ComObject ADODB.Connection; $c.Open("Provider=Search.CollatorDSO;Extended Properties='Application=Windows';"); $r = $c.Execute("SELECT TOP 9 System.ItemUrl, System.Size FROM SYSTEMINDEX WHERE $w"); $r.GetString(2, -1, '|', ' ; ', '') }
for ($t = 0; $t -lt 80; $t += 4) { Start-Sleep 4; try { $u = & $con "SCOPE='file:' AND CONTAINS(System.Search.Contents, '`"factura*`"')"; & $log "indice a los $t s: $u"; break } catch { $e = "$_" } }
& $log "ultimo error del indice: $e"
$iso = (Get-Date).AddDays(-2).ToString('yyyy-MM-dd 05:00:00')
foreach ($w in "SCOPE='file:' AND System.ItemType <> 'Directory' AND (System.FileExtension = '.pdf' OR System.FileExtension = '.mp4') AND System.DateModified >= '$iso' ORDER BY System.Size DESC", "SCOPE='file:$($desc.Replace('\','/'))' AND System.Size >= 100000") { try { & $log "$w => $(& $con $w)" } catch { & $log "$w => ERROR $_" } }
& $busca 'pdf de ayer' '11-pdf-ayer'; & $k '{ESC}'
& $busca 'videos mas grandes en descargas' '12-videos'; & $k '{ESC}'
& $busca 'que diga factura' '13-contenido'; & $k 'x' 10; & $k '{ESC}'
& $busca 'archivos que digan factura' '14-contenido'; & $k '{ESC}'
& $lista 'antes'
& $busca 'ordenar descargas' '20-ordenar'; & $k '{ENTER}' 1500; [T]::Save('21-pregunta')
& $lista 'sin aceptar'
& $k '{ENTER}' 3000; [T]::Save('22-ordenado'); & $lista 'ordenado'
& $busca 'deshacer' '23-deshacer'; & $k '{ENTER}' 1500; [T]::Save('24-deshecho'); & $k '{ENTER}'
& $lista 'deshecho'; & $log "carpetas: $((Get-ChildItem $desc -Directory).Name -join ',') notas: $(Test-Path "$cfg\ordenado.txt")"
[T]::Move(($b.Width - 1), 300); Start-Sleep 1
$p.Refresh(); $c0 = $p.TotalProcessorTime.TotalMilliseconds; Start-Sleep 10; $p.Refresh()
& $log "CPU en 10 s: $($p.TotalProcessorTime.TotalMilliseconds - $c0) ms  RAM $([int]($p.WorkingSet64/1MB)) MB privada $([int]($p.PrivateMemorySize64/1MB)) MB  vivo $(-not $p.HasExited)"
# Icono de red: a la izquierda de los ajustes rapidos.
[T]::Move(($b.Width - 220), 14); Start-Sleep 1; [T]::Save('30-red-encima')
