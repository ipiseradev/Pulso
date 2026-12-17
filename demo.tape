# demo.tape — grabá el GIF del dashboard con VHS: https://github.com/charmbracelet/vhs
#   vhs demo.tape   ->   genera demo.gif
#
# Muestra tres endpoints a la vez: uno que anda, uno lento y uno caído.
# Es lo que más llama la atención en el README y en redes.

Output demo.gif

Set Shell bash
Set FontSize 16
Set Width 1200
Set Height 640
Set Padding 20
Set Theme "Catppuccin Mocha"

# Ajustá la ruta al binario si hace falta (o usá `cargo run -- ...`).
Hide
Type "pulso watch api.github.com https://httpbin.org/delay/2 https://caido.ejemplo.test" Enter
Show

# Dejamos correr unos segundos para que se llenen las tendencias y estadísticas.
Sleep 14s

# Navegamos entre endpoints para mostrar el panel de detalle.
Down
Sleep 2s
Down
Sleep 3s

# Salir limpio.
Type "q"
Sleep 1s
