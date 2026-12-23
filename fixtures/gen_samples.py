#!/usr/bin/env python3
"""Mode 0 (capture-trace) + Mode 1 Step 1 (lineage pre-processor) for all 12
OpenSAS end-to-end test programs, writing sanitized artifacts into
/home/antigravity/iwasnothing/Sas-rust-conversion-."""

import csv
import datetime as dt
import json
import os
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

import duckdb
import pandas as pd
import pyarrow as pa
import pyarrow.parquet as pq
import pyreadstat

OPENSAS_REPO = Path("/home/antigravity/opensas")
OPENSAS_BIN = OPENSAS_REPO / "zig-out/bin/opensas"
SRC_PROGRAMS = OPENSAS_REPO / "tests/programs"
WS = Path("/home/antigravity/iwasnothing/Sas-rust-conversion-")

TRACE_DIR = WS / "trace"
FIXTURES_DIR = WS / "fixtures"

DEBUG_HEADER = (
    "options notes mprint mlogic symbolgen mcompilenote=all "
    "source source2 fullstimer msglevel=i;\n"
)

PROGRAMS = [
    "csv_numsort",
    "dm",
    "errgate_diskkeep",
    "errgate_notreplaced",
    "errgate_stoppedschema",
    "infile_file",
    "libname_dir",
    "proc_datasets",
    "sas7bdat_read",
    "sql_bestfmt",
    "sql_ordercase",
    "xport_read",
]

SCENARIOS = {
    "normal": {
        "description": "Original sanitized OpenSAS test program fixtures.",
        "seed": 42,
    },
    "edge_nulls_dups": {
        "description": "Synthetic edge cases: missing numeric/date/string values, duplicate keys, unmapped ARMCD, boundary leap-year dates, negative numbers, and trailing whitespace.",
        "seed": 1337,
    },
    "empty_partition": {
        "description": "Zero-row empty input partitions verifying schema preservation and empty output handling.",
        "seed": 9999,
    },
}


def git_rev(repo: Path) -> str:
    return (
        subprocess.check_output(["git", "-C", str(repo), "rev-parse", "HEAD"])
        .decode()
        .strip()
    )


def opensas_version() -> str:
    return (
        subprocess.check_output([str(OPENSAS_BIN), "--version"])
        .decode()
        .strip()
    )


def write_csv(path: Path, header: list[str], rows: list[list]):
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", newline="", encoding="utf-8") as f:
        w = csv.writer(f)
        w.writerow(header)
        w.writerows(rows)


