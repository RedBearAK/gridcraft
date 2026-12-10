//! Settling record (ignored; run with `--ignored`, knobs in `SEED.md`): small workbooks of arrays, readers and a driver, each
//! run through a fixed script of edits, compared after every step with a full recalculation of a
//! copy (and, threaded, with one thread).

use super::*;
use std::fmt::Write as _;
use std::io::Write as _;

// CONFIG-BEGIN
fn configured(_threads: usize) -> T {
    T::new()
}
fn cross_check(_a: &T, _b: &T) -> Option<String> {
    None
}
/// The first-round exemption deciding a cell, and a recalculated owner's stored spill blocking an
/// anchor from round two on: zero unless `xtask/settling/counters.py` has patched `pass_host.rs` to
/// count them (then read `crate::recalc::ENUM_EXEMPT_FIRED` and `ENUM_LATER_BLOCKS` here).
fn counters() -> (usize, usize) {
    (0, 0)
}
// CONFIG-END

const DRIVER: &str = "F1";
const UNRELATED: &str = "H7";

/// The grammar: a name and the input; `python` and `pythonfixed` are planted Python cells.
const SHAPES: &[(&str, &str)] = &[
    ("constant", "5"),                                                         // 0
    ("column", "=SEQUENCE(2)"),                                                // 1
    ("literalrow", "={4,5,6}"),                                                // 2
    ("ifcolumn", "=IF($F$1=1,SEQUENCE(2),0)"),                                 // 3
    ("ifrow", "=IF($F$1,SEQUENCE(1,2),0)"),                                    // 4
    ("sizedcolumn", "=SEQUENCE(MOD($F$1,3)+1)"),                               // 5
    ("sizedrow", "=SEQUENCE(1,MOD($F$1+1,3)+1)*10"),                           // 6
    ("swap", "=IF($F$1=2,{7;8},{1,2,3})"),                                     // 7
    ("dyncolumn", "=INDIRECT(\"F1\")+SEQUENCE(2)"),                           // 8
    ("dynrow", "=OFFSET(F1,0,0)*{1,2,3}"),                                     // 9
    ("mirrorb", "=IF($F$1,IF(ISERROR(B2),SEQUENCE(1,2),0),SEQUENCE(2))"),      // 10
    ("mirrora", "=IF(ISERROR(A2),SEQUENCE(2),SEQUENCE(1,3))"),                 // 11
    ("mirrorind", "=IF($F$1,IF(ISERROR(INDIRECT(\"B1\")),SEQUENCE(3),0),SEQUENCE(1,2))"), // 12
    ("refreader", "=B2"),                                                      // 13
    ("spillreader", "=SUM(A2#)"),                                              // 14
    ("sumreader", "=SUM(A1:C1)"),                                              // 15
    ("indreader", "=N(INDIRECT(\"B2\"))+1"),                                   // 16
    ("errreader", "=ISERROR(A2)"),                                             // 17
    ("python", "python"),                                                      // 18
    ("pythonfixed", "pythonfixed"),                                            // 19
    ("mirrorc", "=IF(ISERROR(C2),SEQUENCE(1,2)*$F$1,{9;9;9})"),               // 20
    ("dynmirror", "=IF(ISERROR(INDIRECT(\"A2\")),INDIRECT(\"F1\")+SEQUENCE(1,3),SEQUENCE(2))"), // 21
    // A driver just past a spill that grows: E2 (`=N(C1)`, with ENUM_HELPER) reads C1.
    ("edgegrow", "=SEQUENCE(1,MOD($F$1,3)+2)"),                               // 22
    ("edgemirror", "=IF($E$2,IF(ISERROR(A3),SEQUENCE(2),0),SEQUENCE(2))"),     // 23
    ("edgeanchor", "=IF($E$2,SEQUENCE(1,2)*$E$2,0)"),                          // 24
    ("edgemirrorb", "=IF($E$2,IF(ISERROR(B2),SEQUENCE(1,2),0),SEQUENCE(2))"),  // 25
    ("edgeanchorcol", "=IF($E$2,SEQUENCE(2)*$E$2,0)"),                         // 26
    ("edgesum", "=SUM(A3:C3)+$E$2"),                                           // 27
];

