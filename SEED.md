# Seed: settling (run until quiet) and its enumeration

This branch is a record, not a PR. It keeps the settling work that was taken out of #1499 on
2026-12-10, so it can be picked up again later. Nothing here has to pass a gate.

## Commits

1. **Names as static precedents** (`rb-names-only`): the base, as #1499 now ships it.
2. **Run until quiet** (cherry-picked from `9e6a219e` without changes): after a round that changes
   an array and leaves nothing else to calculate, every dynamic formula runs again with what reads
   it, until a round changes no array or the round limit (`ROUNDS`, 8) is reached. It also holds
   the #5232 spill rule (from the second round on, evaluation applies write-back's blocked-array
   rule to what the sheet held before the round) and the first-round exemption (in the first round,
   an array recalculated in that round gives its cells up). Iterative calculation moves a loop by
   one batch per calculation. Its tests are `crates/calc/src/tests/settle.rs` and
   `crates/calc/src/tests/spill_blocked.rs`.
3. **This record**: the enumeration harness, the probes and their scripts.

Keyed random draws, which run until quiet needs so that a drawn array goes quiet, are the first
commit of the #2319 stack (`rb-2319-on-names`); a revival of this seed would sit on that.

## Pieces

All Rust pieces are test modules of `gridcraft-calc` under `crates/calc/src/tests/settling/`,
every test `#[ignore]`d. Run one with
`cargo test -p gridcraft-calc --lib <name> -- --ignored --nocapture --test-threads=1`.

| Piece | What it is |
|---|---|
| `settling/enum_spill.rs` | The enumeration harness (`enum_spill_first_round`): small workbooks of arrays, readers and a driver (`F1`) in a 3×3 area, each run through a fixed script of six edits; after every step it compares the edited workbook with a full recalculation of a copy, checks the full recalculation is stable, compares the circular-reference lists, and, with several thread counts, cross-checks the threads against the first. Prints one `FINDING` line per finding and a `SUMMARY`/`COUNTERS` line; writes one TSV line per input. |
| `settling/probe_later_round_owner.rs` | An array owner and the anchor it is in the way of, both first recalculated in a later round (the driver reads a spill cell, not its anchor). Prints one `PROBE` line per step. |
| `settling/probe_dynamic_owner_late_driver.rs` | The counterexample to the "exempt owners not dirty in an earlier round" patch: a dynamic owner reading the anchor through INDIRECT or OFFSET, with a driver past a spill that grows. Prints `PROBE` lines. |
| `settling/probe_mirror.rs` | The dirty-anchor recipe with the owner after the anchor in row-major order. |
| `settling/probe_rounds.rs` | Rounds and agreement with a full recalculation for overlapping arrays, dynamic (#5232's shapes) and static. |
| `xtask/settling/counters.py` | Patches `crates/calc/src/recalc/pass_host.rs` to count the first-round exemption deciding a cell (`ENUM_EXEMPT_FIRED`) and a recalculated owner's stored spill blocking an anchor from round two on (`ENUM_LATER_BLOCKS`); point the harness's `counters()` at them after patching. Usage: `counters.py <pass_host.rs> <python-test expression>`. |
| `xtask/settling/mutants.sh` | Builds the harness against a mutant of the exemption line (`noexempt`, `everyround`, `nopython`, `noexprs`), copies the test binary out and restores the file. Environment: `SETTLING_WORKTREE` (checkout to mutate; default the repo the script sits in), `SETTLING_TARGET_DIR` (cargo target dir; default `CARGO_TARGET_DIR`, else `${TMPDIR:-/tmp}/settling-target`), `SETTLING_OUT` (logs and `bins/`; default `${TMPDIR:-/tmp}/settling-out`). |
| `xtask/settling/classify.py` | Groups the TSV findings of one run against another (`main-differs`, `main-matches`, `main-limit`) with examples. Usage: `classify.py head.tsv[,more] main.tsv[,more]`. |
| `xtask/settling/run2319.sh` | Runs a harness binary at one and four threads with `GRIDCRAFT_PARALLEL_MIN=1`. Takes `SETTLING_OUT` as `mutants.sh` does (it reads `bins/head-2319-v4.bin` there). |

## Harness knobs (environment)

| Variable | Meaning (default) |
|---|---|
| `ENUM_K` | Formulas per workbook (2) |
| `ENUM_AREA` | Side of the square of positions, columns A to D (3) |
| `ENUM_GRAMMAR` | Comma-separated indices into `SHAPES` (all 28) |
| `ENUM_SAMPLE`, `ENUM_SEED` | A seeded sample of that many inputs instead of every one (0: all; seed 1) |
| `ENUM_SHARD`, `ENUM_SHARDS` | Run every `ENUM_SHARDS`-th input from `ENUM_SHARD` (0 of 1) |
| `ENUM_THREADS` | Thread counts run in lockstep, e.g. `1,4` (1); needs a build that has a thread setting in `configured` |
| `ENUM_CELLS` | One explicit input, e.g. `A1=22;B2=23` |
| `ENUM_HELPER` | Set: also enter `E2 =N(C1)`, the driver of the `edge*` shapes |
| `ENUM_OUT` | TSV output path (`/dev/null`) |
| `ENUM_PRINT` | Most `FINDING` lines printed (40) |
| `ENUM_SHOW` | Set: print the grid of each step, edited and full |

The sets used: the K=2 full grammar (`ENUM_K=2`, all 28 shapes, 56,160 inputs) and the late-driver
set (`ENUM_K=3 ENUM_HELPER=1 ENUM_GRAMMAR=2,6,11,22,23,24,25,26,27`, 367,416 inputs).

## Results recorded on 2026-12-09 (debug builds, one thread)

| Run | Inputs | Steps | Differing steps | Limit steps |
|---|---|---|---|---|
| main `4d18aaad`, late-driver set | 367,416 | 3,306,744 | 5,636 | 687 |
| #1499 `dab5488c` (this seed's settling), late-driver set | 367,416 | 3,306,744 | 5,825 | 600 |
| #1499, K=2 (first grammar, 34,560 inputs) | 34,560 | 276,480 | 0 | 89 |
| #2319 `b274ad4b`, K=2 sample of 6,000 at 1 and 4 threads | 6,000 | 96,000 | 0 | 14 |
