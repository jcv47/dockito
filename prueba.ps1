$ErrorActionPreference = 'Continue'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms @"
using System; using System.Drawing; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
public static class T {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L,T,Rr,B; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint a,uint b,IntPtr c,uint d);
  [StructLayout(LayoutKind.Sequential)] public struct AI { public uint cb; public int on; }
  [DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint a,uint b,ref AI c,uint d);
  public static void Anim(){ var a=new AI{cb=8,on=1}; SystemParametersInfo(0x49,8,ref a,3); SystemParametersInfo(0x1043,0,(IntPtr)1,3); }
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f,int x,int y,int d,IntPtr e);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h,int c);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out R r);
  [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c,string t);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h,int x,int y,int w,int hh,bool r);
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(System.Drawing.Point p);
  [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h,System.Text.StringBuilder s,int n);
  public static string At(int x,int y){ var s=new System.Text.StringBuilder(99); GetClassName(WindowFromPoint(new System.Drawing.Point(x,y)),s,99); return s.ToString(); }
  public static void Move(int x,int y){ SetCursorPos(x-1,y); mouse_event(1,1,0,0,IntPtr.Zero); Thread.Sleep(30); SetCursorPos(x,y); }
  public static void Click(){ mouse_event(2,0,0,0,IntPtr.Zero); Thread.Sleep(60); mouse_event(4,0,0,0,IntPtr.Zero); }
  public static void Wheel(int d){ mouse_event(0x800,0,0,d,IntPtr.Zero); }
  public static void Drag(int dx,int dy){ mouse_event(2,0,0,0,IntPtr.Zero); for(int i=1;i<=10;i++){ mouse_event(1,dx/10,dy/10,0,IntPtr.Zero); Thread.Sleep(30);} mouse_event(4,0,0,0,IntPtr.Zero); }
  [DllImport("user32.dll")] static extern int GetSystemMetrics(int i);
  static Bitmap Shot(){ var b=new Rectangle(0,0,GetSystemMetrics(0),GetSystemMetrics(1)); var m=new Bitmap(b.Width,b.Height,System.Drawing.Imaging.PixelFormat.Format24bppRgb); using(var g=Graphics.FromImage(m)) g.CopyFromScreen(0,0,0,0,m.Size); return m; }
  public static void Save(string n){ using(var m=Shot()) m.Save("out/"+n+".png"); }
  // Recorta la parte de arriba (el notch) a tamano real, lo mas rapido posible.
  public static void Top(string n,int ms,int w,int h,int cols,Action a){
    var l=new List<Bitmap>(); var at=new List<long>(); bool stop=false; var sw=Stopwatch.StartNew(); int x=(System.Windows.Forms.Screen.PrimaryScreen.Bounds.Width-w)/2;
    var th=new Thread(()=>{ while(!stop){ at.Add(sw.ElapsedMilliseconds); var m=new Bitmap(w,h,System.Drawing.Imaging.PixelFormat.Format24bppRgb); using(var g=Graphics.FromImage(m)) g.CopyFromScreen(x,0,0,0,m.Size); l.Add(m); } }); th.Start();
    Thread.Sleep(40); if(a!=null)a(); Thread.Sleep(ms); stop=true; th.Join(); int rows=(l.Count+cols-1)/cols;
    using(var s=new Bitmap(w*cols,(h+4)*rows)) using(var g=Graphics.FromImage(s)) using(var f=new Font("Arial",8)){
      for(int i=0;i<l.Count;i++){ g.DrawImage(l[i],i%cols*w,i/cols*(h+4),w-4,h); g.DrawString(at[i]+"",f,Brushes.Red,i%cols*w+1,i/cols*(h+4)+h-13); l[i].Dispose(); } s.Save("out/"+n+".png"); }
  }
  // Crop
  // Graba ms milisegundos y guarda una hoja con los cuadros.
  public static void Rec(string n,int ms,int cols,double k,Action a){
    var l=new List<Bitmap>(); var at=new List<long>(); bool stop=false; var sw=Stopwatch.StartNew();
    var th=new Thread(()=>{ while(!stop){ at.Add(sw.ElapsedMilliseconds); l.Add(Shot()); } }); th.Start();
    Thread.Sleep(80); a(); Thread.Sleep(ms); stop=true; th.Join();
    int w=(int)(l[0].Width*k),h=(int)(l[0].Height*k),rows=(l.Count+cols-1)/cols;
    using(var s=new Bitmap(w*cols,h*rows)) using(var g=Graphics.FromImage(s)) using(var f=new Font("Arial",9)){
      for(int i=0;i<l.Count;i++){ g.DrawImage(l[i],i%cols*w,i/cols*h,w-2,h-2); g.DrawString(at[i]+"",f,Brushes.Red,i%cols*w+4,i/cols*h+h/2); l[i].Dispose(); }
      s.Save("out/"+n+".png"); }
  }
}
"@
[T]::SetProcessDPIAware() | Out-Null
mkdir out -Force | Out-Null
[T]::Anim()
$log = { param($m) Write-Host $m; Add-Content out/log.txt $m }
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
& $log "pantalla $($b.Width)x$($b.Height) windows $([Environment]::OSVersion.Version)"
$cfg = "$env:APPDATA\Dockito"; mkdir $cfg -Force | Out-Null
. ./casos.ps1
if (Test-Path "$cfg\depura.txt") { Copy-Item "$cfg\depura.txt" out }
Get-ChildItem $cfg | % { & $log $_.Name }
if (Test-Path "$cfg\error.txt") { & $log (Get-Content "$cfg\error.txt" -Raw) }
