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

[X.K]::Tap(0x5B); Start-Sleep 1; [X.K]::Tap(27); Start-Sleep 1
$np = Get-Process notepad | select -First 1; [T]::SetForegroundWindow($np.MainWindowHandle) | Out-Null; Start-Sleep 1; [void][T]::ShowWindow($np.MainWindowHandle, 6); Start-Sleep 1
[X.K]::Down(18); 1..4 | % { [X.K]::Tap(9) }; Start-Sleep -Milliseconds 400; [T]::Save('01-minimizada'); [X.K]::Up(18); Start-Sleep 1; & $log "ultima, minimizada: $([X.K]::Fg()) minimizada=$([T]::IsIconic($np.MainWindowHandle))"
[X.K]::Down(18); [X.K]::Down(16); [X.K]::Tap(9); [X.K]::Up(16); [X.K]::Up(18); Start-Sleep -Milliseconds 700; & $log "shift: $([X.K]::Fg())"
Start-Process notepad; Start-Sleep 2; $a = [X.K]::Fg(); $h1 = [T]::GetForegroundWindow(); $q = { [X.K]::Down(18); [X.K]::keybd_event(0xC0, 0x29, 0, [IntPtr]::Zero); [X.K]::keybd_event(0xC0, 0x29, 2, [IntPtr]::Zero); Start-Sleep -Milliseconds 50; [X.K]::Up(18); Start-Sleep -Milliseconds 700 }; & $q; & $log "misma app: $([X.K]::Fg()) otra=$([T]::GetForegroundWindow() -ne $h1)"
Start-Process ./target/release/dockito.exe '--finder'; Start-Sleep 2
& $k '^+n' 1500; [T]::Save('13-carpeta-nueva'); & $k 'Mis cosas{ENTER}' 900; & $log "carpeta creada: $(Test-Path "$d\Mis cosas")"; [T]::Save('14-nombrada')
& $k '^f' 300; & $k 'nota' 5000; [T]::Save('15-buscar'); & $k '{ESC}' 1500; & $log "sale de buscar: $([X.K]::Fg())"; & $k '^2' 700; & $k '^w' 900
$sh = New-Object -ComObject Shell.Application
foreach ($i in 1..2) { $sw = [Diagnostics.Stopwatch]::StartNew(); $sh.Open("$d\Proyectos"); while ([T]::FindWindow('DockitoFinder', [NullString]::Value) -eq 0 -and $sw.ElapsedMilliseconds -lt 9000) { Start-Sleep -Milliseconds 5 }; & $log "carpeta desde el escritorio: $($sw.ElapsedMilliseconds) ms"; Start-Sleep 2; if ($i -eq 1) { & $k '^w' 900 } }
& $log "queda: $([X.K]::Wins())"; [T]::Save('20-lista')
[void][T]::PostMessage([T]::FindWindow('DockitoFinder', [NullString]::Value), 0x10, [IntPtr]::Zero, [IntPtr]::Zero); Start-Sleep 1
[void][T]::PostMessage([T]::FindWindow('Dockito', [NullString]::Value), 0x8002, [IntPtr]::Zero, [IntPtr]::Zero); Start-Sleep 2
$r = New-Object T+R; [void][T]::GetWindowRect([T]::FindWindow('DockitoAjustes', [NullString]::Value), [ref]$r); [T]::Move($r.L + 60, $r.T + 150); foreach ($y in 120, 135, 150) { [T]::Move($r.L + 60, $r.T + $y); [T]::Click(); Start-Sleep -Milliseconds 300 }; Start-Sleep 1; [T]::Save('30-ajustes')
(Get-Content "$cfg\config.ini" -Raw) -replace 'finder = \w+', 'finder = no' -replace 'cambiar_apps = \w+', 'cambiar_apps = no' | Set-Content "$cfg\config.ini" -Encoding utf8; Start-Sleep 2
$sh.Open("$d\Proyectos"); Start-Sleep 4; & $log "finder apagado: $([X.K]::Wins())"; [X.K]::Down(18); [X.K]::Tap(9); Start-Sleep -Milliseconds 700; [T]::Save('31-apagado'); [X.K]::Up(18)
Get-Content "$cfg\config.ini" | sls 'finder|cambiar' | % { & $log $_ }
$p.Refresh(); & $log "dock: privada $([int]($p.PrivateMemorySize64/1MB)) MB, vivo $(-not $p.HasExited)"
