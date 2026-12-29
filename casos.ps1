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


$sh = New-Object -ComObject Shell.Application
$tab = { param($n) [X.K]::Down(18); [X.K]::Tap(9); Start-Sleep -Milliseconds 700; [T]::Save($n); & $log "$n panel propio: $([T]::FindWindow('DockitoCambiar', [NullString]::Value) -ne 0)"; [X.K]::Tap(27); [X.K]::Up(18); Start-Sleep -Milliseconds 500 }
& $tab '01-encendido'
$f = New-Object Windows.Forms.Form; $f.FormBorderStyle = 'None'; $f.BackColor = 'Black'; $f.Bounds = New-Object Drawing.Rectangle 0,0,1440,900; $f.StartPosition = 'Manual'; $f.Show(); $f.Activate(); 1..30 | % { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 100 }
& $log "pantalla completa: $([X.K]::Fg())"; & $tab '02-completa'; $f.Close(); [Windows.Forms.Application]::DoEvents(); Start-Sleep 3; & $tab '03-de-vuelta'
Set-Content "$cfg\config.ini" "app = C:\Windows\explorer.exe`ntema = oscuro`nfinder = no`ncambiar_apps = no" -Encoding utf8; Start-Sleep 3
& $tab '04-apagado'; $sh.Open("$d\Proyectos"); Start-Sleep 4; & $log "finder apagado: $([X.K]::Wins())"; [T]::Save('05-explorador')
Set-Content "$cfg\config.ini" "app = C:\Windows\explorer.exe`ntema = oscuro" -Encoding utf8; Start-Sleep 3; & $log "encendido con uno ya abierto: $([X.K]::Wins())"
& $tab '06-encendido'
[void][T]::PostMessage([T]::FindWindow('Dockito', [NullString]::Value), 0x10, [IntPtr]::Zero, [IntPtr]::Zero); Start-Sleep 3; & $log "dockito cerrado: $($p.HasExited)"
& $tab '07-cerrado'; $sh.Open("$d\Facturas"); Start-Sleep 4; & $log "sin dockito: $([X.K]::Wins())"
