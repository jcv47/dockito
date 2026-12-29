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
Remove-Item "$cfg\config.ini" -ErrorAction SilentlyContinue
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
Start-Process notepad; Start-Process charmap; Start-Process mspaint -ErrorAction SilentlyContinue; Start-Process regedit -ErrorAction SilentlyContinue; Start-Sleep 3
$p = Start-Process ./target/release/dockito.exe '--inicio' -PassThru; Start-Sleep 4



$z = [IntPtr]::Zero; $null_ = [NullString]::Value
$win = { [T]::FindWindow('DockitoAjustes', $null_) }
$at = { param($x, $y) $r = New-Object T+R; [void][T]::GetWindowRect((& $win), [ref]$r); $e = [int](($r.Rr - $r.L - 760) / 2); [T]::Move($r.L + $e + $x, $r.B - $e - 560 + $y); [T]::Click(); Start-Sleep -Milliseconds 450 }
& $log "primer arranque abre el manual: $((& $win) -ne 0)"; [T]::Save('t0')
1..6 | % { & $at 620 526; [T]::Move(5, 400); Start-Sleep -Milliseconds 250; [T]::Save("t$_") }
& $at 620 526; [T]::Move(5, 400); Start-Sleep -Milliseconds 250; [T]::Save('indice')
& $at 480 236; & $at 300 526; Start-Sleep 1; & $log "probar busqueda: $([T]::FindWindow('DockitoBuscar', $null_) -ne 0)"; [T]::Save('probar-buscar'); & $k '{ESC}' 700
& $at 676 38; & $at 480 284; & $at 300 526; Start-Sleep 2; & $log "abrir finder: $([X.K]::Wins())"
$sh = New-Object -ComObject Shell.Application; & $k '^w' 900
Start-Process ./target/release/dockito.exe '--finder',"`"$d`""; Start-Sleep 2
& $k 'nota 1' 700; & $k '^c' 500; & $k '^v' 1500; $copia = @(Get-ChildItem $d -Filter 'nota 1*').Count; & $log "copiar y pegar: $copia archivos"
& $k '{DEL}' 1800; & $log "borrar: $(@(Get-ChildItem $d -Filter 'nota 1*').Count) archivos"; [T]::Save('finder-borrar'); & $k '^w' 900
& $at 676 38; & $at 480 332; & $at 480 470; Start-Sleep -Milliseconds 300; & $log "interruptor del manual: $(Get-Content "$cfg\config.ini" | sls 'cambiar_apps =')"; [T]::Save('interruptor')
& $at 676 38; & $at 480 380; & $at 480 140; & $log 'enlace a Comportamiento'; [T]::Save('enlace')
[void][T]::PostMessage((& $win), 0x10, $z, $z); Start-Sleep 1; & $log "ajustes cerrado: $((& $win) -eq 0)"
[T]::Move(720, 862); Start-Sleep 1; [void][T]::PostMessage([T]::FindWindow('Dockito', $null_), 0x205, $z, $z); Start-Sleep 1; [T]::Save('menu'); & $k '{UP}' 200; & $k '{UP}' 200; & $k '{ENTER}' 1200; & $log "menu abre el manual: $((& $win) -ne 0)"
(Get-Content "$cfg\config.ini" -Raw) -replace 'tema = \w+', 'tema = claro' | Set-Content "$cfg\config.ini" -Encoding utf8; Start-Sleep 2; [T]::Move(5, 400); & $at 480 92; Start-Sleep 1; [T]::Save('claro')
$p.Refresh(); & $log "privada con el manual: $([int]($p.PrivateMemorySize64/1MB)) MB"
[void][T]::PostMessage([T]::FindWindow('Dockito', $null_), 0x10, $z, $z); Start-Sleep 3
$p = Start-Process ./target/release/dockito.exe '--inicio' -PassThru; Start-Sleep 4; $p.Refresh(); & $log "segundo arranque sin manual: $((& $win) -eq 0), privada $([int]($p.PrivateMemorySize64/1MB)) MB"
