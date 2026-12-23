/* Reusable Mode 0 SAS trace header for OpenSAS */
options notes mprint mlogic symbolgen mcompilenote=all source source2 fullstimer msglevel=i;
%macro trace_step(step_id=, stage=, in_ds=, out_ds=);
  %put TRACE_STEP|step=&step_id.|stage=&stage.|in=&in_ds.|out=&out_ds.|syscc=&syscc.|syserr=&syserr.;
%mend;
