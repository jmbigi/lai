# Monitorización de energía con RAPL

**Módulo:** `lai_rust/src/benchmark/rapl.rs`
**Vigente desde:** 2026-12-06
**Estado:** implementado; lectura real solo en kernels Linux con `powercap`.

---

## 1. Qué mide

RAPL (*Running Average Power Limit*) expone contadores de energía en
`/sys/class/powercap/intel-rapl*`. LAI lee los dominios:

| Dominio | `name` típico | Uso |
|---|---|---|
| Package | `package-0` … `package-3` | CPU + uncore |
| DRAM | `dram`, `dram-0`, `dram-1` | Controlador de memoria, si existe |

Los dominios `core`, `uncore` y `psys` se ignoran para mantener la lectura
simple y comparable.

---

## 2. API

| Función | Devuelve |
|---|---|
| `RaplMonitor::new()` | Monitor con las zonas descubiertas, o `Err` si no hay `powercap` |
| `RaplMonitor::from_base_path(path)` | Igual, pero leyendo otra raíz (tests o `LAI_RAPL_PATH`) |
| `is_available()` | `true` si `new()` funciona |
| `read()` | `RaplSnapshot { package_uj, dram_uj, timestamp }` |
| `start()` | Guarda la línea base |
| `stop()` | `(package_wh, dram_wh, duration_secs)` desde la línea base |
| `measure(f)` | Ejecuta `f` y devuelve su resultado + energía |
| `measure_async(f)` | Versión async de `measure` |
| `energy_per_1k_tokens(tokens, wh)` | `Wh/1000 tokens`, o `None` si no es calculable |
| `measure_with_rapl(f)` | Wrapper async que devuelve `Option<f64>` de energía |

Conversión: `1 Wh = 3 600 000 000 µJ`. La diferencia usa `saturating_sub`
porque los contadores pueden envolver.

---

## 3. Configuración

| Variable | Efecto | Default |
|---|---|---|
| `LAI_RAPL_PATH` | Raíz alternativa a `/sys/class/powercap` | `/sys/class/powercap` |
| `LAI_RAPL_ZONES` | Lista separada por comas: `package`, `dram`, ambas | ambas |

Valores desconocidos en `LAI_RAPL_ZONES` se ignoran; si la lista no deja
ninguna zona válida se conservan ambas (no se desactiva la medición por error
de tecleo).

---

## 4. Requisitos y permisos

- Kernel Linux con `powercap` y `intel_rapl` (Intel/AMD modernos).
- Lectura de `energy_uj`: normalmente root o grupo `powercap`. Sin permiso, la
  lectura devuelve `Err`; no se inventa un valor.

Comprobar disponibilidad:

```bash
ls /sys/class/powercap/intel-rapl:0/energy_uj
cat /sys/class/powercap/intel-rapl:0/name
```

---

## 5. Uso en `lai measure`

`lai measure <modelo> <clase>` mide tiempo, tokens y —si RAPL está disponible—
energía. Si no lo está, la energía se declara ausente (`None`), nunca `0`.

Regla 11: las cifras de energía solo se publican cuando se midieron en este
equipo, con una variable cambiada a la vez.

---

## 6. Límites declarados

- RAPL mide el **paquete**, no el proceso: incluye el resto de la actividad de
  la CPU durante la ventana. Para aislar el modelo hay que minimizar otra carga.
- No hay integración de muestras periódicas: `measure` toma inicio y fin. Para
  ventanas largas con posible *wrap* del contador, usar `start`/`stop` cerca de
  la operación.
- `dram` no está disponible en todos los equipos (sobre todo en algunos
  portátiles).

---

## 7. Tests

`cargo test benchmark::rapl` usa un árbol `powercap` falso en un directorio
temporal (`from_base_path`) y comprueba:

- descubrimiento de zonas `package`/`dram`;
- suma de varias zonas del mismo dominio;
- delta correcto entre `start` y `stop` (µJ → Wh);
- `stop` sin `start` devuelve error;
- `energy_per_1k_tokens` con tokens o energía cero devuelve `None`;
- `LAI_RAPL_ZONES` filtra dominios.

---

## 8. Referencias

- https://www.kernel.org/doc/html/latest/power/powercap/powercap.html
- Intel SDM Vol. 3B, §14.9 (RAPL)
- `lai_rust/src/benchmark/rapl.rs`
