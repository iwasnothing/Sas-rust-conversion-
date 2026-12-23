options notes mprint mlogic symbolgen mcompilenote=all source source2 fullstimer msglevel=i;
libname s "inputs/te.sas7bdat";
libname target "output";

data target.te;
  set s.te;
run;
