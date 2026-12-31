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
$tab = { param($i) & $at 100 ([int](90.5 + 29 * $i)) }
$shot = { param($n) [T]::Move(5, 500); Start-Sleep -Milliseconds 350; [T]::Save($n) }
$mem = { param($n) $p.Refresh(); & $log "$n : vivo $(-not $p.HasExited), privada $([int]($p.PrivateMemorySize64/1MB)) MB, $([X.K]::Fg())" }
$cierra = { [void][T]::PostMessage((& $win), 0x10, $z, $z); Start-Sleep -Milliseconds 600 }
1..36 | % { "x" > "$([Environment]::GetFolderPath('Desktop'))\doc$('{0:d2}' -f $_).txt" }; Start-Sleep 3
$hd = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel'; New-Item $hd -Force | Out-Null
foreach ($g in '{20D04FE0-3AEA-1069-A2D8-08002B30309D}','{59031a47-3f72-44a7-89c5-5595fe6b30ee}','{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}','{645FF040-5081-101B-9F08-00AA002F954E}') { Set-ItemProperty $hd $g 0 -Type DWord }
mkdir "$([Environment]::GetFolderPath('Desktop'))\Mi carpeta" -Force | Out-Null
Add-Type -MemberDefinition '[DllImport("shell32.dll")] public static extern void SHChangeNotify(int e,uint f,IntPtr a,IntPtr b);' -Name S2 -Namespace X; [X.S2]::SHChangeNotify(0x8000000,0,[IntPtr]::Zero,[IntPtr]::Zero); Start-Sleep 3
Add-Content "$cfg\config.ini" 'novedades = 0.52.0'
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
& $conf "novedades = 0.52.0"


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
$conf = { param($t = '') Set-Content "$cfg\config.ini" ("$base`ntema = oscuro`nnovedades = 0.52.0`nfinder_listo = no`nidioma = $(L 'es' 'en')`n" + $t) -Encoding utf8; Start-Sleep 2 }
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
function Aj([int]$i) { $r = & $rect 'DockitoAjustes'; Go ($r.L + 100) ($r.T + 90 + [int](29 * $i)); Cl 700 }
function En([int]$x, [int]$y, [int]$ms = 700) { $r = & $rect 'DockitoAjustes'; Go ($r.L + $x) ($r.T + $y); Cl $ms }
function Rel($c, [int]$x, [int]$y, [int]$ms = 0) { $r = & $rect $c; Go ($r.L + $x) ($r.T + $y) $ms }
function Fin($carpeta = $docs) { Start-Process explorer $carpeta; foreach ($n in 1..50) { W8 100; if (& $hay 'DockitoFinder') { break } }; W8 1300; $h = & $win 'DockitoFinder'; [void][T]::MoveWindow($h, 440, 170, 1040, 660, $true); W8 500 }
function Ar([int]$i) { $r = & $rect 'DockitoFinder'; Go ($r.L + 250 + 83 * $i) ($r.T + 98) }
function PonAj([int]$i = 0) { Eng; W8 1500; if ($i) { & $tab $i; W8 400 } }
function Mini($n) { [T]::Save("s-$n") }
function Eng { [void][T]::PostMessage([T]::FindWindow('Dockito', 'Dockito'), 0x8002, $z, $z) }
function Ajustes { Eng; W8 1300 }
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

