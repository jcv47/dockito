using System; using System.Drawing; using System.Windows.Forms;
class J { [STAThread] static void Main(string[] a){ var f=new Form{Text="Juego de prueba",BackColor=Color.DarkGreen,StartPosition=FormStartPosition.Manual};
 if(a.Length>0&&a[0]=="ventana"){f.Bounds=new Rectangle(150,120,600,400);} else {f.FormBorderStyle=FormBorderStyle.None; f.Bounds=Screen.PrimaryScreen.Bounds;}
 f.Controls.Add(new Label{Text="JUEGO",Font=new Font("Arial",40),ForeColor=Color.White,AutoSize=true,Location=new Point(150,150)}); Application.Run(f);} }
