# Diccionario de errores de Resona

Lista de todos los errores que puede reportar el compilador hasta el momento, cada uno con su código: del 101 al
199 son léxicos y del 201 al 299 sintácticos. Se actualiza cada vez que una fase agrega un error nuevo.

En el código, el diccionario está en `src/diccionario.rs`: cada error que crean el analizador léxico y el sintáctico
lleva su código (`CodigoError`). La pestaña **Errores** de la interfaz gráfica muestra el diccionario completo y
marca en rojo los errores que aparecieron en el programa compilado, con su línea y columna. La prueba
`diccionario_coincide_con_errores_md` revisa que cada código del diccionario esté en este archivo.

| Fase | Estado |
|---|---|
| Léxica | 8 errores (abajo) |
| Sintáctica | 11 errores (abajo) |
| Semántica | pendiente |

## Cómo se reporta un error

Cada error tiene **código**, **fase**, **mensaje** y **posición** (línea:columna, desde 1). La línea de comandos lo
muestra con su código, la línea del programa y un `^` bajo la columna:

```
error léxico 102: '&' suelto no es un operador; ¿quisiste escribir '&&'?
  --> ejemplos/error_lexico.res:5:24
   |
  5|   si (p1.desp > 0.05 m & p2.desp > 1 m) { alerta "sin cerrar; }
   |                        ^
```

Reglas de la fase léxica:

- **No se detiene en el primer error**: reporta todos los errores del archivo, aunque haya varios en la misma
  línea (la línea 5 de `ejemplos/error_lexico.res` tiene dos).
- Por cada lexema inválido emite un token `ERROR_LEX` con el texto culpable (queda en la lista de tokens). Cada
  error reportado tiene su `ERROR_LEX`; un `ERROR_LEX` que es cascada de otro queda en la lista, pero sin mensaje.
- **Sin errores en cascada** (en `Lexer::quitar_cascadas`). Un error en cascada es uno que solo aparece como
  consecuencia de otro. En el léxico pasa cuando una sola equivocación con comillas, `//` o `&&` desacomoda el resto
  de la línea: si falta la comilla que abre `"hora: 10:30"`, el texto se lee como código y cada `:` da su propio
  error; si a un comentario le falta una `/`, cada acento del comentario da otro.
  1. **Corrección única.** En cada línea con dos o más errores se prueban cambios de **un solo lugar** (ver
     `mejor_correccion`): quitar un carácter cualquiera; poner una comilla justo después de `alerta` (el único lugar
     donde van cadenas); completar un `&&`, un `||` o un `//`; o poner `//` si la línea es la continuación de un
     comentario partido con un Enter (solo si sus errores son de texto: acentos, `ñ`, `:`). Si un cambio hace
     desaparecer dos o más errores sin crear otros, todos venían de la misma equivocación: se reporta el primero,
     con una pista entre paréntesis (por ejemplo `(parece que falta o sobra una comilla '"' en esta línea)`), y los
     demás se descartan. Los errores que el cambio no explica son independientes y se reportan todos.
  2. **Cadena partida.** Si una cadena se quedó sin cerrar porque alguien la partió con un Enter, su resto queda en
     la línea siguiente hasta una comilla que la cierra (la línea siguiente tiene un número impar de comillas). Ese
     resto sale como un `ERROR_LEX` sin mensaje (ver `Lexer::resto_de_cadena`) y lo que viene después de la comilla
     se analiza normalmente, así que sus errores sí se reportan.
  3. **Reservada cortada.** Si un carácter equivocado parte una palabra reservada (`sist:ma`, `@asa`), el pedazo que
     queda pegado a él parece una reservada mal escrita. Solo se reporta el carácter (ver `es_pedazo_cortado`).
  4. **Cómo se midió.** Con dos pruebas, para no cambiar un problema por otro:
     - **Sin cascadas:** a dos programas válidos se les cambió **un solo carácter** (borrarlo, insertar uno o
       reemplazarlo) en todas las posiciones: 8 882 casos con error léxico. Sin estas reglas, el 7.9 % daba más de
       un error; con ellas, 12 casos (0.14 %), casi todos un `&&` o un comentario partidos en dos líneas.
     - **Sin perder errores reales:** a 10 000 líneas se les cambiaron **dos caracteres** separados. El filtro de
       cascadas solo junta dos errores reales en 13 casos (0.13 %), dos equivocaciones pegadas junto a `alerta` que
       de verdad no se pueden distinguir de una sola.