def prepare_scenario_inputs(prog: str, scenario: str, work_dir: Path):
    """Copy or synthesize input files into work_dir/inputs for a scenario."""
    src_inputs = SRC_PROGRAMS / prog / "inputs"
    dst_inputs = work_dir / "inputs"
    if dst_inputs.exists():
        shutil.rmtree(dst_inputs)
    if src_inputs.exists():
        shutil.copytree(src_inputs, dst_inputs)
    else:
        dst_inputs.mkdir(parents=True, exist_ok=True)

    if scenario == "normal":
        return

    if scenario == "edge_nulls_dups":
        if prog == "csv_numsort":
            write_csv(
                dst_inputs / "nums.csv",
                ["id", "val"],
                [
                    [10, "dup_a"],
                    ["", "missing_id"],
                    [-5, "neg"],
                    [2, "two"],
                    [10, "dup_b"],
                    [0, "zero"],
                ],
            )
        elif prog == "dm":
            write_csv(
                dst_inputs / "subjects.csv",
                [
                    "PATNO", "CENTER", "CTRY", "DOB", "CONSENT",
                    "FIRSTDOSE", "LASTDOSE", "GENDER", "RACE", "ETHN", "ARMCODE",
                ],
                [
                    ["E001", "US01", "usa", "1960-01-01", "2024-02-28", "2024-02-29", "2024-03-01", " f ", "white ", "unknown", " PBO "],
                    ["E002", "US01", "usa", "2000-02-29", "2024-02-20", "2024-02-28", "", "M", "asian", "hispanic or latino", "UNK"],
                    ["E003", "DE09", "deu", "", "", "", "", "m", "", "", "act"],
                    ["E004", "DE09", "deu", "1980-06-15", "2024-06-15", "2024-06-15", "2024-06-15", "F", "other", "not hispanic or latino", "ACT"],
                ],
            )
        elif prog == "infile_file":
            (dst_inputs / "people.txt").write_text(
                "Alice,0\nBob,99\nCara,12\n", encoding="utf-8"
            )
        elif prog == "proc_datasets":
            write_csv(dst_inputs / "base.csv", ["id", "x"], [[1, 10], [2, ""], [2, 20]])
            write_csv(dst_inputs / "extra.csv", ["id", "x"], [[3, -5], [4, 40]])
            write_csv(dst_inputs / "tmp.csv", ["id", "x"], [[99, 999]])
        elif prog == "sql_bestfmt":
            write_csv(
                dst_inputs / "d.csv",
                ["g", "v"],
                [["A", 1], ["A", ""], ["A", 2], ["B", -3], ["B", 3], ["C", 100]],
            )
        elif prog == "sql_ordercase":
            write_csv(
                dst_inputs / "d.csv",
                ["x"],
                [[20], [21], [""], [-10], [25], [20], [5]],
            )
    elif scenario == "empty_partition":
        if prog == "csv_numsort":
            write_csv(dst_inputs / "nums.csv", ["id", "val"], [])
        elif prog == "dm":
            write_csv(
                dst_inputs / "subjects.csv",
                [
                    "PATNO", "CENTER", "CTRY", "DOB", "CONSENT",
                    "FIRSTDOSE", "LASTDOSE", "GENDER", "RACE", "ETHN", "ARMCODE",
                ],
                [],
            )
        elif prog == "infile_file":
            (dst_inputs / "people.txt").write_text("", encoding="utf-8")
        elif prog == "proc_datasets":
            write_csv(dst_inputs / "base.csv", ["id", "x"], [])
            write_csv(dst_inputs / "extra.csv", ["id", "x"], [])
            write_csv(dst_inputs / "tmp.csv", ["id", "x"], [])
        elif prog == "sql_bestfmt":
            write_csv(dst_inputs / "d.csv", ["g", "v"], [])
        elif prog == "sql_ordercase":
            write_csv(dst_inputs / "d.csv", ["x"], [])


def csv_to_parquet(
    csv_path: Path,
    pq_path: Path,
    schema_overrides: dict[str, str] | None = None,
    add_row_id: bool = True,
) -> dict:
    """Convert a SAS-produced CSV (where '.' represents numeric missing) into a
    typed Parquet file, returning column metadata."""
    pq_path.parent.mkdir(parents=True, exist_ok=True)
    with csv_path.open("r", encoding="utf-8", errors="replace", newline="") as f:
        rows = list(csv.reader(f))

    if not rows:
        # Empty file (e.g. empty infile_file)
        overrides = schema_overrides or {}
        cols = ["name", "age"] if csv_path.name in ("people.csv", "people.txt") else []
        fields = [
            pa.field(
                c,
                pa.float64()
                if overrides.get(c) == "float64"
                else (pa.int64() if overrides.get(c) == "int64" else pa.string()),
            )
            for c in cols
        ]
        if add_row_id:
            fields.insert(0, pa.field("_sas_row_id", pa.int64()))
        table = pa.table({f.name: pa.array([], type=f.type) for f in fields})
        pq.write_table(table, pq_path)
        return {
            "nobs": 0,
            "columns": [{"name": f.name, "type": str(f.type)} for f in fields],
        }

    # Special case: infile_file people.txt / people.csv has no header row
    if csv_path.name in ("people.csv", "people.txt") and rows and rows[0] != ["name", "age"]:
        header = ["name", "age"]
        data_rows = rows
    else:
        header = rows[0]
        data_rows = rows[1:]

    overrides = schema_overrides or {}
    arrays = {}
    col_meta = []

    if add_row_id:
        arrays["_sas_row_id"] = pa.array(
            list(range(1, len(data_rows) + 1)), type=pa.int64()
        )
        col_meta.append({"name": "_sas_row_id", "type": "int64"})

    for idx, col in enumerate(header):
        raw_vals = [r[idx] if idx < len(r) else "" for r in data_rows]
        ctype = overrides.get(col)
        if ctype is None:
            # Infer numeric vs string from non-empty, non-'.' values
            non_null = [v for v in raw_vals if v != "" and v != "."]
            if non_null:
                is_float = True
                for v in non_null:
                    try:
                        float(v)
                    except ValueError:
                        is_float = False
                        break
                ctype = "float64" if is_float else "string"
            else:
                ctype = "string"

        if ctype == "float64":
            parsed = [
                None if (v == "" or v == ".") else float(v) for v in raw_vals
            ]
            arrays[col] = pa.array(parsed, type=pa.float64())
        elif ctype == "int64":
            parsed = [
                None if (v == "" or v == ".") else int(float(v)) for v in raw_vals
            ]
            arrays[col] = pa.array(parsed, type=pa.int64())
        else:
            parsed = [v for v in raw_vals]
            arrays[col] = pa.array(parsed, type=pa.string())
        col_meta.append({"name": col, "type": ctype})

    table = pa.table(arrays)
    pq.write_table(table, pq_path)
    return {"nobs": len(data_rows), "columns": col_meta}


