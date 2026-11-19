# Catálogo de errores de Resona

Lista de todos los errores que puede reportar el compilador hasta el momento.
Se actualiza cada vez que una fase agrega un error nuevo.

| Fase | Estado |
|---|---|
| Léxica | 7 errores (abajo) |
| Sintáctica | pendiente |
| Semántica | pendiente |

## Cómo se reporta un error

Cada error tiene **fase**, **mensaje** y **posición** (línea:columna, desde 1). La línea de comandos lo muestra
con la línea del programa y un `^` bajo la columna:

```
error léxico: '&' suelto no es un operador; ¿quisiste escribir '&&'?
  --> ejemplos/error_lexico.res:5:24
   |
  5|   si (p1.desp > 0.05 m & p2.desp > 1 m) { alerta "sin cerrar; }
   |                        ^
```

Reglas de la fase léxica:

- **No se detiene en el primer error**: reporta todos los del archivo.
- Por cada lexema inválido emite un token `ERROR_LEX` con el texto culpable (se ve en la tabla de tokens) y
  guarda el mensaje en la lista de errores. Hay **exactamente un `ERROR_LEX` por error**.
- Si hubo algún error, la fase sintáctica no se ejecuta.
- El programa termina con código de salida `1` cuando hay errores de compilación.

## Errores léxicos

| # | Mensaje | Causa | Ejemplo | Posición que se reporta |
|---|---|---|---|---|
| 1 | `carácter no reconocido 'X'` | Carácter que no inicia ningún patrón del lenguaje | `500 @ kg`, `masa año`, `#` | El carácter |
| 2 | `'&' suelto no es un operador; ¿quisiste escribir '&&'?` | `&` sin otro `&` después | `a & b` | El `&` |
| 3 | `'\|' suelto no es un operador; ¿quisiste escribir '\|\|'?` | `\|` sin otro `\|` después | `a \| b` | El `\|` |
| 4 | `cadena sin cerrar: falta la comilla '"' antes del fin de la línea` | La cadena llega al fin de línea o de archivo sin `"` de cierre | `alerta "limite;` | La comilla de apertura |
| 5 | `escape inválido '\X': solo se permiten \n, \t, \" y \\` | Barra invertida seguida de otro carácter | `"ab\qcd"` | La `\` |
| 6 | `el número entero 'N' es demasiado grande` | El entero no cabe en 64 bits (máx. 9223372036854775807) | `99999999999999999999` | Inicio del número |
| 7 | `el número real 'N' está fuera de rango` | El real es infinito al convertirlo a `f64` | `1e999`, `1.5e400` | Inicio del número |

### Detalles

**1. Carácter no reconocido.** El alfabeto de Resona es ASCII: las letras con acento o `ñ` fuera de una cadena o
comentario son error (`masa año` falla en la `ñ`). Dentro de una cadena o un comentario `//` se permite cualquier
carácter. Se detecta en `Lexer::symbol`, en la rama final del `match`.

**2 y 3. `&` y `|` sueltos.** En el autómata, los estados q16 (`&`) y q18 (`|`) no son de aceptación: solo
aceptan al leer el segundo carácter (q17 `&&`, q19 `||`). Se detecta en `Lexer::symbol`.

**4. Cadena sin cerrar.** Las cadenas no pueden ocupar varias líneas. El lexema del `ERROR_LEX` va desde la
comilla hasta el fin de la línea, y el análisis sigue en la línea siguiente. Se detecta en `Lexer::string`
(estado q24).

**5. Escape inválido.** Solo valen `\n`, `\t`, `\"` y `\\`. Si una cadena tiene varios escapes inválidos se reporta
**solo el primero**, pero se lee la cadena hasta su comilla de cierre para no provocar errores en cascada. Toda la
cadena queda como un solo `ERROR_LEX`. Se detecta en `Lexer::string` (estado q25).

**6 y 7. Número fuera de rango.** El autómata de números acepta el lexema, pero falla la conversión a valor: un
entero se guarda como `i64` y un real como `f64`. Se detecta en `Lexer::number`.

### Lo que NO es error léxico

Estos casos parecen errores pero el lexer los acepta porque **sí** se pueden partir en tokens válidos (ver
`ejemplos/ok_solapes.res`). Si el resultado no tiene sentido, lo rechazará la fase sintáctica.

| Entrada | Tokens |
|---|---|
| `2.5e+x` | `REAL 2.5`, `ID e`, `OP_ARIT +`, `ID x` (exponente incompleto: retrocede) |
| `3.x` | `ENTERO 3`, `PUNTO`, `ID x` (punto sin decimales: retrocede) |
| `0.05m` | `REAL 0.05`, `UNIDAD m` |
| `m1`, `mss` | `ID` (no son unidades porque la palabra completa no coincide) |

## Errores de la herramienta (no del programa)

No son errores de compilación: indican un problema al leer o escribir el archivo.

| Dónde | Mensaje | Código de salida |
|---|---|---|
| Línea de comandos | `uso: resona <archivo> [--tokens]` (falta el archivo) | `2` |
| Línea de comandos | `no se pudo leer <ruta>: <motivo>` | `2` |
| Interfaz gráfica | `no se pudo abrir: <motivo>` | — |
| Interfaz gráfica | `no se pudo guardar: <motivo>` | — |

## Dónde probarlos

- `ejemplos/error_lexico.res` produce los 7 tipos de error léxico (8 errores en total, porque el tipo 1 aparece
  dos veces: `@` y `#`):

  ```
  cargo run -- ejemplos/error_lexico.res --tokens
  ```

- En la interfaz gráfica: **Ejemplos → Programa con errores** y luego **Compilar** (F5).
- Pruebas automáticas: las que empiezan con `error_` en `tests/fases.rs`.