fn env_list(name: &str) -> Option<Vec<String>> {
    std::env::var(name).ok().map(|s| s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect())
}

fn env_num(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(default)
}

fn python_result(shape: &str, driver: f64) -> Value {
    let make = |rows: usize, cols: usize| {
        let data = (0..rows * cols).map(|i| Value::Number(5.0 + i as f64)).collect();
        Value::Array(std::sync::Arc::new(gridcraft_core::Array::new(rows, cols, data).unwrap()))
    };
    if shape == "pythonfixed" {
        return make(2, 1);
    }
    match driver as i64 {
        0 => make(2, 1),
        1 => make(1, 3),
        2 => make(3, 1),
        _ => make(1, 2),
    }
}

fn plant(t: &mut T, at: &str, shape: &str, driver: f64) {
    use gridcraft_model::python::{PyCode, PyOutput};
    let shown = t.get(at);
    let output = PyOutput { value: python_result(shape, driver), type_name: "list".into(), preview: String::new(), convertible: true };
    let py = PyCode { output: Some(output), ..PyCode::new("[5, 6]") };
    let cell = Cell { value: shown, formula: None, style: gridcraft_model::StyleId::default(), py: Some(std::sync::Arc::new(py)) };
    t.wb.sheet_mut(0).unwrap().cells.set(c(at), cell);
}

fn is_python(input: &str) -> bool {
    input.starts_with("python")
}

/// One step's record: rounds, differences from a full recalculation, whether the oracle is
/// stable, whether the circular lists differ, and a cross-thread difference.
struct Step {
    label: String,
    rounds: usize,
    diffs: Vec<String>,
    unstable: bool,
    circular: bool,
    cross: Option<String>,
}

fn record(t: &T, label: String) -> Step {
    let rounds = crate::recalc::LAST_ROUNDS.with(std::cell::Cell::get).0;
    let diffs = full_recalc_differences(t);
    let mut once = t.wb.clone();
    Calc::new().recalc_all(&mut once);
    let mut twice = once.clone();
    Calc::new().recalc_all(&mut twice);
    let unstable = !value_differences(&once, &twice, "second full").is_empty();
    if std::env::var_os("ENUM_SHOW").is_some() {
        let grid = |wb: &Workbook| {
            let mut out = String::new();
            for r in 1..=4 {
                for col in ["A", "B", "C", "D", "E"] {
                    let v = wb.sheet(0).unwrap().value(c(&format!("{col}{r}")));
                    let _ = write!(out, "{col}{r}={} ", match v { Value::Empty => "_".to_string(), Value::Number(n) => format!("{n}"), Value::Error(e) => format!("{e:?}"), other => format!("{other:?}") });
                }
                out.push_str("| ");
            }
            out
        };
        println!("SHOW step '{label}' rounds {rounds}\n  edit {}\n  full {}", grid(&t.wb), grid(&once));
    }
    Step { label, rounds, diffs, unstable, circular: circular_differs(t), cross: None }
}

/// Applies one edit to every configuration in lockstep and records each, cross-checking the
/// others with the first after the step.
fn apply(ts: &mut [T], steps: &mut [Vec<Step>], cells: &[(&str, &str)], at: &str, value: &str, label: String) {
    for (i, t) in ts.iter_mut().enumerate() {
        let pythons: Vec<(&str, &str)> = cells.iter().filter(|(_, i)| is_python(i)).copied().collect();
        if at == DRIVER && !pythons.is_empty() {
            let cell = Cell::value(gridcraft_core::parse::parse_input(value, t.wb.date_system).value);
            t.wb.sheet_mut(0).unwrap().cells.set(c(DRIVER), cell);
            let mut keys = vec![(0, c(DRIVER))];
            for (pat, shape) in &pythons {
                plant(t, pat, shape, value.parse().unwrap());
                keys.push((0, c(pat)));
            }
            t.calc.cells_changed(&mut t.wb, &keys);
        } else if is_python(value) {
            plant(t, at, value, 0.0);
            t.calc.cells_changed(&mut t.wb, &[(0, c(at))]);
        } else {
            t.set(at, value);
        }
        steps[i].push(record(t, label.clone()));
    }
    // `record` reads LAST_ROUNDS first, before its own full recalculations; each configuration's
    // rounds are read right after its own edit, so the edits run one configuration at a time.
    for i in 1..ts.len() {
        if let Some(why) = cross_check(&ts[i], &ts[0]) {
            steps[i].last_mut().unwrap().cross = Some(why);
        }
    }
}

