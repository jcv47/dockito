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
$tab = { param($i) & $at 100 ([int](93 + 30.6 * $i)) }
$shot = { param($n) [T]::Move(5, 500); Start-Sleep -Milliseconds 350; [T]::Save($n) }
$mem = { param($n) $p.Refresh(); & $log "$n : vivo $(-not $p.HasExited), privada $([int]($p.PrivateMemorySize64/1MB)) MB, $([X.K]::Fg())" }
$cierra = { [void][T]::PostMessage((& $win), 0x10, $z, $z); Start-Sleep -Milliseconds 600 }
1..36 | % { "x" > "$([Environment]::GetFolderPath('Desktop'))\doc$('{0:d2}' -f $_).txt" }; Start-Sleep 3
$hd = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel'; New-Item $hd -Force | Out-Null
foreach ($g in '{20D04FE0-3AEA-1069-A2D8-08002B30309D}','{59031a47-3f72-44a7-89c5-5595fe6b30ee}','{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}','{645FF040-5081-101B-9F08-00AA002F954E}') { Set-ItemProperty $hd $g 0 -Type DWord }
mkdir "$([Environment]::GetFolderPath('Desktop'))\Mi carpeta" -Force | Out-Null
Add-Type -MemberDefinition '[DllImport("shell32.dll")] public static extern void SHChangeNotify(int e,uint f,IntPtr a,IntPtr b);' -Name S2 -Namespace X; [X.S2]::SHChangeNotify(0x8000000,0,[IntPtr]::Zero,[IntPtr]::Zero); Start-Sleep 3
Add-Content "$cfg\config.ini" 'novedades = 0.43.0'
$in = 'HKCU:\Control Panel\International'; Set-ItemProperty $in sShortTime 'hh:mm tt'; Set-ItemProperty $in s1159 'a. m.'; Set-ItemProperty $in s2359 'p. m.'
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
$conf = { param($t) Set-Content "$cfg\config.ini" ("app = C:\Windows\explorer.exe`napp = C:\Windows\System32\notepad.exe`ntema = oscuro`nfinder_listo = no`n" + $t) -Encoding utf8; Start-Sleep 2 }
$clic = { param($x, $y, $ms = 900) [T]::Move($x, $y); Start-Sleep -m 300; [T]::Click(); Start-Sleep -m $ms }
$cal = { param($x, $y, $ms = 700) $r = & $rect 'DockitoCalendario'; & $clic ($r.L + $x) ($r.T + $y) $ms }
$hay = { param($c) (& $win $c) -ne $z }





$ico = { param($n) & $log "$n | $(./target/release/examples/iconos.exe ver $env:TEMP\ref.txt) | $((Get-Content "$cfg\iconos.txt" -TotalCount 1 -ea 0))" }
$rep = { ./target/release/examples/iconos.exe poner $env:TEMP\ref.txt; Start-Sleep 1; & $log "   (repuestos: $(./target/release/examples/iconos.exe ver $env:TEMP\ref.txt))" }
$sale = { param($x = 640) [T]::Move($x, 1040); Start-Sleep -m 300; [X.M]::Right(); Start-Sleep -m 900; & $k '{UP}{ENTER}' 300 }
$area = { $s = [System.Windows.Forms.Screen]::PrimaryScreen; "pantalla $($s.Bounds.Width)x$($s.Bounds.Height) area $($s.WorkingArea.Y)..$($s.WorkingArea.Bottom)" }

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


Add-Type -MemberDefinition '[DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h); [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);' -Name Z -Namespace X


