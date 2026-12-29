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
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$menu = { [T]::Move([int]($b.Width / 2), 312); Start-Sleep -Milliseconds 300; [X.K]::Right(); Start-Sleep 2 }
& $busca 'clip' '01-clip' 2000; & $menu; & $k 'n' 1500; [T]::Save('02-enviar'); & $k '{ESC}'; & $k '{ESC}'; & $k '{ESC}'
& $busca 'clip' '03-clip' 1500; & $menu; & $k 'd' 2500; [T]::Save('04-eliminar'); & $k '{ENTER}' 1500; [T]::Save('05-eliminado')
$bin = (New-Object -ComObject Shell.Application).NameSpace(10).Items() | % { $_.Name + ' <- ' + $_.Path }
& $log "existe clip: $(Test-Path "$desc\clip.mp4")  papelera: $bin  dock vivo: $(-not $p.HasExited)"
& $busca 'presentacion de ayer' '06-nada'; & $k '{ESC}'
& $busca 'organizar escritorio' '07-escritorio'; & $k '{ESC}'
