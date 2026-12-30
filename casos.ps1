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
$tab = { param($i) & $at 100 ([int](97 + 34.5 * $i)) }
$shot = { param($n) [T]::Move(5, 500); Start-Sleep -Milliseconds 350; [T]::Save($n) }
$mem = { param($n) $p.Refresh(); & $log "$n : vivo $(-not $p.HasExited), privada $([int]($p.PrivateMemorySize64/1MB)) MB, $([X.K]::Fg())" }
$cierra = { [void][T]::PostMessage((& $win), 0x10, $z, $z); Start-Sleep -Milliseconds 600 }
1..36 | % { "x" > "$([Environment]::GetFolderPath('Desktop'))\doc$('{0:d2}' -f $_).txt" }; Start-Sleep 3
$hd = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel'; New-Item $hd -Force | Out-Null
foreach ($g in '{20D04FE0-3AEA-1069-A2D8-08002B30309D}','{59031a47-3f72-44a7-89c5-5595fe6b30ee}','{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}','{645FF040-5081-101B-9F08-00AA002F954E}') { Set-ItemProperty $hd $g 0 -Type DWord }
mkdir "$([Environment]::GetFolderPath('Desktop'))\Mi carpeta" -Force | Out-Null
Add-Type -MemberDefinition '[DllImport("shell32.dll")] public static extern void SHChangeNotify(int e,uint f,IntPtr a,IntPtr b);' -Name S2 -Namespace X; [X.S2]::SHChangeNotify(0x8000000,0,[IntPtr]::Zero,[IntPtr]::Zero); Start-Sleep 3
Add-Content "$cfg\config.ini" 'novedades = 0.22.0'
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
$cf = { param($t) Set-Content "$cfg\config.ini" "app = C:\Windows\explorer.exe`ntema = oscuro`nnovedades = 0.22.0`n$t" -Encoding utf8 }
$res = { param($w, $h) Set-DisplayResolution -Width $w -Height $h -Force }

Add-Type @'
using System; using System.Runtime.InteropServices; using System.Threading;
public class Arr { [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, int d, IntPtr e); [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  public static void Lleva(int a, int b, int c, int d) { SetCursorPos(a,b); Thread.Sleep(250); mouse_event(2,0,0,0,IntPtr.Zero); Thread.Sleep(120); for (int i=1;i<=12;i++) { SetCursorPos(a+(c-a)*i/12, b+(d-b)*i/12); mouse_event(1,0,0,0,IntPtr.Zero); Thread.Sleep(25); } Thread.Sleep(150); mouse_event(4,0,0,0,IntPtr.Zero); }
  public static void Gira(int d) { mouse_event(0x800,0,0,d,IntPtr.Zero); }
  public static void Rueda() { mouse_event(0x20,0,0,0,IntPtr.Zero); Thread.Sleep(60); mouse_event(0x40,0,0,0,IntPtr.Zero); } }
'@
$arr = { param($n, $c, $f) $d = (./target/release/examples/iconos.exe donde $n) -split ' ' | % { [int]$_ }; [Arr]::Lleva($d[0], $d[1], $d[4] + $c * $d[2] + $d[2] / 2, $d[5] + $f * $d[3] + 26) }
$toca = { [T]::Move(1500, 760); Start-Sleep -m 200; [T]::Click(); Start-Sleep -m 900 }
$abre = { param($exe, $a = '--inicio', $s = 9) Start-Process $exe $a; Start-Sleep $s }
$fuera = { [void][T]::PostMessage((& $win 'Dockito'), 0x10, $z, $z); Start-Sleep 3; Get-Process dockito -ea 0 | Stop-Process -Force; Start-Sleep 2 }
$menuSale = { [T]::Move(960, 1079); Start-Sleep -m 500; $r = & $rect 'Dockito'; [T]::Move($r.Rr - 122, 1035); Start-Sleep -m 300; [X.M]::Right(); Start-Sleep -m 900; [T]::Save('i-menu'); & $k '{UP}{ENTER}' 300 }
$nuevo = (Resolve-Path ./target/release/dockito.exe).Path; Copy-Item "$env:TEMP\ref.txt" "$env:TEMP\ref0.txt"
$fv = { Get-CimInstance Win32_Process -Filter "name='dockito.exe'" | ? { $_.CommandLine -match '--fondo' } | % { Get-Process -Id $_.ProcessId -ea 0 } }
$cpu = { param($n) $a = & $fv; if (-not $a) { & $log "$n : sin proceso"; return }; $t = $a.TotalProcessorTime.TotalMilliseconds; Start-Sleep 2; $a.Refresh(); & $log "$n : cpu $([int](($a.TotalProcessorTime.TotalMilliseconds - $t) / 20)) %, privada $([int]($a.PrivateMemorySize64/1MB)) MB, pid $($a.Id)" }

$dcpu = { param($n, $s = 5) $a = Get-CimInstance Win32_Process -Filter "name='dockito.exe'" | ? { $_.CommandLine -notmatch '--fondo' } | % { Get-Process -Id $_.ProcessId -ea 0 } | select -First 1; if (-not $a) { & $log "$n : sin proceso"; return }; $t = $a.TotalProcessorTime.TotalMilliseconds; Start-Sleep $s; $a.Refresh(); & $log "$n : cpu $([math]::Round(($a.TotalProcessorTime.TotalMilliseconds - $t) / 10 / $s, 1)) % de un nucleo, privada $([int]($a.PrivateMemorySize64/1MB)) MB, mascotas $(& $hay 'DockitoMascota')" }
Add-Type -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h,int n);' -Name V -Namespace X

