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

Set-Content "$env:TEMP\srv.py" @'
import http.server,urllib.parse as u,json,hashlib,base64,datetime,sys
log=open(sys.argv[1],'a',buffering=1,encoding='utf-8'); ch={}; mode={'bad':False}
d=datetime.date.today(); D=lambda n:(d+datetime.timedelta(n)).isoformat()
class H(http.server.BaseHTTPRequestHandler):
    def log_message(s,*a): pass
    def out(s,o,c=200):
        b=json.dumps(o).encode(); s.send_response(c); s.send_header('Content-Length',str(len(b))); s.end_headers(); s.wfile.write(b)
    def do_GET(s):
        p=u.urlparse(s.path); q=dict(u.parse_qsl(p.query)); a=s.headers.get('Authorization')
        if p.path=='/auth':
            ch['c']=q['code_challenge']; log.write('auth %s %s %s %s\n'%(q['client_id'],q['scope'],q['access_type'],q['redirect_uri'][:17]))
            s.send_response(302); s.send_header('Location',q['redirect_uri']+'/?'+u.urlencode({'state':q['state'],'code':'4/0A-b c'})); s.send_header('Content-Length','0'); s.end_headers(); return
        if p.path=='/caido': mode['bad']=not mode['bad']; return s.out(mode)
        log.write('GET %s bearer %s page %s\n'%(u.unquote(p.path),a,q.get('pageToken')))
        if a!='Bearer ya29.x-y_z' or mode['bad']: return s.out({'error':'no'},401)
        if p.path.endswith('calendarList'): return s.out({'items':[{'id':'ana@ejemplo.com','summary':'ana@ejemplo.com','primary':True,'backgroundColor':'#9fe1e7','selected':True},{'id':'es#festivos@group.v.calendar.google.com','summary':'Festivos | país','backgroundColor':'#16a765','selected':True},{'id':'oculto','summary':'Oculto','backgroundColor':'#ff0000'}]})
        if 'festivos' in p.path: return s.out({'items':[{'status':'confirmed','summary':'Festivo','start':{'date':D(0)},'end':{'date':D(1)}}]})
        if not q.get('pageToken'): return s.out({'nextPageToken':'p/2=','items':[{'status':'confirmed','summary':'Reunión de equipo; "importante"','location':'Sala 1','hangoutLink':'https://meet.google.com/abc-defg-hij','start':{'dateTime':D(0)+'T23:30:00-05:00'},'end':{'dateTime':D(1)+'T00:15:00-05:00'}},{'status':'cancelled','summary':'NO cancelada','start':{'date':D(0)},'end':{'date':D(1)}},{'summary':'NO rechazada','start':{'date':D(0)},'end':{'date':D(1)},'attendees':[{'self':True,'responseStatus':'declined'}]}]})
        s.out({'items':[{'start':{'dateTime':D(0)+'T15:00:00Z'},'end':{'dateTime':D(0)+'T16:00:00Z'}}]})
    def do_POST(s):
        q=dict(u.parse_qsl(s.rfile.read(int(s.headers['Content-Length'])).decode())); p=s.path
        if p=='/revoke': log.write('revoke %s\n'%q.get('token')); return s.out({})
        ok='refresh'
        if q['grant_type']=='authorization_code': ok=base64.urlsafe_b64encode(hashlib.sha256(q['code_verifier'].encode()).digest()).decode().rstrip('=')==ch.get('c') and q['code']=='4/0A-b c'
        log.write('token %s pkce %s id %s sec %s\n'%(q['grant_type'],ok,q['client_id'],q['client_secret']))
        s.out({'access_token':'ya29.x-y_z','refresh_token':'1//0R-t','expires_in':3599}) if ok else s.out({'error':'invalid_grant'},400)
http.server.ThreadingHTTPServer(('127.0.0.1',8931),H).serve_forever()
'@ -Encoding utf8

