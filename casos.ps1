# Matriz del editor de video
mkdir "$env:TEMP\m" -Force | Out-Null; Copy-Item muestras/sonido.mp4 "$env:TEMP\m\v.mp4"; $env:VIDEO = "$env:TEMP\m\v.mp4"
cargo test every_edit -- --ignored --nocapture 2>&1 | Select-String 'MATRIZ|panicked|result' | % { "$_" } | Tee-Object out\matriz.txt
Get-ChildItem "$env:TEMP\m\m *.mp4" | % { Copy-Item $_ ("out\" + $_.Name.Replace(' ','_')) }
