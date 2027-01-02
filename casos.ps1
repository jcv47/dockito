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
Add-Content "$cfg\config.ini" 'novedades = 0.59.0'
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
& $conf "novedades = 0.59.0"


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
$conf = { param($t = '') Set-Content "$cfg\config.ini" ("$base`ntema = oscuro`nnovedades = 0.59.0`nfinder_listo = no`nidioma = $(L 'es' 'en')`n" + $t) -Encoding utf8; Start-Sleep 2 }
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

# ---------- rama cinco-funciones-isla ----------
Add-Type -Namespace X -Name Q -MemberDefinition '[DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr h,int i); [DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint a,int b,IntPtr c,uint d); [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h); [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);'
$lejos = { [T]::Move(960, 620); W8 900 }
# Ancho de lo negro de la isla en la fila 14.
$ancho = { $b_ = New-Object Drawing.Bitmap 760, 1; $g_ = [Drawing.Graphics]::FromImage($b_); $g_.CopyFromScreen(580, 14, 0, 0, $b_.Size); $m_ = -1; $n_ = -1; for ($i_ = 0; $i_ -lt 760; $i_++) { $p_ = $b_.GetPixel($i_, 0); if ($p_.R + $p_.G + $p_.B -lt 12) { if ($m_ -lt 0) { $m_ = $i_ }; $n_ = $i_ } }; $g_.Dispose(); $b_.Dispose(); if ($m_ -lt 0) { 0 } else { $n_ - $m_ + 1 } }
$serie = { param($n_, $ms_ = 1500) $s_ = [Diagnostics.Stopwatch]::StartNew(); $v_ = @(); while ($s_.ElapsedMilliseconds -lt $ms_) { $v_ += "$($s_.ElapsedMilliseconds):$(& $ancho)"; W8 15 }; & $log "ri ancho $n_ $($v_ -join ' ')" }
$cpu = { param($n_) $c0 = (Get-Process dockito | measure CPU -Sum).Sum; W8 6000; & $log ("ri cpu {0}: {1:n0} ms en 6 s, {2:n0} MB" -f $n_, (1000 * ((Get-Process dockito | measure CPU -Sum).Sum - $c0)), ((Get-Process dockito | measure PrivateMemorySize64 -Sum).Sum / 1MB)) }
$sin = { Remove-Item "$cfg\cancion.txt", "$cfg\letra.txt", "$cfg\golpe.txt", "$cfg\pausa.txt" -ea 0; W8 1800 }
$con = { Set-Content "$cfg\cancion.txt" x }
$dep = { param($q_) & $log "ri depura: $((Get-Content $cfg\depura.txt -ea 0 | ? { $_ -match $q_ }) -join ' / ')" }
$app = { param($exe_, $t_) Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -OutputType WindowsApplication -OutputAssembly $exe_ -TypeDefinition ('using System.Windows.Forms; static class P { [System.STAThread] static void Main() { var f = new Form { Text = "' + $t_ + '", Width = 700, Height = 420, StartPosition = FormStartPosition.Manual, Left = 600, Top = 300 }; Application.Run(f); } }') }