/// Runs the script on every thread count in lockstep; returns the steps of each.
fn script(cells: &[(&str, &str)], threads: &[usize]) -> Vec<Vec<Step>> {
    let mut ts: Vec<T> = threads.iter().map(|n| configured(*n)).collect();
    let mut steps: Vec<Vec<Step>> = threads.iter().map(|_| Vec::new()).collect();
    for t in ts.iter_mut() {
        t.set(DRIVER, "0");
        if std::env::var_os("ENUM_HELPER").is_some() {
            t.set("E2", "=N(C1)");
        }
    }
    for (at, input) in cells {
        apply(&mut ts, &mut steps, cells, at, input, format!("enter {at}"));
    }
    let edits: [(&str, &str); 6] = [(DRIVER, "1"), (DRIVER, "2"), (DRIVER, "0"), (UNRELATED, "9"), (DRIVER, "1"), (DRIVER, "3")];
    for (at, value) in edits {
        apply(&mut ts, &mut steps, cells, at, value, format!("{at}={value}"));
    }
    steps
}

/// A small deterministic generator (splitmix64).
struct Mix(u64);
impl Mix {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

#[test]
#[ignore = "settling record: run with --ignored"]
fn enum_spill_first_round() {
    let k = env_num("ENUM_K", 2);
    let area = env_num("ENUM_AREA", 3);
    let sample = env_num("ENUM_SAMPLE", 0);
    let seed = env_num("ENUM_SEED", 1) as u64;
    let shard = env_num("ENUM_SHARD", 0);
    let shards = env_num("ENUM_SHARDS", 1);
    let threads: Vec<usize> = env_list("ENUM_THREADS").map(|l| l.iter().map(|x| x.parse().unwrap()).collect()).unwrap_or(vec![1]);
    let grammar: Vec<usize> =
        env_list("ENUM_GRAMMAR").map(|l| l.iter().map(|x| x.parse().unwrap()).collect()).unwrap_or((0..SHAPES.len()).collect());
    let out_path = std::env::var("ENUM_OUT").unwrap_or_else(|_| "/dev/null".into());
    let max_print = env_num("ENUM_PRINT", 40);
    let mut out = std::io::BufWriter::new(std::fs::File::create(&out_path).unwrap());
    let cols = ["A", "B", "C", "D"];
    let positions: Vec<String> = (1..=area).flat_map(|r| cols[..area].iter().map(move |c| format!("{c}{r}"))).collect();

    // The inputs: every ordered choice of k positions and k shapes, or a seeded sample of them.
    let mut inputs: Vec<Vec<(usize, usize)>> = Vec::new();
    if let Ok(explicit) = std::env::var("ENUM_CELLS") {
        for part in explicit.split(';') {
            let (at, g) = part.split_once('=').unwrap();
            let p = positions.iter().position(|x| x == at).unwrap();
            let g: usize = g.parse().unwrap();
            inputs.push(vec![(p, g)]);
        }
        let merged: Vec<(usize, usize)> = inputs.drain(..).flatten().collect();
        inputs.push(merged);
    } else if sample == 0 {
        let mut idx = vec![0usize; 2 * k];
        let radix: Vec<usize> = (0..2 * k).map(|i| if i < k { positions.len() } else { grammar.len() }).collect();
        'outer: loop {
            let pos = &idx[..k];
            let distinct = (0..k).all(|i| (0..i).all(|j| pos[i] != pos[j]));
            let pythons = idx[k..].iter().filter(|g| is_python(SHAPES[grammar[**g]].1)).count();
            if distinct && pythons <= 1 {
                inputs.push((0..k).map(|i| (idx[i], grammar[idx[k + i]])).collect());
            }
            let mut d = 0;
            loop {
                if d == 2 * k {
                    break 'outer;
                }
                idx[d] += 1;
                if idx[d] < radix[d] {
                    break;
                }
                idx[d] = 0;
                d += 1;
            }
        }
    } else {
        let mut mix = Mix(seed);
        while inputs.len() < sample {
            let mut pos: Vec<usize> = Vec::new();
            while pos.len() < k {
                let p = mix.below(positions.len());
                if !pos.contains(&p) {
                    pos.push(p);
                }
            }
            let shapes: Vec<usize> = (0..k).map(|_| grammar[mix.below(grammar.len())]).collect();
            if shapes.iter().filter(|g| is_python(SHAPES[**g].1)).count() > 1 {
                continue;
            }
            inputs.push(pos.into_iter().zip(shapes).collect());
        }
    }

