/* ===== csv_numsort (empty_partition) ===== */
libname src "inputs";
libname target "output";

proc sort data=src.nums out=target.sorted;
  by id;
run;

/* ===== dm (empty_partition) ===== */
/*=============================================================================
* Study: DEMO-001
* Domain: DM (Demographics)
* Description: SDTM DM domain derived from the raw SUBJECTS enrolment listing.
*============================================================================*/

libname source "inputs" access=readonly;
libname target "output";

data target.dm;
    length STUDYID  $10
           DOMAIN   $2
           USUBJID  $20
           SUBJID   $4
           RFSTDTC  $10
           RFENDTC  $10
           RFXSTDTC $10
           RFXENDTC $10
           RFICDTC  $10
           SITEID   $4
           BRTHDTC  $10
           AGE       8
           AGEU     $5
           SEX      $1
           RACE     $60
           ETHNIC   $40
           ARMCD    $8
           ARM      $40
           ACTARMCD $8
           ACTARM   $40
           COUNTRY  $3;

    set source.subjects;

    STUDYID = "DEMO-001";
    DOMAIN  = "DM";
    SUBJID  = PATNO;
    SITEID  = CENTER;
    USUBJID = catx("-", STUDYID, SITEID, SUBJID);

    /* ISO 8601 dates: re-emit the raw text through a numeric date so a bad
       value fails at input() instead of passing through unchanged */
    if FIRSTDOSE ne "" then RFSTDTC = put(input(FIRSTDOSE, yymmdd10.), yymmdd10.);
    if LASTDOSE  ne "" then RFENDTC = put(input(LASTDOSE,  yymmdd10.), yymmdd10.);
    if CONSENT   ne "" then RFICDTC = put(input(CONSENT,   yymmdd10.), yymmdd10.);
    if DOB       ne "" then BRTHDTC = put(input(DOB,       yymmdd10.), yymmdd10.);
    RFXSTDTC = RFSTDTC;
    RFXENDTC = RFENDTC;

    /* Age at first dose, whole years; unknown when either date is missing */
    if DOB ne "" and FIRSTDOSE ne "" then do;
        AGE  = floor(yrdif(input(DOB, yymmdd10.), input(FIRSTDOSE, yymmdd10.), "ACT/ACT"));
        AGEU = "YEARS";
    end;

    SEX     = upcase(strip(GENDER));
    RACE    = upcase(strip(RACE));
    ETHNIC  = upcase(strip(ETHN));
    COUNTRY = upcase(strip(CTRY));

    /* Planned arm decoded from the randomisation code; actual arm equals planned
       in this listing (no treatment switches) */
    ARMCD = upcase(strip(ARMCODE));
    select (ARMCD);
        when ("PBO") ARM = "Placebo";
        when ("ACT") ARM = "Active 10 mg";
        otherwise    ARM = "";
    end;
    ACTARMCD = ARMCD;
    ACTARM   = ARM;

    label STUDYID  = 'Study Identifier'
          DOMAIN   = 'Domain Abbreviation'
          USUBJID  = 'Unique Subject Identifier'
          SUBJID   = 'Subject Identifier'
          RFSTDTC  = 'Subject Reference Start Date/Time'
          RFENDTC  = 'Subject Reference End Date/Time'
          RFXSTDTC = 'Referent Start Date/Time of Treatment'
          RFXENDTC = 'Referent End Date/Time of Treatment'
          RFICDTC  = 'Date of Informed Consent'
          SITEID   = 'Study Site Identifier'
          BRTHDTC  = 'Date/Time of Birth'
          AGE      = 'Age'
          AGEU     = 'Age Units'
          SEX      = 'Sex'
          RACE     = 'Race'
          ETHNIC   = 'Ethnic Group'
          ARMCD    = 'Planned Arm Code'
          ARM      = 'Description of Planned Arm'
          ACTARMCD = 'Actual Arm Code'
          ACTARM   = 'Description of Actual Arm'
          COUNTRY  = 'Country';

    drop PATNO CENTER CTRY DOB CONSENT FIRSTDOSE LASTDOSE GENDER ETHN ARMCODE;
run;

