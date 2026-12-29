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
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
Start-Process notepad; Start-Process charmap; Start-Process mspaint -ErrorAction SilentlyContinue; Start-Process regedit -ErrorAction SilentlyContinue; Start-Sleep 3
$p = Start-Process ./target/release/dockito.exe '--inicio' -PassThru; Start-Sleep 4
$p.Refresh(); & $log "dock: privada $([int]($p.PrivateMemorySize64/1MB)) MB"
& $log "delante: $([X.K]::Fg())"
[X.K]::Down(18); [X.K]::Tap(9); Start-Sleep -Milliseconds 500; [T]::Save('01-tab'); [T]::Rec('04-cuadros', 330, 3, 0.5, { [X.K]::Tap(9) }); [X.K]::Tap(9); Start-Sleep -Milliseconds 60; [T]::Save('02-tab-desliza'); Start-Sleep -Milliseconds 300; [X.K]::Tap(0x27); Start-Sleep -Milliseconds 300; [T]::Save('03-tab'); [X.K]::Up(18); Start-Sleep -Milliseconds 600; & $log "tab x3: $([X.K]::Fg())"
[X.K]::Down(18); [X.K]::Tap(9); [X.K]::Up(18); Start-Sleep -Milliseconds 500; & $log "toque rapido: $([X.K]::Fg())"
[X.K]::Down(18); [X.K]::Tap(9); [X.K]::Up(18); Start-Sleep -Milliseconds 500; & $log "toque rapido, de vuelta: $([X.K]::Fg())"
[X.K]::Down(18); [X.K]::Tap(9); Start-Sleep -Milliseconds 300; [X.K]::Tap(27); [X.K]::Up(18); Start-Sleep -Milliseconds 500; & $log "cancelado: $([X.K]::Fg())"
$p.Refresh(); & $log "dock tras cambiar: privada $([int]($p.PrivateMemorySize64/1MB)) MB"
$mem = { param($n) Get-Process dockito | ? { $_.Id -ne $p.Id } | % { & $log "$n finder: privada $([int]($_.PrivateMemorySize64/1MB)) MB, RAM $([int]($_.WorkingSet64/1MB)) MB" } }
$sw = [Diagnostics.Stopwatch]::StartNew(); Start-Process ./target/release/dockito.exe '--finder'; while ([T]::FindWindow('DockitoFinder', [NullString]::Value) -eq 0 -and $sw.ElapsedMilliseconds -lt 5000) { Start-Sleep -Milliseconds 5 }; & $log "finder directo: $($sw.ElapsedMilliseconds) ms"
Start-Sleep 2; & $log "delante: $([X.K]::Fg())"; [T]::Save('10-finder'); & $mem 'recien'
& $k '^2' 900; [T]::Save('11-lista'); & $k '^3' 900; [T]::Save('12-galeria'); & $k '^1' 500
& $k '^+n' 1500; [T]::Save('13-carpeta-nueva'); & $k 'Mis cosas{ENTER}' 900; & $log "carpeta creada: $(Test-Path "$d\Mis cosas")"
& $k '^f' 300; & $k 'nota 3' 4000; & $log "buscando: $([X.K]::Fg()) / $([X.K]::Wins())"; [T]::Save('14-buscar'); & $k '{ESC}' 1500; & $log "sale de buscar: $([X.K]::Fg())"
& $k '%{UP}' 900; & $log "arriba: $([X.K]::Fg())"; & $k '%{LEFT}' 900; & $log "atras: $([X.K]::Fg())"; & $k '%{RIGHT}' 900; & $log "adelante: $([X.K]::Fg())"; [T]::Save('15-arriba')
& $mem 'usado'; & $k '^w' 1200; & $log "cerrado, quedan: $((Get-Process dockito).Count) procesos"
$sw.Restart(); Get-Process dockito | ? { $_.Id -ne $p.Id } | Stop-Process; Start-Sleep 1; $sw.Restart(); Start-Process explorer.exe "$d\Proyectos"; while ([T]::FindWindow('DockitoFinder', [NullString]::Value) -eq 0 -and $sw.ElapsedMilliseconds -lt 9000) { Start-Sleep -Milliseconds 5 }; & $log "explorer reemplazado: $($sw.ElapsedMilliseconds) ms"
Start-Sleep 3; & $log "delante: $([X.K]::Fg()) / $([X.K]::Wins())"; [T]::Save('20-reemplazo'); & $k '^w' 1000
Start-Process explorer.exe "/select,`"$d\nota 4.txt`""; Start-Sleep 5; & $log "ver archivo: $([X.K]::Wins())"; [T]::Save('21-elegido'); & $k '^w' 1000
(New-Object -ComObject Shell.Application).Open("$d\Facturas"); Start-Sleep 4; & $log "desde el shell: $([X.K]::Wins())"; & $k '^w' 900
Start-Process control.exe; Start-Sleep 5; & $log "panel de control: $([X.K]::Wins())"; [T]::Save('22-panel'); & $k '%{F4}' 800
[X.K]::Down(0x5B); [X.K]::Tap(0x45); [X.K]::Up(0x5B); Start-Sleep 5; & $log "Win+E: $([X.K]::Wins())"; [T]::Save('23-win-e')
$c0 = (Get-Process dockito | Measure-Object CPU -Sum).Sum; Start-Sleep 6; & $log "CPU en 6 s, dock y finder: $([int](((Get-Process dockito | Measure-Object CPU -Sum).Sum - $c0) * 1000)) ms"; & $k '^w' 800
(Get-Content "$cfg\config.ini" -Raw) -replace 'tema = \w+', 'tema = claro' | Set-Content "$cfg\config.ini" -Encoding utf8; Start-Sleep 2
Start-Process ./target/release/dockito.exe '--finder'; Start-Sleep 3; [T]::Save('30-claro')
[X.K]::Down(18); [X.K]::Tap(9); Start-Sleep -Milliseconds 400; [T]::Save('31-tab-claro'); [X.K]::Up(18)
