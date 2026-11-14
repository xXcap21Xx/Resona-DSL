// Edificio de dos pisos
sistema Edificio {
  masa p1 = 500 kg;
  masa p2 = 400 kg;
  resorte k1 entre suelo y p1 = 2.5e5 N/m;
  resorte k2 entre p1 y p2 = 1.8e5 N/m;
  amortiguador c1 entre suelo y p1 = 900 N*s/m;
  si (p1.desp > 0.05 m) { alerta "limite"; }
  simular 10 s paso 0.01 s;
}