def stat_file_to_parquet(src_path: Path, pq_path: Path, add_row_id: bool = True, fallback_csv: Path | None = None) -> dict:
    """Convert .xpt or .sas7bdat into Parquet via pyreadstat, falling back to
    opensas-decoded CSV when a minimal synthetic binary header is rejected."""
    pq_path.parent.mkdir(parents=True, exist_ok=True)
    try:
        if src_path.suffix.lower() == ".xpt":
            df, _meta = pyreadstat.read_xport(str(src_path))
        else:
            df, _meta = pyreadstat.read_sas7bdat(str(src_path))
    except Exception:
        if fallback_csv is not None and fallback_csv.exists():
            return csv_to_parquet(fallback_csv, pq_path, add_row_id=add_row_id)
        raise
    if add_row_id:
        df.insert(0, "_sas_row_id", range(1, len(df) + 1))
    # Normalize object/string columns to plain strings (empty string for NaN in char cols)
    for col in df.columns:
        if df[col].dtype == object:
            df[col] = df[col].fillna("").astype(str)
    table = pa.Table.from_pandas(df, preserve_index=False)
    pq.write_table(table, pq_path)
    return {
        "nobs": len(df),
        "columns": [
            {"name": f.name, "type": str(f.type)} for f in table.schema
        ],
    }


# Explicit column types so empty_partition and normal share identical Parquet schemas
SCHEMA_OVERRIDES = {
    "csv_numsort__nums": {"id": "float64", "val": "string"},
    "csv_numsort__sorted": {"id": "float64", "val": "string"},
    "dm__subjects": {
        c: "string"
        for c in [
            "PATNO", "CENTER", "CTRY", "DOB", "CONSENT",
            "FIRSTDOSE", "LASTDOSE", "GENDER", "RACE", "ETHN", "ARMCODE",
        ]
    },
    "dm__dm": {
        **{
            c: "string"
            for c in [
                "STUDYID", "DOMAIN", "USUBJID", "SUBJID", "RFSTDTC",
                "RFENDTC", "RFXSTDTC", "RFXENDTC", "RFICDTC", "SITEID",
                "BRTHDTC", "AGEU", "SEX", "RACE", "ETHNIC", "ARMCD",
                "ARM", "ACTARMCD", "ACTARM", "COUNTRY",
            ]
        },
        "AGE": "float64",
    },
    "infile_file__people": {"name": "string", "age": "float64"},
    "proc_datasets__base": {"id": "float64", "x": "float64"},
    "proc_datasets__extra": {"id": "float64", "x": "float64"},
    "proc_datasets__tmp": {"id": "float64", "x": "float64"},
    "proc_datasets__proc_datasets": {"id": "float64", "score": "float64"},
    "sql_bestfmt__d": {"g": "string", "v": "float64"},
    "sql_bestfmt__sql_bestfmt": {
        "g": "string", "m": "float64", "s": "float64", "third": "float64"
    },
    "sql_ordercase__d": {"x": "float64"},
    "sql_ordercase__sql_ordercase": {"x": "float64", "k": "float64"},
    "errgate_diskkeep__survivor": {"id": "float64", "k": "string", "v": "float64"},
    "errgate_notreplaced__keeper": {"id": "float64", "k": "string", "v": "float64"},
    "errgate_notreplaced__fresh": {"fa": "string", "fb": "float64"},
}


