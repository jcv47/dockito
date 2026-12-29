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
mkdir C:\demo\a, C:\demo\b -Force | Out-Null
$src = @'
using System; using System.IO; using System.Windows.Forms; using System.Diagnostics; using System.Reflection;
[assembly: AssemblyTitle("NOMBRE")]
class F : Form { bool ok; public F(bool ok){ this.ok=ok; Text="oculta"; var h=Handle; }
 protected override void SetVisibleCore(bool v){ base.SetVisibleCore(false); }
 protected override void WndProc(ref Message m){ if(m.Msg==0x10){ if(!ok) return; File.WriteAllText(@"C:\demo\cerrada.txt","bien"); Application.Exit(); return; } base.WndProc(ref m); } }
class P { static void Main(string[] a){ if(a.Length==0) Process.Start(Application.ExecutablePath,"hijo"); var f=new F(!Application.ExecutablePath.Contains(@"\b\")); Application.Run(); } }
'@
Add-Type -TypeDefinition $src.Replace('NOMBRE','App Amable') -OutputAssembly C:\demo\a\amable.exe -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System
Add-Type -TypeDefinition $src.Replace('NOMBRE','App Terca') -OutputAssembly C:\demo\b\terca.exe -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System
Start-Process C:\demo\a\amable.exe; Start-Process C:\demo\b\terca.exe; Start-Process notepad; Start-Process node '-e "setInterval(()=>{},999)"' -WindowStyle Hidden
curl.exe -sSL -o viejo.exe https://github.com/jcv47/dockito/releases/download/v0.9.0/dockito.exe
$p = Start-Process ./viejo.exe '--inicio' -PassThru; Start-Sleep 5
& $bar 1360 'antes-fecha'; & $k '{ESC}' 900; & $bar 1259 'antes-bateria'; & $k '{ESC}' 900
[void][T]::PostMessage([T]::FindWindow('Dockito', $null_), 0x10, $z, $z); Start-Sleep 3
$p = Start-Process ./target/release/dockito.exe '--inicio' -PassThru; Start-Sleep 5; $p.Refresh(); & $log "dock: privada $([int]($p.PrivateMemorySize64/1MB)) MB"
& $bar 1360 'ahora-fecha'; & $k '{ESC}' 900; & $bar 1259 'ahora-bateria'; & $k '{ESC}' 900; Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
& $bar 1140 'fondo'; [T]::Move(5, 500); $p.Refresh(); $c0 = $p.TotalProcessorTime.TotalMilliseconds; Start-Sleep 5; $p.Refresh(); & $log "lista abierta: privada $([int]($p.PrivateMemorySize64/1MB)) MB, CPU $([int]($p.TotalProcessorTime.TotalMilliseconds - $c0)) ms en 5 s"
$vivas = { "amable=$(@(Get-Process amable -ErrorAction SilentlyContinue).Count) terca=$(@(Get-Process terca -ErrorAction SilentlyContinue).Count) node=$(@(Get-Process node -ErrorAction SilentlyContinue).Count)" }
& $log "vivas: $(& $vivas)"
& $at 676 92; Start-Sleep 1; [T]::Save('preguntar'); & $k '{ESC}' 800; & $log "cancelar: $(& $vivas)"
& $at 676 92; & $k '{ENTER}' 3500; & $log "cerrar la primera: $(& $vivas), aviso de cierre: $(Test-Path C:\demo\cerrada.txt)"
& $at 676 92; & $k '{ENTER}' 3500; & $log "cerrar la segunda: $(& $vivas)"; [T]::Move(5, 500); Start-Sleep 1; [T]::Save('fondo-despues')
& $at 100 294; [T]::Save('g-indice'); & $at 480 92
0..6 | % { [T]::Move(5, 500); Start-Sleep -Milliseconds 300; [T]::Save("en$_"); & $at 620 526 }
& $at 646 38; [T]::Move(5, 500); Start-Sleep -Milliseconds 300; [T]::Save('es'); & $log "idioma: $(Get-Content "$cfg\config.ini" | sls '^idioma')"
& $at 480 188; [T]::Move(5, 500); Start-Sleep -Milliseconds 300; [T]::Save('es2')
[void][T]::PostMessage((& $win), 0x10, $z, $z); Start-Sleep 2; $p.Refresh(); & $log "cerrado todo: privada $([int]($p.PrivateMemorySize64/1MB)) MB"
