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
Add-Content "$cfg\config.ini" 'novedades = 0.44.0'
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
& $conf "novedades = 0.44.0"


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
$conf = { param($t = '') Set-Content "$cfg\config.ini" ("$base`ntema = oscuro`nnovedades = 0.44.0`nfinder_listo = no`nidioma = $(L 'es' 'en')`n" + $t) -Encoding utf8; Start-Sleep 2 }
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

# ---------- 0.44: escritorio, píldoras, tema completo ----------
Add-Type @"
using System; using System.Text; using System.Runtime.InteropServices; using System.Collections.Generic;
public static class Q {
  [StructLayout(LayoutKind.Sequential)] public struct RR { public int L,T,R,B; }
  delegate bool EP(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EP f, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RR r);
  [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern void keybd_event(byte k,byte s,uint f,IntPtr e);
  [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern bool SystemParametersInfo(uint a, uint n, ref NCM m, uint f);
  [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)] public struct LF { public int h,w,e,o,wt; public byte i,u,s,c,op,cp,q,pf; [MarshalAs(UnmanagedType.ByValTStr,SizeConst=32)] public string face; }
  [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)] public struct NCM { public int cb, border, sw, sh, cw, ch; public LF cap; public int scw, sch; public LF sm; public int mw, mh; public LF menu, status, msg; public int pad; }
  [DllImport("user32.dll")] static extern void mouse_event(uint f,int x,int y,uint d,IntPtr e); public static void Lleva(int x,int y,int X,int Y,int n){ for(int i=0;i<=n;i++){ mouse_event(0x8001,(int)((x+(X-x)*i/(double)n)*65536/1920)+1,(int)((y+(Y-y)*i/(double)n)*65536/1080)+1,0,IntPtr.Zero); System.Threading.Thread.Sleep(15); } }
  public static void Tap(byte k){ keybd_event(k,0,0,IntPtr.Zero); System.Threading.Thread.Sleep(40); keybd_event(k,0,2,IntPtr.Zero); }
  public static string Font(){ var m=new NCM(); m.cb=Marshal.SizeOf(typeof(NCM)); SystemParametersInfo(0x29,(uint)m.cb,ref m,0); return m.cap.face+"|"+m.menu.face+"|"+m.msg.face; }
  public static string Vis(string c){ var o=new List<string>(); EnumWindows((h,l)=>{ var s=new StringBuilder(200); GetClassName(h,s,200); if(IsWindowVisible(h)&&s.ToString()==c){ RR r; GetWindowRect(h,out r); o.Add(r.L+","+r.T+","+r.R+","+r.B+" medio "+((r.L+r.R)/2)); } return true; },IntPtr.Zero); return string.Join(" ; ",o.ToArray()); }
}
"@
Remove-Item $cfg\cancion.txt -ea 0
$desk = [Environment]::GetFolderPath('Desktop'); $pub = 'C:\Users\Public\Desktop'
1..5 | % { Set-Content "$desk\Nota$_.txt" "hola $_" }; New-Item "$desk\Carpeta" -ItemType Directory -Force | Out-Null; Set-Content "$pub\Comun.txt" 'de todos'; & $conf; W8 2500
$pid0 = (Get-Process dockito | ? { (Get-CimInstance Win32_Process -Filter "ProcessId=$($_.Id)").CommandLine -notmatch '--otro|--finder|--fondo' } | select -First 1).Id
$iconos = { param($n) & $log "esc: $n | $(./target/release/examples/iconos.exe ver $env:TEMP\ref44.txt)" }
./target/release/examples/iconos.exe ref $env:TEMP\ref44.txt | Out-Null
$lista = { (Get-ChildItem $desk,$pub | % Name | sort) -join ', ' }
$que = { param($n) & $log "esc: $n | cristal '$([Q]::Vis('DockitoMenu'))' windows '$([Q]::Vis('#32768'))' | $([X.K]::Fg())" }
$dere = { param($x, $y, $ms = 900) [T]::Move($x, $y); W8 250; [X.V]::B(8); W8 70; [X.V]::B(16); W8 $ms }
$cpu = { param($n) $q = Get-Process -Id $pid0; $c = $q.TotalProcessorTime.TotalMilliseconds; [G]::Go(300, 800, 1100); [G]::Go(1500, 300, 1100); [G]::Go(900, 600, 1100); $q.Refresh(); & $log "esc: cpu moviendo 3,3 s ($n) $([int]($q.TotalProcessorTime.TotalMilliseconds - $c)) ms, privada $([math]::Round($q.PrivateMemorySize64/1MB,1)) MB" }
(New-Object -ComObject Shell.Application).MinimizeAll(); W8 1200
if ($env:PARTE -eq '1') {
[T]::Save('e-00'); & $log "esc: hay $(& $lista)"
& $cpu 'escritorio a la vista'
# --- fondo
& $dere 1200 600; & $que 'fondo'; [T]::Save('e-01fondo')
& $dere 1350 450; & $que 'segundo clic'; [T]::Save('e-02segundo')
[X.K]::Tap(27); W8 500; & $que 'cerrado'
# --- un icono (el primero de la columna)
$primero = 40, 45
& $dere $primero[0] $primero[1]; & $que 'icono'; [T]::Save('e-03icono'); [X.K]::Tap(27); W8 500
# --- varios, con uno de todos los usuarios
[T]::Move(200, 700); W8 200; [X.V]::B(2); W8 150; [G]::Go(5, 2, 700); W8 150; [X.V]::B(4); W8 500; [T]::Save('e-04elegidos')
& $dere $primero[0] $primero[1] 1200; & $que 'varios'; [T]::Save('e-05varios'); [X.K]::Tap(27); W8 500
# --- con Mayús, el de Windows
[T]::Move(1200, 600); [X.K]::Down(16); [X.V]::B(8); W8 60; [X.V]::B(16); W8 60; [X.K]::Up(16); W8 1000; & $que 'mayus'; [T]::Save('e-06mayus'); [X.K]::Tap(27); W8 300; [X.K]::Tap(27); W8 400
# --- arrastrar con el derecho
[T]::Move($primero[0], $primero[1]); W8 250; [X.V]::B(8); W8 100; [Q]::Lleva($primero[0], $primero[1], 700, 500, 40); W8 300; [X.V]::B(16); W8 1000; & $que 'arrastre'; [T]::Save('e-07arrastre'); [X.K]::Tap(27); W8 600
& $iconos 'después de los menús'
# --- nueva carpeta: primera entrada
$elige = { param($abajo) 1..$abajo | % { [X.K]::Tap(40); W8 60 }; [X.K]::Tap(13) }
& $dere 1200 600; & $elige 1; W8 1800; [T]::Save('e-08carpeta'); [System.Windows.Forms.SendKeys]::SendWait('Viajes{ENTER}'); W8 1200; [T]::Save('e-09nombre'); & $log "esc: con carpeta $(& $lista)"
& $iconos 'después de crear'
# --- cambiar nombre desde el icono
& $dere 1178 583 1200; 1..2 | % { [X.K]::Tap(38); W8 80 }; [X.K]::Tap(13); W8 900; [T]::Save('e-10renombra'); [System.Windows.Forms.SendKeys]::SendWait('Playa{ENTER}'); W8 1200; & $log "esc: renombrada $(& $lista)"
# --- borrar varios con el menú
1..3 | % { Set-Content "$desk\Borra$_.txt" x }; W8 1800; [T]::Save('e-10borra')
# --- tecla del menú no pasa por aquí; ver y ordenar
& $dere 1500 250; [X.K]::Tap(40); W8 60; [X.K]::Tap(40); W8 60; [X.K]::Tap(39); W8 700; [T]::Save('e-11ver'); & $que 'ver'; [X.K]::Tap(27); W8 300; [X.K]::Tap(27); W8 300; [X.K]::Tap(27); W8 400
# --- más opciones: la última
& $dere 1500 250; [X.K]::Tap(38); W8 80; [X.K]::Tap(13); W8 1200; & $que 'el de Windows'; [T]::Save('e-12windows'); [X.K]::Tap(27); W8 300; [X.K]::Tap(27); W8 400
# --- copiar y pegar el archivo: Ctrl+C no; con el menú de cristal
[void](ni "$env:TEMP\otra" -ItemType Directory -Force); Set-Content "$env:TEMP\otra\Pegado.txt" hola; Set-Clipboard -Path "$env:TEMP\otra\Pegado.txt"; W8 300; & $dere 1500 700 1100; [T]::Save('e-13pegar'); [X.K]::Tap(27); W8 400
& $dere 1500 700 900; & $elige 5; W8 2500; & $log "esc: pegado $(& $lista)"; [T]::Save('e-14pegado')
[Windows.Forms.Clipboard]::Clear(); & $dere $primero[0] $primero[1] 1200; 1..5 | % { [X.K]::Tap(38); W8 80 }; [T]::Save('e-15copiar'); [X.K]::Tap(13); W8 1200; & $log "esc: copiado '$(([Windows.Forms.Clipboard]::GetFileDropList()) -join ',')'"; [X.K]::Tap(27)
& $iconos 'al final'
}
if ($env:PARTE -eq '2') {
# --- mayúsculas y brillo
$np = Abre notepad 560 250 800 520 $null; W8 600
[Q]::Tap(20); W8 350; & $log "esc: mayus '$([Q]::Vis('DockitoVolumen'))' $([Console]::CapsLock)"; [T]::Save('e-20mayus'); [Q]::Tap(20); W8 350; [T]::Save('e-21minus'); W8 1800
foreach ($v in 60, 30, 85) { powercfg /setacvalueindex scheme_current sub_video aded5e82-b909-4619-9949-f5d71dac0bcb $v; powercfg /setdcvalueindex scheme_current sub_video aded5e82-b909-4619-9949-f5d71dac0bcb $v; powercfg /setactive scheme_current; $t0 = Get-Date; do { W8 60; $vv = [Q]::Vis('DockitoVolumen') } while (-not $vv -and ((Get-Date) - $t0).TotalSeconds -lt 4); W8 250; & $log "esc: brillo $v '$vv' a los $([int]((Get-Date) - $t0).TotalMilliseconds) ms"; [T]::Save("e-22brillo$v"); W8 1900 }
[Q]::Tap(0xAF); W8 400; [T]::Save('e-23volumen'); W8 1800
$np | Stop-Process -Force -ea 0; W8 500
# --- maximizada: el gancho se quita
$np = Abre notepad 560 250 800 520 $null; [void][T]::ShowWindow($np.MainWindowHandle, 3); W8 1500; & $cpu 'maximizada'; $np | Stop-Process -Force -ea 0; W8 1200
& $dere 1200 600; & $que 'tras maximizada'; [X.K]::Tap(27); W8 400
# --- el reloj grande no se corre al cambiar de tamaño
& $conf "escritorio_widgets = profundidad 696 72, clima 40 480`nescritorio_tamano = 1"; W8 3500; $reloj = { param($n) & $log "esc: reloj $n | $([Q]::Vis('DockitoEscritorio')) | $((Select-String -Path "$cfg\config.ini" '^escritorio_(widgets|tamano)').Line -join ' ; ')" }
& $reloj 'al 100 %'; [T]::Save('e-30reloj')
PonAj 3; & $at 681 38 900; $r = & $rect 'DockitoAjustes'; [void][T]::MoveWindow((& $win), 30, 390, 760, 620, $true); W8 700
foreach ($x in 641, 480, 540) { & $at $x 544 1800; & $reloj "clic en $x"; [T]::Save("e-31x$x") }
$r = & $rect 'DockitoAjustes'; [T]::Move($r.L + 540, $r.T + 544); W8 200; [G]::Down(); foreach ($x in 560, 600, 641) { [T]::Move($r.L + $x, $r.T + 544); W8 700; & $reloj "arrastrando $x" }; [G]::Up(); W8 1500; & $reloj 'soltado'
& $at 540 544 1500; & $cierraV 'DockitoAjustes'; W8 600
# --- el logo en el botón de Inicio
& $conf 'inicio_dibujo = dockito'; W8 2500; PonAj 6; & $at 681 38 900; [T]::Save('e-32inicio'); & $at 475 38 100; & $cierraV 'DockitoAjustes'; W8 500
# --- el estilo, página por página
& $conf; W8 2000; PonAj; & $at 55 56 900; & $at 100 543 1200; [T]::Save('e-33colores'); & $at 571 38 900; [T]::Save('e-34detalles'); & $at 630 244 900; & $que 'letras'; [T]::Save('e-35letras'); [X.K]::Tap(27); W8 500
& $at 681 38 900; [T]::Save('e-36cristal'); & $at 461 38 700; & $at 693 158 2500; [T]::Save('e-37tema'); [X.K]::Tap(27); W8 900; $dl = [T]::FindWindow('#32770', 'Dockito'); & $log "esc: pregunta por carpetas $($dl -ne $z)"; if ($dl -ne $z) { [void][T]::PostMessage($dl, 0x10, $z, $z); W8 700 }; [T]::Save('e-38tema'); & $cierraV 'DockitoAjustes'; W8 600
$tema = { param($n) $q = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'; $c = Get-ItemProperty 'HKCU:\Control Panel\Cursors'; $w = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\DWM'; & $log "esc: tema $n | claro $($q.AppsUseLightTheme)/$($q.SystemUsesLightTheme) puntero '$($c.Arrow)' bordes $($w.ColorPrevalence) acento $('{0:x}' -f $w.AccentColor) realce '$((Get-ItemProperty 'HKCU:\Control Panel\Colors').Hilight)' sonido '$((Get-ItemProperty 'HKCU:\AppEvents\Schemes\Apps\.Default\.Default\.Current' -ea 0).'(default)')' letra $([Q]::Font())" }
& $conf; W8 2500; & $tema 'antes'
& $conf "tema_windows = si`nletra_windows = Trebuchet MS"; W8 6000; & $tema 'puesto'; [T]::Save('e-40tema')
Start-Process explorer 'shell:ControlPanelFolder'; W8 3500; [T]::Save('e-41panel'); (New-Object -ComObject Shell.Application).Windows() | % { $_.Quit() }; W8 800
& $conf "tema = claro`ntema_windows = si`npunteros = blanco"; W8 6000; & $tema 'claro'; [T]::Save('e-42claro')
& $conf 'punteros = blanco'; W8 6000; & $tema 'quitado, puntero propio'
& $conf; W8 6000; & $tema 'sin nada'; & $iconos 'tras el tema'
}


$g.StandardInput.Write('q'); $g.StandardInput.Flush(); [void]$g.WaitForExit(20000)
[IO.File]::WriteAllText("$pwd\out\pasos.txt", [G]::L.ToString()); & $log "clips $($script:hechos)"
Get-ChildItem out\g*.mkv | % { & $log "$($_.Name) $([int]($_.Length/1MB)) MB" }
Remove-Item "$cfg\cancion.txt","$cfg\redes.txt" -ea 0
