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

[X.K]::Tap(91); Start-Sleep 3; & $mem 'tecla Windows'; [T]::Save('ini-panel')
& $k 'nota' 2500; [T]::Save('ini-busca'); & $k '{ESC}' 700; & $mem 'esc 1 (sigue)'; $r = & $rect 'DockitoBuscar'
[T]::Move($r.L+30+488, $r.T+30+89); [T]::Click(); Start-Sleep 5; [T]::Save('ini-todas')
[X.K]::Tap(40); [X.K]::Tap(39); [X.K]::Tap(39); [X.K]::Tap(40); [X.K]::Tap(40);[X.K]::Tap(40); Start-Sleep -m 700; [T]::Save('ini-flechas')
[T]::Move($r.L+30+525, $r.B-30-35); [T]::Click(); Start-Sleep 1; [T]::Save('ini-apagar'); [X.K]::Tap(27); Start-Sleep -m 500
[T]::Move($r.L+30+70, $r.T+30+160); [T]::Click(); Start-Sleep 3; & $mem 'clic en una app'; [T]::Save('ini-abre')
[X.K]::Down(91); [X.K]::Tap(82); [X.K]::Up(91); Start-Sleep 2; & $mem 'Win+R'; [X.K]::Tap(27); Start-Sleep 1
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
& $aviso 'Reunion a las 5' 'No olvides llevar los planos del proyecto'; & $aviso 'Descarga lista' 'foto.png se guardo en Descargas'; Start-Sleep 8
[T]::Move(1400, 14); Start-Sleep -m 300; [T]::Click(); Start-Sleep 4; & $mem 'panel'; [T]::Save('pan-dos')
[X.K]::Tap(27); Start-Sleep 1
[T]::Move(1140, 14); Start-Sleep -m 300; [T]::Click(); Start-Sleep 2; & $mem 'ajustes'
$r = & $rect 'DockitoAjustes'; & $log "ajustes $($r.L),$($r.T) $($r.Rr-$r.L)x$($r.B-$r.T)"
0..9 | % { & $tab $_; & $shot "aj$_" }
& $tab 2; & $at 588 188; & $at 691 38 3000; [T]::Move(5,500); [T]::Save('ini-tarjetas'); [X.K]::Tap(27); Start-Sleep -m 700
& $at 676 188; & $at 600 428; & $at 691 38 5000; [T]::Move(5,500); [T]::Save('ini-apps'); [X.K]::Tap(27); Start-Sleep -m 700
& $tab 3; & $at 588 140; & $at 691 38 2500; [T]::Save('pan-una'); [X.K]::Tap(27); Start-Sleep -m 700
& $tab 0; & $at 588 92; & $shot 'claro0'; & $tab 1; & $at 588 228; & $shot 'claro-esmerilado'; & $at 676 228; & $shot 'claro-solido'; & $at 700 564; & $shot 'claro-sin-cristal'
& $at 500 228; & $at 700 564; & $tab 2; & $at 500 188; & $at 691 38 3000; [T]::Save('claro-ini'); [X.K]::Tap(27); Start-Sleep -m 700
& $tab 3; & $at 691 38 2500; [T]::Save('claro-pan'); [X.K]::Tap(27); Start-Sleep -m 700
$r = & $rect 'DockitoAjustes'; [T]::Move($r.L+450,$r.T+60); [T]::Drag(-200,60); Start-Sleep 1; [T]::Save('aj-movida'); $r2 = & $rect 'DockitoAjustes'; & $log "movida $($r2.L-$r.L),$($r2.T-$r.T)"
& $tab 2; & $at 700 92; & $cierra; [X.K]::Tap(91); Start-Sleep 3; & $mem 'Inicio de Windows'; [T]::Save('win-inicio'); [X.K]::Tap(27); Start-Sleep 2
# --- vista previa
[IO.File]::WriteAllBytes("$d\informe.pdf", [Convert]::FromBase64String('JVBERi0xLjQKMSAwIG9iago8PCAvVHlwZSAvQ2F0YWxvZyAvUGFnZXMgMiAwIFIgPj4KZW5kb2JqCjIgMCBvYmoKPDwgL1R5cGUgL1BhZ2VzIC9LaWRzIFszIDAgUiA1IDAgUl0gL0NvdW50IDIgPj4KZW5kb2JqCjMgMCBvYmoKPDwgL1R5cGUgL1BhZ2UgL1BhcmVudCAyIDAgUiAvTWVkaWFCb3ggWzAgMCA2MTIgNzkyXSAvQ29udGVudHMgNCAwIFIgL1Jlc291cmNlcyA8PCAvRm9udCA8PCAvRjEgNyAwIFIgPj4gPj4gPj4KZW5kb2JqCjQgMCBvYmoKPDwgL0xlbmd0aCA4MyA+PgpzdHJlYW0KQlQgL0YxIDM2IFRmIDcyIDcwMCBUZCAoSW5mb3JtZSBkZSBwcnVlYmEpIFRqIEVUIDAuMiAwLjUgMC45IHJnIDcyIDQwMCAzMDAgMjAwIHJlIGYKZW5kc3RyZWFtCmVuZG9iago1IDAgb2JqCjw8IC9UeXBlIC9QYWdlIC9QYXJlbnQgMiAwIFIgL01lZGlhQm94IFswIDAgNjEyIDc5Ml0gL0NvbnRlbnRzIDYgMCBSIC9SZXNvdXJjZXMgPDwgL0ZvbnQgPDwgL0YxIDcgMCBSID4+ID4+ID4+CmVuZG9iago2IDAgb2JqCjw8IC9MZW5ndGggODAgPj4Kc3RyZWFtCkJUIC9GMSAzNiBUZiA3MiA3MDAgVGQgKFNlZ3VuZGEgcGFnaW5hKSBUaiBFVCAwLjIgMC41IDAuOSByZyA3MiA0MDAgMzAwIDIwMCByZSBmCmVuZHN0cmVhbQplbmRvYmoKNyAwIG9iago8PCAvVHlwZSAvRm9udCAvU3VidHlwZSAvVHlwZTEgL0Jhc2VGb250IC9IZWx2ZXRpY2EgPj4KZW5kb2JqCnhyZWYKMCA4CjAwMDAwMDAwMDAgNjU1MzUgZiAKMDAwMDAwMDAwOSAwMDAwMCBuIAowMDAwMDAwMDU4IDAwMDAwIG4gCjAwMDAwMDAxMjEgMDAwMDAgbiAKMDAwMDAwMDI0NyAwMDAwMCBuIAowMDAwMDAwMzgwIDAwMDAwIG4gCjAwMDAwMDA1MDYgMDAwMDAgbiAKMDAwMDAwMDYzNiAwMDAwMCBuIAp0cmFpbGVyIDw8IC9TaXplIDggL1Jvb3QgMSAwIFIgPj4Kc3RhcnR4cmVmCjcwNgolJUVPRg==')); Copy-Item C:\Windows\Media\Alarm01.wav "$d\cancion.wav"
Set-Content "$d\codigo.rs" ((Get-Content src\query.rs -TotalCount 80) -join "`n") -Encoding utf8
$v = { param($f, $n, $ms = 2500) Start-Process ./target/release/dockito.exe '--finder','--ver',"`"$f`""; Start-Sleep 4; & $k ' ' $ms; [T]::Save($n); & $mem $n }
& $v "$d\foto.png" 'vis-foto'; & $k '{RIGHT}' 2000; [T]::Save('vis-derecha'); & $k '{RIGHT}' 2000; [T]::Save('vis-derecha2'); & $k ' ' 700; & $log "cerrada: $((& $win 'DockitoVista') -eq $z)"; & $k '^w' 800
& $v "$d\informe.pdf" 'vis-pdf'; $r = & $rect 'DockitoVista'; [T]::Move([int](($r.L+$r.Rr)/2)+60, $r.B-28); [T]::Click(); Start-Sleep 2; [T]::Save('vis-pdf2'); & $k '{ESC}' 700; & $k '^w' 800
& $v "$d\codigo.rs" 'vis-texto'; & $k ' '; & $k '^w' 800
& $v "$d\cancion.wav" 'vis-musica'; & $k ' '; & $k '^w' 800
& $v "$d\Proyectos" 'vis-carpeta'; & $k ' '; & $k '^w' 800
Get-Process dockito | % { & $log "dockito $($_.Id): $([int]($_.PrivateMemorySize64/1MB)) MB" }
Copy-Item "$d\foto.png" "$([Environment]::GetFolderPath('Desktop'))\zfoto.png"; (New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 2
[T]::Move(700, 600); [T]::Click(); Start-Sleep -m 500; & $k 'zfoto' 1500; & $k ' ' 3000; & $mem 'escritorio'; [T]::Save('vis-escritorio'); & $k ' ' 1000; & $log "cerrada: $((& $win 'DockitoVista') -eq $z)"
& $mem 'final'
