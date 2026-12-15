// Programa con errores léxicos: el analizador debe reportarlos todos.
sistema Edificio {
  masa p1 = 500 @ kg;
  masa p2 = 400 kg #
  si (p1.desp > 0.05 m & p2.desp > 1 m) { alerta "sin cerrar; }
  alerta "escape \q malo";
  masa p3 = 99999999999999999999 kg;
  masa p4 = 1.5e400 kg;
  rete k1 entre suelo y p1 = 2.5e5 N/m;
  si (p1.desp > 1 m | p2.desp > 1 m) { alerta "doble falla"; }
  masaa p5 = 300 kg;
}
