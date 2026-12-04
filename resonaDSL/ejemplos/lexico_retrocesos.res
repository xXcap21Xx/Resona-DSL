// Casos de retroceso de la sección 6.1. Solo es una demostración de la fase
// léxica: no tiene errores léxicos, pero no es un programa, así que la fase
// sintáctica lo rechaza. Véanse los tokens con:
//   cargo run -- ejemplos/lexico_retrocesos.res --tokens

// Exponente incompleto: q5 no tiene dígito, retrocede a q3.
// Tokens: REAL(2.5), ID(e), OP_ARIT(+), ID(x)
2.5e+x

// Punto sin decimales: q2 no tiene dígito, retrocede a q1.
// Tokens: ENTERO(3), PUNTO, ID(x)
3.x