Add-Type -TypeDefinition @"
using System; using System.Text; using System.Runtime.InteropServices;
public class Pila { delegate bool E(IntPtr h, IntPtr l); [DllImport("user32.dll")] static extern bool EnumWindows(E e, IntPtr l); [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n); [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h); [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr h,int i);
  public static string Ver() { string o = ""; EnumWindows((h,l) => { if (IsWindowVisible(h)) { var s = new StringBuilder(200); GetClassName(h, s, 200); o += s + ((GetWindowLong(h,-20)&8)!=0?"*":"") + " > "; } return true; }, IntPtr.Zero); return o; } }
"@
$pila = { param($n) & $log "$n | $([Pila]::Ver())" }

Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @"
using System; using System.Drawing; using System.Runtime.InteropServices; using System.Collections.Generic;
public class Raton {
  [StructLayout(LayoutKind.Sequential)] public struct CI { public int size, flags; public IntPtr cur; public int x, y; }
  [StructLayout(LayoutKind.Sequential)] public struct II { public bool icon; public int hx, hy; public IntPtr mask, color; }
  [DllImport("user32.dll")] static extern bool GetCursorInfo(ref CI c);
  [DllImport("user32.dll")] static extern bool GetIconInfo(IntPtr h, out II i);
  [DllImport("user32.dll")] static extern bool DrawIconEx(IntPtr dc,int x,int y,IntPtr i,int w,int h,int s,IntPtr b,int f);
  [DllImport("user32.dll")] static extern IntPtr LoadCursor(IntPtr h, int id);
  [DllImport("user32.dll")] public static extern uint GetSysColor(int i);
  public static string Ver() { var c = new CI(); c.size = Marshal.SizeOf(typeof(CI)); GetCursorInfo(ref c); II i; GetIconInfo(c.cur, out i); var b = i.color != IntPtr.Zero ? Image.FromHbitmap(i.color) : Image.FromHbitmap(i.mask); return "puntero " + b.Width + "x" + b.Height + " toca " + i.hx + "," + i.hy; }
  public static void Foto(string f) { var b = new Bitmap(1300, 110); using (var g = Graphics.FromImage(b)) { g.Clear(Color.SteelBlue); var dc = g.GetHdc(); int k = 0; foreach (var id in new[]{32512,32649,32513,32514,32650,32515,32648,32651,32516,32644,32645,32642,32643,32646}) DrawIconEx(dc, 4 + 92 * k++, 4, LoadCursor(IntPtr.Zero, id), 0, 0, 0, IntPtr.Zero, 3); g.ReleaseHdc(dc); } b.Save(f); }
}
"@
$raton = { param($n) [T]::Move(1500, 760); Start-Sleep -m 500; & $log "$n | $([Raton]::Ver())"; [Raton]::Foto((Join-Path $PWD "salida\$n.png")) }
$claves = 'HKCU:\Control Panel\Cursors','HKCU:\Software\Microsoft\Windows\DWM','HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Accent','HKCU:\Control Panel\Colors','HKCU:\AppEvents\Schemes\Apps\.Default'
$copia = { $o = @(); foreach ($c in $claves) { foreach ($i in @(Get-Item $c -ea 0) + @(Get-ChildItem $c -Recurse -ea 0)) { foreach ($v in $i.GetValueNames()) { $o += "$($i.Name)|$v|$($i.GetValueKind($v))|$(@($i.GetValue($v, '', 'DoNotExpandEnvironmentNames')) -join ',')" } } }; $q = Get-Item 'HKCU:\Control Panel\Desktop'; $o += "auto|$($q.GetValue('AutoColorization'))"; $o += "sys|$([Raton]::GetSysColor(13))|$([Raton]::GetSysColor(26))"; $o | sort }
$dif = { param($n, $a) $x = @(Compare-Object $a (& $copia)); & $log "$n | $($x.Count) valores distintos"; $x | select -First 6 | % { & $log "     $($_.SideIndicator) $($_.InputObject)" } }
$bloq = { try { [void][Windows.System.UserProfile.LockScreen,Windows.System.UserProfile,ContentType=WindowsRuntime]; "$([Windows.System.UserProfile.LockScreen]::OriginalImageFile)" } catch { "error $_" } }
mkdir salida -Force | Out-Null
$ic = { $o = @(); foreach ($c in 'HKCU:\Software\Classes\Directory','HKCU:\Software\Classes\Folder','HKCU:\Software\Classes\CLSID','HKCU:\Software\Classes\Applications','HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\CLSID') { foreach ($i in @(Get-Item $c -ea 0) + @(Get-ChildItem $c -Recurse -ea 0)) { if ($i) { $o += "$($i.Name)"; foreach ($v in $i.GetValueNames()) { $o += "$($i.Name)|$v|$($i.GetValueKind($v))|$($i.GetValue($v, '', 'DoNotExpandEnvironmentNames'))" } } } }; foreach ($f in 'Desktop','Documents','Downloads','Pictures','Music','Videos') { $q = Get-Item "$env:USERPROFILE\$f\desktop.ini" -Force -ea 0; $o += "$f $($q.Attributes) $(if ($q) { [Convert]::ToBase64String([IO.File]::ReadAllBytes($q.FullName)) })" }; $o | sort }
$di = { param($n, $a) $x = @(Compare-Object $a (& $ic)); & $log "$n | $($x.Count) diferencias"; $x | select -First 8 | % { $m = "$($_.InputObject)"; & $log "     $($_.SideIndicator) $($m.Substring(0, [Math]::Min(170, $m.Length)))" } }
$ex = { param($n, $q) Start-Process explorer.exe $q; Start-Sleep 4; $h = [T]::FindWindow('CabinetWClass', $null_); [X.V]::ShowWindow($h, 9) | Out-Null; [void][T]::Move(1800, 900); Start-Sleep -m 400; [T]::Save($n); [void][T]::PostMessage($h, 0x10, $z, $z); Start-Sleep 1 }
$base = 'finder = no'
& $fuera; $antes = & $ic; $antes | select -First 12 | % { $m = "$_"; & $log "hay $($m.Substring(0, [Math]::Min(120, $m.Length)))" }
& $cf $base; & $abre $nuevo; & $di 'recien abierto' $antes; & $ico 'antes'; & $dcpu 'reposo'
& $ex 'c-0-casa' $env:USERPROFILE; & $ex 'c-0-pc' '::{20D04FE0-3AEA-1069-A2D8-08002B30309D}'
$j = 0; foreach ($t in 'iconos_windows = azul', "iconos_windows = acento`nacento = #ff5e9c", 'iconos_windows = oscuro') { $j++; & $cf "$base`n$t"; Start-Sleep 7; if ($j -eq 1) { Copy-Item (Get-ChildItem "$cfg\iconos\*\carpeta.ico")[0].FullName "$env:TEMP\azul.ico"; Add-Content "$cfg\config.ini" 'novedades = 0.20.0'; Start-Sleep 5 }; & $shot "c-$j-esc"; & $ico "iconos $j"; & $ex "c-$j-casa" $env:USERPROFILE; if ($j -lt 3) { & $ex "c-$j-pc" '::{20D04FE0-3AEA-1069-A2D8-08002B30309D}' }; & $log "archivos $((Get-ChildItem "$cfg\iconos" -Recurse -File -ea 0).Count), $([int]((Get-ChildItem "$cfg\iconos" -Recurse -File -ea 0 | measure Length -Sum).Sum/1KB)) KB" }
& $cf "iconos_windows = azul`nfinder = si"; Start-Sleep 7; Start-Process $nuevo "--finder `"$env:USERPROFILE`""; Start-Sleep 4; [T]::Save('c-finder'); Get-CimInstance Win32_Process -Filter "name='dockito.exe'" | ? { $_.CommandLine -match 'finder' } | % { Stop-Process -Id $_.ProcessId -Force }
& $fuera; & $abre $nuevo; & $cf $base; Start-Sleep 7; & $di 'iconos apagados' $antes; & $shot 'c-9-esc'; & $ico 'iconos apagados'; & $ex 'c-9-casa' $env:USERPROFILE
# todas las carpetas
$hk = { param($n) $q = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Icons' -ea 0; & $log "$n | 3=$($q.'3') 4=$($q.'4') | archivo $(Test-Path "$cfg\carpeta.ico")" }
& $cf "$base`niconos_windows = azul"; Start-Sleep 7; & $hk 'antes de permitir'; & $wini; & $at 100 564 900; & $shot 't-antes'; & $at 656 602 1200; [T]::Save('t-aviso'); & $k '{ENTER}' 6000; & $hk 'permitido'; [T]::Save('t-permitido'); & $cierra
& $ex 't-1-casa' $env:USERPROFILE; & $shot 't-1-esc'; & $ico 'todas azules'
& $cf "$base`niconos_windows = acento`nacento = #ff5e9c"; Start-Sleep 8; & $ex 't-2-casa' $env:USERPROFILE; & $shot 't-2-esc'; & $hk 'otro color'
& $cf $base; Start-Sleep 7; & $wini; & $at 100 564 900; [T]::Save('t-quitar'); & $at 656 602 6000; & $hk 'quitado'; & $cierra; & $ex 't-9-casa' $env:USERPROFILE; & $shot 't-9-esc'; & $di 'carpetas quitadas' $antes; & $ico 'carpetas quitadas'
# ajustes, en los dos idiomas
foreach ($l in 'es','en') { & $cf "$base`nidioma = $l"; Start-Sleep 3; Start-Process $nuevo '--inicio'; Start-Sleep 3; & $tab 8; [T]::Save("a-$l-com"); & $cierra; & $wini; & $at 100 564 900; [T]::Save("a-$l-pc"); & $cierra }
# deslizar
& $cf $base; Start-Sleep 3
$n1 = Start-Process notepad -PassThru; Start-Sleep 2; $n2 = Start-Process powershell -ArgumentList '-NoProfile','-NoExit','-Command',"`$host.UI.RawUI.BackgroundColor='DarkMagenta'; cls; 'dos'; Get-Process | select -First 30" -PassThru; Start-Sleep 4; $n1.Refresh(); $n2.Refresh()
[X.V]::ShowWindow($n1.MainWindowHandle, 3) | Out-Null; [X.V]::ShowWindow($n2.MainWindowHandle, 3) | Out-Null; Start-Sleep 2; & $log "delante $([X.K]::Fg()) | $([X.K]::Wins())"
$alt = { param($veces = 1, $ms = 1500, $aguanta = 0) [X.K]::Down(0x12); 1..$veces | % { [X.K]::Tap(9) }; Start-Sleep -m $aguanta; [X.K]::Up(0x12); Start-Sleep -m $ms }
$cu = { param($n) $q = Get-Content "$cfg\cuadros.txt" -ea 0; $m = @($q | % { [int]($_ -split ' ')[0] } | ? { $_ -ge 0 }); $mx = 0; for ($i = 1; $i -lt $m.Count; $i++) { if ($m[$i] -gt $m[$i-1]) { $mx = [Math]::Max($mx, $m[$i] - $m[$i-1]) } }; & $log "$n | delante $([X.K]::Fg()) | cuadros $($m.Count) salto mayor $mx ms, ultimo $($q | select -Last 1)"; Remove-Item "$cfg\cuadros.txt" -ea 0 }
Set-Content "$cfg\desliza.txt" 'tiempos'
& $alt; & $cu 'rapido 1'; & $alt; & $cu 'rapido 2'; & $alt 1 1500 600; & $cu 'con la fila'; & $alt 1 60; & $alt 1 1500; & $cu 'dos seguidos'
[X.V]::ShowWindow($n1.MainWindowHandle, 6) | Out-Null; Start-Sleep 1; & $alt; & $cu 'desde minimizada'; & $pila 'ventanas'
Set-Content "$cfg\desliza.txt" 'fotos'; Remove-Item "$cfg\cuadro-*.bmp" -ea 0; & $alt 1 6000; $w0 = @(Get-ChildItem "$cfg\cuadro-*.bmp"); & $cu 'con fotos'; $w0 | % { $im = [Drawing.Image]::FromFile($_.FullName); $im.Save((Join-Path $PWD "salida\$($_.BaseName).png")); $im.Dispose() }; & $shot 'z-final'
Remove-Item "$cfg\desliza.txt"; & $cf "$base`ndeslizar_apps = no"; Start-Sleep 3; Set-Content "$cfg\desliza.txt" 'tiempos'; & $alt; & $cu 'apagado'; & $dcpu 'despues de deslizar'
Stop-Process -Id $n1.Id,$n2.Id -Force -ea 0; Remove-Item "$cfg\desliza.txt"; & $ico 'tras deslizar'
# reloj de cristal
$fotos = Get-ChildItem C:\Windows\Web\Wallpaper -Recurse -Include *.jpg; $foto = @($fotos | sort Length -Descending)[0].FullName; $vert = (Resolve-Path muestras/vertical.jpg).Path; $flor = @($fotos | ? { $_.Name -match 'img1[0-9]?\.jpg$|img2\.jpg|img4\.jpg' })
$pon = { param($f, $e = '') [void][X.W]::SystemParametersInfo(20,0,$f,3); & $cf "fondo = $f`nescritorio_widgets = profundidad 680 100$e" }
Get-Process SystemSettings -ea 0 | Stop-Process -Force; $q = 1; foreach ($f in @($vert, $foto) + @($flor | select -First 2 | % FullName)) { & $pon $f; Start-Sleep 5; & $shot "d-$q"; $q++ }
& $dcpu 'reloj de cristal' 5; & $pon $vert "`nescritorio_color = fondo"; Start-Sleep 5; & $shot 'd-tinte'
& $di 'al final' $antes; & $ico 'despues'
Copy-Item salida\*.png out -ea 0
# optimizar
$tmp = [IO.Path]::GetTempPath(); $viejo = (Get-Date).AddDays(-3); $so = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
$hace = { param($n, $mb, $v = $true) mkdir "$tmp$n" -Force | Out-Null; $f = "$tmp$n\datos.bin"; [IO.File]::WriteAllBytes($f, (New-Object byte[] ($mb * 1MB))); if ($v) { foreach ($x in (Get-Item $f), (Get-Item "$tmp$n")) { $x.CreationTime = $viejo; $x.LastWriteTime = $viejo } } }
& $hace 'zz-vieja' 40; & $hace 'zz-nueva' 5 $false; & $hace 'zz-abierta' 7; $fh = [IO.File]::Open("$tmp`zz-abierta\datos.bin", 'Open', 'Read', 'ReadWrite'); (Get-Item "$tmp`zz-abierta").LastWriteTime = $viejo
mkdir "$env:USERPROFILE\zz-mia" -Force | Out-Null; 'mio' > "$env:USERPROFILE\zz-mia\a.txt"; cmd /c mklink /J "$tmp`zz-enlace" "$env:USERPROFILE\zz-mia" | Out-Null; (Get-Item "$tmp`zz-enlace").CreationTime = $viejo
foreach ($n in 'Prueba A','Prueba B','Prueba C','Prueba D','Prueba E','Prueba F') { Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' $n 'C:\Windows\System32\notepad.exe' }
$que = { param($n) & $log "$n | $((Get-ChildItem $tmp -Force -ea 0 | ? Name -like 'zz-*' | % Name) -join ' ') | mia $(Test-Path "$env:USERPROFILE\zz-mia\a.txt") | anuncios $((Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager' -ea 0).SoftLandingEnabled) juego $((Get-ItemProperty 'HKCU:\Software\Microsoft\GameBar' -ea 0).AutoGameModeEnabled) graba $((Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR' -ea 0).HistoricalCaptureEnabled) | inicio $((Get-Item $so -ea 0).GetValueNames() | ? { $_ -like 'Prueba*' } | % { "$_=$((Get-ItemProperty $so).$_[0])" })" }
foreach ($l in 'en','es') { & $cf "$base`nidioma = $l"; Start-Sleep 3; & $wini; & $at 100 596 4000; & $shot "o-$l"; if ($l -eq 'en') { & $cierra } }
& $que 'antes'; & $dcpu 'optimizar abierto' 3
& $at 675 92 6000; & $que 'borrar'; & $shot 'o-borrado'
& $at 675 390 800; & $que 'inicio A'; & $at 675 390 800; & $que 'inicio A otra vez'; [Arr]::Gira(-240); Start-Sleep 1; & $shot 'o-rueda'
& $at 675 202 800; & $que 'anuncios'; & $at 671 38 6000; & $que 'todo'; & $shot 'o-todo'
$fh.Close(); (Get-Item "$tmp`zz-abierta").LastWriteTime = $viejo; & $at 675 92 6000; & $que 'ya cerrada'; & $dcpu 'despues de optimizar' 3; & $cierra
# avisos
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
Add-Type -MemberDefinition @"
[DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h,System.Text.StringBuilder s,int n);
[DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h,System.Text.StringBuilder s,int n);
[DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
[DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);
[DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr h,int i);
[DllImport("user32.dll")] public static extern int SetWindowLong(IntPtr h,int i,int v);
[DllImport("user32.dll")] public static extern bool SetLayeredWindowAttributes(IntPtr h,int c,byte a,int f);
[DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h,int a,out int v,int n);
[DllImport("user32.dll",SetLastError=true)] public static extern bool SetWindowPos(IntPtr h,IntPtr a,int x,int y,int w,int t,uint f);
[StructLayout(LayoutKind.Sequential)] public struct R { public int L,T,Ri,B; }
[DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h,out R r);
[DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr p,IntPtr a,string c,string t);
public static string One(IntPtr h){ var a=new System.Text.StringBuilder(200); var b=new System.Text.StringBuilder(200); GetClassName(h,a,200); GetWindowText(h,b,200); uint p; GetWindowThreadProcessId(h,out p); int c; DwmGetWindowAttribute(h,14,out c,4); R r; GetWindowRect(h,out r); string n="?"; try{ n=System.Diagnostics.Process.GetProcessById((int)p).ProcessName; }catch{}; return h+" "+a+"|"+b+"|"+n+"|vis "+IsWindowVisible(h)+" cloak "+c+" ex "+GetWindowLong(h,-20).ToString("x")+" "+r.L+","+r.T+","+r.Ri+","+r.B; }
public static IntPtr[] Core(){ var o=new System.Collections.Generic.List<IntPtr>(); IntPtr h=IntPtr.Zero; while((h=FindWindowEx(IntPtr.Zero,h,"Windows.UI.Core.CoreWindow",null))!=IntPtr.Zero) o.Add(h); return o.ToArray(); }
delegate void P(IntPtr k,uint e,IntPtr h,int o,int c,uint t,uint m);
[DllImport("user32.dll")] static extern IntPtr SetWinEventHook(uint a,uint b,IntPtr m,P p,uint x,uint y,uint f);
static P keep; static System.Diagnostics.Stopwatch w; public static System.Text.StringBuilder Log=new System.Text.StringBuilder();
public static void Hear(){ w=System.Diagnostics.Stopwatch.StartNew(); keep=(k,e,h,o,c,t,m)=>{ if(o!=0) return; var a=new System.Text.StringBuilder(200); GetClassName(h,a,200); if(a.ToString()!="Windows.UI.Core.CoreWindow") return; if(Log.Length<9000) Log.Append(w.ElapsedMilliseconds+" ev "+e.ToString("x")+" "+One(h)+"\n"); }; SetWinEventHook(0x8000,0x800B,IntPtr.Zero,keep,0,0,0); SetWinEventHook(0x8017,0x8018,IntPtr.Zero,keep,0,0,0); }
"@ -Name N -Namespace X
$oye = { param($ms) $fin = (Get-Date).AddMilliseconds($ms); while ((Get-Date) -lt $fin) { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -m 10 } }
$arbol = { param($h) try { $e = [System.Windows.Automation.AutomationElement]::FromHandle($h); $q = $e.FindAll('Descendants', [System.Windows.Automation.Condition]::TrueCondition); foreach ($i in $q) { $c = $i.Current; $pt = ($i.GetSupportedPatterns() | % { $_.ProgrammaticName -replace 'PatternIdentifiers.Pattern','' }) -join ','; & $log "    $($c.ControlType.ProgrammaticName -replace 'ControlType.','') id='$($c.AutomationId)' cl='$($c.ClassName)' n='$($c.Name)' $pt $([int]$c.BoundingRectangle.X),$([int]$c.BoundingRectangle.Y) $([int]$c.BoundingRectangle.Width)x$([int]$c.BoundingRectangle.Height)" } } catch { & $log "    arbol: $_" } }
Set-Content "$env:TEMP\avisox.ps1" @"
param([string]`$f)
[void][Windows.UI.Notifications.ToastNotificationManager,Windows.UI.Notifications,ContentType=WindowsRuntime]
[void][Windows.Data.Xml.Dom.XmlDocument,Windows.Data.Xml.Dom.XmlDocument,ContentType=WindowsRuntime]
`$x=New-Object Windows.Data.Xml.Dom.XmlDocument; `$x.LoadXml([IO.File]::ReadAllText(`$f))
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe').Show([Windows.UI.Notifications.ToastNotification]::new(`$x))
"@
$xml = { param($t) Set-Content "$env:TEMP\t.xml" $t -Encoding utf8; powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\avisox.ps1" "$env:TEMP\t.xml" 2>&1 | % { & $log "  xml: $_" } }

$np = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\PushNotifications'; New-Item $np -Force -ea 0 | Out-Null; Set-ItemProperty $np ToastEnabled 1 -Type DWord
$ns = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings'
& $log "avisos antes: $((Get-ItemProperty $ns -ea 0 | select NOC* | Out-String).Trim() -replace '\s+',' ') | pol $((Get-ItemProperty 'HKLM:\Software\Policies\Microsoft\Windows\Explorer','HKCU:\Software\Policies\Microsoft\Windows\Explorer','HKCU:\Software\Policies\Microsoft\Windows\CurrentVersion\PushNotifications' -ea 0 | Out-String).Trim() -replace '\s+',' ')"
Get-Service Wpn*,cbdhsvc* | % { & $log "  $($_.Name) $($_.Status)" }
New-Item "$ns\{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe" -Force -ea 0 | Out-Null
Set-ItemProperty $ns NOC_GLOBAL_SETTING_TOASTS_ENABLED 1 -Type DWord
$nt = { [X.N]::Core() | ? { [X.N]::One($_) -match 'ShellExperience.*cloak 0' } | % { [X.N]::One($_) } }
$card = { if (& $hay 'DockitoAviso') { $r = & $rect 'DockitoAviso'; "tarjeta $($r.L),$($r.T) $($r.Rr-$r.L)x$($r.B-$r.T)" } else { 'sin tarjeta' } }
$dice = { param($a,$b,$extra='') & $xml "<toast launch=`"hola`"><visual><binding template=`"ToastGeneric`"><text>$a</text><text>$b</text></binding></visual>$extra</toast>" }
& $conf "novedades = 0.22.0"
& $dice 'Primero' 'Para despertar al que muestra avisos'; Start-Sleep 8
& $conf "novedades = 0.22.0`navisos = abajo"
& $dice 'Corto' 'Una linea'; Start-Sleep -m 1800; & $log "abajo | $(& $card) | $(& $nt)"; [T]::Save('a-abajo')
if (& $hay 'DockitoAviso') { $r = & $rect 'DockitoAviso'; & $clic ($r.Rr - 36) ($r.T + 36) 900; & $log "cerrado | $(& $card) | $(& $nt)" }
Start-Sleep 6
& $dice 'Luis' 'Escribe' '<actions><input id="r" type="text" placeHolderContent="Responder"/><action content="Enviar" arguments="a"/></actions>'; Start-Sleep -m 1800; & $log "con botones | $(& $card) | $(& $nt)"; [T]::Save('a-botones'); Start-Sleep 7
& $dice 'Simple' 'y luego botones'; & $dice 'Botones' 'despues' '<actions><action content="Si" arguments="a"/></actions>'; foreach ($t in 1..12) { Start-Sleep -m 1000; & $log "  mezcla $t | $(& $card) | $(& $nt)" }
& $dice 'Uno' 'primero'; & $dice 'Dos' 'segundo'; foreach ($t in 1..14) { Start-Sleep -m 1000; & $log "  seguidos $t | $(& $card) | $(& $nt)" }
& $conf "novedades = 0.22.0`navisos = windows"; & $dice 'Normal' 'de Windows'; Start-Sleep -m 1800; & $log "windows | $(& $card) | $(& $nt)"; Start-Sleep 6
Copy-Item salida\*.png out -ea 0
Get-Process dockito -ea 0 | % { & $log "   dockito $([int]($_.PrivateMemorySize64/1MB)) MB" }
Get-Content "$cfg\error.txt" -ea 0 | % { & $log "ERROR $_" }