- **La fase sintáctica corre aunque haya errores léxicos**, para reportar todos los errores de una vez (por ejemplo,
  una reservada mal escrita y un `;` que falta más abajo). Antes de analizar, cada `ERROR_LEX` se cambia por el token
  que casi seguro se quiso escribir (ver `Parser::con_errores_lexicos`): una reservada mal escrita por la reservada
  (`resort` → `resorte`), `&`/`|` sueltos por `&&`/`||`, un número fuera de rango por un número y una cadena con un
  escape inválido por una cadena. Los demás `ERROR_LEX` (carácter no reconocido, cadena sin cerrar, pedazos en
  cascada) se quitan, y los errores sintácticos de esa línea no se reportan: serían consecuencia del léxico. Tampoco
  se reporta un error sintáctico justo en un token reparado (`masa mas = 1 kg;`: `mas` → `masa`, y faltaría el
  nombre). Todos los errores se muestran juntos, en orden de línea y columna.
- El programa termina con código de salida `1` cuando hay errores de compilación.

## Errores léxicos

| Código | Mensaje | Causa | Ejemplo | Posición que se reporta |
|---|---|---|---|---|
| 101 | `carácter no reconocido 'X'` | Carácter que no inicia ningún patrón del lenguaje | `500 @ kg`, `masa año`, `#` | El carácter |
| 102 | `'&' suelto no es un operador; ¿quisiste escribir '&&'?` | `&` sin otro `&` después | `a & b` | El `&` |
| 103 | `'\|' suelto no es un operador; ¿quisiste escribir '\|\|'?` | `\|` sin otro `\|` después | `a \| b` | El `\|` |
| 104 | `cadena sin cerrar: falta la comilla '"' antes del fin de la línea` | La cadena llega al fin de línea o de archivo sin `"` de cierre | `alerta "limite;` | La comilla de apertura |
| 105 | `escape inválido '\X': solo se permiten \n, \t, \" y \\` | Barra invertida seguida de otro carácter | `"ab\qcd"` | La `\` |
| 106 | `el número entero 'N' es demasiado grande` | El entero no cabe en 64 bits (máx. 9223372036854775807) | `99999999999999999999` | Inicio del número |
| 107 | `el número real 'N' está fuera de rango` | El real es infinito al convertirlo a `f64` | `1e999`, `1.5e400` | Inicio del número |
| 108 | `'X' no es una palabra de Resona; ¿quisiste escribir 'R'?` | Palabra reservada mal escrita: letras de menos, de más, cambiadas o en mayúsculas | `rete`, `masaa`, `rezorte`, `enter`, `Masa` | Inicio de la palabra |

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

**8. Palabra reservada mal escrita.** En el autómata de palabras (q7), el lexema completo se busca en la tabla de
reservadas; si no está, antes de aceptarlo como `ID` se revisa si es **cualquiera** de las once reservadas mal escrita
(ver `reservada_mal_escrita` en `src/lexer.rs`). Es error si cumple una de estas dos reglas:

- **Es un recorte**: se obtiene borrando letras de la reservada, empieza con la misma letra y conserva más de la mitad
  (`rete` por `resorte`). Con menos letras (`re`, `ma`) no se sabe qué se quiso escribir y se queda como `ID`.
- **Se parece mucho**: se convierte en la reservada con pocos cambios. Un cambio es quitar, agregar o reemplazar una
  letra, o intercambiar dos vecinas. Las mayúsculas y las letras repetidas seguidas (`masaaa`) no cuentan como cambio.

| Reservadas | Cambios permitidos | Ejemplos de error | Siguen siendo `ID` |
|---|---|---|---|
| `y` | 0 (solo repetida) | `yy` | `Y`, `x` |
| `si` | 1, solo con letras de más o al revés | `sii`, `sin`, `is`, `Si` | `ki`, `sa` |
| `masa`, `paso`, `entre`, `suelo`, `alerta` | 1 | `masaa`, `maza`, `enter`, `alarta` | `pisos`, `centro`, `puerta` |
| `sistema`, `resorte`, `simular`, `amortiguador` | 2 | `rezortee`, `resirte`, `cistema` | `soporte`, `simulacion` |

Nunca se revisan:

- los nombres con dígitos o `_` (`p1`, `masa1`, `masa_a`) ni los de una sola letra;
- `piso`, `peso`, `mesa` y `casa`: están a una letra de `paso` o `masa`, pero son buenos nombres (lista
  `NOMBRES_PERMITIDOS`). Si se escriben en lugar de la reservada, lo reporta la fase sintáctica.

Como consecuencia, un nombre no puede parecerse mucho a una reservada: `masa masas = 1 kg;` es error.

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
  después del bloque `{ ... }` de un `si` cuya cabecera se rompió (se salta entero, contando las llaves anidadas).
- El token culpable **no** se consume, para que el `^` apunte a él. La excepción es el `;` que falta (error 205).
- Si hubo errores, no se construye el árbol sintáctico.

### Sin errores en cascada

Un **error en cascada** es un error falso que aparece solo como consecuencia de otro: el programador se equivocó
una vez y el compilador reporta dos o más errores. El parser los evita con estas reglas (en `Parser::reportar`,
`Parser::recuperar`, `Parser::sincronizar` y `Parser::programa`):

1. **Mismo lugar.** Si un error cae en el mismo token que el anterior, no se reporta. Ejemplo: en
   `si (x > 1) alerta "a";` falta la `{`; el parser se recupera justo en `alerta` y la reportaría otra vez como
   "fuera de un `si`". También cubre un archivo que se corta a media sentencia: no se reporta además la `}` que le
   falta al sistema en el mismo lugar.
2. **Pedazo sobrante.** Después de un error, el análisis se reanuda en algún token. Si ese token es el mismo que
   causó el error, o el que va justo después a media línea, lo que sigue es el **resto de la sentencia rota**, no una
   sentencia nueva: sus errores no se reportan hasta que esa sentencia termina. Ejemplo: en `masa p1 = si 500 kg;`
   sobra el `si`; sin esta regla el parser lo tomaría como una sentencia nueva y reportaría también "se esperaba '('
   después de 'si'". En cuanto empieza otra sentencia de verdad, aunque sea **en la misma línea**
   (`masa a = ; masa b 2 kg;`), sus errores sí se reportan.
3. **Falta el `;` o sobra una palabra.** En `masa p1 = 500 masa kg;` y en `masa p = 5 kg resorte k entre p y = 1;`
   pasa lo mismo: después de una expresión completa viene una palabra a media línea. Puede sobrar la palabra o faltar
   el `;` entre dos sentencias. Un pedazo sobrante falla **de inmediato** (`masa kg`), así que solo se ignoran los
   errores de sus dos primeros tokens; si empieza bien (`resorte k entre p y ...`), era una sentencia de verdad y su
   error de más adelante sí se reporta. Lo mismo vale cuando a un `si` le falta su `}` y aparece un elemento del
   sistema: el `si` se da por cerrado ahí y el elemento es una sentencia nueva. Si sobraba (`masa alerta "a";`
   dentro del bloque), falla de inmediato y no se reporta; si es de verdad (`simular 10 s paso 0.01 s` sin `;`),
   su error sí se reporta.
4. **Cabeceras rotas.** Si la cabecera de `sistema` o de un `si` está mal (`sistema && {`, `si (a > ) {`), el error
   se reporta y el parser busca la `{` del bloque para **analizar el cuerpo de todas formas**: sus errores son
   independientes. Si un bloque queda huérfano (`(a > 1) { ... }`, sin la palabra `si`), también se analiza como cuerpo
   de `si`: se reportan sus errores reales, pero su `alerta` no se marca como fuera de lugar.
5. **Llaves que sobran.** Una `{` de más, como en `alerta "a" { }`, o al inicio de una línea, se descarta sola: tomarla
   como bloque se comería la `}` del `si` y lo dejaría sin cerrar. Una `{` que sobra antes de la verdadera
   (`si (p1 { .desp > 1) { alerta ...`) tampoco se confunde: se prefiere la que tiene forma de cuerpo.
6. **Sistema cerrado antes de tiempo.** Si ya hubo errores y después de la `}` del sistema sobra texto que no es otro
   `sistema`, es que una llave desbalanceada cerró el sistema antes de tiempo. En vez de reportar "se esperaba el fin
   del archivo", el parser sigue analizando el resto como parte del sistema, así tampoco pierde los errores
   verdaderos de más abajo.

**Cómo se midió.** Con dos pruebas, para no cambiar un problema por otro:

- **Sin cascadas:** a programas válidos se les metió **una sola** equivocación (borrar, insertar o cambiar un token)
  en todas las posiciones posibles: 13 123 programas. Sin estas reglas, el 25.4 % producía más de un error; con
  ellas, borrar un token produce **siempre un solo error** y quedan 69 casos (0.5 %) con dos. De esos, 52 son una `}`
  reemplazada por otra palabra (`}` → `sistema`): ahí hay dos problemas reales (falta la `}` y sobra la palabra).
- **Sin perder errores reales:** a programas válidos se les metieron **dos** equivocaciones en sentencias distintas
  (1 038 de ellas en la misma línea): 12 000 programas. Solo en 7 (0.06 %) sale un error en vez de dos. Una regla
  anterior, "ignorar el resto de la línea", perdía el segundo error en el 12.9 % de los casos y en **todos** los de la
  misma línea; por eso se cambió por las reglas de arriba.

Las pruebas `error_una_equivocacion_da_un_solo_error` y `error_varios_errores_reales_se_reportan_todos` fijan las dos
cosas.

| Código | Mensaje | Causa | Ejemplo | Posición que se reporta |
|---|---|---|---|---|
| 201 | `se esperaba X, pero se encontró Y` | Falta un token que la regla exige en ese lugar. También un tiempo de `simular` sin su unidad `s` o `ms`, o con otra unidad | `masa p2 400 kg;` (falta `=`), `simular 10 s paso 0.01;` (falta la unidad) | El token encontrado; si a un tiempo le falta la unidad, el número; si falta la `{` de un bloque, justo después del token anterior (como el `;` del 205) |
| 202 | `el programa debe empezar con 'sistema', pero se encontró Y` | El archivo no empieza con `sistema` (o está vacío) | `masa p1 = 1 kg;` | El primer token |
| 203 | `se esperaba un elemento del sistema ('masa', 'resorte', 'amortiguador', 'si' o 'simular'), pero se encontró Y` | Una sentencia del sistema empieza con un token que no inicia ningún elemento | `= 3;` | El token encontrado |
| 204 | `'alerta' solo puede ir dentro de un bloque 'si'` | `alerta` directo en el sistema | `alerta "x";` | `alerta` |
| 205 | `falta ';' al final de la sentencia (después venía Y)` | Sentencia sin `;` | `masa p1 = 500 kg` | Justo después del último token de la sentencia |
| 206 | `se esperaba una expresión (un número, un nombre o '('), pero se encontró Y` | Falta un valor donde va una expresión | `= * 900 N*s/m` | El token encontrado |
| 207 | `no se pueden encadenar comparaciones; usa '&&' (por ejemplo 'a < b && b < c')` | Dos operadores relacionales seguidos | `0 m < p1.desp < 1 m` | El segundo operador |
| 208 | `falta '}' para cerrar X abierto en la línea N (se encontró Y)` | Un bloque (`sistema` o `si`) no se cerró | `si (...) { alerta "a";` y luego `masa ...` | Lo que se encontró en lugar de `}` |
| 209 | `se esperaba el fin del archivo (solo puede haber un sistema por archivo), pero se encontró Y` | Hay algo después de la `}` del sistema | `sistema Otro { }` | El primer token sobrante |
| 210 | `hay demasiados niveles anidados (el máximo es 64: paréntesis, signos o bloques 'si' uno dentro de otro)` | Más de 64 niveles de `(`, `-`, `!`, `^` o `si` dentro de `si` | 65 paréntesis: `((((...1...))))` | El primer token del nivel 65 |
| 211 | `la sentencia tiene demasiados operadores (el máximo es 256)` | Más de 256 operadores en una sola sentencia | `1+1+1+...` con 257 `+` | El operador 257 |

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
| Interfaz gráfica | `no se pudo crear: <motivo>` | — |

## Dónde probarlos

- `ejemplos/error_lexico.res` produce los 8 tipos de error léxico (9 errores en total, porque el 101 aparece
  dos veces: `@` y `#`):

  ```
  cargo run -- ejemplos/error_lexico.res --tokens
  ```

- `ejemplos/error_sintactico.res` produce 11 errores sintácticos, uno por cada línea incorrecta, y cubre los
  errores 201, 203, 204, 205, 206, 207, 208 y 209 (el 201 aparece cuatro veces: `'='`, `'y'`, `'paso'` y `'alerta' o 'si'`). El
  error 202 no cabe en el mismo archivo porque detiene el análisis; lo cubre la prueba `error_programa_sin_sistema`.
  Los errores 210 y 211 necesitan programas enormes; los cubren `error_limite_de_anidamiento` y
  `error_limite_de_operadores`.

  ```
  cargo run -- ejemplos/error_sintactico.res
  ```

- En la interfaz gráfica: presiona **Abrir**, elige `ejemplos/error_lexico.res` (o `error_sintactico.res`) y luego **Compilar** (F5). La pestaña **Errores** muestra el diccionario aunque no se haya compilado.
- Pruebas automáticas: las que empiezan con `error_` en `tests/fases.rs`.
