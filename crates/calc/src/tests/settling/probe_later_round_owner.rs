//! Scratch probe (not for commit): an array owner and the anchor it is in the way of, both first
//! recalculated in a later round of a calculation (the driver reads a spill cell, not the anchor
//! that spills it, so it becomes dirty only when write-back finds the spill area changed). Runs on
//! main `4d18aaad`, #1499 `dab5488c` and #2319 `b274ad4b` unchanged: drop it into
//! `crates/calc/src/tests/` and declare `mod probe_later_round_owner;` near the top of
//! `crates/calc/src/tests.rs`. Prints one PROBE line per step; read them, don't assert.

use super::*;

fn full(wb: &Workbook) -> Workbook {
    let mut copy = wb.clone();
    Calc::new().recalc_all(&mut copy);
    copy
}

fn show(wb: &Workbook, cells: &[&str]) -> String {
    cells.iter().map(|a| format!("{a}={:?}", wb.sheet(0).unwrap().value(c(a)))).collect::<Vec<_>>().join(" ")
}

/// A label, the cells entered in order, the edits (cell, input) in order, the cells to print.
type Shape<'a> = (&'a str, &'a [(&'a str, &'a str)], &'a [(&'a str, &'a str)], &'a [&'a str]);

const SHAPES: [Shape; 4] = [
    (
        "static driver on a spill cell, owner above its anchor",
        &[
            ("A1", "=SEQUENCE(1,2)"),
            ("D1", "=C1"),
            ("B3", "=IF($D$1,IF(ISERROR(A4),SEQUENCE(2),0),SEQUENCE(2))"),
            ("A4", "=IF($D$1,SEQUENCE(1,2)*$D$1,0)"),
        ],
        &[
            ("A1", "=SEQUENCE(1,3)"),
            ("A1", "=SEQUENCE(1,2)"),
            ("X9", "4"),
            ("A1", "=SEQUENCE(1,5)"),
            ("A1", "=SEQUENCE(1,4)"),
            ("A1", "=SEQUENCE(1,2)"),
            ("A1", "=SEQUENCE(1,3)"),
        ],
        &["D1", "B3", "B4", "A4"],
    ),
    (
        "owner and anchor read the spill cell themselves, SUM reader",
        &[
            ("A1", "=SEQUENCE(1,2)"),
            ("B3", "=IF($C$1,IF(ISERROR(A4),SEQUENCE(3),0),SEQUENCE(3))"),
            ("A4", "=IF($C$1,SEQUENCE(1,3)*$C$1,0)"),
            ("E6", "=SUM(A4:C4)"),
        ],
        &[("A1", "=SEQUENCE(1,4)"), ("A1", "=SEQUENCE(1,2)"), ("Y2", "7"), ("A1", "=SEQUENCE(1,3)"), ("A1", "=SEQUENCE(1,6)")],
        &["B3", "B4", "A4", "C4", "E6"],
    ),
    (
        "anchor block above its owner's row, driver a COUNT over spill cells",
        &[
            ("A1", "=SEQUENCE(1,2)"),
            ("H1", "=COUNT(C1:F1)"),
            ("B7", "=IF($H$1,IF(ISERROR(C5),SEQUENCE(1,4),0),SEQUENCE(1,4))"),
            ("C5", "=IF($H$1,SEQUENCE(4,2)*$H$1,0)"),
            ("G9", "=SUM(C5:D8)"),
        ],
        &[("A1", "=SEQUENCE(1,5)"), ("A1", "=SEQUENCE(1,2)"), ("A1", "=SEQUENCE(1,3)"), ("Z3", "1"), ("A1", "=SEQUENCE(1,4)")],
        &["H1", "B7", "C7", "C5", "G9"],
    ),
    (
        "size from a constant, driver two steps from the spill",
        &[
            ("K1", "2"),
            ("A1", "=SEQUENCE(1,K1)"),
            ("D1", "=C1*1"),
            ("E1", "=D1+0"),
            ("B3", "=IF($E$1,IF(ISERROR(A4),SEQUENCE(2),0),SEQUENCE(2))"),
            ("A4", "=IF($E$1,SEQUENCE(1,2)*$E$1,0)"),
        ],
        &[("K1", "3"), ("K1", "2"), ("X9", "4"), ("K1", "5"), ("K1", "1"), ("K1", "3")],
        &["E1", "B3", "B4", "A4"],
    ),
];

/// Each shape through its edits, automatic calculation, one thread as shipped.
#[test]
#[ignore = "settling record: run with --ignored"]
fn probe_later_round_owner_automatic() {
    run_shapes("automatic", |_| {});
}

/// The same in manual calculation: the edit pass runs the spill-change rounds too.
#[test]
#[ignore = "settling record: run with --ignored"]
fn probe_later_round_owner_manual() {
    run_shapes("manual", |t| t.wb.calc.mode = gridcraft_model::CalcMode::Manual);
}

/// #2319 only (the fields don't exist on main or #1499): planned, on 1, 2 and 4 threads, every
/// level to the workers. Delete this test before running on main or #1499.
#[test]
#[ignore = "settling record: run with --ignored"]
fn probe_later_round_owner_threads() {
    for n in [1usize, 2, 4] {
        run_shapes(&format!("{n} threads"), move |t| {
            t.wb.calc.multi_threaded = n > 1;
            t.wb.calc.threads = n as u32;
            t.calc.threads = Some(n);
            t.calc.plan_one_thread = true;
            t.calc.parallel_min = 1;
        });
    }
}

fn run_shapes(mode: &str, setup: impl Fn(&mut T)) {
    for (label, cells, edits, watched) in SHAPES {
        let mut t = T::new();
        for (at, input) in cells {
            t.set(at, input);
        }
        setup(&mut t);
        eprintln!("PROBE [{mode}] [{label}] setup: {}", show(&t.wb, watched));
        for (at, input) in edits {
            t.set(at, input);
            let edited = show(&t.wb, watched);
            let recalculated = show(&full(&t.wb), watched);
            eprintln!("PROBE [{mode}] [{label}] {at} = {input}: edit {edited}");
            eprintln!("PROBE [{mode}] [{label}] {at} = {input}: full {recalculated}");
            eprintln!("PROBE [{mode}] [{label}] {at} = {input}: edit==full {}", edited == recalculated);
        }
    }
}

// End of File //
