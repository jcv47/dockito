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
Add-Content "$cfg\config.ini" 'novedades = 0.21.0'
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
$conf = { param($t) Set-Content "$cfg\config.ini" ("app = C:\Windows\explorer.exe`napp = C:\Windows\System32\notepad.exe`ntema = oscuro`n" + $t) -Encoding utf8; Start-Sleep 2 }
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
& $conf "novedades = 0.25.0"

$script:ty = 258
Add-Type -Namespace X -Name Bt -MemberDefinition '[DllImport("user32.dll")] static extern void mouse_event(uint f,uint x,uint y,uint d,IntPtr e); public static void Boton(uint f){ mouse_event(f,0,0,0,IntPtr.Zero); }'
# Bandeja
'hola' | Set-Content "$env:TEMP\carta.txt"; Copy-Item "$env:WINDIR\Web\Wallpaper\Windows\img0.jpg" "$env:TEMP\foto.jpg" -ea 0
[X.Sh]::Suelta([X.Sh]::Isla(), @("$env:TEMP\carta.txt","$env:TEMP\foto.jpg","C:\Windows")); Start-Sleep 1; [T]::Move(960, 150); Start-Sleep 1; & $tab2 2; [T]::Move(815, 90); Start-Sleep -m 600; [T]::Save('n-2')
& $log "bandeja: $((Get-Content "$cfg\bandeja.txt" -ea 0) -join ' ; ')"
# Arrastrar a una ventana que recibe archivos
Set-Content "$env:TEMP\recibe.ps1" "Add-Type -AssemblyName System.Windows.Forms; `$f=New-Object Windows.Forms.Form; `$f.Text='Recibe'; `$f.StartPosition='Manual'; `$f.Left=600; `$f.Top=500; `$f.Width=500; `$f.Height=300; `$f.AllowDrop=`$true; `$f.Add_DragEnter({ `$_.Effect='Copy' }); `$f.Add_DragDrop({ (`$_.Data.GetData('FileDrop')) -join ' ; ' | Set-Content '$env:TEMP\recibido.txt' }); [Windows.Forms.Application]::Run(`$f)"
Start-Process powershell "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$env:TEMP\recibe.ps1`""; Start-Sleep 4
$lleva = { param($x, $y) [T]::Move(960, 10); Start-Sleep 1; [T]::Move($x, $y); Start-Sleep -m 400; [X.Bt]::Boton(2); Start-Sleep -m 200; foreach ($s in 1..20) { [T]::Move([int]($x + (850 - $x) * $s / 20), [int]($y + (650 - $y) * $s / 20)); Start-Sleep -m 40 }; Start-Sleep -m 300; [X.Bt]::Boton(4); Start-Sleep 1; & $log "recibio: $(Get-Content "$env:TEMP\recibido.txt" -ea 0)"; Remove-Item "$env:TEMP\recibido.txt" -ea 0 }
& $lleva 815 90; & $lleva 1040 31; & $log "siguen: $(Test-Path "$env:TEMP\carta.txt")"; & $mem 'bandeja'

# Panel: Windows + N y avisos difíciles
Add-Type -AssemblyName System.Drawing
$im = New-Object Drawing.Bitmap 600,300; $g = [Drawing.Graphics]::FromImage($im); $g.Clear('SeaGreen'); $im.Save("$env:TEMP\grande.png")
$nt = { [X.N]::Core() | ? { [X.N]::One($_) -match 'ShellExperience.*cloak 0' } | % { [X.N]::One($_) } }
$card = { if ((& $win 'DockitoAviso') -ne $z) { $r = & $rect 'DockitoAviso'; "tarjeta $($r.L),$($r.T) $($r.B-$r.T) alto" } else { 'SIN TARJETA' } }
$crudo = { param($n, $x) & $xml "<toast launch=`"hola`"><visual><binding template=`"ToastGeneric`">$($x[0])</binding></visual>$($x[1])</toast>"; Start-Sleep -m 1800; & $log "aviso $n | $(& $card) | $(& $nt)"; [T]::Save("t-$n"); Start-Sleep 6 }
& $conf "novedades = 0.25.0"

Add-Type -Namespace X -Name Wnf -MemberDefinition '[DllImport("ntdll.dll")] static extern int NtQueryWnfStateData(ref ulong n,IntPtr t,IntPtr s,out int c,out int v,ref int z); public static string Q(){ ulong n=0xD83063EA3BF1C75UL; int c,v,z=4; int r=NtQueryWnfStateData(ref n,IntPtr.Zero,IntPtr.Zero,out c,out v,ref z); return r.ToString("x")+" valor "+v; }'
& $log "no molestar: $([X.Wnf]::Q()) | build $((Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').CurrentBuild).$((Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').UBR)"
& $log "ajustes: $(Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings' -ea 0 | Out-String)"
& $log "push: $(Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\PushNotifications' -ea 0 | Out-String)"
& $conf "novedades = 0.25.0`npanel = no"; [X.K]::Down(0x5B); [X.K]::Tap(0x4E); [X.K]::Up(0x5B); Start-Sleep 3; [T]::Save('d-1')
foreach ($h in [X.N]::Core()) { $u = [X.N]::One($h); if ($u -match 'ShellExperience.*cloak 0') { & $log "centro $u"; & $arbol $h
  $e = [System.Windows.Automation.AutomationElement]::FromHandle($h)
  foreach ($i in $e.FindAll('Descendants', [System.Windows.Automation.Condition]::TrueCondition)) { if ("$($i.Current.AutomationId) $($i.Current.Name)" -match 'disturb|molest|Quiet|Focus ?Assist') { & $log "boton: $($i.Current.AutomationId) $($i.Current.Name)"; $pt = $null; if ($i.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$pt)) { & $log "  estaba $($pt.Current.ToggleState)"; $pt.Toggle(); Start-Sleep 1; & $log "  queda $($pt.Current.ToggleState) $([X.Wnf]::Q())"; if ($pt.Current.ToggleState -eq 'On') { $pt.Toggle(); Start-Sleep 1; & $log "  otra vez $($pt.Current.ToggleState) $([X.Wnf]::Q())" }; break } elseif ($i.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$pt)) { $pt.Invoke(); Start-Sleep 1; & $log "  invocado $([X.Wnf]::Q())" } } } } }
