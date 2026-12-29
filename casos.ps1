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

$z = [IntPtr]::Zero; $null_ = [NullString]::Value
$win = { [T]::FindWindow('DockitoAjustes', $null_) }
$at = { param($x, $y) $r = New-Object T+R; [void][T]::GetWindowRect((& $win), [ref]$r); $e = [int](($r.Rr - $r.L - 760) / 2); [T]::Move($r.L + $e + $x, $r.B - $e - 560 + $y); [T]::Click(); Start-Sleep -Milliseconds 450 }
$bar = { param($x, $n) [T]::Move($x, 14); Start-Sleep -Milliseconds 300; [T]::Click(); Start-Sleep -Milliseconds 2500; & $log "$n -> $([X.K]::Fg())"; [T]::Save($n) }
$p = Start-Process ./target/release/dockito.exe '--inicio' -PassThru; Start-Sleep 5; $p.Refresh(); & $log "dock: privada $([int]($p.PrivateMemorySize64/1MB)) MB"
$id = { "$(Get-Content "$cfg\config.ini" | sls '^idioma') | $([X.K]::Fg())" }
$shot = { param($n) [T]::Move(5, 500); Start-Sleep -Milliseconds 350; [T]::Save($n) }
$dl = "$env:USERPROFILE\Downloads"; mkdir $dl -Force | Out-Null; 'a','b' | % { Copy-Item "$d\foto.png" "$dl\$_.png" }; 'x' > "$dl\c.pdf"; 'x' > "$dl\d.xyz"
'x' > "$d\recibo.pdf"; (Get-Item "$d\recibo.pdf").LastWriteTime = (Get-Date).AddDays(-1)
$dirs = { (Get-ChildItem $dl | % Name) -join ', ' }
& $bar 1140 'fondo'; & $at 100 42; & $shot 'es0'; & $at 676 508; & $log "EN: $(& $id)"
0..5 | % { & $at 100 (42 + 42 * $_); & $shot "en$_" }
& $at 100 294; & $at 480 236; & $shot 'en-buscar'; & $at 100 42
& $at 100 526; Start-Sleep 1; [T]::Save('en-reset'); & $k '{ESC}'
& $at 500 508; & $log "auto en Windows en ingles: $(& $id)"; & $at 588 508; & $log "ES: $(& $id)"; & $shot 'es-otra'; & $at 676 508; & $log "EN: $(& $id)"
[void][T]::PostMessage((& $win), 0x10, $z, $z); Start-Sleep 1
[T]::Move(720, 862); Start-Sleep 1; [void][T]::PostMessage([T]::FindWindow('Dockito', $null_), 0x205, $z, $z); Start-Sleep 1; [T]::Save('en-menu'); & $k '{ESC}'
$busca = { param($t, $n) [X.K]::Down(18); [X.K]::Tap(32); [X.K]::Up(18); Start-Sleep -Milliseconds 700; [T]::Save("$n-vacia"); & $k $t 3000; [T]::Save($n) }
& $busca "yesterday's pdfs" 'q1'; & $k '{ESC}'; & $k '{ESC}'
& $busca 'how much space is left' 'q2'; & $k '{ESC}'; & $k '{ESC}'
& $log "descargas: $(& $dirs)"
& $busca 'sort downloads' 'q3'; & $k '{ENTER}' 1500; [T]::Save('q3-pregunta'); & $k '{ENTER}' 2500; & $log "ordenadas: $(& $dirs)"
& $busca 'undo' 'q4'; & $k '{ENTER}' 1500; [T]::Save('q4-listo'); & $k '{ENTER}' 800; & $log "deshecho: $(& $dirs)"
Start-Process ./target/release/dockito.exe '--finder'; Start-Sleep 4; [T]::Save('en-finder')
$u = Start-Process ./target/release/dockito.exe '--desinstalar' -PassThru; Start-Sleep 2; [T]::Save('en-desinstalar'); & $k '{ESC}'; & $log "desinstalar cancelado: $($u.HasExited)"
$u = Start-Process ./target/release/dockito.exe -PassThru; Start-Sleep 2; [T]::Save('en-instalar'); & $k '{ESC}'; & $log "instalar cancelado: $($u.HasExited)"
$p.Refresh(); & $log "dock al final: vivo $(-not $p.HasExited), privada $([int]($p.PrivateMemorySize64/1MB)) MB"
