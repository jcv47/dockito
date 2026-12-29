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


$ram = { param($n) $p.Refresh(); & $log "$n : RAM $([int]($p.WorkingSet64/1MB)) MB, privada $([int]($p.PrivateMemorySize64/1MB)) MB" }
$gl = New-Object Drawing.Bitmap 400,60; $g = [Drawing.Graphics]::FromImage($gl); $g.Clear('White'); $ft = New-Object Drawing.Font 'Segoe MDL2 Assets',28
$x = 0; foreach ($c in 0xE872,0xE873,0xE874,0xE701,0xE839,0xE8DE,0xE7A7) { $g.DrawString([string][char]$c, $ft, [Drawing.Brushes]::Black, $x, 5); $x += 55 }; $gl.Save("$pwd\out\40-simbolos.png")
$p = Start-Process ./target/release/dockito.exe '--inicio' -PassThru; Start-Sleep 4
& $ram 'recien abierto'
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
[T]::Move(($b.Width - 208), 14); Start-Sleep -Milliseconds 300; [T]::Click(); Start-Sleep 3; [T]::Save('01-red-clic'); & $log "delante: $([T]::At(($b.Width - 150), ($b.Height - 200)))"
& $k '{ESC}'
Set-Service WSearch -StartupType Manual; Start-Service WSearch
& $busca 'pdf de ayer' '02-a-medias'; & $k '{ESC}'; & $ram 'tras buscar'
$con = { param($w) $c = New-Object -ComObject ADODB.Connection; $c.Open("Provider=Search.CollatorDSO;Extended Properties='Application=Windows';"); $r = $c.Execute("SELECT TOP 9 System.ItemUrl, System.Size FROM SYSTEMINDEX WHERE $w"); $r.GetString(2, -1, '|', ' ; ', '') }
for ($t = 0; $t -lt 90; $t += 5) { Start-Sleep 5; try { $u = & $con "SCOPE='file:' AND CONTAINS(System.FileName, '`"pelicula*`"')"; & $log "indice a los $t s: $u"; break } catch {} }
Start-Sleep 5
$a = (Get-Date).Date.AddDays(-1).ToUniversalTime().ToString('yyyy-MM-dd HH:mm:00'); $h = (Get-Date).Date.ToUniversalTime().ToString('yyyy-MM-dd HH:mm:00')
$no = "System.ItemType <> 'Directory'"
foreach ($w in "SCOPE='file:' AND $no AND (System.FileExtension = '.pdf') AND System.DateModified >= '$a' AND System.DateModified < '$h' ORDER BY System.DateModified DESC", "SCOPE='file:$($desc.Replace('\','/'))' AND $no AND (System.FileExtension = '.mp4' OR System.FileExtension = '.mkv') ORDER BY System.Size DESC", "SCOPE='file:' AND $no AND System.Size >= 100000 AND System.Size <= 1000000 ORDER BY System.DateModified DESC", "SCOPE='file:' AND CONTAINS(System.FileName, '`"trabajo*`"')") { try { & $log "$w => $(& $con $w)" } catch { & $log "$w => ERROR $_" } }
& $busca 'pdf de ayer' '11-pdf-ayer'; & $k '{ESC}'
& $busca 'videos mas grandes en descargas' '12-videos'; & $k '^{ENTER}' 3000; [T]::Save('13-en-carpeta')
& $busca 'archivos de mas de 100kb' '14-tamano'; & $k '{ESC}'
& $busca 'trabajo' '15-carpeta'; & $k '{ESC}'
& $busca 'clip' '16-clip' 2000; [T]::Move([int]($b.Width / 2), 312); Start-Sleep -Milliseconds 300; [X.K]::Right(); Start-Sleep 2; & $k 's' 1500; [T]::Save('17-submenu'); & $k '{ESC}'; & $k '{ESC}'; & $k '{ESC}'; & $k '{ESC}'
& $ram 'tras el menu'
[T]::Move(($b.Width - 1), 300); Start-Sleep 1
$c0 = $p.TotalProcessorTime.TotalMilliseconds; Start-Sleep 10; $p.Refresh(); & $log "CPU en 10 s: $($p.TotalProcessorTime.TotalMilliseconds - $c0) ms, vivo $(-not $p.HasExited)"
