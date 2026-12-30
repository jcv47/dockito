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
$h = Get-Date; $pron = $h.AddMinutes(12).ToString('HH:mm')
# --- calendario
& $conf ''; & $shot 'w-0'
& $der 640 864; [T]::Save('w-menu'); & $k '{ESC}'
# el primer widget: justo después de los iconos (se busca con el menú)
$xs = 715,740,690,765,665
$tar = { param($clase, $n) foreach ($x in $xs) { & $clic $x 864 700; if (& $hay $clase) { & $log "$n abre desde x=$x"; return $x } ; & $k '{ESC}' 200 }; & $log "$n NO abre"; 0 }
$cx = & $tar 'DockitoCalendario' 'calendario'
[T]::Save('c-vacio'); $r = & $rect 'DockitoCalendario'; & $log "calendario $($r.L),$($r.T) $($r.Rr),$($r.B)"
& $k "$pron Dentista" 500; [T]::Save('c-escribe'); & $k '{ENTER}' 600
& $k 'Comprar tiquetes{ENTER}' 500; & $k 'Gym a las 7 pm cada semana{ENTER}' 500; & $k '9:00-10:30 Clase de inglés{ENTER}' 700; & $shot 'c-propios'
Get-Content "$cfg\eventos.txt" -Encoding utf8 | % { & $log "  $_" }
& $k '{PGDN}' 500; & $shot 'c-mes'; & $k '{PGUP}' 400
# calendarios de internet
$r = & $rect 'DockitoCalendario'; $q = $r.Rr - $r.L
& $cal ($q - 30 - 38 - 38 - 68 - 60 - 20) 52 900; [T]::Save('c-enlaces')
& $k 'hola{ENTER}' 500; [T]::Save('c-malo'); & $k '^a' 200; & $k "$url{ENTER}" 4000; [T]::Save('c-agregado'); & $k '{ESC}' 700; & $shot 'c-todos'
[T]::Move($r.Rr - 160, $r.T + 160); Start-Sleep -m 500; [T]::Save('c-encima')
& $mem 'con calendario'
& $k '{RIGHT}' 500; & $shot 'c-otro'; & $k '{ESC}' 500; & $log "Esc cierra: $(-not (& $hay 'DockitoCalendario'))"
Start-Sleep 2; & $shot 'w-1'
& $log "archivos: $((Get-ChildItem $cfg | % Name) -join ' ')"
# --- los demas widgets
Set-Content "$cfg\simula.txt" 2; Set-Content "$cfg\cancion.txt" 1
& $conf "widgets = calendario,clima,sistema,tiempo,musica,bateria`nclima_lugar = 4.610,-74.082 Bogotá`ncalendario = #30b158 | Trabajo | $url"
Start-Sleep 6; & $shot 'w-todos'; [T]::Move($cx, 864); Start-Sleep 1; [T]::Save('w-encima')
$xs = 8..26 | % { $_ * 45 }
$i = 0; foreach ($x in $xs) { & $clic $x 864 900; if (& $hay 'DockitoPanel') { $i++; [T]::Save("t-$i"); & $log "tarjeta $i en x=$x"; & $k '{ESC}' 300 } elseif (& $hay 'DockitoCalendario') { & $k '{ESC}' 300 } }
& $mem 'con todos'
& $der 700 864; [T]::Save('w-menu2'); & $k '{ESC}'
& $conf "widgets = calendario,clima,sistema,tiempo,musica,bateria`nwidgets_compactos = si`nclima_lugar = 4.610,-74.082 Bogotá"; Start-Sleep 5; & $shot 'w-compactos'
& $conf "widgets = calendario,clima,sistema,tiempo,bateria`nposicion = izquierda`nclima_lugar = 4.610,-74.082 Bogotá"; Start-Sleep 3; [T]::Move(900, 500); Start-Sleep -m 500; [T]::Save('w-lado')
& $conf "widgets = calendario,clima,sistema,tiempo,musica,bateria`ntema = claro`nclima_unidad = f`nclima_lugar = 4.610,-74.082 Bogotá"; Start-Sleep 4; & $shot 'w-claro'
# --- ajustes: widgets
& $conf ''; Remove-Item "$cfg\cancion.txt"
& $der 5 5 100; & $k '{ESC}'; & $der 715 864; & $k '{UP}{UP}{UP}{ENTER}' 2500; & $log "ajustes $(& $hay 'DockitoAjustes')"; & $tab 3; & $shot 'a-widgets'
$r = & $rect 'DockitoAjustes'; & $k 'bogota' 300; [T]::Save('a-ciudad'); & $k '{ENTER}' 4000; [T]::Save('a-ciudad2')
& $at 700 (68 + 48 * 3 + 24) 900; [T]::Save('a-tiempo')
Get-Content "$cfg\config.ini" -Encoding utf8 | Select-String '^(widgets|clima)' | % { & $log "  $_" }
# --- fondo
& $tab 2; Start-Sleep 2; & $shot 'g-0'
foreach ($n in 1,2) { & $at (272 + 96 * $n) 270 3500; [T]::Save("g-p$n") }
& $at (272 + 96) 270 2500; & $at 284 330 3500; [T]::Save('g-puesto')
& $at (272 + 288) 270 900; & $at 560 368 2500; & $at 520 416 2500; [T]::Save('g-retoques'); & $log "fondo: $((Get-ItemProperty 'HKCU:\Control Panel\Desktop').WallPaper)"
& $at 272 270 900; & $at 420 330 3000; [T]::Save('g-colores'); & $mem 'con fondo'; & $cierra; [T]::Save('g-final')
Get-Content "$cfg\config.ini" -Encoding utf8 | Select-String '^fondo' | % { & $log "  $_" }
# --- fondo de una carpeta en el Finder
$q = Start-Process ./target/release/dockito.exe "--finder `"$d`"" -PassThru; Start-Sleep 4; $r = & $rect 'DockitoFinder'
& $der ($r.Rr - 90) ($r.B - 90) 1500; & $log "menu en el fondo: $(& $menu)"; [T]::Save('f-fondo'); & $k '{DOWN}{RIGHT}' 1200; [T]::Save('f-sub'); & $k '{ESC}' 300; & $k '{ESC}' 500; & $log "cerrado: $(-not (& $menu))"
& $der ($r.L + 270) ($r.T + 110) 1500; [T]::Save('f-archivo'); & $k '{ESC}' 400; [void][T]::PostMessage((& $win 'DockitoFinder'), 0x10, $z, $z); Start-Sleep 1
& $mem 'fin'
