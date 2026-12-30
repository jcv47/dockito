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

Add-Type -Name G -Namespace X -MemberDefinition '
[StructLayout(LayoutKind.Sequential)] public struct RC { public int l,t,r,b; }
[StructLayout(LayoutKind.Sequential,Pack=4)] public struct TP { public uint f; public RC d; public RC s; public byte o; public int v; public int c; }
[StructLayout(LayoutKind.Sequential)] public struct MG { public int a,b,c,d; }
[DllImport("dwmapi.dll")] static extern int DwmRegisterThumbnail(IntPtr d,IntPtr s,out IntPtr t);
[DllImport("dwmapi.dll")] static extern int DwmUpdateThumbnailProperties(IntPtr t,ref TP p);
[DllImport("dwmapi.dll")] static extern int DwmExtendFrameIntoClientArea(IntPtr h,ref MG m);
[DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr CreateWindowEx(uint x,string c,string t,uint s,int X,int Y,int W,int H,IntPtr p,IntPtr m,IntPtr i,IntPtr l);
[DllImport("user32.dll")] static extern bool SetLayeredWindowAttributes(IntPtr h,uint k,byte a,uint f);
public static string Go(int x,uint ex,bool glass,IntPtr src){ var h=CreateWindowEx(ex|0x08000088,"Static","p",0x90000000,x,650,220,200,IntPtr.Zero,IntPtr.Zero,IntPtr.Zero,IntPtr.Zero);
 if(h==IntPtr.Zero) return "sin ventana "+Marshal.GetLastWin32Error(); if(glass){ var m=new MG{a=-1,b=-1,c=-1,d=-1}; DwmExtendFrameIntoClientArea(h,ref m);} if((ex&0x80000)!=0) SetLayeredWindowAttributes(h,0,255,2);
 IntPtr t; int a=DwmRegisterThumbnail(h,src,out t); var p=new TP{f=0x1d,d=new RC{l=20,t=20,r=170,b=120},o=255,v=1,c=0}; int b=DwmUpdateThumbnailProperties(t,ref p); return h+" "+a.ToString("x")+" "+b.ToString("x"); }'
foreach ($a in 'Rojo','Verde','Azul') { Set-Content "$env:TEMP\$a.ps1" "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; [Windows.Forms.Application]::EnableVisualStyles(); `$f = New-Object Windows.Forms.Form; `$f.Text='$a'; `$f.StartPosition='Manual'; `$f.BackColor='$(@{Rojo='IndianRed';Verde='SeaGreen';Azul='RoyalBlue'}[$a])'; `$f.Left=$(@{Rojo=500;Verde=700;Azul=560}[$a]); `$f.Top=$(@{Rojo=160;Verde=260;Azul=200}[$a]); `$f.Width=$(@{Rojo=900;Verde=600;Azul=800}[$a]); `$f.Height=560; `$l=New-Object Windows.Forms.Label; `$l.Text='$a'; `$l.Font=New-Object Drawing.Font('Arial',60); `$l.AutoSize=`$true; `$f.Controls.Add(`$l); [Windows.Forms.Application]::Run(`$f)" }
$exe = @{}; foreach ($a in 'Rojo','Verde','Azul') { $d = "$env:TEMP\w$a"; mkdir $d -Force | Out-Null; Copy-Item "$PSHOME\powershell.exe" "$d\$a.exe" -Force; $exe[$a] = "$d\$a.exe" }
$abre = { param($a) Start-Process "$($exe[$a])" "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$env:TEMP\$a.ps1`"" }
$est = { param($t) $o = foreach ($a in 'Rojo','Verde','Azul') { $h = [T]::FindWindow([NullString]::Value, $a); if ($h -eq [IntPtr]::Zero) { "${a}: no"; continue }; $r = New-Object T+R; [T]::GetWindowRect($h, [ref]$r) | Out-Null; "${a}: $(if ([X.Z]::IsIconic($h)) {'aparte'} else {'a la vista'})$(if ([X.Z]::IsZoomed($h)) {' max'}) $($r.L),$($r.T) $($r.Rr-$r.L)x$($r.B-$r.T)$(if ([T]::GetForegroundWindow() -eq $h) {' DELANTE'})" }; & $log "$t | $($o -join ' | ')" }
& $conf "novedades = 0.24.0`norganizador = no"
foreach ($a in 'Rojo','Verde','Azul') { & $abre $a; Start-Sleep 3 }; & $est 'sin organizador'; [T]::Save('e-0'); & $mem 'antes'
$orig = foreach ($a in 'Rojo','Verde','Azul') { $h = [T]::FindWindow([NullString]::Value, $a); $r = New-Object T+R; [T]::GetWindowRect($h, [ref]$r) | Out-Null; "$($r.L),$($r.T)" }
(Get-Content "$cfg\config.ini") -replace '^organizador = .*','organizador = si' | Set-Content "$cfg\config.ini"
[T]::Rec('e-entra', 1600, 5, 0.3, [Action]{ }); & $est 'encendido'; [T]::Save('e-1'); & $mem 'encendido'
[T]::Move(95, 470); Start-Sleep -m 400; [T]::Save('e-hover')
$reg = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Icons'
[T]::Rec('e-cambia', 900, 5, 0.3, [Action]{ [T]::Click() }); Start-Sleep 1; & $est 'clic en la primera'; [T]::Save('e-2')
& $clic 95 600 1500; & $est 'clic en la segunda'; [T]::Save('e-3')
$h = [T]::GetForegroundWindow(); [T]::ShowWindow($h, 3) | Out-Null; Start-Sleep 2; & $est 'maximizada'; [T]::Move(960, 500); Start-Sleep 1; [T]::Save('e-4'); [T]::Move(0, 500); Start-Sleep 1; [T]::Save('e-5'); [T]::Move(960, 500); Start-Sleep 1; [T]::Save('e-6')
[T]::Move(0, 500); Start-Sleep 1; & $clic 95 470 1500; & $est 'otra, desde la raya'; [T]::Save('e-7')
[System.Windows.Forms.SendKeys]::SendWait('%{TAB}'); Start-Sleep 2; & $est 'alt+tab'; [T]::Save('e-8')
Stop-Process -Name Rojo; Start-Sleep 2; & $est 'se cerro Rojo'; [T]::Save('e-9')
(Get-Content "$cfg\config.ini") -replace '^organizador = .*','organizador = no' | Set-Content "$cfg\config.ini"; Start-Sleep 3; & $est 'apagado'; [T]::Save('e-10'); & $log "al principio $($orig -join ' / ')"
(Get-Content "$cfg\config.ini") -replace '^organizador = .*','organizador = si' | Set-Content "$cfg\config.ini"; Start-Sleep 3; & $est 'encendido otra vez'; & $mem 'fin'
[void][T]::PostMessage([T]::FindWindow('Dockito', [NullString]::Value), 0x10, [IntPtr]::Zero, [IntPtr]::Zero); Start-Sleep 3; & $est 'sin Dockito'; $p.Refresh(); & $log "salio $($p.HasExited)"
# Carpetas: elegir el color pide el permiso ahi mismo.
$vive = { param($t) $p.Refresh(); & $log "$t | salio $($p.HasExited) codigo $($p.ExitCode) ventana $([T]::FindWindow('Dockito',[NullString]::Value)) barra $([T]::FindWindow('DockitoBarra',[NullString]::Value)) procesos $((Get-CimInstance Win32_Process -Filter "Name='dockito.exe'" | % { "$($_.ProcessId) $($_.CommandLine)" }) -join ' ; ') error $(Get-Content "$cfg\error.txt" -ea 0)" }
& $vive 'recien cerrado'
foreach ($n in 1..3) { $p = Start-Process ./target/release/dockito.exe '--inicio' -PassThru; Start-Sleep 3; & $vive "abierto $n"; if ($n -lt 3) { [void][T]::PostMessage([T]::FindWindow('Dockito', [NullString]::Value), 0x10, [IntPtr]::Zero, [IntPtr]::Zero); Start-Sleep 3; & $vive "cerrado $n" } }
[T]::Save('c-0')
& $clic 1570 13 1500; & $log "ajustes: $(& $win)"; & $at 55 57 800; & $at 100 565 1200; [T]::Save('c-1')
$ic = { (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Icons' -ea 0).'3' }
& $log "antes: $(& $ic)"
& $at 500 265 1500; [T]::Save('c-2'); & $log "pregunta: $([T]::FindWindow('#32770','Dockito'))"
& $k '{ESC}' 1200; & $log "dijo que no: $(& $ic)"; [T]::Save('c-3')
& $at 590 265 1500; & $k '{ENTER}' 3500; & $log "dijo que si: $(& $ic)"; [T]::Save('c-4')
& $at 675 265 1500; & $log "otro color, sin preguntar: $([T]::FindWindow('#32770','Dockito'))"
& $at 412 265 3500; & $log "de vuelta a Windows: $(& $ic)"; [T]::Save('c-5')
