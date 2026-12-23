options notes mprint mlogic symbolgen mcompilenote=all source source2 fullstimer msglevel=i;
/*=============================================================================
* INFILE + FILE external text I/O: read a delimited text file line by line,
* then write each record back out through a FILE destination (a round trip).
*============================================================================*/
data _null_;
  infile "inputs/people.txt" dlm="," ;
  input name $ age;
  length line $40;
  line = catx(",", name, age);
  file "output/people.csv";
  if _N_ <= 25 then putlog "TRACE_PDV|step=infile_roundtrip|n=" _N_ "|" name= age= line=;
  put line;
run;
