# Consolidated SAS Execution Trace Report

## Scenario: `normal`

| Step ID | Exit Code | Inputs (nobs) | Outputs (nobs) | PDV Probes |
| :--- | ---: | :--- | :--- | ---: |
| `csv_numsort` | 0 | csv_numsort__nums(3) | csv_numsort__sorted(3) | 0 |
| `dm` | 0 | dm__subjects(4) | dm__dm(4) | 4 |
| `errgate_diskkeep` | 1 | inline | errgate_diskkeep__survivor(3) | 0 |
| `errgate_notreplaced` | 1 | inline | errgate_notreplaced__fresh(0), errgate_notreplaced__keeper(3) | 0 |
| `errgate_stoppedschema` | 1 | inline | errgate_stoppedschema__c1(0), errgate_stoppedschema__c10(0), errgate_stoppedschema__c11(0), errgate_stoppedschema__c12(0), errgate_stoppedschema__c13(0), errgate_stoppedschema__c2(0), errgate_stoppedschema__c3a(0), errgate_stoppedschema__c3b(0), errgate_stoppedschema__c4(0), errgate_stoppedschema__c5(0), errgate_stoppedschema__c6(0), errgate_stoppedschema__c7(0), errgate_stoppedschema__c8(0), errgate_stoppedschema__c9(0), errgate_stoppedschema__keeper(1) | 0 |
| `infile_file` | 0 | infile_file__people(3) | infile_file__people(3) | 3 |
| `libname_dir` | 0 | libname_dir__te(5) | libname_dir__te(5) | 0 |
| `proc_datasets` | 0 | proc_datasets__base(2), proc_datasets__extra(2), proc_datasets__tmp(1) | proc_datasets__proc_datasets(4) | 0 |
| `sas7bdat_read` | 0 | sas7bdat_read__te(2) | sas7bdat_read__te(2) | 0 |
| `sql_bestfmt` | 0 | sql_bestfmt__d(8) | sql_bestfmt__sql_bestfmt(3) | 0 |
| `sql_ordercase` | 0 | sql_ordercase__d(5) | sql_ordercase__sql_ordercase(5) | 0 |
| `xport_read` | 0 | xport_read__te(5) | xport_read__te(5) | 0 |

## Scenario: `edge_nulls_dups`

| Step ID | Exit Code | Inputs (nobs) | Outputs (nobs) | PDV Probes |
| :--- | ---: | :--- | :--- | ---: |
| `csv_numsort` | 0 | csv_numsort__nums(6) | csv_numsort__sorted(6) | 0 |
| `dm` | 0 | dm__subjects(4) | dm__dm(4) | 4 |
| `errgate_diskkeep` | 1 | inline | errgate_diskkeep__survivor(3) | 0 |
| `errgate_notreplaced` | 1 | inline | errgate_notreplaced__fresh(0), errgate_notreplaced__keeper(3) | 0 |
| `errgate_stoppedschema` | 1 | inline | errgate_stoppedschema__c1(0), errgate_stoppedschema__c10(0), errgate_stoppedschema__c11(0), errgate_stoppedschema__c12(0), errgate_stoppedschema__c13(0), errgate_stoppedschema__c2(0), errgate_stoppedschema__c3a(0), errgate_stoppedschema__c3b(0), errgate_stoppedschema__c4(0), errgate_stoppedschema__c5(0), errgate_stoppedschema__c6(0), errgate_stoppedschema__c7(0), errgate_stoppedschema__c8(0), errgate_stoppedschema__c9(0), errgate_stoppedschema__keeper(1) | 0 |
| `infile_file` | 0 | infile_file__people(3) | infile_file__people(3) | 3 |
| `libname_dir` | 0 | libname_dir__te(5) | libname_dir__te(5) | 0 |
| `proc_datasets` | 0 | proc_datasets__base(3), proc_datasets__extra(2), proc_datasets__tmp(1) | proc_datasets__proc_datasets(5) | 0 |
| `sas7bdat_read` | 0 | sas7bdat_read__te(2) | sas7bdat_read__te(2) | 0 |
| `sql_bestfmt` | 0 | sql_bestfmt__d(6) | sql_bestfmt__sql_bestfmt(3) | 0 |
| `sql_ordercase` | 0 | sql_ordercase__d(7) | sql_ordercase__sql_ordercase(7) | 0 |
| `xport_read` | 0 | xport_read__te(5) | xport_read__te(5) | 0 |

## Scenario: `empty_partition`

| Step ID | Exit Code | Inputs (nobs) | Outputs (nobs) | PDV Probes |
| :--- | ---: | :--- | :--- | ---: |
| `csv_numsort` | 0 | csv_numsort__nums(0) | csv_numsort__sorted(0) | 0 |
| `dm` | 0 | dm__subjects(0) | dm__dm(0) | 0 |
| `errgate_diskkeep` | 1 | inline | errgate_diskkeep__survivor(3) | 0 |
| `errgate_notreplaced` | 1 | inline | errgate_notreplaced__fresh(0), errgate_notreplaced__keeper(3) | 0 |
| `errgate_stoppedschema` | 1 | inline | errgate_stoppedschema__c1(0), errgate_stoppedschema__c10(0), errgate_stoppedschema__c11(0), errgate_stoppedschema__c12(0), errgate_stoppedschema__c13(0), errgate_stoppedschema__c2(0), errgate_stoppedschema__c3a(0), errgate_stoppedschema__c3b(0), errgate_stoppedschema__c4(0), errgate_stoppedschema__c5(0), errgate_stoppedschema__c6(0), errgate_stoppedschema__c7(0), errgate_stoppedschema__c8(0), errgate_stoppedschema__c9(0), errgate_stoppedschema__keeper(1) | 0 |
| `infile_file` | 0 | infile_file__people(0) | infile_file__people(0) | 0 |
| `libname_dir` | 0 | libname_dir__te(5) | libname_dir__te(5) | 0 |
| `proc_datasets` | 1 | proc_datasets__base(0), proc_datasets__extra(0), proc_datasets__tmp(0) | proc_datasets__proc_datasets(0) | 0 |
| `sas7bdat_read` | 0 | sas7bdat_read__te(2) | sas7bdat_read__te(2) | 0 |
| `sql_bestfmt` | 0 | sql_bestfmt__d(0) | sql_bestfmt__sql_bestfmt(0) | 0 |
| `sql_ordercase` | 0 | sql_ordercase__d(0) | sql_ordercase__sql_ordercase(0) | 0 |
| `xport_read` | 0 | xport_read__te(5) | xport_read__te(5) | 0 |

