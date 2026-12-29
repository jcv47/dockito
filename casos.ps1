Add-Type -AssemblyName System.Windows.Forms
Add-Type -MemberDefinition @'
[DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
public static void AltEspacio(){ keybd_event(0x12,0,0,IntPtr.Zero); keybd_event(0x20,0,0,IntPtr.Zero); System.Threading.Thread.Sleep(40); keybd_event(0x20,0,2,IntPtr.Zero); keybd_event(0x12,0,2,IntPtr.Zero); }
'@ -Name K -Namespace X
$docs = [Environment]::GetFolderPath('MyDocuments'); mkdir "$docs\Trabajo" -Force | Out-Null
'a' > "$docs\Trabajo\Informe musica 2024.txt"; 'b' > "$docs\Informe final.txt"; 'c' > "$docs\M$([char]0xFA)sica favorita.txt"
$fg = { $s = New-Object Text.StringBuilder 99; [void][T]::GetClassName([T]::GetForegroundWindow(), $s, 99); $s.ToString() }
$k = { param($t, $ms = 700) [System.Windows.Forms.SendKeys]::SendWait($t); Start-Sleep -Milliseconds $ms }
Set-Content "$cfg\config.ini" "app = C:\Windows\explorer.exe`ntema = oscuro" -Encoding utf8

$p = Start-Process ./target/release/dockito.exe '--inicio' -PassThru; Start-Sleep 4
[X.K]::AltEspacio(); Start-Sleep -Milliseconds 600; & $k 'musica' 2500; [T]::Save('01-sin-indice'); & $k '{ESC}'
Set-Service WSearch -StartupType Manual; Start-Service WSearch
for ($t = 0; $t -lt 60; $t += 3) { Start-Sleep 3; try { $c = New-Object -ComObject ADODB.Connection; $c.Open("Provider=Search.CollatorDSO;Extended Properties='Application=Windows';"); $r = $c.Execute("SELECT TOP 5 System.ItemUrl FROM SYSTEMINDEX WHERE SCOPE='file:' AND CONTAINS(System.FileName, '`"favorita*`"')"); $u = $r.GetString(2, -1, '', "`n", ''); & $log "indice a los $t s: $u"; break } catch { $e = "$_" } }
foreach ($q in 'musica', "m$([char]0xFA)sica") { $c = New-Object -ComObject ADODB.Connection; $c.Open("Provider=Search.CollatorDSO;Extended Properties='Application=Windows';"); $r = $c.Execute("SELECT TOP 5 System.ItemUrl FROM SYSTEMINDEX WHERE SCOPE='file:' AND CONTAINS(System.FileName, '`"$q*`"')"); $n = 0; while (-not $r.EOF) { $n++; $r.MoveNext() }; & $log "$($q.Length) letras, tilde $($q -match [char]0xFA): $n" }
[X.K]::AltEspacio(); Start-Sleep -Milliseconds 600; & $k 'musica' 2500; [T]::Save('02-con-indice'); & $k '{ESC}'
Start-Process ./target/release/dockito.exe '--inicio'; Start-Sleep 2
$h = [T]::FindWindow('DockitoAjustes', [NullString]::Value); $r = New-Object T+R; [void][T]::GetWindowRect($h, [ref]$r)
[T]::Move($r.L + 114, $r.T + 157); [T]::Click(); Start-Sleep 1; [T]::Save('03-ajustes')
