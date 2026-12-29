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
Set-Content "$cfg\config.ini" "app = C:\Windows\explorer.exe`ntema = oscuro`nposicion = izquierda" -Encoding utf8; $p = Start-Process ./target/release/dockito.exe '--inicio' -PassThru; Start-Sleep 4



$z = [IntPtr]::Zero; $null_ = [NullString]::Value
$win = { [T]::FindWindow('DockitoAjustes', $null_) }
$at = { param($x, $y) $r = New-Object T+R; [void][T]::GetWindowRect((& $win), [ref]$r); $e = [int](($r.Rr - $r.L - 760) / 2); [T]::Move($r.L + $e + $x, $r.B - $e - 560 + $y); [T]::Click(); Start-Sleep -Milliseconds 450 }

& $log "con ajustes ya hechos no salta: $((& $win) -eq 0)"
[void][T]::PostMessage([T]::FindWindow('Dockito', $null_), 0x8002, $z, $z); Start-Sleep 2; & $at 100 252; [T]::Move(5, 700); Start-Sleep -Milliseconds 300; [T]::Save('indice')
& $at 480 92; [T]::Move(5, 700); Start-Sleep -Milliseconds 300; [T]::Save('primeros')
& $at 676 38; & $at 480 332; $ver = { Get-Content "$cfg\config.ini" | sls '^cambiar_apps' }
& $log "antes: $(& $ver)"; & $at 480 392; & $log "clic: $(& $ver)"; [T]::Save('apagado'); & $at 480 392; & $log "clic: $(& $ver)"