    let (mut runs, mut step_count, mut diff_steps, mut limit_steps, mut unstable_steps, mut circ_steps, mut cross_steps) = (0, 0, 0, 0, 0, 0, 0);
    let mut diff_inputs = 0usize;
    let mut printed = 0usize;
    let mut rounds_hist = [0usize; 10];
    let (mut exempt_inputs, mut later_inputs) = (0usize, 0usize);
    let start_counters = counters();
    for (n, input) in inputs.iter().enumerate() {
        if n % shards != shard {
            continue;
        }
        let cells: Vec<(&str, &str)> = input.iter().map(|(p, g)| (positions[*p].as_str(), SHAPES[*g].1)).collect();
        let names: Vec<String> = input.iter().map(|(p, g)| format!("{}:{}", positions[*p], SHAPES[*g].0)).collect();
        let before = counters();
        let mut line = format!("{n}\t{}", names.join(" "));
        let mut input_differs = false;
        let all = script(&cells, &threads);
        runs += threads.len();
        for (ti, steps) in all.iter().enumerate() {
            let th = threads[ti];
            let _ = write!(line, "\tthreads{th}:");
            for s in steps {
                step_count += 1;
                rounds_hist[s.rounds.min(9)] += 1;
                let limit = s.rounds >= crate::recalc::ROUNDS;
                let differs = !s.diffs.is_empty();
                diff_steps += usize::from(differs && !s.unstable);
                unstable_steps += usize::from(s.unstable);
                limit_steps += usize::from(limit);
                circ_steps += usize::from(s.circular);
                cross_steps += usize::from(s.cross.is_some());
                let _ = write!(line, " {}/{}{}{}{}", s.rounds, s.diffs.len(), if s.unstable { "u" } else { "" }, if s.circular { "c" } else { "" }, if s.cross.is_some() { "x" } else { "" });
                if (differs || limit || s.circular || s.cross.is_some()) && printed < max_print {
                    printed += 1;
                    println!(
                        "FINDING input {n} threads {th} [{}] step '{}': rounds {} unstable {} circular {} cross {:?} diffs {:?}",
                        names.join(" "),
                        s.label,
                        s.rounds,
                        s.unstable,
                        s.circular,
                        s.cross,
                        s.diffs
                    );
                }
                input_differs |= differs || limit || s.circular || s.cross.is_some();
            }
        }
        let after = counters();
        exempt_inputs += usize::from(after.0 > before.0);
        later_inputs += usize::from(after.1 > before.1);
        let _ = write!(line, "\texempt {} later {}", after.0 - before.0, after.1 - before.1);
        diff_inputs += usize::from(input_differs);
        writeln!(out, "{line}").unwrap();
    }
    let end_counters = counters();
    println!(
        "SUMMARY k {k} area {area} inputs {} (shard {shard}/{shards}) runs {runs} steps {step_count} differing-steps {diff_steps} \
         unstable-oracle-steps {unstable_steps} limit-steps {limit_steps} circular-differs {circ_steps} cross-thread {cross_steps} \
         inputs-with-finding {diff_inputs}",
        inputs.len()
    );
    println!(
        "COUNTERS exempt-fired {} (in {exempt_inputs} inputs) later-blocks {} (in {later_inputs} inputs) rounds-per-step {:?}",
        end_counters.0 - start_counters.0,
        end_counters.1 - start_counters.1,
        rounds_hist
    );
}

// End of File //