/* ===== errgate_diskkeep (empty_partition) ===== */
/* GAP-errgatereplaces, the CROSS-RUN half: the member exists ONLY ON DISK.

   main's `loadLibInputs` deliberately does NOT preload a `data <libref.x>`
   OUTPUT target, so a member written by an EARLIER RUN is invisible to
   `lib.find` — and that is precisely the clinical case, a failing rerun of
   yesterday's program silently emptying yesterday's data set. The in-Library
   check alone does not cover it; the fix reuses BUG-existdisk's disk probe.

   PROC COPY is the way to stage that state inside ONE run: it writes through
   the libref EAGERLY (GAP-proccopy) and does NOT register `target.survivor` in
   the Library, so when the failing step below runs, the member is on disk and
   nowhere else. Ordinary `data target.x;` output is only flushed at end of run,
   which would not reproduce it.

   Pre-fix, this left output/survivor.csv holding the single column `z` and no
   rows. Re-runnable: PROC COPY rewrites the 3 observations every run.

   BUG-nofixturepinsrc: this fixture's POINT is that the run fails while the
   data survives, so the exit code is half of what it asserts — and until now
   the runner ignored it, so "the outputs are right" would have passed even at
   rc 0. A step error is the user's SAS being wrong: D-009 rc 1.
   expect-rc: 1 */

libname target "output";

data survivor;
  input id k $ v;
  datalines;
1 aa 10
2 bb 20
3 cc 30
;
run;

proc copy in=work out=target;
  select survivor;
run;

/* FAILING STEP, LAST — the undefined-GOTO compile-time gate (exec.zig:3916). */
data target.survivor;
  length z 8;
  goto nowhere;
run;

/* ===== errgate_notreplaced (empty_partition) ===== */
/* GAP-errgatereplaces — a step STOPPED by an error must not REPLACE an existing
   member, but must still CREATE one for a NEW name. Both halves in ONE step,
   because a step ERROR errhalt-skips every later step (BUG-errhalt), so a
   fixture gets exactly one failing step and it has to be last.

   Language Reference: Concepts printed p.175 (Example Code 8.6, pdf index 192, offset +17):
     "WARNING: Data set WORK.TEST was not replaced because this step was
      stopped."
   and the SAME example's following `proc print data=test` reports
     "NOTE: No variables in data set WORK.TEST."
   rather than "does not exist" — so the stopped step still left a member
   behind. That is the two-case rule this fixture pins.

   BUG-nofixturepinsrc: the failing step is the whole premise, so the exit code
   is pinned too (D-009 rc 1 — the user's SAS is what is wrong). Both program
   fixtures that legitimately exit non-zero now say so; the other 168 stay
   unpinned, which is why the marker is opt-in.
   expect-rc: 1

   Pre-fix (verified on a clean-rebuilt baseline binary): the compile-time gate
   at exec.zig:770 `return`s rather than erroring, so main.zig's `lib.put` still
   fired and TARGET.KEEPER — a live 3-observation member — came out with 0 rows
   and the failing step's schema. Asserting the ERROR alone passes with the bug;
   what has to be pinned is the SURVIVOR'S CONTENT, which is expected/keeper.csv.

   The failing step names TWO outputs on purpose: the extra output went through
   its own `lib.put` (up front, before the step even ran) and was equally
   destroyed — patching only the primary would have left the sibling broken. */

libname target "output";

/* A live 3-observation permanent member with its own schema. */
data target.keeper;
  input id k $ v;
  datalines;
1 aa 10
2 bb 20
3 cc 30
;
run;

/* FAILING STEP, LAST. `fresh` is a NEW name (primary output) and must still be
   created with 0 rows and its compile-time columns; `target.keeper` already
   exists (extra output) and must survive untouched. The gate is the undefined
   GOTO label (exec.zig:3916, compileProgram — one of the 8 GATED sites). */
data target.fresh target.keeper;
  length fa $3 fb 8;
  goto nowhere;
run;

/* ===== errgate_stoppedschema (empty_partition) ===== */
/* GATEFIX-1 — a DATA step STOPPED AT COMPILE TIME still creates every NEW
   output member, with 0 observations and the step's FULL compile-time
   variable list, and the DATA-statement KEEP=/DROP=/RENAME= options applied.

   SAS 9.4 run (OPTIONS NOSYNTAXCHECK so every step is
   attempted); each step logs
     "WARNING: The data set WORK.<X> may be incomplete.  When this step was
      stopped there were 0 observations and <N> variables."
   and DICTIONARY.COLUMNS gave the names/order pinned in expected/*.csv:
     c1 fa fb | c2 fa fb y z | c3a, c3b x q | c4 fa | c5 i c l x w | c6 y q
     c7 a b z t | c8 ga k | c9 x y | c10 i c y | c11 y i c z | c12 r f k2

   Why each case exists (the step is stopped at a different gate, or a
   different statement declares the variables):
     c1  LENGTH-declared variables only (the shape that regressed: the LENGTH
         statement is defined in the declare walk, which the early gate skipped,
         so the member had 0 variables and could not be stored at all)
     c2  assignments before AND after the failing statement
     c3  two NEW members: the extra output gets the columns too
     c4  KEEP= option on a new member     c8  RENAME= + DROP= options
     c5  SET columns, then LENGTH, then assignments
     c6  the SET itself fails (KEEP= of an unknown variable): the source
         columns are not defined, the rest of the step still is
     c7  INPUT- and ATTRIB LENGTH=-declared variables
     c9  WHERE with no input data set    c10 LENGTH type conflict after SET
     c11 LEAVE outside a DO loop         c12 RETAIN / FORMAT / KEEP statement
   The last step (c13) re-pins the other half of the rule in the same step: an
   EXISTING member is not replaced and its own DROP= option is NOT applied to
   the survivor (expected/keeper.csv is its original content), while the new
   sibling follows the c2 rule. c13 was not a separate SAS run.
   expect-rc: 1 */

