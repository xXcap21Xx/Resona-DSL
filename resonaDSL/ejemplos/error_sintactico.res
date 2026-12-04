// Programa con errores sintácticos: el analizador debe reportarlos todos.
// No tiene errores léxicos: todos los tokens son válidos, pero el orden no.
sistema Edificio {
  masa p1 = 500 kg
  masa p2 400 kg;
  resorte k1 entre suelo p1 = 2.5e5 N/m;
  amortiguador c1 entre suelo y p1 = * 900 N*s/m;
  alerta "fuera de lugar";
  si (0 m < p1.desp < 1 m) { alerta "rango"; }
  si (p1.desp > 0.05 m) {
    alerta "limite";
  masa p3 = 300 kg;
  simular 10 s 0.01 s;
  si (p2.desp > 1 m) { 5; }
  = 3;
}
sistema Otro { }