[T]::Save('d-2'); [X.K]::Tap(27); Start-Sleep 1
# Uno de Windows, a cara descubierta, para ver de que esta hecho.
& $conf "novedades = 0.25.0`navisos = windows"; & $xml '<toast launch="hola"><visual><binding template="ToastGeneric"><text>De Windows</text><text>sin tocar</text></binding></visual><actions><input id="r" type="text" placeHolderContent="Responder"/><action content="Enviar" arguments="a"/></actions></toast>'; Start-Sleep 2; [T]::Save('d-3'); & $log "core: $([X.N]::Core() | % { "`n   " + [X.N]::One($_) })"
foreach ($h in [X.N]::Core()) { $u = [X.N]::One($h); if ($u -match 'ShellExperience.*cloak 0') { & $log "aviso $u"; & $arbol $h } }
Start-Sleep 6
& $conf "novedades = 0.25.0"
& $crudo 'normal' @('<text>Primero</text><text>uno</text>', '')
& $crudo 'normal2' @('<text>Segundo</text><text>dos</text>', '')
$f = "file:///$($env:TEMP -replace '\\','/')/grande.png"
& $crudo 'foto' @("<text>LOS REYES</text><text>Mira esta foto</text><image src=`"$f`"/>", '')
& $crudo 'avatar' @("<text>LOS REYES</text><text>Con avatar</text><image placement=`"appLogoOverride`" hint-crop=`"circle`" src=`"$f`"/>", '<actions><input id="r" type="text" placeHolderContent="Responder"/><action content="Enviar" arguments="a" hint-inputId="r"/><action content="Marcar como visto" arguments="b"/></actions>')
& $crudo 'avance' @('<text>Descarga</text><progress title="Archivo" value="0.6" status="Bajando"/>', '')
& $crudo 'grupo' @('<text>Titulo</text><group><subgroup><text hint-style="base">Suki</text><text hint-style="captionSubtle">EVENTS</text></subgroup></group>', '')
& $crudo 'soloimagen' @("<text></text><image src=`"$f`"/>", '')
& $crudo 'lista' @('<text>Elige</text><text>una hora</text>', '<actions><input id="s" type="selection" defaultInput="1"><selection id="1" content="Uno"/><selection id="2" content="Dos"/></input><action content="Ok" arguments="a"/></actions>')
& $log "avisos.txt: $((Get-Content "$cfg\avisos.txt" -ea 0) -join ' ; ')"
[X.K]::Down(0x5B); [X.K]::Tap(0x4E); [X.K]::Up(0x5B); Start-Sleep 2; & $log "win+n | dockito $((& $win 'DockitoPanel') -ne $z) | $(& $nt)"; [T]::Save('p-1'); [X.K]::Tap(27); Start-Sleep 1
[X.K]::Down(0x5B); [X.K]::Tap(0x41); [X.K]::Up(0x5B); Start-Sleep 2; & $log "win+a | dockito $((& $win 'DockitoPanel') -ne $z) | $(& $nt)"; [X.K]::Tap(27); Start-Sleep 1
& $conf "novedades = 0.25.0`npanel_columnas = 2"; & $clic 1840 14 2000; [T]::Save('p-2'); [X.K]::Tap(27); Start-Sleep 1
& $conf "novedades = 0.25.0`npanel = no"; [X.K]::Down(0x5B); [X.K]::Tap(0x4E); [X.K]::Up(0x5B); Start-Sleep 2; & $log "apagado, win+n | dockito $((& $win 'DockitoPanel') -ne $z) | $(& $nt)"; [X.K]::Tap(27); Start-Sleep 1
& $conf "novedades = 0.25.0"; & $clic 1570 13 1500; & $tab 7; [T]::Save('p-3'); & $cierra

& $conf "novedades = 0.25.0"; & $crudo 'suki' @('<text>Suki (event-news)</text><text>S11.5 RIVALS Streaming</text>', '')
$t0 = Get-Date; powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\avisox.ps1" "$env:TEMP\t.xml"; foreach ($i in 1..14) { & $log "  a los $([int]((Get-Date)-$t0).TotalMilliseconds) | $(& $card) | $(& $nt)"; Start-Sleep -m 150 }
