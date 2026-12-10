//! Scratch probe (not for commit, not run by its author): the counterexample to the "exempt owners
//! not dirty in an earlier round" patch. The owner reads the anchor through INDIRECT or OFFSET, so
//! it is dynamic and in every round, round one included; the driver reads a cell just past a spill
//! that grows, so the anchor first runs in round two, when the owner is no longer "new". Drop it
//! into `crates/calc/src/tests/` and declare `mod probe_dynamic_owner_late_driver;` near the top
//! of `crates/calc/src/tests.rs`. Prints one PROBE line per step; read them, don't assert.
//!
//! Prediction from reading: on the heads (first-round flag) and with the patch, the edit leaves
//! the owner's array in place and the anchor `#SPILL!`; a full recalculation of the result gives
//! the owner 0 and the anchor spilling; main matches the full recalculation.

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

const SHAPES: [Shape; 3] = [
    (
        "owner reads the anchor through INDIRECT, driver on a growing spill",
        &[
            ("K1", "2"),
            ("A1", "=SEQUENCE(1,K1)"),
            ("D1", "=C1"),
            ("B3", "=IF($D$1,IF(ISERROR(INDIRECT(\"A4\")),SEQUENCE(2),0),SEQUENCE(2))"),
            ("A4", "=IF($D$1,SEQUENCE(1,2)*$D$1,0)"),
        ],
        &[("K1", "3"), ("K1", "2"), ("X9", "4"), ("K1", "5"), ("K1", "1"), ("K1", "3")],
        &["D1", "B3", "B4", "A4"],
    ),
    (
        "owner reads the anchor through OFFSET, anchor block above the owner's row, SUM reader",
        &[
            ("K1", "2"),
            ("A1", "=SEQUENCE(1,K1)"),
            ("H1", "=COUNT(C1:F1)"),
            ("B7", "=IF($H$1,IF(ISERROR(OFFSET(C5,0,0)),SEQUENCE(1,4),0),SEQUENCE(1,4))"),
            ("C5", "=IF($H$1,SEQUENCE(4,2)*$H$1,0)"),
            ("G9", "=SUM(C5:D8)"),
        ],
        &[("K1", "4"), ("K1", "2"), ("K1", "6"), ("Z3", "1"), ("K1", "3")],
        &["H1", "B7", "C7", "C5", "G9"],
    ),
    (
        "two steps from the spill, owner through INDIRECT, a third array apart",
        &[
            ("K1", "2"),
            ("A1", "=SEQUENCE(1,K1)"),
            ("D1", "=C1*1"),
            ("E1", "=D1+0"),
            ("B3", "=IF($E$1,IF(ISERROR(INDIRECT(\"A4\")),SEQUENCE(3),0),SEQUENCE(3))"),
            ("A4", "=IF($E$1,SEQUENCE(1,3)*$E$1,0)"),
            ("M2", "=SEQUENCE(2,2)"),
        ],
        &[("K1", "3"), ("X9", "4"), ("K1", "2"), ("K1", "7"), ("K1", "3")],
        &["E1", "B3", "B4", "A4", "C4"],
    ),
];

#[test]
#[ignore = "settling record: run with --ignored"]
fn probe_dynamic_owner_late_driver() {
    for (label, cells, edits, watched) in SHAPES {
        let mut t = T::new();
        for (at, input) in cells {
            t.set(at, input);
        }
        eprintln!("PROBE [{label}] setup: {}", show(&t.wb, watched));
        for (at, input) in edits {
            t.set(at, input);
            let edited = show(&t.wb, watched);
            let recalculated = show(&full(&t.wb), watched);
            eprintln!("PROBE [{label}] {at} = {input}: edit {edited}");
            eprintln!("PROBE [{label}] {at} = {input}: full {recalculated}");
            eprintln!("PROBE [{label}] {at} = {input}: edit==full {}", edited == recalculated);
        }
    }
}

// End of File //