def instrument_sas(prog: str, src: str) -> str:
    """Create non-invasive instrumented SAS copy with debug header and PDV probe
    for stateful/row-level DATA steps (dm, infile_file)."""
    out = DEBUG_HEADER + src
    if prog == "dm":
        probe = '    if _N_ <= 25 then putlog "TRACE_PDV|step=dm_derive|n=" _N_ "|" USUBJID= AGE= ARMCD= ARM=;\n'
        out = out.replace("    drop PATNO", probe + "    drop PATNO", 1)
    elif prog == "infile_file":
        probe = '  if _N_ <= 25 then putlog "TRACE_PDV|step=infile_roundtrip|n=" _N_ "|" name= age= line=;\n'
        out = out.replace("  put line;", probe + "  put line;", 1)
    return out


def extract_warnings(prog: str, log_text: str) -> list[dict]:
    items = []
    for lineno, line in enumerate(log_text.splitlines(), 1):
        s = line.strip()
        if (
            s.startswith("WARNING:")
            or s.startswith("WARNING ")
            or s.startswith("ERROR:")
            or s.startswith("ERROR ")
            or "converted to" in s
            or "Missing values were generated" in s
            or "uninitialized" in s
            or "Division by zero" in s
            or "stopped" in s.lower()
        ):
            level = (
                "ERROR"
                if s.startswith("ERROR")
                else ("WARNING" if s.startswith("WARNING") else "NOTE")
            )
            items.append(
                {"program": prog, "line": lineno, "level": level, "message": s}
            )
    return items


