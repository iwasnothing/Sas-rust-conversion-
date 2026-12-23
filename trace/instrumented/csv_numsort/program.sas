options notes mprint mlogic symbolgen mcompilenote=all source source2 fullstimer msglevel=i;
libname src "inputs";
libname target "output";

proc sort data=src.nums out=target.sorted;
  by id;
run;
