# Catálogo de errores de Resona

Lista de todos los errores que puede reportar el compilador hasta el momento.
Se actualiza cada vez que una fase agrega un error nuevo.

| Fase | Estado |
|---|---|
| Léxica | 7 errores (abajo) |
| Sintáctica | 11 errores (abajo) |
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
`ejemplos/ok_solapes.res`, un programa válido, y `ejemplos/lexico_retrocesos.res`, que solo pasa la fase léxica).
Si el resultado no tiene sentido, lo rechazará la fase sintáctica.

| Entrada | Tokens |
|---|---|
| `2.5e+x` | `REAL 2.5`, `ID e`, `OP_ARIT +`, `ID x` (exponente incompleto: retrocede) |
| `3.x` | `ENTERO 3`, `PUNTO`, `ID x` (punto sin decimales: retrocede) |
| `0.05m` | `REAL 0.05`, `UNIDAD m` |
| `m1`, `mss` | `ID` (no son unidades porque la palabra completa no coincide) |

## Errores sintácticos

Los detecta `src/parser.rs`. La fase sintáctica solo se ejecuta si la léxica no tuvo errores, así que aquí todos
los tokens son válidos: el problema es el **orden** en que aparecen, según `gramatica.ebnf`.

Reglas de la fase sintáctica:

- **Modo pánico**: al encontrar un error se guarda, se descartan tokens hasta un punto seguro y se sigue
  analizando, para reportar todos los errores del archivo. Los puntos seguros son: después de un `;`, antes de una
  palabra que inicia sentencia (`masa`, `resorte`, `amortiguador`, `si`, `simular`, `alerta`), antes de una `}`, y
  después de un bloque `{ ... }` completo (se salta entero, contando las llaves anidadas).
- El token culpable **no** se consume, para que el `^` apunte a él. La excepción es el `;` que falta (error 5).
- **Sin cascada**: si un error cae en el mismo token que el anterior, no se reporta, porque es consecuencia de
  aquel. Ejemplo: en `si (x > 1) alerta "a";` falta la `{`; el parser se recupera justo en `alerta` y, sin esta
  regla, la reportaría otra vez como "fuera de un `si`". Lo mismo pasa si el archivo se corta a media sentencia: solo
  se reporta el error de esa sentencia, no también la `}` que le falta al sistema en el mismo lugar.
- Si hubo errores, no se construye el árbol sintáctico.

| # | Mensaje | Causa | Ejemplo | Posición que se reporta |
|---|---|---|---|---|
| 1 | `se esperaba X, pero se encontró Y` | Falta un token que la regla exige en ese lugar | `masa p2 400 kg;` (falta `=`) | El token encontrado |
| 2 | `el programa debe empezar con 'sistema', pero se encontró Y` | El archivo no empieza con `sistema` (o está vacío) | `masa p1 = 1 kg;` | El primer token |
| 3 | `se esperaba un elemento del sistema ('masa', 'resorte', 'amortiguador', 'si' o 'simular'), pero se encontró Y` | Una sentencia del sistema empieza con un token que no inicia ningún elemento | `= 3;` | El token encontrado |
| 4 | `'alerta' solo puede ir dentro de un bloque 'si'` | `alerta` directo en el sistema | `alerta "x";` | `alerta` |
| 5 | `falta ';' al final de la sentencia (después venía Y)` | Sentencia sin `;` | `masa p1 = 500 kg` | Justo después del último token de la sentencia |
| 6 | `se esperaba una expresión (un número, un nombre o '('), pero se encontró Y` | Falta un valor donde va una expresión | `= * 900 N*s/m` | El token encontrado |
| 7 | `no se pueden encadenar comparaciones; usa '&&' (por ejemplo 'a < b && b < c')` | Dos operadores relacionales seguidos | `0 m < p1.desp < 1 m` | El segundo operador |
| 8 | `falta '}' para cerrar X abierto en la línea N (se encontró Y)` | Un bloque (`sistema` o `si`) no se cerró | `si (...) { alerta "a";` y luego `masa ...` | Lo que se encontró en lugar de `}` |
| 9 | `se esperaba el fin del archivo (solo puede haber un sistema por archivo), pero se encontró Y` | Hay algo después de la `}` del sistema | `sistema Otro { }` | El primer token sobrante |
| 10 | `hay demasiados niveles anidados (el máximo es 64: paréntesis, signos o bloques 'si' uno dentro de otro)` | Más de 64 niveles de `(`, `-`, `!`, `^` o `si` dentro de `si` | 65 paréntesis: `((((...1...))))` | El primer token del nivel 65 |
| 11 | `la sentencia tiene demasiados operadores (el máximo es 256)` | Más de 256 operadores en una sola sentencia | `1+1+1+...` con 257 `+` | El operador 257 |