Add-Type -Namespace X -Name Sh -MemberDefinition '[DllImport("shell32.dll")] public static extern int DragQueryFile(IntPtr h,uint i,System.Text.StringBuilder b,int n);
[DllImport("kernel32.dll")] static extern IntPtr GlobalAlloc(uint f,UIntPtr n); [DllImport("kernel32.dll")] static extern IntPtr GlobalLock(IntPtr h); [DllImport("kernel32.dll")] static extern bool GlobalUnlock(IntPtr h); [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
[DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr p,IntPtr a,string c,string t);
[StructLayout(LayoutKind.Sequential)] public struct R { public int L,T,Ri,B; } [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h,out R r);
public static IntPtr Isla(){ IntPtr h=IntPtr.Zero; while((h=FindWindowEx(IntPtr.Zero,h,"DockitoBarra",null))!=IntPtr.Zero){ R r; GetWindowRect(h,out r); if(r.Ri-r.L<900) return h; } return h; }
public static void Suelta(IntPtr w,string[] f){ string s=string.Join("\0",f)+"\0\0"; byte[] b=System.Text.Encoding.Unicode.GetBytes(s); IntPtr g=GlobalAlloc(0x42,(UIntPtr)(uint)(20+b.Length)); IntPtr p=GlobalLock(g); Marshal.WriteInt32(p,0,20); Marshal.WriteInt32(p,16,1); Marshal.Copy(b,0,(IntPtr)(p.ToInt64()+20),b.Length); GlobalUnlock(g); PostMessage(w,0x233,g,IntPtr.Zero); }'
$tab2 = { param($i) & $clic (960 + [int](($i - 2.5) * 46)) $script:ty 700 }
& $conf "novedades = 0.43.0"


Add-Type -Namespace X -Name V -MemberDefinition '[DllImport("user32.dll")] static extern void mouse_event(uint f,uint x,uint y,uint d,IntPtr e); public static void B(uint f){ mouse_event(f,0,0,0,IntPtr.Zero); } public static void Rueda(int d){ mouse_event(0x800,0,0,(uint)d,IntPtr.Zero); }'
$video = { param($f) $q = Start-Process ./target/release/dockito.exe "--video `"$((Resolve-Path $f).Path)`"" -PassThru; Start-Sleep 3; $q }
$dv = { param($n) $v = & $win 'DockitoVideo'; $t = New-Object T+R; [void][T]::GetWindowRect($v, [ref]$t); $q.Refresh(); & $log "$n | ventana $($v -ne $z) $($t.L),$($t.T),$($t.Rr),$($t.B) | vivo $(-not $q.HasExited) RAM $([int]($q.PrivateMemorySize64/1MB)) MB cpu $([int]$q.TotalProcessorTime.TotalMilliseconds) | $([X.K]::Fg())" }


# ---------- el estudio ----------
$es = [Environment]::OSVersion.Version.Build -gt 21000
function L($a, $b) { if ($es) { $a } else { $b } }
Get-Process explorer | Out-Null
$desk = [Environment]::GetFolderPath('Desktop'); Remove-Item "$desk\*","C:\Users\Public\Desktop\*" -Recurse -Force -ea 0
foreach ($g in '{20D04FE0-3AEA-1069-A2D8-08002B30309D}','{59031a47-3f72-44a7-89c5-5595fe6b30ee}','{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}','{645FF040-5081-101B-9F08-00AA002F954E}') { Set-ItemProperty $hd $g 1 -Type DWord }
$docs = [Environment]::GetFolderPath('MyDocuments'); Remove-Item "$docs\*" -Recurse -Force -ea 0; Remove-Item "$env:USERPROFILE\Downloads\*" -Recurse -Force -ea 0
$fotos = "$docs\$(L 'Fotos' 'Photos')"; mkdir $fotos,"$docs\$(L 'Proyectos' 'Projects')","$docs\$(L 'Facturas' 'Invoices')" -Force | Out-Null
$nf = @((L 'Atardecer' 'Sunset'),(L 'Bosque' 'Forest'),(L 'Playa' 'Beach'),(L 'Valle' 'Valley'),(L 'Noche' 'Night'),(L 'Amanecer' 'Sunrise'))
1..6 | % { Copy-Item "muestras\paisaje$_.jpg" "$fotos\$($nf[$_-1]).jpg" }; Copy-Item muestras\Viaje.mp4 "$docs\$(L 'Viaje' 'Trip').mp4"
Set-Content "$docs\$(L 'Factura enero' 'January invoice').txt" (L 'factura de enero: 120' 'January invoice: 120'); Set-Content "$docs\$(L 'Lista de compras' 'Shopping list').txt" (L "pan`r`nleche`r`nfruta" "bread`r`nmilk`r`nfruit"); Copy-Item muestras\paisaje2.jpg "$docs\$(L 'Portada' 'Cover').jpg"
Set-Content "$docs\$(L 'Facturas' 'Invoices')\$(L 'Factura febrero' 'February invoice').txt" 'x'
$fondo = "$env:TEMP\estudio.jpg"; Copy-Item muestras\paisaje1.jpg $fondo; [void][X.W]::SystemParametersInfo(20,0,$fondo,3)
[X.S2]::SHChangeNotify(0x8000000,0,[IntPtr]::Zero,[IntPtr]::Zero)
$calc = "$env:WINDIR\System32\win32calc.exe"; $paint = "$env:WINDIR\System32\mspaint.exe"; $wp = "$env:ProgramFiles\Windows NT\Accessories\wordpad.exe"
$apps = @("$env:WINDIR\explorer.exe","$env:WINDIR\System32\notepad.exe",$calc,$paint,$wp,"$env:ProgramFiles\Google\Chrome\Application\chrome.exe","$env:ProgramFiles\Mozilla Firefox\firefox.exe") | ? { Test-Path $_ }
& $log "apps $($apps -join ' | ')"
$base = ($apps | % { "app = $_" }) -join "`n"
$conf = { param($t = '') Set-Content "$cfg\config.ini" ("$base`ntema = oscuro`nnovedades = 0.43.0`nfinder_listo = no`nidioma = $(L 'es' 'en')`n" + $t) -Encoding utf8; Start-Sleep 2 }
& $sim 3; & $conf

# ---------- grabar ----------
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms @"
using System; using System.Text; using System.Threading; using System.Runtime.InteropServices; using System.Diagnostics;
public static class G {
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x,int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f,int x,int y,int d,IntPtr e);
  [DllImport("user32.dll")] static extern bool GetCursorPos(out System.Drawing.Point p);
  [DllImport("winmm.dll")] static extern uint timeBeginPeriod(uint n);
  static Stopwatch w=Stopwatch.StartNew(); public static StringBuilder L=new StringBuilder();
  public static void Log(string s){ L.Append(w.ElapsedMilliseconds).Append('|').Append(s).Append('\n'); }
  public static void Go(int x,int y,int ms){ timeBeginPeriod(1); System.Drawing.Point p; GetCursorPos(out p); double d=Math.Sqrt(Math.Pow(x-p.X,2)+Math.Pow(y-p.Y,2)); if(ms<=0) ms=(int)(260+d*0.62); if(ms<1||ms>1100) ms=1100; x=Math.Max(0,Math.Min(1919,x)); y=Math.Max(0,Math.Min(1079,y));
    var s=Stopwatch.StartNew(); while(true){ double t=Math.Min(1.0,s.ElapsedMilliseconds/(double)ms); double k=t*t*t*(t*(6*t-15)+10); int a=(int)Math.Round(p.X+(x-p.X)*k), b=(int)Math.Round(p.Y+(y-p.Y)*k); SetCursorPos(a,b); mouse_event(1,0,0,0,IntPtr.Zero); Log("m|"+a+"|"+b); if(t>=1) break; Thread.Sleep(12); } }
  public static void Bt(uint d,uint u,string n){ Log(n); mouse_event(d,0,0,0,IntPtr.Zero); Thread.Sleep(90); mouse_event(u,0,0,0,IntPtr.Zero); }
  public static void Down(){ Log("d"); mouse_event(2,0,0,0,IntPtr.Zero); } public static void Up(){ Log("u"); mouse_event(4,0,0,0,IntPtr.Zero); }
  [DllImport("user32.dll")] static extern void keybd_event(byte k,byte s,uint f,IntPtr e); public static void Same(){ keybd_event(0xC0,0x29,0,IntPtr.Zero); Thread.Sleep(40); keybd_event(0xC0,0x29,2,IntPtr.Zero); }
  public static void Wheel(int n){ mouse_event(0x800,0,0,n,IntPtr.Zero); }
}
"@
function W8([int]$ms) { Start-Sleep -Milliseconds $ms }
function Go([int]$x, [int]$y, [int]$ms = 0) { [G]::Go($x, $y, $ms); W8 180 }
function Cl([int]$ms = 700) { [G]::Bt(2, 4, 'c'); W8 $ms }
function Rc([int]$ms = 900) { [G]::Bt(8, 16, 'r'); W8 $ms }
function Mc([int]$ms = 900) { [G]::Bt(32, 64, 'w'); W8 $ms }
function Dc([int]$ms = 1200) { [G]::Bt(2, 4, 'c'); W8 60; [G]::Bt(2, 4, 'c'); W8 $ms }
function Drag([int]$x, [int]$y, [int]$ms = 900) { [G]::Down(); W8 200; [G]::Go($x, $y, $ms); W8 300; [G]::Up(); W8 500 }
function Cam([int]$x, [int]$y, [int]$w) { [G]::Log("z|$x|$y|$w") }
function Key($es_, $en_, $vk, [int]$ms = 700) { [G]::Log("k|$(L $es_ $en_)"); W8 250; foreach ($v in $vk) { [X.K]::Down($v) }; W8 60; [array]::Reverse($vk); foreach ($v in $vk) { [X.K]::Up($v) }; W8 $ms }
function Typ($t, [int]$ms = 500) { foreach ($c in $t.ToCharArray()) { $s = "$c"; if ('+^%~(){}[]'.Contains($s)) { $s = "{$s}" }; [System.Windows.Forms.SendKeys]::SendWait($s); W8 75 }; W8 $ms }
function Abre($f, $x, $y, $w, $h, $a) { $q = if ($a) { Start-Process $f $a -PassThru } else { Start-Process $f -PassThru }; foreach ($n in 1..30) { W8 100; $q.Refresh(); if ($q.MainWindowHandle -ne 0) { break } }; [void][T]::MoveWindow($q.MainWindowHandle, $x, $y, $w, $h, $true); [void][T]::SetForegroundWindow($q.MainWindowHandle); W8 300; $q }
$es = [Environment]::OSVersion.Version.Build -gt 21000
$cierraV = { param($c) $h = & $win $c; if ($h -ne $z) { [void][T]::PostMessage($h, 0x10, $z, $z) } }
function Limpia { foreach ($c in 'DockitoAjustes','DockitoFinder','DockitoFinder','DockitoVideo','DockitoVideo') { & $cierraV $c; W8 60 }; if ($script:ido -like '8.*') { [void][X.W]::SystemParametersInfo(20, 0, $fondo, 3); W8 500 }; Get-ChildItem $docs | ? { $_.Name -notin $ori } | Remove-Item -Recurse -Force -ea 0; Get-Process notepad,win32calc,mspaint,charmap,cmake-gui -ea 0 | Stop-Process -Force; foreach ($n in 1..2) { $dl = [T]::FindWindow('#32770', 'Dockito'); if ($dl -ne $z) { [void][T]::PostMessage($dl, 0x10, $z, $z); W8 250 } }; if (& $hay 'DockitoMenu') { [X.K]::Tap(27); W8 200 }; [X.K]::Tap(27); W8 200; [T]::Move(1890, 700); [T]::Click(); W8 150; [T]::SetCursorPos(900, 560) | Out-Null; W8 700 }
$ori = (Get-ChildItem $docs).Name; $script:ido = ''
$script:d0 = 596
$script:hechos = 0
function Clip($id, [scriptblock]$b, $c = $null, $p = $null) {
  if ($solo -and $id -notin $solo) { return }; $script:turno++; if ($script:turno % 3 -ne [int]$env:PARTE) { return }
  if ($null -ne $c) { & $conf $c } elseif ($script:tocado) { & $conf }; $script:tocado = $null -ne $c
  Limpia; if ($p) { try { & $p } catch { & $log "FALLO prep $id $_" }; [T]::SetCursorPos(900, 560) | Out-Null; W8 700 }; [G]::Log("m|900|560"); [G]::Log("z|960|540|1920"); [G]::Log("clip|$id"); W8 500
  $script:ido = $id; try { & $b } catch { & $log "FALLO $id $_" }; W8 900; [G]::Log("fin|$id"); $script:hechos++; [IO.File]::WriteAllText("$pwd\out\pasos.txt", [G]::L.ToString())
}
function D([int]$i) { $script:d0 + 56 * $i }
function Bar([int]$i) { (L 1537 1527) + 40 * $i }   # 0 engranaje 1 pulso 2 lupa 3 sonido 4 wifi 5 accesos
function Mira { Cam 960 505 1180 }
function MiraDock { Cam 960 640 1560 }
function Sec([int]$i) { $r = & $rect 'DockitoAjustes'; Go ($r.L + 100) ($r.T + 123 + 30 * $i); Cl 900 }
function MiPC { En 55 42 900 }
function Tira([int]$x1, [int]$x2, [int]$y) { $r = & $rect 'DockitoAjustes'; Go ($r.L + $x1) ($r.T + $y); Drag ($r.L + $x2) ($r.T + $y) 900 }
function Isla([int]$i) { Cam 960 0 760; Go 960 12; W8 900; Go (799 + 46 * $(if ($i) { $i + 1 } else { 0 })) 212; Cl 900 }
function Mezcla { Cam 960 0 760; Go 960 12; W8 900; Go 845 212; Cl 900 }
function Bv([int]$x, [int]$y, [int]$ms = 700) { $r = & $rect 'DockitoVideo'; $an = [math]::Min(620, $r.Rr - $r.L - 32); if ($x -lt 0) { $x = $an + $x }; Go (($r.L + $r.Rr) / 2 - $an / 2 + $x) ($r.B - 100 + $y); if ($ms) { Cl $ms } }
function Pon($f, [int]$ms = 2500) { Start-Process ./target/release/dockito.exe "--video `"$f`""; W8 $ms }
function Aj([int]$i) { $r = & $rect 'DockitoAjustes'; Go ($r.L + 100) ($r.T + 93 + [int](30.6 * $i)); Cl 700 }
function En([int]$x, [int]$y, [int]$ms = 700) { $r = & $rect 'DockitoAjustes'; Go ($r.L + $x) ($r.T + $y); Cl $ms }
function Rel($c, [int]$x, [int]$y, [int]$ms = 0) { $r = & $rect $c; Go ($r.L + $x) ($r.T + $y) $ms }
function Fin($carpeta = $docs) { Start-Process explorer $carpeta; foreach ($n in 1..50) { W8 100; if (& $hay 'DockitoFinder') { break } }; W8 1300; $h = & $win 'DockitoFinder'; [void][T]::MoveWindow($h, 440, 170, 1040, 660, $true); W8 500 }
function Ar([int]$i) { $r = & $rect 'DockitoFinder'; Go ($r.L + 250 + 83 * $i) ($r.T + 98) }
function PonAj([int]$i = 0) { [T]::Move((Bar 0), 13); [T]::Click(); W8 1500; if ($i) { & $tab $i; W8 400 } }
function Mini($n) { [T]::Save("s-$n") }
function Ajustes { Go (Bar 0) 13; Cl 1300 }
$con = [T]::FindWindow('ConsoleWindowClass', $null_); if ($con -ne $z) { [T]::ShowWindow($con, 0) | Out-Null }; $con = [T]::FindWindow('CASCADIA_HOSTING_WINDOW_CLASS', $null_); if ($con -ne $z) { [T]::ShowWindow($con, 0) | Out-Null }
$apps = $apps | ? { $_ -notmatch 'wordpad' }; $base = ($apps | % { "app = $_" }) -join "`n"
Set-Content "$cfg\cancion.txt" x; Set-Content "$cfg\redes.txt" x; & $conf; Limpia; W8 2500
[T]::Save('base')
mkdir ff -Force | Out-Null; Push-Location ff; npm pack '@ffmpeg-installer/win32-x64' 2>&1 | Out-Null; tar -xf (Get-ChildItem *.tgz)[0].Name; Pop-Location
$ff = (Get-ChildItem ff -Recurse -Filter ffmpeg.exe)[0].FullName
$g = New-Object Diagnostics.Process; $g.StartInfo.FileName = $ff; $g.StartInfo.UseShellExecute = $false; $g.StartInfo.RedirectStandardInput = $true; $g.StartInfo.WorkingDirectory = "$pwd\out"
$g.StartInfo.Arguments = '-hide_banner -loglevel error -f gdigrab -framerate 30 -draw_mouse 0 -i desktop -vsync cfr -r 30 -c:v libx264 -preset superfast -crf 19 -g 60 -pix_fmt yuv420p -f segment -segment_time 60 -reset_timestamps 0 g%02d.mkv'
[void]$g.Start(); W8 3000
# La marca que une el video con los pasos.
$m = New-Object Windows.Forms.Form; $m.FormBorderStyle = 'None'; $m.StartPosition = 'Manual'; $m.BackColor = 'Magenta'; $m.TopMost = $true; $m.SetBounds(900, 500, 120, 120); $m.Show(); [Windows.Forms.Application]::DoEvents(); [G]::Log('marca'); W8 500; $m.Close(); [Windows.Forms.Application]::DoEvents(); W8 500

# ---------- el celular como control remoto ----------
Remove-Item $cfg\cancion.txt -ea 0; & $conf; W8 2500
python -m pip install -q playwright opencv-python-headless zxing-cpp 2>&1 | Out-Null
$pid0 = (Get-Process dockito | ? { (Get-CimInstance Win32_Process -Filter "ProcessId=$($_.Id)").CommandLine -notmatch '--otro|--finder|--fondo' } | select -First 1).Id
$mide = { param($t) $p = Get-Process -Id $pid0; $c = $p.TotalProcessorTime.TotalMilliseconds; W8 6000; $p.Refresh(); & $log "$t : privada $([math]::Round($p.PrivateMemorySize64/1MB,1)) MB, cpu en 6 s $([int]($p.TotalProcessorTime.TotalMilliseconds - $c)) ms, escucha $([bool](Get-NetTCPConnection -LocalPort 47821 -State Listen -ea 0))" }
& $mide 'antes'
Set-Content $env:TEMP\qr.py "import cv2,sys,zxingcpp`nprint(zxingcpp.read_barcodes(cv2.imread(sys.argv[1]))[0].text)"
Set-Content $env:TEMP\cel.py @'
import sys,time,os
from playwright.sync_api import sync_playwright
url,out,es=sys.argv[1],sys.argv[2],sys.argv[3]=='es'
def dice(t): print(t,flush=True)
def orden(n):
    p=os.path.join(out,'orden.txt')
    for i in range(400):
        if os.path.exists(p):
            try: t=open(p).read().strip(); os.remove(p); return t
            except OSError: pass
        time.sleep(.1)
    return 'fin'
with sync_playwright() as w:
    b=w.chromium.launch(channel='chrome'); c=b.new_context(**w.devices['iPhone 13'],locale='es-CO' if es else 'en-US'); p=c.new_page()
    p.on('pageerror',lambda e:dice('ERROR '+str(e)))
    p.goto(url); p.wait_for_timeout(2500); casa=p.url; dice('titulo '+p.inner_text('#t')+' | '+p.inner_text('#p')); p.screenshot(path=out+'/tel-1.png')
    n=1
    while True:
        o=orden(n); n+=1
        if o=='fin': break
        if o=='recarga': p.reload(); p.wait_for_timeout(2500); dice('recarga '+p.inner_text('body')[:160].replace('\n',' / '))
        elif o.startswith('vol'): p.locator('#v').evaluate('(e,v)=>{e.value=v;e.dispatchEvent(new Event("input"))}',o[4:])
        elif o.startswith('manda '): p.fill('#x',o[6:].replace('|','\n')); p.tap('#g')
        elif o=='ver': p.locator('#o').scroll_into_view_if_needed(); p.tap('#o'); p.wait_for_timeout(1500); dice('ve: '+p.inner_text('#e')+' lista '+p.eval_on_selector('#l','e=>[...e.options].map(o=>o.value[0]+":"+o.text).join(", ")'))
        elif o.startswith('acuesta '): a,l=map(int,o[8:].split()); p.set_viewport_size({'width':a,'height':l}); p.wait_for_timeout(600)
        elif o.startswith('que '): p.select_option('#l',o[4:]); p.wait_for_timeout(900)
        elif o.startswith(('toca ','manten ','jala ','baja ')):
            v,*q=o.split(); q=[float(i) for i in q]; pt=lambda x,y:p.evaluate('([x,y])=>[V.x+x*V.w*V.s,V.y+y*V.h*V.s]',[x,y]); g=c.new_cdp_session(p); T=lambda t,k=[]:g.send('Input.dispatchTouchEvent',{'type':t,'touchPoints':[{'x':a,'y':b} for a,b in k]})
            a=pt(q[0],q[1]); T('touchStart',[a])
            if v in('manten','jala'): p.wait_for_timeout(620)
            else: p.wait_for_timeout(50)
            if len(q)>2:
                z=pt(q[2],q[3])
                for i in range(1,21): T('touchMove',[[a[0]+(z[0]-a[0])*i/20,a[1]+(z[1]-a[1])*i/20]]); p.wait_for_timeout(25)
            T('touchEnd')
        elif o.startswith('letras '): p.tap('#j'); p.keyboard.type(o[7:],delay=30)
        elif o=='fps': a=p.evaluate('V.n'); p.wait_for_timeout(3000); dice('cuadros por segundo: %.1f, imagen %s'%((p.evaluate('V.n')-a)/3,p.evaluate('V.w+"x"+V.h')))
        elif o=='vista': p.screenshot(path=out+f'/ve-{n}.png')
        elif o=='cerrada': dice('cerrada: '+str(p.evaluate("document.getElementById('w').hidden"))+' boton oculto: '+str(p.evaluate("document.getElementById('y').hidden")))
        elif o=='vuelve': p.tap('#z')
        elif o=='trae': p.tap('#b'); p.wait_for_timeout(1500); dice('traido: '+p.input_value('#x').replace('\n',' / ')+' | '+p.inner_text('#g')+' | '+p.inner_text('#s'))
        elif o=='foto': p.screenshot(path=out+f'/tel-{n}.png',full_page=True)
        else:
            s=f'[data-o={o}],[data-s={o}]'; p.tap(s)
            if p.locator(f'[data-s={o}]').count() and o!='bloquear': p.wait_for_timeout(200); p.tap(s)
        dice('hecho '+o)
    b.close()
'@
$ot = "$pwd\out\cel"; mkdir $ot -Force | Out-Null
$pide = { param($o, $ms = 900) Set-Content "$ot\orden.t" $o; Move-Item "$ot\orden.t" "$ot\orden.txt" -Force; W8 $ms }
PonAj 13;
En 681 38 900; [T]::Save('c-1pagina'); En 658 172 1600; [T]::Save('c-2codigo'); & $mide 'con el codigo a la vista'
$u = python $env:TEMP\qr.py (Get-ChildItem -Recurse -Filter '*c-2codigo*.png' | select -First 1).FullName; & $log "qr: $([bool]($u -match '^http://[\d.]+:47821/[\w-]+/#[\w-]{43}$'))"
$py = Start-Process python "$env:TEMP\cel.py $u $ot $(L 'es' 'en')" -PassThru -WindowStyle Hidden -RedirectStandardOutput "$ot\cel.log" -RedirectStandardError "$ot\err.log"
foreach ($i in 1..60) { W8 250; if (Test-Path "$cfg\celulares.bin") { break } }; W8 700; [T]::Save('c-3unido'); W8 2500; [T]::Save('c-4lista')
& $log "guardado $((Get-Item "$cfg\celulares.bin" -ea 0).Length) bytes, celular = $((Select-String -Path "$cfg\config.ini" '^celular').Line)"; En 696 290 900; [T]::Save('v-1activada'); & $log "$((Select-String -Path "$cfg\config.ini" '^celular_pantalla').Line)"; & $cierraV 'DockitoAjustes'

& $pide 'acuesta 844 390' 900
$nota = Abre notepad 400 200 900 600 $null; W8 500; Typ 'abc'; W8 400
Add-Type -Namespace X -Name R -MemberDefinition '[DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, int[] r); public static string De(IntPtr h){ var r=new int[4]; GetWindowRect(h,r); return r[0]+","+r[1]+" "+(r[2]-r[0])+"x"+(r[3]-r[1]); }'
$lugar = { [X.R]::De($nota.MainWindowHandle) }
& $pide ver 2600; & $pide vista 900; [T]::Save('v-2notch')
& $mide 'viendo la pantalla quieta'
& $pide fps 50; foreach ($i in 0..110) { [void][T]::MoveWindow($nota.MainWindowHandle, 400 + 3 * $i, 200, 900, 600, $true); W8 30 }; W8 600
$t0 = (Get-Process -Id $pid0).TotalProcessorTime.TotalMilliseconds; foreach ($i in 0..100) { [void][T]::MoveWindow($nota.MainWindowHandle, 700 - 3 * $i, 200, 900, 600, $true); W8 30 }; & $log "cpu con movimiento, unos 5 s: $([int]((Get-Process -Id $pid0).TotalProcessorTime.TotalMilliseconds - $t0)) ms"
[void][T]::MoveWindow($nota.MainWindowHandle, 400, 200, 900, 600, $true); [T]::Move(60, 600); [T]::Click(); W8 500
& $pide 'toca 0.4427 0.4630' 700; & $pide 'letras  desde el cel ñ€' 1800; [T]::Save('v-3escrito'); [System.Windows.Forms.SendKeys]::SendWait('^a^c'); W8 400; & $log "nota por el celular: $(Get-Clipboard)"
& $log "antes de jalar: $(& $lugar)"; & $pide 'jala 0.4427 0.2 0.5427 0.3' 2400; & $log "despues: $(& $lugar)"
& $pide 'manten 0.4427 0.5' 1800; [T]::Save('v-4derecho'); & $pide vista 700; [System.Windows.Forms.SendKeys]::SendWait('{ESC}'); W8 400
Set-Clipboard ((1..120 | % { "linea $_" }) -join "`r`n"); [System.Windows.Forms.SendKeys]::SendWait('^a^v'); W8 600; & $pide 'baja 0.5 0.4 0.5 0.8' 2200; [T]::Save('v-5bajado')
$h = $nota.MainWindowHandle; $tapa = Abre mspaint 300 120 1300 850 $null; W8 900; [T]::Move(900, 136); [T]::Click(); W8 600
& $pide "que w$h" 2200; & $pide vista 800; [T]::Save('v-6tapada'); & $mide 'viendo una ventana'
& $pide 'toca 0.5 0.5' 1200; [T]::Save('v-7al frente'); & $pide vista 700
Stop-Process -Id $nota.Id -Force; W8 2600; & $pide vista 700; Stop-Process -Id $tapa.Id -Force -ea 0; Get-Process mspaint -ea 0 | Stop-Process -Force
& $pide 'acuesta 1080 810' 1200; & $pide 'toca 0.307 0.964' 1800; & $pide vista 900; [T]::Save('v-8inicio'); [System.Windows.Forms.SendKeys]::SendWait('{ESC}'); W8 700
& $pide vuelve 4500; [T]::Save('v-9sin nadie'); & $mide 'despues de cerrar'
& $pide 'acuesta 390 664' 700; & $pide ver 2000; & $conf "celular = si`ncelular_pantalla = no`nnovedades = 0.43.0"; W8 3500; & $pide cerrada 700; & $pide foto 800
& $pide fin 1500; Get-Content "$ot\cel.log", "$ot\err.log" -ea 0 | % { & $log "cel: $_" }
Remove-Item "$cfg\celulares.bin" -ea 0


$g.StandardInput.Write('q'); $g.StandardInput.Flush(); [void]$g.WaitForExit(20000)
[IO.File]::WriteAllText("$pwd\out\pasos.txt", [G]::L.ToString()); & $log "clips $($script:hechos)"
Get-ChildItem out\g*.mkv | % { & $log "$($_.Name) $([int]($_.Length/1MB)) MB" }
Remove-Item "$cfg\cancion.txt","$cfg\redes.txt" -ea 0
