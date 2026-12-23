options notes mprint mlogic symbolgen mcompilenote=all source source2 fullstimer msglevel=i;
libname src "inputs";
libname target "output";

data target.te;
  set src.te;
run;
