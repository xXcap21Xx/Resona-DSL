// Casos de la sección 6.1 (lexemas que se solapan) dentro de un programa
// válido: pasa las fases léxica y sintáctica. Los dos casos de retroceso
// (2.5e+x y 3.x) están en lexico_retrocesos.res, porque no forman un programa.

// sistema y si/simular son reservadas; simulacion es ID.
sistema simulacion {
  // m y ms son unidades; m1 y mss son ID. 0.05m es REAL y luego UNIDAD.
  masa m1 = 0.05m;
  masa mss = 2.5e5 kg / 2 ms;
  // entre es reservada; entrada es ID.
  resorte entrada entre m1 y mss = 1 N/m;
  // p1.desp es ID, PUNTO, ID. >= gana sobre > porque es más largo.
  si (p1.desp >= 0.05 m && p1.desp > a / b) { // a / b es división; esto es comentario
    alerta "tab:\t comillas:\" barra:\\";
  }
  si (a == b || a != b && !(a < b) && a <= b) { alerta "operadores"; }
  simular 10 s paso 1 ms;
}