if ([int]$env:PARTE -eq 0) {
  & $sin; & $conf 'isla = si'; & $lejos; & $log "ri reposo $(& $ancho)"; [T]::Save('p-01reposo'); & $cpu 'isla en reposo'
  [T]::Move(960, 2); W8 1400; [T]::Save('p-02abre'); & $lejos; & $log "ri tras abrir $(& $ancho)"
  & $con; & $serie 'llega musica' 2200; [T]::Save('p-03musica'); & $cpu 'isla con musica'
  Set-Content "$cfg\pausa.txt" x; & $serie 'pausa' 2200; [T]::Save('p-04pausa'); Remove-Item "$cfg\pausa.txt"; & $serie 'sigue' 1200; & $sin
  $ck = 'HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\webcam\Microsoft.WindowsCamera_8wekyb3d8bbwe'
  [Microsoft.Win32.Registry]::SetValue($ck, 'LastUsedTimeStart', [long](Get-Date).ToFileTime(), 'QWord'); [Microsoft.Win32.Registry]::SetValue($ck, 'LastUsedTimeStop', [long]0, 'QWord'); W8 2500; [T]::Save('p-05camara'); [Microsoft.Win32.Registry]::SetValue($ck, 'LastUsedTimeStop', [long](Get-Date).ToFileTime(), 'QWord'); W8 1800
  $bj = "$env:USERPROFILE\Downloads"; [IO.File]::WriteAllBytes("$bj\x.pdf.crdownload", (New-Object byte[] 200000)); W8 1500; [IO.File]::WriteAllBytes("$bj\x.pdf.crdownload", (New-Object byte[] 900000)); W8 1500; [T]::Save('p-06baja'); & $log "ri bajando $(& $ancho)"; Move-Item "$bj\x.pdf.crdownload" "$bj\x.pdf" -Force; W8 1200; [T]::Save('p-07bajo'); W8 8000; & $log "ri tras bajar $(& $ancho)"
  Isla 4; Go 1023 84 200; Cl 700; & $lejos; [T]::Save('p-08tiempo'); & $log "ri temporizador $(& $ancho)"; W8 62000; [T]::Save('p-09suena'); W8 9000; & $log "ri tras temporizador $(& $ancho)"; [T]::Save('p-10vuelve')
  & $conf; & $lejos; & $log "ri notch de siempre $(& $ancho)"; [T]::Save('p-11notch'); & $con; W8 1800; & $log "ri notch con musica $(& $ancho)"; [T]::Save('p-12notchmusica'); & $cpu 'notch con musica'
}
if ([int]$env:PARTE -eq 1) {
  & $conf 'isla = si'; PonAj 10; foreach ($i in 1, 2) { En (411, 520, 618)[$i] 37 900; [T]::Save("a-1elementos$i") }; & $tab 9; W8 900; [T]::Save('a-2modos'); & $cierraV 'DockitoAjustes'; W8 500
  # Modos
  $w = "$env:TEMP\WINWORD.EXE"; $st = "$env:TEMP\steam.exe"; & $app $w 'Word'; & $app $st 'Steam'
  $modo = { param($n_) & $log "ri modo $n_ : $((Get-Content $cfg\config.ini | ? { $_ -match '^modo =' }) -join '')" }
  & $sin; & $conf "isla = si`nmodos_auto = si"; W8 2500; & $modo 'al empezar'
  $pw = Start-Process $w -PassThru; W8 3200; & $modo 'abre Word'; [T]::Save('a-3word'); W8 4000
  $ps = Start-Process $st -PassThru; W8 4500; & $modo 'abre Steam'; [T]::Save('a-4steam'); Stop-Process $ps; W8 4500; & $modo 'cierra Steam'; Stop-Process $pw; W8 4500; & $modo 'cierra Word'
  $pw = Start-Process $w -PassThru; W8 4500; $t_ = (Get-Content "$cfg\config.ini") -replace '^modo = .*', 'modo = stream'; Set-Content "$cfg\config.ini" $t_ -Encoding utf8; W8 3000; & $modo 'a mano'; Stop-Process $pw; W8 4500; & $modo 'cierra Word tras cambio a mano'
  Set-Content "$cfg\reloj.txt" (20820 * 1440 + 1319); W8 4500; & $modo '21:59'; Set-Content "$cfg\reloj.txt" (20820 * 1440 + 1320); W8 4500; & $modo '22:00'; Remove-Item "$cfg\reloj.txt"
  # Tu semana
  $caps = "$([Environment]::GetFolderPath('MyPictures'))\Screenshots"; & $conf "isla = si`nresumen_semanal = no"; W8 2500
  $ch = "$env:ProgramFiles\Google\Chrome\Application\chrome.exe"; $ls = @(); $k = 0; foreach ($d_ in 20815..20821) { $k++; $ls += "$d_ $(3000 + 1700 * ($k % 4)) $ch"; $ls += "$d_ $(1200 * $k) $env:WINDIR\System32\notepad.exe"; $ls += "$d_ 2400 $env:ProgramFiles\Mozilla Firefox\firefox.exe"; $ls += "$d_ 900 $env:WINDIR\System32\mspaint.exe"; $ls += "$d_ 700 $env:WINDIR\explorer.exe"; $ls += "$d_ 100 $env:WINDIR\System32\cmd.exe" }
  [IO.File]::WriteAllLines("$cfg\uso.txt", $ls); & $conf 'isla = si'; W8 2500; Set-Content "$cfg\reloj.txt" (20821 * 1440 + 1079); W8 3000; & $log "ri semana 17:59: $(@(Get-ChildItem $caps -Filter '*Dockito*' -ea 0).Count)"
  Set-Content "$cfg\reloj.txt" (20821 * 1440 + 1080); foreach ($i in 1..6) { W8 700; [T]::Save("s-semana$i") }; $f_ = @(Get-ChildItem $caps -Filter '*Dockito*' -ea 0); & $log "ri semana 18:00: $($f_.Count) $($f_.Name) $((Get-Content $cfg\config.ini | ? { $_ -match 'resumen' }) -join ', ')"
  if ($f_) { Copy-Item $f_[0].FullName "out\z-tarjeta.png"; Remove-Item $f_[0].FullName }; [T]::Move(960, 30); W8 700; [T]::Click(); W8 4000; [T]::Save('s-abierta'); & $log "ri tocar el aviso: $([X.K]::Fg())"
  Set-Content "$cfg\reloj.txt" (20821 * 1440 + 1085); W8 4000; & $log "ri semana repetida: $(@(Get-ChildItem $caps -Filter '*Dockito*' -ea 0).Count)"
  & $conf "isla = no`nresumen_visto = 0"; W8 2000; Set-Content "$cfg\reloj.txt" (20821 * 1440 + 1090); W8 4500; [T]::Save('s-globo'); $f_ = @(Get-ChildItem $caps -Filter '*Dockito*' -ea 0); & $log "ri semana sin isla: $($f_.Count)"; $f_ | Remove-Item; Remove-Item "$cfg\reloj.txt"
  # Escala 150 y 200
  foreach ($e in 2, 4) { & $conf 'isla = si'; [void][X.Q]::SystemParametersInfo(0x9F, $e, $z, 1); W8 5000; $v = [X.Q]::SetThreadDpiAwarenessContext([IntPtr](-4)); & $log "ri escala $e : $([X.Q]::GetDpiForWindow([T]::FindWindow('Dockito', 'Dockito')))"; [T]::Save("e-$e-reposo"); & $con; W8 2000; [T]::Save("e-$e-musica"); & $sin }
  [void][X.Q]::SystemParametersInfo(0x9F, 0, $z, 1); W8 3000
}
if ([int]$env:PARTE -eq 2) {
  # Latido
  $anillo = { "$(& $hay 'DockitoLatido')" }
  & $con; & $conf 'isla = si'; & $lejos; & $cpu 'musica sin latido'; Set-Content "$cfg\golpe.txt" x; & $conf "isla = si`nlatido = si"; & $lejos; & $log "ri latido, borde: $(& $anillo)"; foreach ($i in 1..8) { [T]::Save("l-1abajo$i"); W8 40 }; & $cpu 'con latido'
  $r = & $rect 'DockitoLatido'; $q = @{}; foreach ($y_ in $r.T..($r.B - 1)) { $a_ = [T]::At(960, $y_); $q[$a_] = 1 + $q[$a_] }; & $log "ri bajo el mouse en el dock: $(($q.GetEnumerator() | % { "$($_.Key) $($_.Value)" }) -join ', ')"
  Set-Content "$cfg\pausa.txt" x; W8 2500; & $log "ri en pausa, borde: $(& $anillo)"; Remove-Item "$cfg\pausa.txt"
  foreach ($l in 'izquierda', 'derecha') { & $conf "isla = si`nlatido = si`nposicion = $l"; W8 1500; foreach ($i in 1..4) { [T]::Save("l-2$l$i"); W8 50 } }
  & $conf "isla = si`nlatido = si`nauto_ocultar = si"; & $lejos; W8 2000; foreach ($i in 1..3) { [T]::Save("l-3escondido$i"); W8 50 }; [T]::Move(960, 1079); W8 1500; foreach ($i in 1..3) { [T]::Save("l-4sale$i"); W8 50 }; & $lejos
  & $conf 'latido = si'; W8 1500; foreach ($i in 1..4) { [T]::Save("l-5notch$i"); W8 50 }
  $j = "$env:TEMP\llena.exe"; Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -OutputType WindowsApplication -OutputAssembly $j -TypeDefinition 'using System.Windows.Forms; static class P { [System.STAThread] static void Main() { Application.Run(new Form { Text = "Llena", FormBorderStyle = FormBorderStyle.None, WindowState = FormWindowState.Maximized, TopMost = true, BackColor = System.Drawing.Color.DarkGreen }); } }'
  $pj = Start-Process $j -PassThru; W8 4000; & $log "ri a pantalla completa, borde: $(& $anillo)"; [T]::Save('l-6llena'); Stop-Process $pj; W8 2500; & $log "ri al salir, borde: $(& $anillo)"; & $dep 'altavoces'; Remove-Item "$cfg\golpe.txt"
  # Letras
  $pista = { param($t_) Set-Content "$cfg\letra.txt" $t_ -Encoding ascii }
  & $pista 'Bohemian Rhapsody|Queen|354|50'; & $conf "isla = si`nisla_letras = si"; & $lejos; foreach ($i in 1..30) { W8 500; if ((Get-Content "$cfg\depura.txt" -ea 0) -match '^letras Boh') { & $log "ri letras en $($i * 500) ms"; break } }
  & $dep '^letras'; foreach ($i in 1..8) { W8 900; [T]::Save("t-1verso$i"); & $log "ri verso $i ancho $(& $ancho)" }; & $cpu 'con letras'; & $pista 'Bohemian Rhapsody|Queen|354|200'; W8 900; [T]::Save('t-2salta'); W8 1500; [T]::Save('t-2salta2')
  & $conf 'isla_letras = si'; W8 9000; foreach ($i in 1..3) { [T]::Save("t-3notch$i"); W8 1200 }
  & $pista 'Zzqx no existe 991|Nadie Zzqx|200|20'; W8 14000; [T]::Save('t-4sinletra'); & $pista 'Radio en vivo|Emisora|0|0'; W8 5000; [T]::Save('t-5radio'); & $dep '^letras'; & $sin; & $con
  # Ventana flotante
  Set-Content "$env:TEMP\vivo.html" '<body style="margin:0;background:#123"><h1 id=a style="font:160px sans-serif;color:#fff;text-align:center"></h1><script>setInterval(()=>{a.textContent=Math.floor(performance.now()/100);document.body.style.background="hsl("+performance.now()/20%360+",60%,40%)"},50)</script>'
  & $conf 'isla = si'; Start-Process "$env:ProgramFiles\Google\Chrome\Application\chrome.exe" "--no-first-run --no-default-browser-check --user-data-dir=$env:TEMP\chr --window-position=200,120 --window-size=1000,640 file:///$($env:TEMP -replace '\\', '/')/vivo.html"; W8 7000
  [T]::Move((D 5), 1038); W8 900; [G]::Bt(8, 16, 'r'); W8 1300; [T]::Save('f-1menu'); [X.K]::Tap(0x28); W8 200; [X.K]::Tap(0x28); W8 400; [T]::Save('f-1menub'); [X.K]::Tap(0x0D); W8 2000; & $lejos; [T]::Save('f-2sale')
  $fl = [T]::FindWindow('DockitoFlotante', $null_); $mide = { $r = & $rect 'DockitoFlotante'; "$($r.L),$($r.T) $($r.Rr - $r.L)x$($r.B - $r.T)" }; & $log "ri flotante $(& $hay 'DockitoFlotante') $(& $mide) estilo $('{0:x}' -f [X.Q]::GetWindowLong($fl, -20))"
  $huella = { $r = & $rect 'DockitoFlotante'; $b_ = New-Object Drawing.Bitmap 60, 60; $g_ = [Drawing.Graphics]::FromImage($b_); $g_.CopyFromScreen($r.L + 100, $r.T + 60, 0, 0, $b_.Size); $p_ = $b_.GetPixel(5, 5); $g_.Dispose(); "$($p_.R),$($p_.G),$($p_.B)" }
  & $log "ri viva: $((1..5 | % { & $huella; W8 300 }) -join ' | ')"; & $cpu 'con flotante'
  if (& $hay 'DockitoFlotante') {
    $r = & $rect 'DockitoFlotante'; [T]::Move($r.L + 150, $r.T + 90); W8 300; [T]::Drag(-500, -300); W8 700; & $log "ri arrastrada $(& $mide)"; [T]::Save('f-3arrastra')
    $r = & $rect 'DockitoFlotante'; [T]::Move($r.L + 150, $r.T + 90); W8 300; foreach ($i in 1..4) { [T]::Wheel(120); W8 150 }; W8 400; & $log "ri rueda arriba $(& $mide)"; [T]::Save('f-4grande'); foreach ($i in 1..14) { [T]::Wheel(-120); W8 100 }; W8 400; & $log "ri rueda abajo $(& $mide)"
    Start-Process notepad; W8 2000; & $log "ri delante $([X.K]::Fg())"; $r = & $rect 'DockitoFlotante'; [T]::Move($r.L + 60, $r.T + 40); W8 300; [T]::Click(); W8 60; [T]::Click(); W8 1500; & $log "ri doble clic $([X.K]::Fg())"
    $r = & $rect 'DockitoFlotante'; [T]::Move($r.L + 60, $r.T + 40); W8 300; [G]::Bt(8, 16, 'r'); W8 1200; & $log "ri tras clic derecho, sigue: $(& $hay 'DockitoFlotante')"; [T]::Save('f-5cierra')
    if (-not (& $hay 'DockitoFlotante')) { [T]::Move((D 5), 1038); W8 900; [G]::Bt(8, 16, 'r'); W8 1300; [X.K]::Tap(0x28); W8 200; [X.K]::Tap(0x28); W8 300; [X.K]::Tap(0x0D); W8 1800 }
    & $log "ri otra vez $(& $hay 'DockitoFlotante')"; Get-Process chrome -ea 0 | ? { $_.MainWindowHandle -ne 0 } | % { [void]$_.CloseMainWindow() }; W8 3500; & $log "ri tras cerrar Chrome, sigue: $(& $hay 'DockitoFlotante')"; [T]::Save('f-6fin')
  }
  & $conf 'ventana_flotante = no'; Start-Process notepad; W8 2000; [T]::Move((D 2), 1038); W8 900; [G]::Bt(8, 16, 'r'); W8 1300; [T]::Save('f-7apagada'); [X.K]::Tap(27); Get-Process notepad -ea 0 | Stop-Process
}


$g.StandardInput.Write('q'); $g.StandardInput.Flush(); [void]$g.WaitForExit(20000)
[IO.File]::WriteAllText("$pwd\out\pasos.txt", [G]::L.ToString()); & $log "clips $($script:hechos)"
Get-ChildItem out\g*.mkv | % { & $log "$($_.Name) $([int]($_.Length/1MB)) MB" }
Remove-Item "$cfg\cancion.txt","$cfg\redes.txt" -ea 0