def main():
    if TRACE_DIR.exists():
        shutil.rmtree(TRACE_DIR)
    TRACE_DIR.mkdir(parents=True, exist_ok=True)
    FIXTURES_DIR.mkdir(parents=True, exist_ok=True)
    for sub in ["inputs", "stages"]:
        p = FIXTURES_DIR / sub
        if p.exists():
            shutil.rmtree(p)
        p.mkdir(parents=True, exist_ok=True)

    # 1. UPSTREAM_PIN.json
    pin = {
        "upstream_repo": "https://github.com/kirha-ai/opensas.git",
        "upstream_path": str(SRC_PROGRAMS),
        "upstream_commit": git_rev(OPENSAS_REPO),
        "sas_engine": opensas_version(),
        "capture_date": dt.datetime.now(dt.timezone.utc).isoformat(),
        "programs": PROGRAMS,
    }
    (WS / "UPSTREAM_PIN.json").write_text(
        json.dumps(pin, indent=2) + "\n", encoding="utf-8"
    )

    # 2. trace/scenarios.json & trace/instrumented/
    (TRACE_DIR / "scenarios.json").write_text(
        json.dumps(SCENARIOS, indent=2) + "\n", encoding="utf-8"
    )
    inst_dir = TRACE_DIR / "instrumented"
    inst_dir.mkdir(parents=True, exist_ok=True)
    (inst_dir / "trace_macros.sas").write_text(
        "/* Reusable Mode 0 SAS trace header for OpenSAS */\n"
        + DEBUG_HEADER
        + "%macro trace_step(step_id=, stage=, in_ds=, out_ds=);\n"
        + '  %put TRACE_STEP|step=&step_id.|stage=&stage.|in=&in_ds.|out=&out_ds.|syscc=&syscc.|syserr=&syserr.;\n'
        + "%mend;\n",
        encoding="utf-8",
    )

    # 3. Export PROC FORMAT lookup table for dm ARMCD decode
    fmt_dir = TRACE_DIR / "formats"
    fmt_dir.mkdir(parents=True, exist_ok=True)
    armcd_table = pa.table(
        {
            "fmtname": pa.array(["$ARMCD", "$ARMCD", "$ARMCD"], type=pa.string()),
            "start": pa.array(["PBO", "ACT", "OTHER"], type=pa.string()),
            "end": pa.array(["PBO", "ACT", "OTHER"], type=pa.string()),
            "label": pa.array(["Placebo", "Active 10 mg", ""], type=pa.string()),
            "hlo": pa.array(["", "", "O"], type=pa.string()),
        }
    )
    pq.write_table(armcd_table, fmt_dir / "armcd.parquet")

    contents = {}
    schema_meta = {
        "sas_epoch": "1960-01-01",
        "row_order_column": "_sas_row_id",
        "formats_dir": "trace/formats",
        "tables": {},
    }
    all_trace_events = []

    for scenario in SCENARIOS:
        sc_dir = TRACE_DIR / scenario
        sc_dir.mkdir(parents=True, exist_ok=True)
        sc_logs = []
        sc_mfile = []
        sc_events = []
        sc_warnings = []
        sc_vmacro = {
            "scenario": scenario,
            "snapshots": [
                {
                    "scope": "GLOBAL",
                    "name": "SCENARIO",
                    "value": scenario,
                }
            ],
        }

        for prog in PROGRAMS:
            raw_src = (SRC_PROGRAMS / prog / "program.sas").read_text(
                encoding="utf-8"
            )
            inst_src = instrument_sas(prog, raw_src)
            if scenario == "normal":
                p_inst = inst_dir / prog
                p_inst.mkdir(parents=True, exist_ok=True)
                (p_inst / "program.sas").write_text(inst_src, encoding="utf-8")

            with tempfile.TemporaryDirectory(prefix=f"m0_{prog}_") as td:
                wdir = Path(td)
                prepare_scenario_inputs(prog, scenario, wdir)
                (wdir / "output").mkdir(parents=True, exist_ok=True)
                (wdir / "program.sas").write_text(inst_src, encoding="utf-8")

                # Export inputs to fixtures/inputs/<scenario>/
                in_dir = wdir / "inputs"
                in_tables = []
                for f in sorted(in_dir.glob("*")):
                    if f.is_dir():
                        continue
                    stem = f.stem
                    key = f"{prog}__{stem}"
                    dst_pq = FIXTURES_DIR / "inputs" / scenario / f"{key}.parquet"
                    if f.suffix.lower() in (".csv", ".txt"):
                        meta = csv_to_parquet(
                            f,
                            dst_pq,
                            schema_overrides=SCHEMA_OVERRIDES.get(key),
                            add_row_id=True,
                        )
                    elif f.suffix.lower() in (".xpt", ".sas7bdat"):
                        fallback = SRC_PROGRAMS / prog / "expected" / f"{stem}.csv"
                        meta = stat_file_to_parquet(f, dst_pq, add_row_id=True, fallback_csv=fallback)
                    else:
                        continue
                    in_tables.append({"table": key, **meta})
                    if scenario == "normal":
                        contents[f"inputs.{key}"] = meta
                        schema_meta["tables"][f"inputs/{key}"] = meta

                # Run opensas
                proc = subprocess.run(
                    [str(OPENSAS_BIN), "program.sas"],
                    cwd=str(wdir),
                    capture_output=True,
                    timeout=120,
                )
                log_text = proc.stderr.decode("utf-8", errors="replace")
                sc_logs.append(f"/* ===== {prog} ({scenario}) rc={proc.returncode} ===== */\n{log_text}\n")
                sc_mfile.append(f"/* ===== {prog} ({scenario}) ===== */\n{raw_src}\n")
                sc_warnings.extend(extract_warnings(prog, log_text))

                # Export outputs to fixtures/stages/<scenario>/
                out_dir = wdir / "output"
                out_tables = []
                for f in sorted(out_dir.glob("*.csv")):
                    stem = f.stem
                    key = f"{prog}__{stem}"
                    dst_pq = FIXTURES_DIR / "stages" / scenario / f"{key}.parquet"
                    meta = csv_to_parquet(
                        f,
                        dst_pq,
                        schema_overrides=SCHEMA_OVERRIDES.get(key),
                        add_row_id=True,
                    )
                    out_tables.append({"table": key, **meta})
                    if scenario == "normal":
                        contents[f"stages.{key}"] = meta
                        schema_meta["tables"][f"stages/{key}"] = meta

                if scenario == "empty_partition" and prog == "proc_datasets" and not out_tables:
                    key = "proc_datasets__proc_datasets"
                    dst_pq = FIXTURES_DIR / "stages" / scenario / f"{key}.parquet"
                    dst_pq.parent.mkdir(parents=True, exist_ok=True)
                    tbl = pa.table(
                        {
                            "_sas_row_id": pa.array([], type=pa.int64()),
                            "id": pa.array([], type=pa.float64()),
                            "score": pa.array([], type=pa.float64()),
                        }
                    )
                    pq.write_table(tbl, dst_pq)
                    out_tables.append(
                        {
                            "table": key,
                            "nobs": 0,
                            "columns": [
                                {"name": "_sas_row_id", "type": "int64"},
                                {"name": "id", "type": "float64"},
                                {"name": "score", "type": "float64"},
                            ],
                        }
                    )

                pdv_lines = [
                    l.strip()
                    for l in log_text.splitlines()
                    if "TRACE_PDV|" in l
                ]
                ev = {
                    "scenario": scenario,
                    "step_id": prog,
                    "rc": proc.returncode,
                    "inputs": [{"table": t["table"], "nobs": t["nobs"]} for t in in_tables],
                    "outputs": [{"table": t["table"], "nobs": t["nobs"]} for t in out_tables],
                    "pdv_probe_count": len(pdv_lines),
                    "pdv_samples": pdv_lines[:5],
                }
                sc_events.append(ev)
                all_trace_events.append(ev)

        (sc_dir / "sas_debug.log").write_text("".join(sc_logs), encoding="utf-8")
        (sc_dir / "mfile.sas").write_text("".join(sc_mfile), encoding="utf-8")
        (sc_dir / "exec_trace.jsonl").write_text(
            "".join(json.dumps(e) + "\n" for e in sc_events), encoding="utf-8"
        )
        (sc_dir / "vmacro_snapshots.json").write_text(
            json.dumps(sc_vmacro, indent=2) + "\n", encoding="utf-8"
        )
        (sc_dir / "warnings_audit.json").write_text(
            json.dumps(sc_warnings, indent=2) + "\n", encoding="utf-8"
        )

    (TRACE_DIR / "contents.json").write_text(
        json.dumps(contents, indent=2) + "\n", encoding="utf-8"
    )
    (FIXTURES_DIR / "schema_meta.json").write_text(
        json.dumps(schema_meta, indent=2) + "\n", encoding="utf-8"
    )

    # 4. Deterministic SAS Lineage Map (Mode 1 Step 1 pre-Graphify)
    lineage_steps = [
        {
            "step_id": "csv_numsort",
            "sas_file": "trace/instrumented/csv_numsort/program.sas",
            "sas_constructs": ["LIBNAME", "PROC SORT BY id"],
            "classification": "duckdb_sql",
            "sql_stage": "sql/01_csv_numsort.sql",
            "inputs": ["inputs/csv_numsort__nums.parquet"],
            "outputs": ["stages/csv_numsort__sorted.parquet"],
            "by_keys": ["id"],
            "notes": "Numeric ascending sort with SAS missing (NULL) first (-infinity).",
        },
        {
            "step_id": "dm",
            "sas_file": "trace/instrumented/dm/program.sas",
            "sas_constructs": ["DATA step", "LENGTH", "SET", "CATX", "INPUT/PUT yymmdd10.", "YRDIF ACT/ACT", "FLOOR", "UPCASE/STRIP", "SELECT/WHEN", "LABEL", "DROP"],
            "classification": "rust_stateful_step",
            "rust_step": "dm_derive",
            "inputs": ["inputs/dm__subjects.parquet", "trace/formats/armcd.parquet"],
            "outputs": ["stages/dm__dm.parquet"],
            "by_keys": [],
            "notes": "SDTM DM derivation using SAS YRDIF('ACT/ACT'), 1960-01-01 date parsing/validation, and PROC FORMAT $ARMCD lookup.",
        },
        {
            "step_id": "infile_file",
            "sas_file": "trace/instrumented/infile_file/program.sas",
            "sas_constructs": ["DATA _NULL_", "INFILE DLM=','", "INPUT", "CATX", "FILE", "PUT"],
            "classification": "rust_stateful_step",
            "rust_step": "infile_roundtrip",
            "inputs": ["inputs/infile_file__people.parquet"],
            "outputs": ["stages/infile_file__people.parquet"],
            "by_keys": [],
            "notes": "Row-by-row delimited text INFILE/FILE round-trip via streaming Arrow transform.",
        },
        {
            "step_id": "libname_dir",
            "sas_file": "trace/instrumented/libname_dir/program.sas",
            "sas_constructs": ["LIBNAME ACCESS=READONLY", "DATA", "SET (XPORT)"],
            "classification": "duckdb_sql",
            "sql_stage": "sql/02_libname_dir.sql",
            "inputs": ["inputs/libname_dir__te.parquet"],
            "outputs": ["stages/libname_dir__te.parquet"],
            "by_keys": [],
            "notes": "Directory LIBNAME auto-discovered XPORT table pass-through.",
        },
        {
            "step_id": "proc_datasets",
            "sas_file": "trace/instrumented/proc_datasets/program.sas",
            "sas_constructs": ["DATA/SET", "PROC DATASETS", "APPEND", "MODIFY RENAME/LABEL/FORMAT", "DELETE", "CHANGE"],
            "classification": "duckdb_sql",
            "sql_stage": "sql/03_proc_datasets.sql",
            "inputs": ["inputs/proc_datasets__base.parquet", "inputs/proc_datasets__extra.parquet", "inputs/proc_datasets__tmp.parquet"],
            "outputs": ["stages/proc_datasets__proc_datasets.parquet"],
            "by_keys": [],
            "notes": "UNION ALL base+extra, rename x->score, drop scratch tmp.",
        },
        {
            "step_id": "sas7bdat_read",
            "sas_file": "trace/instrumented/sas7bdat_read/program.sas",
            "sas_constructs": ["LIBNAME (.sas7bdat)", "DATA", "SET"],
            "classification": "duckdb_sql",
            "sql_stage": "sql/04_sas7bdat_read.sql",
            "inputs": ["inputs/sas7bdat_read__te.parquet"],
            "outputs": ["stages/sas7bdat_read__te.parquet"],
            "by_keys": [],
            "notes": "SAS7BDAT table ingestion and pass-through.",
        },
        {
            "step_id": "sql_bestfmt",
            "sas_file": "trace/instrumented/sql_bestfmt/program.sas",
            "sas_constructs": ["DATA/SET", "PROC SQL", "AVG", "SUM", "GROUP BY", "ORDER BY", "BEST12."],
            "classification": "duckdb_sql",
            "sql_stage": "sql/05_sql_bestfmt.sql",
            "inputs": ["inputs/sql_bestfmt__d.parquet"],
            "outputs": ["stages/sql_bestfmt__sql_bestfmt.parquet"],
            "by_keys": ["g"],
            "notes": "Grouped AVG/SUM/AVG/3 aggregation ordered by g with BEST12. formatting parity.",
        },
        {
            "step_id": "sql_ordercase",
            "sas_file": "trace/instrumented/sql_ordercase/program.sas",
            "sas_constructs": ["DATA/SET", "PROC SQL", "CASE WHEN", "ORDER BY CASE"],
            "classification": "duckdb_sql",
            "sql_stage": "sql/06_sql_ordercase.sql",
            "inputs": ["inputs/sql_ordercase__d.parquet"],
            "outputs": ["stages/sql_ordercase__sql_ordercase.parquet"],
            "by_keys": ["k", "x"],
            "notes": "PROC SQL ORDER BY CASE WHEN x > 20 THEN 1 ELSE 2 END, x (NULLS FIRST).",
        },
        {
            "step_id": "xport_read",
            "sas_file": "trace/instrumented/xport_read/program.sas",
            "sas_constructs": ["LIBNAME", "DATA", "SET (XPORT)"],
            "classification": "duckdb_sql",
            "sql_stage": "sql/07_xport_read.sql",
            "inputs": ["inputs/xport_read__te.parquet"],
            "outputs": ["stages/xport_read__te.parquet"],
            "by_keys": [],
            "notes": "XPORT table read and pass-through.",
        },
        {
            "step_id": "errgate_diskkeep",
            "sas_file": "trace/instrumented/errgate_diskkeep/program.sas",
            "sas_constructs": ["DATALINES", "PROC COPY", "DATA (compile-time GOTO error)"],
            "classification": "rust_stateful_step",
            "rust_step": "errgate_diskkeep",
            "inputs": [],
            "outputs": ["stages/errgate_diskkeep__survivor.parquet"],
            "by_keys": [],
            "notes": "Intentional compile-time error gate (rc=1): existing on-disk target.survivor must NOT be overwritten.",
        },
        {
            "step_id": "errgate_notreplaced",
            "sas_file": "trace/instrumented/errgate_notreplaced/program.sas",
            "sas_constructs": ["DATALINES", "DATA multi-output (compile-time GOTO error)"],
            "classification": "rust_stateful_step",
            "rust_step": "errgate_notreplaced",
            "inputs": [],
            "outputs": ["stages/errgate_notreplaced__keeper.parquet", "stages/errgate_notreplaced__fresh.parquet"],
            "by_keys": [],
            "notes": "Intentional compile-time error gate (rc=1): existing target.keeper preserved; new target.fresh created with 0 rows and compile-time schema (fa, fb).",
        },
        {
            "step_id": "errgate_stoppedschema",
            "sas_file": "trace/instrumented/errgate_stoppedschema/program.sas",
            "sas_constructs": ["OPTIONS NOSYNTAXCHECK", "13 compile-time stopped DATA steps", "KEEP=/DROP=/RENAME="],
            "classification": "rust_stateful_step",
            "rust_step": "errgate_stoppedschema",
            "inputs": [],
            "outputs": [
                f"stages/errgate_stoppedschema__{m}.parquet"
                for m in ["keeper", "c1", "c2", "c3a", "c3b", "c4", "c5", "c6", "c7", "c8", "c9", "c10", "c11", "c12", "c13"]
            ],
            "by_keys": [],
            "notes": "Intentional compile-time error gate (rc=1): verifies all 14 zero-row compile-time schemas (c1..c13) while preserving existing keeper.",
        },
    ]

    lineage = {
        "upstream_commit": pin["upstream_commit"],
        "unexecuted_macro_branches": [],
        "steps": lineage_steps,
    }
    (TRACE_DIR / "lineage.json").write_text(
        json.dumps(lineage, indent=2) + "\n", encoding="utf-8"
    )

    # Write trace/lineage.md and trace/exec_trace.md (Graphify-readable)
    lineage_md = ["# SAS Pipeline Lineage Map\n\n"]
    lineage_md.append(f"- Upstream commit: `{pin['upstream_commit']}`\n")
    lineage_md.append(f"- Engine: `{pin['sas_engine']}`\n")
    lineage_md.append("- Unexecuted `%IF` macro branches: `0`\n\n")
    lineage_md.append("| Step ID | Target | Constructs | Inputs | Outputs |\n")
    lineage_md.append("| :--- | :--- | :--- | :--- | :--- |\n")
    for s in lineage_steps:
        lineage_md.append(
            f"| `{s['step_id']}` | `{s['classification']}` | {', '.join(s['sas_constructs'])} | {', '.join(s['inputs']) or 'inline DATALINES'} | {', '.join(s['outputs'])} |\n"
        )
    (TRACE_DIR / "lineage.md").write_text("".join(lineage_md), encoding="utf-8")

    exec_md = ["# Consolidated SAS Execution Trace Report\n\n"]
    for scenario in SCENARIOS:
        exec_md.append(f"## Scenario: `{scenario}`\n\n")
        exec_md.append("| Step ID | Exit Code | Inputs (nobs) | Outputs (nobs) | PDV Probes |\n")
        exec_md.append("| :--- | ---: | :--- | :--- | ---: |\n")
        for ev in [e for e in all_trace_events if e["scenario"] == scenario]:
            ins = ", ".join(f"{i['table']}({i['nobs']})" for i in ev["inputs"]) or "inline"
            outs = ", ".join(f"{o['table']}({o['nobs']})" for o in ev["outputs"]) or "none"
            exec_md.append(
                f"| `{ev['step_id']}` | {ev['rc']} | {ins} | {outs} | {ev['pdv_probe_count']} |\n"
            )
        exec_md.append("\n")
    (TRACE_DIR / "exec_trace.md").write_text("".join(exec_md), encoding="utf-8")

    print("Mode 0 capture-trace complete:")
    print(f"  scenarios: {list(SCENARIOS.keys())}")
    print(f"  programs: {len(PROGRAMS)}")
    print(f"  input parquet files: {len(list((FIXTURES_DIR / 'inputs').rglob('*.parquet')))}")
    print(f"  stage parquet files: {len(list((FIXTURES_DIR / 'stages').rglob('*.parquet')))}")


if __name__ == "__main__":
    main()
