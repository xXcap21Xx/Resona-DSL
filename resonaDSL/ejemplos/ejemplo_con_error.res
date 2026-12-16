sistea Edifici 
  masa p1 = 500 kg
  masa p2 = 40 kg;
  resote k1 entre suelo y p1 = 2.5e5 N/m;
  reste k2 enre p1 y p2= 1.8e5 N/m;
  amortiguador c1 entre suelo y p1 = 900 N*s/m;
  si (p1.desp > 0.05 m) { alerta "limite"; 
  simular 10  paso 0.01 s
}
