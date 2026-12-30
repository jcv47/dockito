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
$tab = { param($i) & $at 100 (64 + 40 * $i) }
$shot = { param($n) [T]::Move(5, 500); Start-Sleep -Milliseconds 350; [T]::Save($n) }
$mem = { param($n) $p.Refresh(); & $log "$n : vivo $(-not $p.HasExited), privada $([int]($p.PrivateMemorySize64/1MB)) MB, $([X.K]::Fg())" }
$cierra = { [void][T]::PostMessage((& $win), 0x10, $z, $z); Start-Sleep -Milliseconds 600 }
$p = Start-Process ./target/release/dockito.exe '--inicio' -PassThru; Start-Sleep 5
& $mem 'inicio'

$dlg = [T]::FindWindow('#32770', 'System Properties'); if ($dlg -ne $z) { [void][T]::PostMessage($dlg, 0x10, $z, $z); Start-Sleep 1 }

$own = { [T]::Move(1187, 14); Start-Sleep -m 300; [T]::Click(); Start-Sleep 2 }
$sim = { param($n) Set-Content "$cfg\simula.txt" $n }

& $sim 3; & $own; & $mem 'sonido'
[T]::Move(1400, 14); [T]::Click(); Start-Sleep 3; [T]::Save('s-panel'); $r = & $rect 'DockitoPanel'; & $mem 'panel'
[T]::Move($r.L+30+308, $r.T+30+271); [T]::Click(); Start-Sleep 2; & $mem 'desde el panel'; [T]::Save('s-desde-panel')
[T]::Move(1187, 14); [T]::Click(); Start-Sleep 1; & $log "se cierra: $((& $win 'DockitoPanel') -eq $z)"
[T]::Move(1106, 14); [T]::Click(); Start-Sleep 2; & $tab 9; & $at 480 186 900; [T]::Save('s-manual'); & $cierra
# --- iconos del escritorio
$sal = { [void][T]::PostMessage([T]::FindWindow('Dockito', $null_), 0x10, $z, $z); $p.WaitForExit(9000) | Out-Null; Start-Sleep 3; & $log "cerrado: $($p.HasExited)" }
& $sal; Remove-Item "$cfg\*" -Force
Set-DisplayResolution -Width 1920 -Height 1080 -Force; Start-Sleep 3
$e = [Environment]::GetFolderPath('Desktop'); 1..46 | % { "x" > "$e\ico$('{0:d2}' -f $_).txt" }; Start-Sleep 4
$ico = { param($n, $a = @('ver','out\r.txt')) & $log "$n | $(./target/release/examples/iconos.exe @a)" }
$mv = { ./target/release/examples/iconos.exe mover @args | Out-Null; Start-Sleep 1 }
$pon = { param($auto, $ms = 7000) Set-Content "$cfg\config.ini" "app = C:\Windows\explorer.exe`ntema = oscuro`nidioma = es`nauto_ocultar = $auto`nreservar_espacio = si`nbarra_superior = completa" -Encoding utf8; Start-Sleep -Milliseconds $ms }
$abre = { param($exe, $como = '--inicio') $script:p = Start-Process $exe $como -PassThru; Start-Sleep 8 }
& $ico 'inicio' ref,'out\r.txt'
Invoke-WebRequest https://github.com/jcv47/dockito/releases/download/v0.12.0/dockito.exe -OutFile viejo.exe -UseBasicParsing
& $pon 'no' 0; & $abre ./viejo.exe; & $ico '0.12.0 normal'
& $mv ico20 15 3; & $mv ico21 16 3; & $ico '0.12.0 movidos 20 y 21'
& $pon 'si'; & $ico '0.12.0 AL OCULTAR (el fallo)'; & $pon 'no'; & $ico '0.12.0 de vuelta'
& $abre ./target/release/dockito.exe '--actualizado'; & $ico 'NUEVO encima'
& $pon 'si'; & $ico 'NUEVO al ocultar'; [T]::Save('i-oculto')
& $mv ico30 18 9; & $mv ico31 18 5; & $ico 'movidos 30 y 31 ocultando'
& $pon 'no'; & $ico 'normal'; & $pon 'si'; & $ico 'ocultar otra vez'; & $pon 'no'; & $ico 'normal otra vez'; [T]::Save('i-normal')
& $sal; & $ico 'cerrado'; & $abre ./target/release/dockito.exe; & $ico 'abierto otra vez'; & $pon 'si'; & $ico 'ocultar tras reabrir'
Set-DisplayResolution -Width 1440 -Height 900 -Force; Start-Sleep 9; & $ico 'pantalla 1440x900'; Set-DisplayResolution -Width 1920 -Height 1080 -Force; Start-Sleep 11; & $ico 'pantalla 1920x1080'
Set-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon' AutoRestartShell 0
$p.Kill(); Stop-Process -Name explorer -Force; Start-Sleep 2; & $abre ./target/release/dockito.exe; Start-Process explorer.exe; Start-Sleep 13; & $ico 'encendido: el escritorio llega tarde'
& $pon 'no'; & $ico 'y normal'; & $mem 'final'