# ---------- 0.52.0: Windows base y memoria ----------
Add-Type -Namespace B -Name W -MemberDefinition @'
delegate bool E(IntPtr h, IntPtr l);
[DllImport("user32.dll")] static extern bool EnumWindows(E e, IntPtr l);
[DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
[DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
[DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, System.Text.StringBuilder s, int n);
[DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr p, IntPtr a, string c, string t);
[DllImport("user32.dll")] static extern int SendMessage(IntPtr h, int m, IntPtr w, IntPtr l);
[DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint a, bool i, uint p);
[DllImport("kernel32.dll")] static extern IntPtr VirtualAllocEx(IntPtr h, IntPtr a, IntPtr n, uint t, uint p);
[DllImport("kernel32.dll")] static extern bool ReadProcessMemory(IntPtr h, IntPtr a, int[] b, IntPtr n, out IntPtr r);
[DllImport("user32.dll")] static extern bool GetLayeredWindowAttributes(IntPtr h, IntPtr k, out byte a, IntPtr f);
[DllImport("user32.dll")] static extern int GetWindowLong(IntPtr h, int i);
public static string Seen(uint pid){ string o=""; EnumWindows((h,l)=>{ uint p; GetWindowThreadProcessId(h,out p); if(p==pid && IsWindowVisible(h)){ var s=new System.Text.StringBuilder(80); GetClassName(h,s,80); o+=s+" "; } return true; },IntPtr.Zero); return o; }
public static string Bar(){ var h=FindWindowEx(IntPtr.Zero,IntPtr.Zero,"Shell_TrayWnd",null); byte a=255; bool l=(GetWindowLong(h,-20)&0x80000)!=0; if(l) GetLayeredWindowAttributes(h,IntPtr.Zero,out a,IntPtr.Zero); return IsWindowVisible(h)+" alfa "+a+" fantasma "+((GetWindowLong(h,-20)&0x20)!=0); }
public static string Icons(){
  IntPtr v=IntPtr.Zero; EnumWindows((h,l)=>{ var d=FindWindowEx(h,IntPtr.Zero,"SHELLDLL_DefView",null); if(d!=IntPtr.Zero) v=FindWindowEx(d,IntPtr.Zero,"SysListView32",null); return true; },IntPtr.Zero);
  int n=SendMessage(v,0x1004,IntPtr.Zero,IntPtr.Zero); uint p; GetWindowThreadProcessId(v,out p); var pr=OpenProcess(0x38,false,p); var m=VirtualAllocEx(pr,IntPtr.Zero,(IntPtr)8,0x3000,4); string o=n+":";
  for(int i=0;i<n;i++){ SendMessage(v,0x1010,(IntPtr)i,m); var b=new int[2]; IntPtr r; ReadProcessMemory(pr,m,b,(IntPtr)8,out r); o+=b[0]+","+b[1]+" "; } return o; }
'@
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
namespace B { public static class N {
[StructLayout(LayoutKind.Sequential)] struct I { public int cb; public IntPtr h; public uint id; public Guid g; }
[StructLayout(LayoutKind.Sequential)] struct R { public int a,b,c,d; }
[DllImport("shell32.dll")] static extern int Shell_NotifyIconGetRect(ref I i, out R r);
[DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr FindWindow(string c, string t);
public static string Has(){ var i=new I(); i.cb=Marshal.SizeOf(typeof(I)); i.h=FindWindow("Dockito","Dockito"); i.id=2; R r; int hr=Shell_NotifyIconGetRect(ref i, out r); i.id=99; R q; return "hr "+hr+" en "+r.a+","+r.b+" (uno que no existe: hr "+Shell_NotifyIconGetRect(ref i, out q)+")"; } } }
'@
Remove-Item $cfg\cancion.txt -ea 0
$mac = "barra_superior = completa`nocultar_barra_windows = si`nescritorio = si`nmenu = si`nmenu_tecla = si`npanel = si`navisos = arriba`nvolumen = si`nfinder = si`nconfiguracion = si`ncambiar_apps = si`norganizador = si`nventanas = si`nsemaforo = si`nindicadores = si`nclic_escritorio = si`nmascotas = buho,gato`nescritorio_widgets = reloj 40 60`nwidgets = calendario,sistema`ntema_windows = si`nreservar_espacio = si"
$celdas = { $x_ = ([B.W]::Icons() -split ':')[1].Trim() -split ' '; $ys = @($x_ | % { [int]($_ -split ',')[1] } | sort -Unique); ($x_ | % { $q_ = $_ -split ','; "$($q_[0])/$([array]::IndexOf($ys, [int]$q_[1]))" }) -join ' ' }
$mira = { param($n) & $log "base $n ventanas: $([B.W]::Seen($p.Id))"; & $log "base $n barra: $([B.W]::Bar()) area $([Windows.Forms.SystemInformation]::WorkingArea)" }
$ini = { Get-Content $cfg\config.ini -Encoding utf8 }
$ciclos = { $s_ = 0.0; Get-Process dockito | % { [uint64]$c_ = 0; [void][X.Q]::QueryProcessCycleTime($_.Handle, [ref]$c_); $s_ += $c_ }; $s_ }
Add-Type -Namespace X -Name Q -MemberDefinition '[DllImport("kernel32.dll")] public static extern bool QueryProcessCycleTime(IntPtr h, out ulong c);'
$mhz = (Get-CimInstance Win32_Processor | select -First 1).MaxClockSpeed
$gasta = { param($n) W8 2500; $a = & $ciclos; $t = [Diagnostics.Stopwatch]::StartNew(); W8 8000; $b_ = & $ciclos; & $log ("base cpu {0}: {1:n2} % de un nucleo, {2:n1} MB, {3} procesos" -f $n, (100 * ($b_ - $a) / ($t.ElapsedMilliseconds * 1000.0 * $mhz)), ((Get-Process dockito | measure PrivateMemorySize64 -Sum).Sum / 1MB), @(Get-Process dockito).Count) }
$menu_ = { param($m) [void][T]::PostMessage([T]::FindWindow('Dockito', 'Dockito'), 0x800F, $z, [IntPtr]$m) }

# Apps de mentira: gastan memoria, con o sin ventana.
$pw = "$env:WINDIR\System32\WindowsPowerShell\v1.0\powershell.exe"
$app = { param($dir, $mb, $ver) mkdir $dir -Force | Out-Null; $e = "$dir\$(Split-Path $dir -Leaf).exe"; Copy-Item $pw $e -ea 0
  $c = "`$a = New-Object byte[] ($mb * 1MB); for (`$i = 0; `$i -lt `$a.Length; `$i += 4096) { `$a[`$i] = 1 + `$i % 250 }; "
  if ($ver) { $c += "Add-Type -A System.Windows.Forms; `$f = New-Object Windows.Forms.Form; `$f.Text = '$ver'; `$f.StartPosition = 'Manual'; `$f.SetBounds(300, 200, 700, 420); [void]`$f.ShowDialog()" } else { $c += 'Start-Sleep 600' }
  Start-Process $e -ArgumentList '-NoProfile', '-EncodedCommand', ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($c))) -WindowStyle $(if ($ver) { 'Normal' } else { 'Hidden' }) -PassThru }
$ws = { param($q) $q.Refresh(); if ($q.HasExited) { 'cerrada' } else { "$([int]($q.WorkingSet64 / 1MB)) MB" } }
$libre = { "$([int]((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory / 1024)) MB libres" }


Add-Type -Namespace B -Name M -MemberDefinition '[DllImport("ntdll.dll")] static extern int NtQuerySystemInformation(int c, IntPtr[] b, int n, out int r); public static string Lists(){ var b=new IntPtr[22]; int r; int s=NtQuerySystemInformation(80,b,176,out r); long k=0; for(int i=5;i<13;i++) k+=(long)b[i]; return "cache "+(k*4096>>20)+" MB, por guardar "+((long)b[2]*4096>>20)+" MB, vacia "+(((long)b[0]+(long)b[1])*4096>>20)+" MB (0x"+s.ToString("x")+")"; }'
$uso = { $o = Get-CimInstance Win32_OperatingSystem; "en uso $([int](($o.TotalVisibleMemorySize - $o.FreePhysicalMemory) / 1024)) MB, $([B.M]::Lists()), $((Get-Process).Count) procesos" }
$pf = 'C:\Program Files\Dockito'
$tarea = { $i = Get-ScheduledTaskInfo -TaskName 'Dockito memoria' -ea 0; "existe $([bool]$i) ultima $($i.LastRunTime) resultado $($i.LastTaskResult) ; carpeta: $((Get-ChildItem $pf -ea 0 | % { "$($_.Name) $($_.Length)" }) -join ', ')" }
$srv = { ('DiagTrack','MapsBroker','WMPNetworkSvc','RetailDemo','SEMgrSvc','WalletService','PcaSvc','TrkWks','XblAuthManager','XblGameSave','XboxNetApiSvc','Spooler' | % { $k = Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Services\$_" -ea 0; "$_=$($k.Start)/$($k.DelayedAutostart)/$((Get-Service $_ -ea 0).Status)" }) -join ' ' }
$val = { ('SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot|TurnOffWindowsCopilot','SOFTWARE\Policies\Microsoft\Windows\WindowsAI|DisableAIDataAnalysis','SOFTWARE\Policies\Microsoft\Windows\Windows Search|EnableDynamicContentInWSB','SOFTWARE\Policies\Microsoft\Windows\System|EnableMmx','SYSTEM\CurrentControlSet\Control|SvcHostSplitThresholdInKB','SOFTWARE\Policies\Microsoft\Dsh|AllowNewsAndInterests' | % { $a, $b = $_ -split '\|'; "$b=$((Get-ItemProperty "HKLM:\$a" -ea 0).$b)" }) -join ' ' }
$rueda = { param($n) $r = & $rect 'DockitoAjustes'; Go ($r.L + 450) ($r.T + 300) 400; 1..4 | % { [G]::Wheel($n); W8 250 }; W8 500 }

if ([int]$env:PARTE -eq 0) {
  $solo = @('14.5'); $script:turno = -1
  Clip '14.5' { Cam 960 540 1280; Ajustes; MiPC; En 100 546 900; En 621 38 1600; W8 1800; Mini 'lig-clip'; & $rueda -360; W8 1800; Mini 'lig-clip2'; En 666 444 900; W8 9000; Mini 'lig-clip3'; W8 1200 } '' { W8 500 }
  & $cierraV 'DockitoAjustes'
}
if ([int]$env:PARTE -eq 1) {
  # Windows ligero: lo de siempre, lo demás, y todo de vuelta.
  $s0 = & $srv; $v0 = & $val; & $log "lig antes: $s0"; & $log "lig antes: $v0"; & $log "lig antes: $(& $uso)"
  Ajustes; MiPC; En 100 546 900; En 621 38 1500; W8 2500; [T]::Save('lig-1'); & $rueda -360; [T]::Save('lig-2abajo')
  En 666 444 600; W8 12000; [T]::Save('lig-3aligerado'); & $log "lig aligerado: $(& $srv)"; & $log "lig aligerado: $(& $val)"; & $log "lig aligerado: $(& $uso)"
  & $rueda -360; foreach ($y_ in $(if (Get-Service XblAuthManager -ea 0) { 394, 346, 298 } else { 394, 346 })) { En 699 $y_ 500 }; W8 600; [T]::Save('lig-5marcado'); En 666 444 600; W8 9000; [T]::Save('lig-6todo'); & $log "lig todo: $(& $srv)"; & $log "lig todo: $(& $val)"; & $log "lig anotado: $((Get-Content $cfg\ligero.txt -ea 0) -join ' ')"
  En 681 444 600; W8 12000; [T]::Save('lig-7vuelta'); $s1 = & $srv; $v1 = & $val; & $log "lig vuelta: $s1"; & $log "lig vuelta: $v1"
  $q_ = { param($t) (($t -split ' ') | % { $_ -replace '/[A-Za-z]*$', '' }) -join ' ' }
  & $log "lig arranques iguales: $((& $q_ $s0) -eq (& $q_ $s1)) valores iguales: $($v0 -eq $v1) anotado queda: $(Test-Path $cfg\ligero.txt)"; & $cierraV 'DockitoAjustes'
}
if ([int]$env:PARTE -eq 2) {
  # Caché de verdad: leer archivos grandes.
  $lee = { Get-ChildItem C:\Windows\System32\*.dll -ea 0 | sort Length -desc | select -First 900 | % { try { $f = [IO.File]::OpenRead($_.FullName); $f.CopyTo([IO.Stream]::Null, 1048576); $f.Close() } catch {} } }
  $solo = @('14.6', '14.7'); $script:turno = 1
  $uno = & $app 'C:\Program Files\Uno' 500; $dos = & $app 'C:\Program Files\Dos' 700; $tres = & $app 'C:\Program Files\Tres' 300 'Tres'; W8 9000
  Clip '14.6' { Cam 960 540 1280; Ajustes; MiPC; En 100 546 900; En 707 38 1200; W8 2200; Mini 'ram-pagina'; En 699 322 900; W8 600; En 675 140 300; W8 5500; Mini 'ram-libre'; En 699 188 900; W8 1600 } '' { W8 500 }
  & $cierraV 'DockitoAjustes'; $uno, $dos, $tres | ? { -not $_.HasExited } | Stop-Process -Force; & $conf; W8 1500
  & $lee; & $log "fondo antes de activar: $(& $uso)"; $script:turno = 1
  Clip '14.7' { Cam 960 540 1280; Ajustes; MiPC; En 100 546 900; En 707 38 1200; W8 1800; En 699 236 900; W8 5000; Mini 'fondo-puesto'; En 675 140 900; W8 13000; Mini 'fondo-libre'; W8 1500 } '' { W8 500 }
  [T]::Save('fondo-1'); & $log "fondo tras el clip: $(& $uso)"; & $log "fondo tarea: $(& $tarea)"; & $log "fondo permisos: $((icacls $pf) -join ' ')"
  $sv_ = New-Object -ComObject Schedule.Service; $sv_.Connect(); & $log "fondo sddl: $($sv_.GetFolder('\').GetTask('Dockito memoria').GetSecurityDescriptor(4))"
  & $cierraV 'DockitoAjustes'
  # Sin permisos de administrador también se puede pedir.
  $a_ = (Get-ScheduledTaskInfo -TaskName 'Dockito memoria' -ea 0).LastRunTime; W8 2500; & $lee; $m0 = & $uso
  Set-Content "$env:TEMP\pide.cmd" "whoami /groups > `"$env:TEMP\quien.txt`"`r`nschtasks /run /tn `"Dockito memoria`" > `"$env:TEMP\pide.txt`" 2>&1"
  Set-Content "$env:TEMP\ver.ps1" @'
Add-Type -Namespace B -Name M -MemberDefinition '[DllImport("ntdll.dll")] public static extern int NtQuerySystemInformation(int c, IntPtr[] b, int n, out int r);'
$b = New-Object IntPtr[] 22; $r = 0; $s = [B.M]::NtQuerySystemInformation(80, $b, 176, [ref]$r)
"estado $s paginas $($b[5..12] -join ',')" | Set-Content "$env:TEMP\ver.txt"
'@
  Add-Content "$env:TEMP\pide.cmd" "powershell -NoProfile -ExecutionPolicy Bypass -File `"$env:TEMP\ver.ps1`""
  runas /trustlevel:0x20000 "$env:TEMP\pide.cmd" | Out-Null; W8 12000; & $log "fondo cache sin administrador: $(Get-Content $env:TEMP\ver.txt -ea 0)"
  & $log "fondo sin administrador: $((Get-Content $env:TEMP\pide.txt -ea 0) -join ' ') ; corrio otra vez $((Get-ScheduledTaskInfo -TaskName 'Dockito memoria' -ea 0).LastRunTime -gt $a_) ; grupo: $((Get-Content $env:TEMP\quien.txt -ea 0 | sls 'S-1-5-32-544|S-1-5-4 ') -join ' ')"; & $log "fondo sin administrador: antes $m0 ; despues $(& $uso)"
  # Con un juego: no se toca, y lo demás sigue vivo.
  $dos = & $app 'C:\Program Files\Dos' 700; W8 5000; & $conf 'ram_juegos = si'; W8 1500; & $lee; & $log "fondo juego antes: dos $(& $ws $dos), $(& $uso)"
  $jue = & $app 'C:\steamapps\common\Juego' 400 'Juego'; W8 9000; $jue.Refresh(); [void][T]::SetForegroundWindow($jue.MainWindowHandle); W8 12000
  & $log "fondo juego despues: dos $(& $ws $dos), juego $(& $ws $jue), $(& $uso)"; & $log "fondo todo vivo: explorer $([bool](Get-Process explorer -ea 0)) dockito $(-not $p.HasExited) dos $(-not $dos.HasExited) juego responde $($jue.Responding) antivirus $((Get-Service WinDefend -ea 0).Status)"
  $jue, $dos | ? { -not $_.HasExited } | Stop-Process -Force; W8 1500; & $conf; W8 1500
  $t_ = [Diagnostics.Stopwatch]::StartNew(); Start-Process "$pf\dockito-memoria.exe" '--memoria' -Wait; & $log "fondo tarda $($t_.ElapsedMilliseconds) ms"
  Ajustes; MiPC; En 100 546 900; En 707 38 1200; W8 800; En 699 236 900; W8 5000; [T]::Save('fondo-2quitado'); & $log "fondo quitado: $(& $tarea) carpeta queda $(Test-Path $pf)"; & $cierraV 'DockitoAjustes'
  # Desinstalar con la limpieza puesta: no queda nada.
  Ajustes; MiPC; En 100 546 900; En 707 38 1200; W8 800; En 699 236 900; W8 5000; & $log "desinstalar antes: $(& $tarea)"; & $cierraV 'DockitoAjustes'
  & $conf 'novedades = 0.52.0'; W8 3000; [T]::Save('b53-boletin'); & $conf; PonAj 15; W8 700; & $tab 15; W8 700; En 450 585 900; [T]::Save('b53-manual'); & $cierraV 'DockitoAjustes'
  $q_ = Start-Process (Get-Process dockito | select -First 1).Path '--desinstalar' -PassThru; W8 3000; [T]::Save('des-1'); [X.K]::Tap(13); W8 9000; [T]::Save('des-2'); [X.K]::Tap(13); W8 3000; & $log "desinstalar despues: $(& $tarea) carpeta queda $(Test-Path $pf) termino $($q_.HasExited)"
}


$g.StandardInput.Write('q'); $g.StandardInput.Flush(); [void]$g.WaitForExit(20000)
[IO.File]::WriteAllText("$pwd\out\pasos.txt", [G]::L.ToString()); & $log "clips $($script:hechos)"
Get-ChildItem out\g*.mkv | % { & $log "$($_.Name) $([int]($_.Length/1MB)) MB" }
Remove-Item "$cfg\cancion.txt","$cfg\redes.txt" -ea 0