$srv = Start-Process python "`"$env:TEMP\srv.py`" `"$cfg\srv.txt`"" -PassThru -WindowStyle Hidden; Start-Sleep 2
& $log "servidor vivo $(-not $srv.HasExited)"
$cl = { param($n) & $log "$n | $((Get-Content "$cfg\config.ini" -Encoding utf8 | sls '^calendario') -join ' ; ') | dat $(@(Get-ChildItem "$cfg\google-*.dat" -ea 0).Count) ics $(@(Get-ChildItem "$cfg\calendario-*.ics" -ea 0).Count)" }
$abreCal = { if (-not (& $hay 'DockitoCalendario')) { [X.K]::Down(0); [T]::Move(1, 1); $r = & $rect 'Dockito'; & $clic $script:cx 1035 1200 }; & $log "calendario abierto $(& $hay 'DockitoCalendario')" }
& $conf "novedades = 0.23.0"; [T]::Save('w-dock')
$script:cx = 960; foreach ($x in 940,980,1020,900,860,1060,1100,820,780) { if (& $hay 'DockitoCalendario') { break }; & $clic $x 1035 900; $script:cx = $x }
& $log "x $cx | $(& $hay 'DockitoCalendario')"; [T]::Save('w-0')
$r = & $rect 'DockitoCalendario'; & $log "cal $($r.L),$($r.T) $($r.Rr-$r.L)x$($r.B-$r.T)"
& $cal (30 + 880 - 16 - 30 - 8 - 30 - 8 - 30 - 8 - 60 - 8 - 50) 62; [T]::Save('w-1')
& $cal (30 + 16 + 848 - 86) 102 600; [T]::Save('w-2'); 
foreach ($t in 1..15) { Start-Sleep 1; if (Test-Path "$cfg\google-*.dat") { break } }
& $cl "tras el navegador ($t s)"; Start-Sleep 2; [T]::Save('w-navegador')
if (-not (Test-Path "$cfg\google-*.dat")) { curl.exe -sL (Get-Content "$cfg\url.txt" -Raw).Trim() | % { & $log "pagina: $_" }; Start-Sleep 3; & $cl 'con curl' }
Get-Process msedge,chrome,firefox -ea 0 | Stop-Process -Force -ea 0; Start-Sleep 3
Get-ChildItem "$cfg\calendario-*.ics" | % { & $log "--- $($_.Name)"; Get-Content $_ -Encoding utf8 | % { & $log "    $_" } }
& $log "el .dat en claro: $([IO.File]::ReadAllText((Get-ChildItem "$cfg\google-*.dat")[0].FullName) -match '0R-t')"
& $abreCal; [T]::Save('w-3'); & $cal (30 + 880 - 16 - 30 - 8 - 30 - 8 - 30 - 8 - 60 - 8 - 50) 62; [T]::Save('w-4'); & $mem 'conectado'
# otra vez conectar: no duplica
& $cal (30 + 16 + 848 - 86) 102 600; Start-Sleep 7; Get-Process msedge,chrome,firefox -ea 0 | Stop-Process -Force -ea 0; & $cl 'segunda vez'
# sin conexion: conserva lo leido
curl.exe -s http://127.0.0.1:8931/caido | Out-Null; & $abreCal; & $cal (30 + 880 - 16 - 30 - 8 - 30 - 8 - 30 - 8 - 60 - 8 - 50) 62; [T]::Save('w-5')
$r = & $rect 'DockitoCalendario'; & $cl 'antes de quitar'
& $cal (30 + 16 + 848 - 51) (30 + 62 + 4 + 100 + 24) 900; & $cl 'quito uno'; & $cal (30 + 16 + 848 - 51) (30 + 62 + 4 + 100 + 24) 2500; & $cl 'quito el otro'; [T]::Save('w-6')
Get-Content "$cfg\srv.txt" | % { & $log "  srv $_" }; & $mem 'fin'; Stop-Process -Id $srv.Id -Force
