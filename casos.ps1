Set-DisplayResolution -Width 1440 -Height 900 -Force; Start-Sleep 2
Add-Type -ReferencedAssemblies System.Windows.Forms -MemberDefinition @'
[DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
[DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h,System.Text.StringBuilder s,int n);
[DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h,System.Text.StringBuilder s,int n);
[DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
delegate bool E(IntPtr h, IntPtr l);
[DllImport("user32.dll")] static extern bool EnumWindows(E e, IntPtr l);
[DllImport("user32.dll")] static extern int GetWindowLong(IntPtr h,int i);
public static void Down(int k){ keybd_event((byte)k,0,0,IntPtr.Zero); System.Threading.Thread.Sleep(25); }
public static void Up(int k){ keybd_event((byte)k,0,2,IntPtr.Zero); System.Threading.Thread.Sleep(25); }
public static void Tap(int k){ Down(k); Up(k); }
static string N(IntPtr h){ var a=new System.Text.StringBuilder(200); var b=new System.Text.StringBuilder(200); GetClassName(h,a,200); GetWindowText(h,b,200); return a+":"+b; }
public static string Fg(){ return N(GetForegroundWindow()); }
public static string Wins(){ string o=""; EnumWindows((h,l)=>{ var n=N(h); if((n.StartsWith("Cabinet")||n.StartsWith("DockitoFinder"))) o+=n+(IsWindowVisible(h)?"":" (oculta)")+((GetWindowLong(h,-20)&0x20)!=0?" (fantasma)":"")+" | "; return true; },IntPtr.Zero); return o; }
'@ -Name K -Namespace X
$k = { param($t, $ms = 500) [System.Windows.Forms.SendKeys]::SendWait($t); Start-Sleep -Milliseconds $ms }
$d = [Environment]::GetFolderPath('MyDocuments'); mkdir "$d\Proyectos","$d\Facturas" -Force | Out-Null; 1..9 | % { "hola $_" > "$d\nota $_.txt" }
$bmp = New-Object Drawing.Bitmap 400,300; $g = [Drawing.Graphics]::FromImage($bmp); $g.Clear('OrangeRed'); $bmp.Save("$d\foto.png")
Set-Content "$cfg\config.ini" "app = C:\Windows\explorer.exe`ntema = oscuro" -Encoding utf8


# Fondo con color y formas, para ver el cristal
$w = New-Object Drawing.Bitmap 1440,900; $g = [Drawing.Graphics]::FromImage($w); $g.SmoothingMode = 'AntiAlias'
$br = New-Object Drawing.Drawing2D.LinearGradientBrush (New-Object Drawing.Point 0,0),(New-Object Drawing.Point 1440,900),([Drawing.Color]::FromArgb(20,60,140)),([Drawing.Color]::FromArgb(240,110,80)); $g.FillRectangle($br,0,0,1440,900)
$r0 = New-Object Random 7; 1..26 | % { $c = [Drawing.Color]::FromArgb(150, $r0.Next(30,256), $r0.Next(30,256), $r0.Next(30,256)); $q = $r0.Next(60,340); $g.FillEllipse((New-Object Drawing.SolidBrush $c), $r0.Next(-100,1400), $r0.Next(-100,860), $q, $q) }
$w.Save("$env:TEMP\fondo.bmp", [Drawing.Imaging.ImageFormat]::Bmp)
Add-Type -MemberDefinition '[DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern bool SystemParametersInfo(uint a,uint b,string c,uint d);' -Name W -Namespace X
[void][X.W]::SystemParametersInfo(20,0,"$env:TEMP\fondo.bmp",3)
$cs = 'Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\userNotificationListener'
foreach ($h in 'HKCU:','HKLM:') { foreach ($x in $cs,"$cs\NonPackaged") { New-Item "$h\$x" -Force -ErrorAction SilentlyContinue | Out-Null; Set-ItemProperty "$h\$x" Value Allow -ErrorAction SilentlyContinue } }
Set-Content "$env:TEMP\aviso.ps1" @'
param($a,$b)
[void][Windows.UI.Notifications.ToastNotificationManager,Windows.UI.Notifications,ContentType=WindowsRuntime]
$x=[Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent('ToastText02'); $t=$x.GetElementsByTagName('text')
[void]$t.Item(0).AppendChild($x.CreateTextNode($a)); [void]$t.Item(1).AppendChild($x.CreateTextNode($b))
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe').Show([Windows.UI.Notifications.ToastNotification]::new($x))
'@
$aviso = { param($a,$b) powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\aviso.ps1" $a $b }
Get-ChildItem $d -File | select -First 5 | % { $ws = New-Object -ComObject WScript.Shell; $l = $ws.CreateShortcut("$env:APPDATA\Microsoft\Windows\Recent\$($_.Name).lnk"); $l.TargetPath = $_.FullName; $l.Save() }
(New-Object -ComObject Shell.Application).MinimizeAll(); Get-ChildItem "$env:APPDATA\Microsoft\Windows\Recent\*.lnk" | Select -First 3 | % { & $log "reciente $($_.Name)" }

$z = [IntPtr]::Zero; $null_ = [NullString]::Value
$win = { param($c = 'DockitoAjustes') [T]::FindWindow($c, $null_) }
$rect = { param($c) $r = New-Object T+R; [void][T]::GetWindowRect((& $win $c), [ref]$r); $r }
$at = { param($x, $y, $ms = 450) $r = & $rect 'DockitoAjustes'; [T]::Move($r.L + $x, $r.T + $y); [T]::Click(); Start-Sleep -Milliseconds $ms }
$tab = { param($i) & $at 100 (99 + 37 * $i) }
$shot = { param($n) [T]::Move(5, 500); Start-Sleep -Milliseconds 350; [T]::Save($n) }
$mem = { param($n) $p.Refresh(); & $log "$n : vivo $(-not $p.HasExited), privada $([int]($p.PrivateMemorySize64/1MB)) MB, $([X.K]::Fg())" }
$cierra = { [void][T]::PostMessage((& $win), 0x10, $z, $z); Start-Sleep -Milliseconds 600 }
$p = Start-Process ./target/release/dockito.exe '--inicio' -PassThru; Start-Sleep 5
& $mem 'inicio'

$dlg = [T]::FindWindow('#32770', 'System Properties'); if ($dlg -ne $z) { [void][T]::PostMessage($dlg, 0x10, $z, $z); Start-Sleep 1 }

$own = { [T]::Move(1187, 14); Start-Sleep -m 300; [T]::Click(); Start-Sleep 2 }
$sim = { param($n) Set-Content "$cfg\simula.txt" $n }


$sec = { param($i, $ms = 450) & $at 100 ([int](131 + 35.5 * $i)) $ms }
$wini = { [X.K]::Down(0x5B); [X.K]::Tap(0x49); [X.K]::Up(0x5B); Start-Sleep 2 }
$reg = { param($n) $q = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'; & $log "$n | oscuro $(1-$q.AppsUseLightTheme) transp $($q.EnableTransparency) juego $((Get-ItemProperty 'HKCU:\Software\Microsoft\GameBar' -ErrorAction SilentlyContinue).AutoGameModeEnabled) mouse $((Get-ItemProperty 'HKCU:\Control Panel\Mouse').MouseSensitivity) rueda $((Get-ItemProperty 'HKCU:\Control Panel\Desktop').WheelScrollLines) fondo $((Get-ItemProperty 'HKCU:\Control Panel\Desktop').WallPaper)" }
foreach ($t in 'Performance Options','System Properties') { $q = [T]::FindWindow('#32770', $t); if ($q -ne $z) { [void][T]::PostMessage($q, 0x10, $z, $z); Start-Sleep 1 } }

Add-Type -MemberDefinition '[DllImport("user32.dll")] static extern void mouse_event(uint f,int x,int y,int d,IntPtr e); public static void Right(){ mouse_event(8,0,0,0,IntPtr.Zero); System.Threading.Thread.Sleep(60); mouse_event(16,0,0,0,IntPtr.Zero); }' -Name M -Namespace X
$der = { param($x, $y, $ms = 900) [T]::Move($x, $y); Start-Sleep -m 350; [X.M]::Right(); Start-Sleep -m $ms }
$menu = { (& $win 'DockitoMenu') -ne $z }
$conf = { param($t) Set-Content "$cfg\config.ini" ("app = C:\Windows\explorer.exe`napp = C:\Windows\System32\notepad.exe`ntema = oscuro`n" + $t) -Encoding utf8; Start-Sleep 2 }
$clic = { param($x, $y, $ms = 900) [T]::Move($x, $y); Start-Sleep -m 300; [T]::Click(); Start-Sleep -m $ms }
$cal = { param($x, $y, $ms = 700) $r = & $rect 'DockitoCalendario'; & $clic ($r.L + $x) ($r.T + $y) $ms }
$hay = { param($c) (& $win $c) -ne $z }


$url = 'https://raw.githubusercontent.com/jcv47/dockito/prueba/prueba.ics'
$xs = 715,740,690,765,665
$h = Get-Date; $pron = $h.AddMinutes(2).ToString('HH:mm')
& $conf ''
$tar = { foreach ($x in $xs) { & $clic $x 864 700; if (& $hay 'DockitoCalendario') { return $x } ; & $k '{ESC}' 200 }; & $log 'NO abre'; 0 }
$cx = & $tar
& $k "$pron Reunión con Ñoño{ENTER}" 500; & $k 'Comprar tiquetes{ENTER}' 500; & $k 'Gym a las 7 pm cada semana{ENTER}' 500
& $cal 662 62 900; [T]::Save('d-enlaces')
& $k 'hola{ENTER}' 500; [T]::Save('d-malo'); & $k '^a' 200; & $k 'https://example.com/no.ics{ENTER}' 4000; & $k "$url{ENTER}" 4000; [T]::Save('d-agregado')
& $cal 48 224 700; [T]::Save('d-color'); & $k '{ESC}' 700; & $shot 'd-todos'
# encima de un evento propio, cambiarlo y borrarlo
$r = & $rect 'DockitoCalendario'; $n = (Get-Content "$cfg\eventos.txt").Count
[T]::Move($r.L + 740, $r.T + 197); Start-Sleep -m 500; [T]::Save('d-encima')
& $cal 740 197 600; [T]::Save('d-cambia'); & $k '{ESC}' 400
& $cal 876 197 600; [T]::Save('d-borra1'); & $log "antes $n, tras un clic $((Get-Content "$cfg\eventos.txt").Count)"; & $cal 850 197 700; [T]::Save('d-borra2'); & $log "tras confirmar $((Get-Content "$cfg\eventos.txt").Count)"
& $k '{LEFT}' 500; & $shot 'd-ayer'; & $k '{ESC}' 500
Get-Content "$cfg\eventos.txt" -Encoding utf8 | % { & $log "  $_" }; Get-Content "$cfg\config.ini" -Encoding utf8 | Select-String '^calendario' | % { & $log "  $_" }
& $mem 'con calendarios'
[T]::Save('d-aviso1'); Start-Sleep 5
# panel de notificaciones con los dias marcados: clic en uno abre el calendario
[T]::Move(1330, 14); Start-Sleep -m 300; [T]::Click(); Start-Sleep 2; [T]::Save('d-panel'); & $k '{ESC}' 500
# manual
& $der $cx 864; & $k '{UP}{UP}{ENTER}' 2500; [T]::Save('m-lista'); & $at 480 (68 + 48 * 7 + 24) 700; [T]::Save('m-wid'); & $at 480 (68 + 48 * 8 + 24) 200
& $tab 12; & $at 480 (68 + 48 * 8 + 24) 700; [T]::Save('m-fondo'); & $cierra
# en ingles
& $conf "idioma = en`nwidgets = calendario,clima,sistema,tiempo`nclima_lugar = 4.610,-74.082 Bogotá`ncalendario = #30b158 | Work | $url"; Start-Sleep 5; & $shot 'e-dock'
$xs = 400,450,500,350; [void](& $tar); [T]::Save('e-cal'); & $cal 662 62 900; [T]::Save('e-feeds'); & $k '{ESC}' 300; & $k '{ESC}' 500
& $der 400 864; [T]::Save('e-menu'); & $k '{ESC}'
& $der 400 864; & $k '{UP}{UP}{UP}{ENTER}' 2500; & $tab 3; [T]::Save('e-wid'); & $tab 2; Start-Sleep 1; [T]::Save('e-fondo'); & $tab 1; [T]::Save('e-iconos'); & $cierra
# se oculta solo, con widgets
& $conf "auto_ocultar = si"; [T]::Move(700, 400); Start-Sleep 2; [T]::Save('o-1'); [T]::Move(715, 899); Start-Sleep 1; [T]::Save('o-2'); [T]::Move(700, 400); Start-Sleep 2; [T]::Save('o-3')
Start-Sleep 20; $c0 = $p.TotalProcessorTime.TotalMilliseconds; Start-Sleep 10; $p.Refresh(); & $log "CPU en reposo: $([int](($p.TotalProcessorTime.TotalMilliseconds - $c0) / 100)) por mil"
& $conf ''; [T]::Move(700, 400); Start-Sleep 3; $p.Refresh(); $c0 = $p.TotalProcessorTime.TotalMilliseconds; Start-Sleep 10; $p.Refresh(); & $log "CPU con widgets a la vista: $([int](($p.TotalProcessorTime.TotalMilliseconds - $c0) / 100)) por mil"
[T]::Save('d-aviso2'); & $mem 'fin'