`Y` es el lexema del token entre comillas (`'masa'`), o `el fin del archivo`.

### Detalles

**1. Token esperado.** Es el error general de `Parser::expect` y aparece con distintos `X` según la regla:
`'='`, `'entre'`, `'y'`, `'paso'`, `'('`, `')'`, `'{'`, el nombre del sistema/masa/resorte/amortiguador,
`'suelo' o el nombre de una masa` (en `conexion`), `una cadena entre comillas después de 'alerta'`,
`el nombre de una propiedad después de '.'` (en `p1.`) y `'alerta' o 'si' dentro del bloque` (en el cuerpo de un
`si`).

**2. Programa sin `sistema`.** Es el único error que detiene el análisis de inmediato: sin `sistema` no hay
bloque donde recuperarse.

**5. Falta `;`.** El parser se da cuenta al ver el token siguiente, que muchas veces ya está en la otra línea.
Por eso el error se marca al final del token anterior, donde debía ir el `;`.

**7. Comparaciones encadenadas.** En matemáticas `0 < x < 1` es común, pero la gramática dice
`comparacion = expr [ OP_REL expr ]`: una sola comparación. Se reporta con un mensaje propio en lugar del
genérico `se esperaba ')'`.

**8. Falta `}`.** Para el `sistema` se detecta al llegar al fin del archivo. Para un `si` se detecta también al
encontrar `masa`, `resorte`, `amortiguador` o `simular`: esas sentencias no pueden ir dentro de un `si`, así que lo
más probable es que falte la `}`. El bloque se termina ahí y el análisis sigue con esa sentencia como parte del
sistema, sin errores en cascada.

**10 y 11. Límites.** No vienen de la gramática sino de la máquina. El parser es recursivo: cada nivel anidado es
una llamada más y ocupa espacio en la pila del programa (1 MB en Windows). Sin el límite 10, unos 120 paréntesis
anidados hacían que el compilador se cayera con "stack overflow" en vez de reportar un error. El límite 11 existe
porque una suma muy larga (`1+1+...`) no anida llamadas al analizarla, pero produce un árbol muy alto, y
recorrerlo para dibujarlo o liberarlo también llenaba la pila. Ningún programa real se acerca a estos límites. Se
verifican en `Parser::anidado` y `Parser::contar_operador`.

### Lo que NO es error sintáctico

La gramática acepta estos casos; si no tienen sentido, los rechazará la fase semántica.

| Entrada | Por qué es válida |
|---|---|
| `masa p = 5 m;` | La unidad no se revisa aquí: que una masa no esté en metros es un error **semántico** |
| `resorte k entre p9 y p1 = ...` con `p9` sin declarar | Declaraciones y referencias se revisan en la fase semántica |
| `500 kg * 2` | Es `(500 kg) * 2`: un `*` solo es parte de la unidad si después viene otra unidad |
| `2 m^2` | Es `2` con unidad `m^2`: un `^` después de una unidad es parte de ella si le sigue un entero |
| `si (p1.desp > 1 m) { }` | Un bloque vacío está permitido |

## Errores de la herramienta (no del programa)

No son errores de compilación: indican un problema al leer o escribir el archivo.

| Dónde | Mensaje | Código de salida |
|---|---|---|
| Línea de comandos | `uso: resona <archivo> [--tokens \| --ast]` (falta el archivo u opción desconocida) | `2` |
| Línea de comandos | `no se pudo leer <ruta>: <motivo>` | `2` |
| Interfaz gráfica | `no se pudo abrir: <motivo>` | — |
| Interfaz gráfica | `no se pudo guardar: <motivo>` | — |

## Dónde probarlos

- `ejemplos/error_lexico.res` produce los 7 tipos de error léxico (8 errores en total, porque el tipo 1 aparece
  dos veces: `@` y `#`):

  ```
  cargo run -- ejemplos/error_lexico.res --tokens
  ```

- `ejemplos/error_sintactico.res` produce 11 errores sintácticos, uno por cada línea incorrecta, y cubre los
  errores 1, 3, 4, 5, 6, 7, 8 y 9 (el 1 aparece cuatro veces: `'='`, `'y'`, `'paso'` y `'alerta' o 'si'`). El
  error 2 no cabe en el mismo archivo porque detiene el análisis; lo cubre la prueba `error_programa_sin_sistema`.
  Los errores 10 y 11 necesitan programas enormes; los cubren `error_limite_de_anidamiento` y
  `error_limite_de_operadores`.

  ```
  cargo run -- ejemplos/error_sintactico.res
  ```

- En la interfaz gráfica: **Ejemplos → Programa con errores léxicos** (o **sintácticos**) y luego **Compilar** (F5).
- Pruebas automáticas: las que empiezan con `error_` en `tests/fases.rs`.
