//! Scratch probe (not for commit): the dirty-anchor recipe with the owner after the anchor in
//! row-major order, so the anchor is evaluated before the owner that reads it.

use super::*;

fn show(wb: &Workbook, cells: &[&str]) -> String {
    cells.iter().map(|a| format!("{a}={:?}", wb.sheet(0).unwrap().value(c(a)))).collect::<Vec<_>>().join(" ")
}

fn full(wb: &Workbook) -> Workbook {
    let mut copy = wb.clone();
    Calc::new().recalc_all(&mut copy);
    copy
}

type Variant<'a> = (&'a str, &'a str, &'a [(&'a str, &'a str)], &'a [&'a str]);

#[test]
#[ignore = "settling record: run with --ignored"]
fn probe_mirror_owner_after_anchor() {
    let variants: [Variant; 4] = [
        (
            "owner row under anchor column",
            "D1",
            &[("D1", "0"), ("A2", "=IF($D$1,IF(ISERROR(B1),SEQUENCE(1,3),0),SEQUENCE(1,3))"), ("B1", "=IF($D$1,SEQUENCE(2,1),0)")],
            &["A2", "B2", "C2", "B1"],
        ),
        (
            "owner row under anchor block, SUM reader",
            "H1",
            &[
                ("H1", "0"),
                ("B4", "=IF($H$1,IF(ISERROR(C2),SEQUENCE(1,4),0),SEQUENCE(1,4))"),
                ("C2", "=IF($H$1,SEQUENCE(4,2),0)"),
                ("G8", "=SUM(C2:D5)"),
            ],
            &["B4", "C4", "C2", "D5", "G8"],
        ),
        (
            "owner reads the anchor through INDIRECT",
            "D1",
            &[("D1", "0"), ("A3", "=IF($D$1,IF(ISERROR(INDIRECT(\"C2\")),SEQUENCE(1,5),0),SEQUENCE(1,5))"), ("C2", "=IF($D$1,SEQUENCE(3,1)*7,0)")],
            &["A3", "C3", "C2", "C4"],
        ),
        (
            "owner before anchor, reads it through INDIRECT",
            "D1",
            &[("D1", "0"), ("F1", "=IF($D$1,IF(ISERROR(INDIRECT(\"E2\")),SEQUENCE(3),0),SEQUENCE(3))"), ("E2", "=IF($D$1,SEQUENCE(1,2),0)")],
            &["F1", "F2", "E2"],
        ),
    ];
    for (label, driver, cells, watched) in variants {
        let mut t = T::new();
        for (at, input) in cells {
            t.set(at, input);
        }
        eprintln!("PROBE mirror [{label}] setup: {}", show(&t.wb, watched));
        for value in ["1", "0", "1", "0", "1"] {
            t.set(driver, value);
            let rounds = crate::recalc::LAST_ROUNDS.with(std::cell::Cell::get);
            let edited = show(&t.wb, watched);
            let recalculated = show(&full(&t.wb), watched);
            eprintln!("PROBE mirror [{label}] {driver}={value}: edit {edited}");
            eprintln!("PROBE mirror [{label}] {driver}={value}: full {recalculated}");
            eprintln!("PROBE mirror [{label}] {driver}={value}: edit==full {} rounds {rounds:?}", edited == recalculated);
        }
    }
}

// End of File //
