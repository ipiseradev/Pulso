# 🫀 pulso

**Monitor de APIs en tu terminal.** Uptime, latencia (promedio y p95) y errores en un dashboard en vivo. Un solo binario, sin dependencias, sin cuenta, sin nada que instalar en un servidor.

> 📽️ _Acá va el GIF del dashboard (ver "Cómo grabar el GIF" abajo)_

```bash
pulso watch api.miapp.com/health api.github.com
```

## Instalación

**Descargá el binario** para tu sistema desde [Releases](https://github.com/ipiseradev/Pulso/releases) (Windows, macOS, Linux), o con Rust:

```bash
cargo install --git https://github.com/ipiseradev/Pulso
```

## Uso

```bash
# Dashboard en vivo con URLs sueltas (agrega https:// solo; localhost usa http://)
pulso watch api.miapp.com/health localhost:3000/ping

# Con un archivo de configuración
pulso init              # crea pulso.toml de ejemplo
pulso watch             # usa ./pulso.toml

# Chequeo único para CI: sale con código 1 si algo falla
pulso check api.miapp.com/health --max-latency 500
```

| Tecla | Acción |
|-------|--------|
| `↑` `↓` (o `j` `k`) | elegir endpoint |
| `r` | reiniciar estadísticas |
| `q` / `Esc` | salir |

### Opciones

- `-i, --interval <seg>`: cada cuánto chequear (default 5)
- `-t, --timeout <seg>`: timeout por request (default 10)
- `-c, --config <archivo>`: usar otro archivo de configuración

### `pulso.toml`

```toml
interval_secs = 5
timeout_secs = 10

[[endpoint]]
name = "Mi API"
url = "https://api.ejemplo.com/health"
expected_status = 200   # opcional: si no, cualquier 2xx es OK

[[endpoint]]
name = "API privada"
url = "https://api.ejemplo.com/v1/me"
headers = { Authorization = "Bearer TU_TOKEN" }
```

### En CI (GitHub Actions)

```yaml
- run: pulso check https://api.miapp.com/health --max-latency 800
```

## Qué mide

- **Latencia**: tiempo hasta recibir los headers de la respuesta.
- **Uptime**: % de chequeos exitosos desde que arrancó (o desde la última `r`).
- **P95** y **promedio**: sobre los últimos 240 chequeos exitosos.
- Un chequeo falla por timeout, error de conexión, o código distinto al esperado.

## Apoyar el proyecto

pulso es gratis y de código abierto. Si te ahorró un dolor de cabeza, podés Aportar tu granito de arena dejo mi Alias (No Es para nada Obligatorio):

☕ **Ncho2006 (A nombre de Ignacio Pisera)** · o dejale una ⭐ al repo que tambien me sirve mucho.

## Cómo grabar el GIF

Con [VHS](https://github.com/charmbracelet/vhs): escribí un `demo.tape` que ejecute `pulso watch ...`, esperá unos segundos y corré `vhs demo.tape`. Mostrá una API que anda, una lenta y una caída: es lo que más llama la atención.

## Desarrollo

```bash
cargo test
cargo run -- watch api.github.com
```

## Licencia

MIT