options nosyntaxcheck;
libname t "output";

data src; i=1; c='a'; run;
data t.keeper; k=7; run;

data t.c1; length fa $3 fb 8; goto nowhere; run;
data t.c2; length fa $3 fb 8; y=1; goto nowhere; z=2; run;
data t.c3a t.c3b; x=1; length q 8; goto nowhere; run;
data t.c4(keep=fa); length fa $3 fb 8; goto nowhere; run;
data t.c5; set src; length l 8; x=1; goto nowhere; w=2; run;
data t.c6; set src(keep=nope); y=1; length q $2; run;
data t.c7; input a b $; attrib z length=$5; goto nowhere; t=1;
datalines;
1 x
;
run;
data t.c8(rename=(fa=ga) drop=fb); length fa $3 fb 8; k=1; goto nowhere; run;
data t.c9; x=1; where x>0; y=2; run;
data t.c10; set src; length i $3; y=2; run;
data t.c11; y=1; set src; leave; z=2; run;
data t.c12; retain r 5; format f date9.; label lb='x'; keep r f k2; k2=1; goto nowhere; run;
data t.c13 t.keeper(drop=k); q=1; k=2; goto nowhere; run;

/* ===== infile_file (empty_partition) ===== */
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
  put line;
run;

/* ===== libname_dir (empty_partition) ===== */
/*=============================================================================
* Directory LIBNAME: `libname src "inputs"` points at a directory; the member
* `src.te` is auto-discovered as inputs/te.xpt and read via the XPORT engine
* (engine picked by extension). A fictional-study SDTM Trial-Elements table.
*============================================================================*/
libname src "inputs" access=readonly;
libname target "output";

data target.te;
  set src.te;
run;

/* ===== proc_datasets (empty_partition) ===== */
/*=============================================================================
* Synthetic data. Fixture for CLIN-datasets: PROC DATASETS core sub-statements.
* APPEND extra onto base (row-matched by name), MODIFY renames a column and sets
* label/format, DELETE drops a scratch member, CHANGE renames the member. The
* renamed+appended member is written out to be diffed. Exercises PROC DATASETS
* APPEND / MODIFY(RENAME,LABEL,FORMAT) / DELETE / CHANGE.
*============================================================================*/
libname source "inputs" access=readonly;
libname target "output";

data base;  set source.base;  run;
data extra; set source.extra; run;
data tmp;   set source.tmp;   run;

proc datasets library=work nolist;
    append base=base data=extra;
    modify base;
        rename x=score;
        label score="Test Score";
        format score 8.2;
    delete tmp;
    change base=combined;
quit;

data target.proc_datasets; set combined; run;

/* ===== sas7bdat_read (empty_partition) ===== */
libname s "inputs/te.sas7bdat";
libname target "output";

data target.te;
  set s.te;
run;

/* ===== sql_bestfmt (empty_partition) ===== */
/*=============================================================================
* Synthetic data. Regression guard for BUG-sqlbestfmt: a fractional PROC SQL
* aggregate result must render with the BEST12. format (matching the DATA step),
* not Zig's full-precision {d}. avg over each group gives non-integer means.
*============================================================================*/
libname source "inputs" access=readonly;
libname target "output";

data d; set source.d; run;

proc sql;
    create table target.sql_bestfmt as
    select g, avg(v) as m, sum(v) as s, avg(v) / 3 as third
    from d
    group by g
    order by g;
quit;

/* ===== sql_ordercase (empty_partition) ===== */
/*=============================================================================
* Synthetic data. Regression guard for BUG-ordercase: PROC SQL ORDER BY a CASE
* expression must sort by the CASE key (not fall back to unsorted order).
* Rows with x>20 get key 1 (first), others key 2; ties keep input order.
*============================================================================*/
libname source "inputs" access=readonly;
libname target "output";

data d; set source.d; run;

proc sql;
    create table target.sql_ordercase as
    select x, case when x > 20 then 1 else 2 end as k
    from d
    order by case when x > 20 then 1 else 2 end, x;
quit;

/* ===== xport_read (empty_partition) ===== */
libname src "inputs";
libname target "output";

data target.te;
  set src.te;
run;

