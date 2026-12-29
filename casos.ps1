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


Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.Runtime.InteropServices; using System.Diagnostics;
public static class G {
 [DllImport("user32.dll",SetLastError=true)] static extern bool PaintDesktop(IntPtr dc);
 [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern IntPtr CreateFile(string n,uint a,uint s,IntPtr p,uint c,uint f,IntPtr t);
 public static string Desk(){ using(var m=new Bitmap(1440,900)){ bool ok; var w=Stopwatch.StartNew(); using(var g=Graphics.FromImage(m)){ var dc=g.GetHdc(); ok=PaintDesktop(dc); g.ReleaseHdc(dc);} m.Save("out/escritorio.png"); return ok+" "+Marshal.GetLastWin32Error()+" "+w.ElapsedMilliseconds+"ms"; } }
 public static string Lcd(){ var h=CreateFile(@"\\.\LCD",0xC0000000,3,IntPtr.Zero,3,0,IntPtr.Zero); return h+" "+Marshal.GetLastWin32Error(); }
}
'@
& $log "PaintDesktop: $([G]::Desk())"
& $log "LCD: $([G]::Lcd())"
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$asTask = ([System.WindowsRuntimeSystemExtensions].GetMethods() | ? { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
$await = { param($op, $t) $x = $asTask.MakeGenericMethod($t).Invoke($null, @($op)); [void]$x.Wait(8000); $x.Result }
[void][Windows.UI.Notifications.Management.UserNotificationListener,Windows.UI.Notifications.Management,ContentType=WindowsRuntime]
[void][Windows.UI.Notifications.ToastNotificationManager,Windows.UI.Notifications,ContentType=WindowsRuntime]
[void][Windows.Data.Xml.Dom.XmlDocument,Windows.Data.Xml.Dom,ContentType=WindowsRuntime]
[void][Windows.Devices.Radios.Radio,Windows.System.Devices,ContentType=WindowsRuntime]
try {
 $x = New-Object Windows.Data.Xml.Dom.XmlDocument; $x.LoadXml('<toast><visual><binding template="ToastGeneric"><text>Titulo de prueba</text><text>Cuerpo de prueba</text></binding></visual></toast>')
 [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe').Show((New-Object Windows.UI.Notifications.ToastNotification $x)); Start-Sleep 2
} catch { & $log "toast: $_" }
try {
 $l = [Windows.UI.Notifications.Management.UserNotificationListener]::Current
 & $log "acceso antes: $($l.GetAccessStatus())"
 & $log "acceso: $(& $await $l.RequestAccessAsync() ([Windows.UI.Notifications.Management.UserNotificationListenerAccessStatus]))"
 $n = & $await $l.GetNotificationsAsync(1) ([System.Collections.Generic.IReadOnlyList[Windows.UI.Notifications.UserNotification]])
 & $log "notificaciones: $($n.Count)"
 $n | % { & $log " - $($_.Id) app=$($_.AppInfo.DisplayInfo.DisplayName) aumid=$($_.AppInfo.AppUserModelId) texto=$(($_.Notification.Visual.Bindings[0].GetTextElements() | % Text) -join ' / ')" }
} catch { & $log "escucha: $($_.Exception.InnerException) $_" }
try { $r = & $await ([Windows.Devices.Radios.Radio]::GetRadiosAsync()) ([System.Collections.Generic.IReadOnlyList[Windows.Devices.Radios.Radio]]); & $log "radios: $($r.Count)" } catch { & $log "radios: $_" }
Get-ChildItem "$env:APPDATA\Microsoft\Windows\Recent" -Filter *.lnk | select -First 5 | % { & $log "reciente: $($_.Name)" }
