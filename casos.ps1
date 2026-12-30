Set-DisplayResolution -Width 1920 -Height 1080 -Force; Start-Sleep 2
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
1..36 | % { "x" > "$([Environment]::GetFolderPath('Desktop'))\doc$('{0:d2}' -f $_).txt" }; Start-Sleep 3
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





$ico = { param($n) & $log "$n | $(./target/release/examples/iconos.exe ver $env:TEMP\ref.txt) | $((Get-Content "$cfg\iconos.txt" -TotalCount 1 -ea 0))" }
$rep = { ./target/release/examples/iconos.exe poner $env:TEMP\ref.txt; Start-Sleep 1; & $log "   (repuestos: $(./target/release/examples/iconos.exe ver $env:TEMP\ref.txt))" }
$sale = { param($x = 640) [T]::Move($x, 1040); Start-Sleep -m 300; [X.M]::Right(); Start-Sleep -m 900; & $k '{UP}{ENTER}' 300 }
$area = { $s = [System.Windows.Forms.Screen]::PrimaryScreen; "pantalla $($s.Bounds.Width)x$($s.Bounds.Height) area $($s.WorkingArea.Y)..$($s.WorkingArea.Bottom)" }
Add-Type -ReferencedAssemblies System.Windows.Forms,System.Drawing -OutputType WindowsApplication -OutputAssembly "$env:TEMP\juego.exe" -TypeDefinition @'
using System; using System.Drawing; using System.Windows.Forms; using System.Runtime.InteropServices;
public class J : Form {
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] public struct D { [MarshalAs(UnmanagedType.ByValTStr,SizeConst=32)] public string n; public short a,b,s,e; public int f; public int x,y,o,fo; public short c,d,yr,tt,co; [MarshalAs(UnmanagedType.ByValTStr,SizeConst=32)] public string fn; public short lp; public int bpp,w,h,df,fr; public int i1,i2,i3,i4,i5,i6,i7,i8; }
  [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int ChangeDisplaySettingsW(ref D d,uint f);
  [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int ChangeDisplaySettingsW(IntPtr d,uint f);
  [STAThread] static void Main(string[] a) {
    int w=int.Parse(a[0]),h=int.Parse(a[1]),s=int.Parse(a[2]);
    if(w>0){ var d=new D(); d.s=(short)Marshal.SizeOf(typeof(D)); d.w=w; d.h=h; d.f=0x180000; Console.WriteLine(ChangeDisplaySettingsW(ref d,4)); }
    var f=new J{FormBorderStyle=FormBorderStyle.None,WindowState=FormWindowState.Maximized,BackColor=Color.DarkRed,TopMost=true,Text="Juego"};
    f.Bounds=Screen.PrimaryScreen.Bounds; var t=new Timer{Interval=s*1000}; t.Tick+=(o,e)=>f.Close(); t.Start(); Application.Run(f);
    if(w>0) ChangeDisplaySettingsW(IntPtr.Zero,0);
  } }
'@
$jd = 'C:\Juegos\steamapps\common\Prueba'; mkdir $jd -Force | Out-Null; Copy-Item "$env:TEMP\juego.exe" "$jd\juego.exe"
Start-Sleep 6; & $log (& $area)
# acomodo del usuario: huecos, varios lejos, abajo del todo
foreach ($m in 'doc01 14 2','doc02 9 4','doc03 20 0','doc04 6 8','doc05 6 0','doc06 7 0','doc07 8 1','doc08 12 7') { $a = $m -split ' '; [void](./target/release/examples/iconos.exe mover $a[0] $a[1] $a[2]) }
Start-Sleep 1; ./target/release/examples/iconos.exe ref $env:TEMP\ref.txt | Out-Null; & $ico '0 acomodado'; & $shot 'i-0'

Add-Type @'
using System; using System.Runtime.InteropServices;
public class Esc {
  [StructLayout(LayoutKind.Sequential)] public struct H { public int type, size; public uint lo; public int hi; public uint id; public int rel; }
  [DllImport("user32.dll")] static extern int GetDisplayConfigBufferSizes(uint f, out uint p, out uint m);
  [DllImport("user32.dll")] static extern int QueryDisplayConfig(uint f, ref uint p, byte[] ps, ref uint m, byte[] ms, IntPtr z);
  [DllImport("user32.dll")] static extern int DisplayConfigSetDeviceInfo(ref H h);
  public static string Pon(int rel) { uint p, m; GetDisplayConfigBufferSizes(2, out p, out m); var a = new byte[p*72]; var b = new byte[m*64]; int q = QueryDisplayConfig(2, ref p, a, ref m, b, IntPtr.Zero);
    var h = new H { type = -4, size = 24, lo = BitConverter.ToUInt32(a,0), hi = BitConverter.ToInt32(a,4), id = BitConverter.ToUInt32(a,8), rel = rel }; return q + "/" + DisplayConfigSetDeviceInfo(ref h); }
}
'@
$ref = { ./target/release/examples/iconos.exe ref $env:TEMP\ref.txt | Out-Null }
$mv = { param($n, $c, $f) [void](./target/release/examples/iconos.exe mover $n $c $f) }
$cf = { param($t) Set-Content "$cfg\config.ini" "app = C:\Windows\explorer.exe`ntema = oscuro`n$t" -Encoding utf8 }
$res = { param($w, $h) Set-DisplayResolution -Width $w -Height $h -Force }

Add-Type @'
using System; using System.Runtime.InteropServices; using System.Threading;
public class Arr { [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, int d, IntPtr e); [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  public static void Lleva(int a, int b, int c, int d) { SetCursorPos(a,b); Thread.Sleep(250); mouse_event(2,0,0,0,IntPtr.Zero); Thread.Sleep(120); for (int i=1;i<=12;i++) { SetCursorPos(a+(c-a)*i/12, b+(d-b)*i/12); mouse_event(1,0,0,0,IntPtr.Zero); Thread.Sleep(25); } Thread.Sleep(150); mouse_event(4,0,0,0,IntPtr.Zero); }
  public static void Rueda() { mouse_event(0x20,0,0,0,IntPtr.Zero); Thread.Sleep(60); mouse_event(0x40,0,0,0,IntPtr.Zero); } }
'@
$arr = { param($n, $c, $f) $d = (./target/release/examples/iconos.exe donde $n) -split ' ' | % { [int]$_ }; [Arr]::Lleva($d[0], $d[1], $d[4] + $c * $d[2] + $d[2] / 2, $d[5] + $f * $d[3] + 26) }
$toca = { [T]::Move(1500, 760); Start-Sleep -m 200; [T]::Click(); Start-Sleep -m 900 }
$abre = { param($exe, $a = '--inicio', $s = 9) Start-Process $exe $a; Start-Sleep $s }
$fuera = { Get-Process dockito -ea 0 | Stop-Process -Force; Start-Sleep 2 }
$menuSale = { [T]::Move(960, 1079); Start-Sleep -m 500; $r = & $rect 'Dockito'; [T]::Move($r.Rr - 122, 1035); Start-Sleep -m 300; [X.M]::Right(); Start-Sleep -m 900; [T]::Save('i-menu'); & $k '{UP}{ENTER}' 300 }
$nuevo = (Resolve-Path ./target/release/dockito.exe).Path; Copy-Item "$env:TEMP\ref.txt" "$env:TEMP\ref0.txt"
Invoke-WebRequest https://github.com/jcv47/dockito/releases/download/v0.15.0/dockito.exe -OutFile "$env:TEMP\dockito.exe" -UseBasicParsing
$serie = { param($exe, $t)
  & $fuera; Remove-Item "$cfg\iconos*.txt" -ea 0; & $cf 'auto_ocultar = si'; & $abre $exe
  Copy-Item "$env:TEMP\ref0.txt" "$env:TEMP\ref.txt"; & $rep; & $toca; & $ref
  Start-Process "$jd\juego.exe" '1280 960 4'; Start-Sleep 14; & $ico "$t juego"; & $rep; & $toca
  [void][T]::PostMessage((& $win 'Dockito'), 0x10, $z, $z); & $abre $exe '--actualizado' 12; & $ico "$t actualizar"; & $rep; & $toca
  & $fuera; & $ico "$t (sin dock)"; & $abre $exe; & $ico "$t muerto y vivo" }
& $serie $nuevo 'nuevo'
# con el dock siempre a la vista
& $cf ''; Start-Sleep 6; & $rep; & $toca
# 1 arrastrar y enseguida un juego
& $arr 'doc05' 11 3; Start-Sleep -m 700; & $arr 'doc09' 12 3; Start-Sleep -m 900; & $ref; & $log "   $(Get-Content $env:TEMP\ref.txt | Select-String 'doc05|doc09')"
Start-Process "$jd\juego.exe" '1280 960 4'; Start-Sleep 14; & $ico '1 arrastrar y juego'
# 2 parpadeo
[void](& $res 1280 1024); [void](& $res 1920 1080); Start-Sleep 7; & $ico '2 parpadeo'
# 3 cerrar por el menu, mover con el dock cerrado, abrir
& $menuSale; Start-Sleep 6; & $log "   vivos $(@(Get-Process dockito -ea 0).Count) $(& $area)"; & $ico '3 cerrado'; & $mv 'doc07' 16 6; & $ref; & $abre $nuevo; & $ico '3 abierto otra vez'
# 4 cerrar y abrir ya
& $menuSale; & $abre $nuevo '--inicio' 11; & $log "   vivos $(@(Get-Process dockito -ea 0).Count)"; & $ico '4 cerrar y abrir ya'
# 5 archivo borrado y vuelto a crear
$ds = [Environment]::GetFolderPath('Desktop'); 'x' > "$ds\nuevo.txt"; Start-Sleep 3; & $arr 'nuevo' 18 2; Start-Sleep 1; & $ref; Remove-Item "$ds\nuevo.txt"; Start-Sleep 2; & $toca; 'y' > "$ds\nuevo.txt"; Start-Sleep 2; & $toca; Start-Sleep 2; & $ico '5 vuelto a crear'
# 6 ocultar, izquierda, sin barra
& $cf 'auto_ocultar = si'; Start-Sleep 5; & $cf 'posicion = izquierda'; Start-Sleep 5; & $cf 'barra_superior = no'; Start-Sleep 5; & $cf ''; Start-Sleep 6; & $ico '6 de vuelta'
# 7 explorer y escala
Stop-Process -Name explorer -Force; Start-Sleep 12; & $ico '7 explorer'
[void][Esc]::Pon(1); Start-Sleep 7; & $ico '7 escala mayor'; [void][Esc]::Pon(0); Start-Sleep 8; & $ico '7 escala normal'
# 8 guardar y restaurar
Start-Process $nuevo '--inicio'; Start-Sleep 3; & $tab 7; [T]::Save('i-aj'); $r = & $rect 'DockitoAjustes'; $w = $r.Rr - $r.L; & $at ($w - 86) 526 1500; & $mv 'doc05' 21 1; & $mv 'doc20' 21 2; & $toca; & $at 300 20 1500; [T]::Save('i-aj2'); & $at ($w - 86) 526 5000; & $cierra; & $ico '8 restaurado'
# Finder con pestanas
mkdir C:\Prueba\Uno, C:\Prueba\Dos -Force | Out-Null; 1..60 | % { "x" > "C:\Prueba\Uno\a$_.txt" }
$fp = Start-Process $nuevo '--finder C:\Prueba' -PassThru; Start-Sleep 3
$fm = { param($n) $fp.Refresh(); $q = New-Object System.Text.StringBuilder; & $log "$n : $($fp.MainWindowTitle), vivo $(-not $fp.HasExited), $([int]($fp.PrivateMemorySize64/1MB)) MB" }
$r = & $rect 'DockitoFinder'; & $fm 'f una'; [T]::Save('f-1')
[T]::Move($r.L + 262, $r.T + 100); Start-Sleep -m 300; [Arr]::Rueda(); Start-Sleep -m 1200; & $fm 'f rueda'; [T]::Save('f-2')
& $k '^t' 1200; & $fm 'f ctrl t'; [T]::Move($r.L + 60, $r.T + 114); Start-Sleep -m 200; [T]::Click(); Start-Sleep 1; & $fm 'f otra carpeta'; [T]::Move($r.L + 420, $r.T + 66); Start-Sleep -m 500; [T]::Save('f-3')
& $k '^{TAB}' 900; & $fm 'f ctrl tab'; & $k '^+{TAB}' 900; & $fm 'f ctrl mayus tab'
[T]::Click(); Start-Sleep 1; & $fm 'f clic en pestana'; & $k 'a40' 700; [T]::Save('f-4'); & $k '^{TAB}' 900; & $k '^+{TAB}' 1200; [T]::Save('f-5')
& $k '%{LEFT}' 900; & $fm 'f atras (nada antes)'
& $k '^f' 400; & $k 'a5' 1800; & $fm 'f busca'; & $k '^{TAB}' 1000; & $fm 'f sale de busca'; & $k '^+{TAB}' 2000; & $fm 'f vuelve a busca'; [T]::Save('f-6')
1..9 | % { & $k '^t' 500 }; & $fm 'f doce'; [T]::Save('f-7'); 1..11 | % { & $k '^w' 400 }; Start-Sleep 1; & $fm 'f queda una'; [T]::Save('f-8')
& $k '^w' 1500; & $log "f cerrado $($fp.HasExited)"
$fp = Start-Process $nuevo '--finder C:\Prueba' -PassThru; Start-Sleep 3; $r = & $rect 'DockitoFinder'; & $der ($r.L + 262) ($r.T + 100) 1200; [T]::Save('f-9'); & $k '{DOWN}{DOWN}{ENTER}' 1500; & $fm 'f menu'; [T]::Save('f-10'); [void][T]::PostMessage((& $win 'DockitoFinder'), 0x10, $z, $z)
Get-Content "$cfg\error.txt" -ea 0 | % { & $log "ERROR $_" }; & $log "   vivos $(@(Get-Process dockito -ea 0).Count)"
$lugar = { "$(Get-Content "$cfg\config.ini" -Encoding utf8 | Select-String '^clima_lugar')" }
$busca = { param($de) foreach ($q in 1..36) { Start-Sleep -m 500; $l = & $lugar; if ($l -ne $de) { break } }; "$l en $($q / 2) s" }
$ciudad = { param($exe, $t)
  & $fuera; & $cf 'widgets = clima'; & $abre $exe; $x = 0; $r = & $rect 'Dockito'; $y = [int](($r.T + $r.B) / 2) + 10; if ($y -lt 1000) { $y = 1035 }
  foreach ($q in 940..1060 | ? { $_ % 20 -eq 0 }) { [T]::Move($q, $y); Start-Sleep -m 200; [T]::Click(); Start-Sleep -m 900; if (& $hay 'DockitoAjustes') { $x = $q; break }; & $k '{ESC}' 200 }
  & $log "$t : ajustes en x=$x, al frente $([X.K]::Fg())"; & $k 'bogota' 400; & $shot "c-$t-1"; & $k '{ENTER}' 4000; & $shot "c-$t-2"; & $log "$t : $(& $lugar)"
  & $cierra; [T]::Move($x, $y); Start-Sleep -m 200; [T]::Click(); Start-Sleep 2; $r = & $rect 'DockitoPanel'; [T]::Save("c-$t-3")
  [T]::Move($r.Rr - 58, $r.T + 57); Start-Sleep -m 300; [T]::Click(); Start-Sleep 2; & $log "$t : engranaje, al frente $([X.K]::Fg())"; & $at 400 444 500; [T]::Save("c-$t-4"); $a = & $lugar; & $k 'quito' 400; [T]::Save("c-$t-5"); & $k '{ENTER}' 100; & $log "$t quito : $(& $busca $a)"
  & $k 'xqzwv{ENTER}' 4000; [T]::Save("c-$t-6"); & $k '{ESC}' 200; [Windows.Forms.Clipboard]::SetText('Cartagena'); $a = & $lugar; & $k '^v' 400; & $k '{ENTER}' 100; & $log "$t pegada : $(& $busca $a)"; [T]::Save("c-$t-7"); & $cierra }
& $ciudad $nuevo 'final'
Start-Process $nuevo '--inicio'; Start-Sleep 3; & $tab 12; [T]::Save('m-0'); & $tab 7; Start-Sleep 1; [T]::Save('m-comp'); & $cierra
