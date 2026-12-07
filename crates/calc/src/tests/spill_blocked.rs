//! Whether an array is blocked, at evaluation and at write-back. Evaluation applies write-back's
//! rule to the cells, Python cells and spills the sheet held before the round (`spill_blocked` in
//! `recalc/pass_host.rs`, `spill_is_blocked` in `recalc.rs`): another array recalculated in the
//! same round still blocks with the cells it held, so the anchor that loses is `#SPILL!` while the
//! round runs, and what reads it reads `#SPILL!`, as in Excel. Two overlapping arrays evaluated in
//! every round no longer turn `#SPILL!` again in every round (#5232). Write-back also settles the
//! arrays of the same round against each other, in its own order, so a new array that meets
//! another new one is blocked only at write-back and its readers wait one more round.

use super::names::check_step;
use super::*;
use crate::recalc::ROUNDS;

/// The rounds the last calculation on this thread ran.
fn rounds() -> usize {
    crate::recalc::LAST_ROUNDS.with(std::cell::Cell::get).0
}

fn spill() -> Value {
    Value::Error(CellError::Spill)
}

/// An overlap: its label, the cells it enters in order (the winning array first), the anchor that
/// loses, a cell of the winner inside the loser's area with the winner's value there for Z1 = 1,
/// and the area a SUM reader reads, which holds the losing anchor.
struct Overlap {
    label: &'static str,
    cells: &'static [(&'static str, &'static str)],
    loser: &'static str,
    shared: (&'static str, f64),
    area: &'static str,
}

/// Varied overlaps whose arrays both read Z1 through INDIRECT or OFFSET, so both run in every
/// round: a column over a block, a 40-row column across a 1×12 row, a 250-row column into a
/// 200×3 block, and an irregular one where the loser loses cells to a row and a column at once.
const OVERLAPS: [Overlap; 4] = [
    Overlap {
        label: "column over a block",
        cells: &[("B1", "=INDIRECT(\"Z1\")*SEQUENCE(3,1)"), ("A2", "=INDIRECT(\"Z1\")*SEQUENCE(2,3)")],
        loser: "A2",
        shared: ("B2", 2.0),
        area: "A2:C3",
    },
    Overlap {
        label: "40-row column across a 1×12 row",
        cells: &[("F5", "=OFFSET(Z1,0,0)*SEQUENCE(40,1)"), ("A20", "=HSTACK(INDIRECT(\"Z1\"),SEQUENCE(1,11))")],
        loser: "A20",
        shared: ("F20", 16.0),
        area: "A20:L20",
    },
    Overlap {
        label: "250-row column into a 200×3 block",
        cells: &[("M2", "=OFFSET(Z1,0,0)+SEQUENCE(200,3)"), ("N1", "=INDIRECT(\"Z1\")*SEQUENCE(250,1)")],
        loser: "N1",
        shared: ("N2", 3.0),
        area: "N1:N250",
    },
    Overlap {
        label: "a block under a row and a column",
        cells: &[("C32", "=INDIRECT(\"Z1\")*SEQUENCE(1,6)"), ("E33", "=OFFSET(Z1,0,0)+SEQUENCE(9,1)"), ("B32", "=INDIRECT(\"Z1\")*SEQUENCE(3,5)")],
        loser: "B32",
        shared: ("E33", 2.0),
        area: "B32:F34",
    },
];

/// The readers of the losing anchor: static, through INDIRECT, and a SUM over an area holding it.
fn readers(overlap: &Overlap) -> [(&'static str, String); 3] {
    [("AA5", format!("={}", overlap.loser)), ("AA6", format!("=INDIRECT(\"{}\")", overlap.loser)), ("AA7", format!("=SUM({})", overlap.area))]
}

/// Excel (checked by Kris on the Mac, 2026-12-07): B1 `=SEQUENCE(2)`, then A2 `=SEQUENCE(1,2)`,
/// which shows `#SPILL!`, then D1 `=A2` and D2 `=SUM(A2:B2)`: D1 and D2 show `#SPILL!`. Here the
/// recipe as entered and in a full recalculation, where both arrays are in the round; then the
/// varied overlaps of [`OVERLAPS`], each with a static, an INDIRECT and a SUM reader, through
/// edits of Z1 out of order, a cell nothing reads, and Z1 again after a gap.
#[test]
fn readers_of_a_losing_anchor_read_spill() {
    // Agreement with Excel: the recipe as entered (main gives `#SPILL!` there too) and recalculated
    // in full.
    let mut t = T::new();
    for (at, input) in [("B1", "=SEQUENCE(2)"), ("A2", "=SEQUENCE(1,2)"), ("D1", "=A2"), ("D2", "=SUM(A2:B2)"), ("D3", "=INDIRECT(\"A2\")")] {
        t.set(at, input);
    }
    let excel = [("B2", Value::number(2.0)), ("A2", spill()), ("D1", spill()), ("D2", spill()), ("D3", spill())];
    check_step(&t, "Excel's recipe", &excel);
    Calc::new().recalc_all(&mut t.wb);
    check_step(&t, "Excel's recipe, recalculated in full", &excel);

    // The change from main: overlaps whose arrays both read Z1 through INDIRECT or OFFSET, so both
    // are recalculated in every round of a calculation, where main left the readers on the losing
    // array's first element.
    for overlap in &OVERLAPS {
        let mut t = T::new();
        t.set("Z1", "1");
        for (at, input) in overlap.cells {
            t.set(at, input);
        }
        for (at, input) in readers(overlap) {
            t.set(at, &input);
        }
        for (at, input) in [("Z1", "3"), ("Z1", "1"), ("Y9", "5"), ("Z1", "2"), ("X3", "8"), ("Z1", "1")] {
            t.set(at, input);
            let mut watched = vec![(overlap.loser, spill()), (overlap.shared.0, Value::number(overlap.shared.1))];
            if t.num("Z1") != 1.0 {
                watched.pop();
            }
            watched.extend(readers(overlap).map(|(reader, _)| (reader, spill())));
            check_step(&t, &format!("{}, {at} = {input}", overlap.label), &watched);
        }
    }
}

/// A value stored as spilled with no array owning it (a stray, which only a damaged sheet holds)
/// blocks an array at write-back but not at evaluation, which looks only at the areas arrays own.
/// Write-back then turns the anchor's evaluated value to `#SPILL!`, which counts as an array
/// change, so the round until quiet runs the INDIRECT reader again and it settles on `#SPILL!` in
/// the same calculation. Varied: a column, a block whose stray is text, and a row whose stray is
/// on its last cell, each on a sheet that holds another array.
#[test]
fn a_reader_of_an_anchor_blocked_by_a_stray_spill_value_settles_on_spill() {
    let shapes = [
        ("A1", "=SEQUENCE(3)", "A3", Value::number(9.0)),
        ("C5", "=SEQUENCE(2,4)*2", "E6", Value::text("stray")),
        ("B20", "=SEQUENCE(1,5)+1", "F20", Value::Bool(true)),
    ];
    for (anchor, input, stray, value) in shapes {
        let mut t = T::new();
        t.set("Z5", &format!("=INDIRECT(\"{anchor}\")"));
        t.set("Q2", "=SEQUENCE(2)");
        t.wb.sheet_mut(0).unwrap().spill.insert(c(stray), value);
        t.set(anchor, input);
        assert_eq!(t.get(anchor), spill(), "{anchor}: its array is blocked by the stray value in {stray}");
        assert_eq!(t.get("Z5"), spill(), "{anchor}: Z5 reads it through INDIRECT");
        assert!(rounds() < ROUNDS, "{anchor}: the calculation stops before the limit, after {} rounds", rounds());
    }
}

/// Cells to enter, or edits to make, in order: where and what.
type Cells<'a> = &'a [(&'a str, &'a str)];

/// The overlaps of issue #5232's recipe and one more: a label, the cells entered in order, and the
/// anchor that loses. Only the static column (the issue's control) has an array not run in every
/// round.
const ISSUE_SHAPES: [(&str, Cells, &str); 6] = [
    ("INDIRECT column over an INDIRECT block", &[("B1", "=INDIRECT(\"Z1\")*SEQUENCE(3,1)"), ("A2", "=INDIRECT(\"Z1\")*SEQUENCE(2,3)")], "A2"),
    ("OFFSET column over an INDIRECT row", &[("C4", "=OFFSET(Z1,0,0)+SEQUENCE(4,1)*2"), ("A6", "=HSTACK(7,INDIRECT(\"Z1\"),3,5)")], "A6"),
    ("RANDARRAY block over an INDIRECT column", &[("H2", "=RANDARRAY(3,2)"), ("I1", "=INDIRECT(\"Z1\")*SEQUENCE(4,1)")], "I1"),
    ("two plain arrays reading NOW()", &[("K1", "=NOW()"), ("B1", "=K1*0+SEQUENCE(3,1)"), ("A2", "=K1*0+SEQUENCE(2,3)")], "A2"),
    (
        "three arrays on NOW(), one apart",
        &[("L1", "=NOW()"), ("C1", "=L1*0+SEQUENCE(6,2)"), ("R30", "=L1*0+SEQUENCE(2,2)*Z1"), ("A4", "=L1*0+SEQUENCE(3,7)")],
        "A4",
    ),
    ("static column over an INDIRECT row", &[("E1", "=SEQUENCE(5,1,10)"), ("D3", "=INDIRECT(\"Z1\")+{4,1,9}")], "D3"),
];

/// Issue #5232: two overlapping arrays that both run in every round ran every edit to the round
/// limit, the losing anchor turning `#SPILL!` again at each write-back. Each shape of the issue's
/// recipe (and one of three arrays), with no reader, a static one and an INDIRECT one, now stops
/// before the limit at every edit of the recipe (Z1 = 1, then Y9 = 5, Y9 = 2, X3 = 8, Y9 = 5,
/// Z1 = 3, Z1 = 1), the losing anchor and its reader `#SPILL!`.
#[test]
fn overlapping_arrays_run_in_every_round_stop_before_the_limit() {
    for (label, cells, loser) in ISSUE_SHAPES {
        for reader in [None, Some(format!("={loser}")), Some(format!("=INDIRECT(\"{loser}\")"))] {
            let label = format!("{label}, reader {reader:?}");
            let mut t = T::new();
            t.set("Z1", "1");
            for (at, input) in cells {
                t.set(at, input);
            }
            if let Some(reader) = &reader {
                t.set("Z5", reader);
            }
            for (at, input) in [("Y9", "5"), ("Y9", "2"), ("X3", "8"), ("Y9", "5"), ("Z1", "3"), ("Z1", "1")] {
                t.set(at, input);
                let step = format!("{label}, {at} = {input}");
                assert!(rounds() < ROUNDS, "{step}: {} rounds, the limit {ROUNDS}", rounds());
                assert_eq!(t.get(loser), spill(), "{step}: {loser}");
                if reader.is_some() {
                    assert_eq!(t.get("Z5"), spill(), "{step}: Z5 reads {loser}");
                }
            }
        }
    }
}

/// Arrays new in the same round, none stored before: its label, the value of Z1, the cells loaded
/// at once, the anchor that loses (the later one in row-major order, which write-back settles
/// second), and a reader of it.
type SameRound<'a> = (&'a str, &'a str, Cells<'a>, &'a str, (&'a str, &'a str));

/// Arrays new in one load, which meet each other only at write-back: B1 and A2 of the recipe,
/// a row under a column, a block beside a block, and an irregular one, where a row loses to two
/// columns at once and an array apart from them spills.
const SAME_ROUND: [SameRound; 4] = [
    ("column over a row", "1", &[("B1", "=INDIRECT(\"Z1\")*SEQUENCE(3)"), ("A2", "=INDIRECT(\"Z1\")*SEQUENCE(1,3)")], "A2", ("D1", "=A2")),
    ("row under a column", "4", &[("C5", "=OFFSET(Z1,0,0)+SEQUENCE(1,6)"), ("E3", "=INDIRECT(\"Z1\")*SEQUENCE(5,1)")], "C5", ("AA2", "=SUM(C5:H5)")),
    (
        "block beside a block",
        "2",
        &[("K20", "=INDIRECT(\"Z1\")*SEQUENCE(4,3)"), ("J22", "=HSTACK(INDIRECT(\"Z1\"),SEQUENCE(2,4))")],
        "J22",
        ("AA3", "=INDIRECT(\"J22\")"),
    ),
    (
        "a row under two columns, one array apart",
        "7",
        &[
            ("P1", "=OFFSET(Z1,0,0)*SEQUENCE(10,1)"),
            ("R2", "=INDIRECT(\"Z1\")+SEQUENCE(5)"),
            ("O4", "=INDIRECT(\"Z1\")*SEQUENCE(1,4)"),
            ("T1", "=INDIRECT(\"Z1\")*SEQUENCE(2,2)"),
        ],
        "O4",
        ("AA4", "=O4"),
    ),
];

/// Evaluation applies write-back's rule to what the sheet held before the round, so two arrays new
/// in the same round don't block each other while it runs; write-back settles them against each
/// other in its own order, and the one it lays out second is `#SPILL!`. The next round reads it so.
/// Each shape of [`SAME_ROUND`] loaded at once: more than one round and fewer than the limit, the
/// losing anchor and its reader `#SPILL!`, and every value a full recalculation's.
#[test]
fn arrays_new_in_the_same_round_settle_at_write_back() {
    for (label, driver, cells, loser, reader) in SAME_ROUND {
        let mut t = T::new();
        let sheet = t.wb.sheet_mut(0).unwrap();
        sheet.cells.set(c("Z1"), Cell::value(Value::number(driver.parse().unwrap())));
        for (at, input) in cells.iter().chain([&reader]) {
            sheet.cells.set(c(at), Cell::formula(Formula::new(input)));
        }
        t.calc.recalc_all(&mut t.wb);
        let ran = rounds();
        assert!(ran > 1 && ran < ROUNDS, "{label}: {ran} rounds, the limit {ROUNDS}");
        check_step(&t, label, &[(loser, spill()), (reader.0, spill())]);
    }
}

/// Makes `at` a Python cell with code and no result yet (an empty value), as one is before
/// Python has run it.
fn plant_python_without_result(t: &mut T, at: &str) {
    let py = gridcraft_model::python::PyCode::new("[1, 2]");
    let cell = Cell { value: Value::Empty, formula: None, style: gridcraft_model::StyleId::default(), py: Some(std::sync::Arc::new(py)) };
    t.wb.sheet_mut(0).unwrap().cells.set(c(at), cell);
    t.calc.cells_changed(&mut t.wb, &[(0, c(at))]);
}

/// A Python cell with no result blocks a dynamic array whose area holds it, at evaluation as at
/// write-back: the anchor and its static, INDIRECT and SUM readers read `#SPILL!`, and the edit
/// stops before the round limit. Two shapes: a column of A1 sized by C1, with the Python cell in
/// A4; and a block of H5 sized by C2 and C3, with the Python cell in I40, both sizes taken out of
/// order and repeated after a gap.
#[test]
fn a_python_cell_without_a_result_blocks_an_array_at_evaluation() {
    type PythonShape<'a> = (&'a str, &'a str, &'a str, &'a str, &'a [(&'a str, &'a str)], fn(f64, f64) -> bool);
    let shapes: [PythonShape; 2] = [
        ("A1", "=SEQUENCE(INDIRECT(\"C1\"))", "A4", "A1:A9", &[("C1", "5"), ("C1", "3"), ("C1", "4"), ("C1", "7"), ("C1", "2")], |rows, _| {
            rows >= 4.0
        }),
        (
            "H5",
            "=SEQUENCE(INDIRECT(\"C2\"),INDIRECT(\"C3\"))",
            "I40",
            "H5:I400",
            &[("C2", "30"), ("C2", "300"), ("C2", "2"), ("C2", "300"), ("C3", "1"), ("C2", "50"), ("C3", "2")],
            |rows, cols| rows >= 36.0 && cols >= 2.0,
        ),
    ];
    for (anchor, array, python, area, edits, covers) in shapes {
        let mut t = T::new();
        t.set("C1", "2");
        t.set("C2", "7");
        t.set("C3", "2");
        t.set(anchor, array);
        plant_python_without_result(&mut t, python);
        let readers = [("M1", format!("={anchor}")), ("M2", format!("=INDIRECT(\"{anchor}\")")), ("M3", format!("=SUM({area})"))];
        for (at, input) in &readers {
            t.set(at, input);
        }
        for (at, input) in edits {
            t.set(at, input);
            let step = format!("{anchor} {array}, Python in {python}, {at} = {input}");
            assert!(rounds() < ROUNDS, "{step}: {} rounds, the limit {ROUNDS}", rounds());
            let blocked = covers(if anchor == "A1" { t.num("C1") } else { t.num("C2") }, t.num("C3"));
            if blocked {
                let mut watched = vec![(anchor, spill())];
                watched.extend(readers.iter().map(|(reader, _)| (*reader, spill())));
                check_step(&t, &step, &watched);
            } else {
                assert_eq!(t.get(anchor), Value::number(1.0), "{step}: {anchor} spills");
                assert_eq!(t.get("M1"), t.get(anchor), "{step}: M1 reads {anchor}");
                check_step(&t, &step, &[]);
            }
        }
    }
}

/// A trade of cells: its label, the cells it enters, the edits it makes, and the two anchors.
type Trade<'a> = (String, Vec<(&'a str, String)>, Cells<'a>, [&'a str; 2]);

/// Arrays that trade cells in one edit: Z1 or Z2 grows one array into cells the other gives up,
/// the giver first or after the taker in the sheet, sized statically or through INDIRECT, at three
/// sizes, through edits out of order and repeated after a gap. After each edit every value is a
/// full recalculation's, and each reader reads the anchor it names.
#[test]
fn arrays_trading_cells_in_one_edit_end_as_a_full_recalculation() {
    let trade_edits: Cells = &[("Z1", "1"), ("Z1", "3"), ("Z1", "2"), ("Z1", "1"), ("Z1", "3")];
    let mut shapes: Vec<Trade> = Vec::new();
    for size in ["Z1", "INDIRECT(\"Z1\")"] {
        shapes.push((
            format!("giver first, C1 and A2, by {size}"),
            vec![("Z1", "3".into()), ("C1", format!("=SEQUENCE({size},3)")), ("A2", format!("=SEQUENCE(1,5-{size})"))],
            trade_edits,
            ["A2", "C1"],
        ));
        shapes.push((
            format!("giver after, D1 and B3, by {size}"),
            vec![("Z1", "3".into()), ("D1", format!("=SEQUENCE(7-2*{size})")), ("B3", format!("=SEQUENCE({size},{size})"))],
            trade_edits,
            ["B3", "D1"],
        ));
    }
    shapes.push((
        "giver first, G10 and E12, mixed".into(),
        vec![("Z1", "7".into()), ("G10", "=SEQUENCE(Z1,4)".into()), ("E12", "=SEQUENCE(1,IF(INDIRECT(\"Z1\")<3,8,2))".into())],
        &[("Z1", "30"), ("Z1", "2"), ("Z1", "300"), ("Z1", "1"), ("Z1", "7"), ("Z1", "2")],
        ["E12", "G10"],
    ));
    shapes.push((
        "giver after, H1 and F6, mixed".into(),
        vec![("Z1", "7".into()), ("H1", "=SEQUENCE(IF(INDIRECT(\"Z1\")<3,40,1))".into()), ("F6", "=SEQUENCE(Z1,IF(Z1<3,2,4))".into())],
        &[("Z1", "2"), ("Z1", "30"), ("Z1", "1"), ("Z1", "300"), ("Z1", "2"), ("Z1", "7")],
        ["F6", "H1"],
    ));
    for (label, cells, edits, [first, second]) in shapes {
        let mut t = T::new();
        for (at, input) in &cells {
            t.set(at, input);
        }
        t.set("AA5", &format!("={first}"));
        t.set("AA6", &format!("=INDIRECT(\"{second}\")"));
        for (at, input) in edits {
            t.set(at, input);
            let step = format!("{label}, {at} = {input}");
            check_step(&t, &step, &[("AA5", t.get(first)), ("AA6", t.get(second))]);
        }
    }
}

/// An owner whose stored spill is in an anchor's way, and whose own result depends on that
/// anchor: its label, the cell driving both, the cells entered in order, the owner, the anchor,
/// and the anchor's first value for each unit of the driver.
type DependentOwner<'a> = (&'a str, &'a str, Cells<'a>, &'a str, &'a str, f64);

/// Review comment 4858452389's recipe and varied shapes of it: B1's array holds B2 while D1 is 0,
/// and from D1 = 1 on, A2's array wants B2 and B1 gives it up when A2 spills. The anchor comes
/// after the owner in row-major order or before it, the owner reads it directly or through
/// INDIRECT, and one shape has a SUM reader over the anchor's area.
const DEPENDENT_OWNERS: [DependentOwner; 5] = [
    (
        "the recipe as given",
        "D1",
        &[("D1", "0"), ("B1", "=IF($D$1,IF(ISERROR(A2),SEQUENCE(2),0),SEQUENCE(2))"), ("A2", "=IF($D$1,SEQUENCE(1,2)*$D$1,0)")],
        "B1",
        "A2",
        1.0,
    ),
    (
        "wider, with a SUM reader",
        "D1",
        &[
            ("D1", "0"),
            ("B1", "=IF($D$1,IF(ISERROR(A2),SEQUENCE(3),0),SEQUENCE(3))"),
            ("A2", "=IF($D$1,SEQUENCE(1,3)*$D$1,0)"),
            ("E5", "=SUM(A2:C2)"),
        ],
        "B1",
        "A2",
        1.0,
    ),
    (
        "the anchor before its owner, a block under a row",
        "H1",
        &[
            ("H1", "0"),
            ("B4", "=IF($H$1,IF(ISERROR(C2),SEQUENCE(1,4),0),SEQUENCE(1,4))"),
            ("C2", "=IF($H$1,SEQUENCE(4,2)*$H$1,0)"),
            ("G8", "=SUM(C2:D5)"),
        ],
        "B4",
        "C2",
        1.0,
    ),
    (
        "the anchor before its owner, read through INDIRECT",
        "D1",
        &[("D1", "0"), ("A3", "=IF($D$1,IF(ISERROR(INDIRECT(\"C2\")),SEQUENCE(1,5),0),SEQUENCE(1,5))"), ("C2", "=IF($D$1,SEQUENCE(3,1)*$D$1*7,0)")],
        "A3",
        "C2",
        7.0,
    ),
    (
        "the owner before the anchor, read through INDIRECT",
        "D1",
        &[("D1", "0"), ("F1", "=IF($D$1,IF(ISERROR(INDIRECT(\"E2\")),SEQUENCE(3),0),SEQUENCE(3))"), ("E2", "=IF($D$1,SEQUENCE(1,2)*$D$1,0)")],
        "F1",
        "E2",
        1.0,
    ),
];

/// An array blocked only by the stored spill of an owner whose new result depends on it is not
/// blocked by that spill: the owner gives its cells up, and the edit ends as a full recalculation
/// does (which lays every spill out afresh). Each shape of [`DEPENDENT_OWNERS`] through edits of
/// its driver out of order, a cell nothing reads, and a value repeated after a gap; after each, the
/// anchor spills and the owner is 0 while the driver is set, and every value is a full
/// recalculation's.
#[test]
fn an_owner_that_depends_on_the_anchor_gives_its_cells_up() {
    for (label, driver, cells, owner, anchor, scale) in DEPENDENT_OWNERS {
        let mut t = T::new();
        for (at, input) in cells {
            t.set(at, input);
        }
        for (at, input) in [(driver, "1"), (driver, "0"), ("X9", "4"), (driver, "3"), (driver, "0"), (driver, "2"), (driver, "3")] {
            t.set(at, input);
            let step = format!("{label}, {at} = {input}");
            let set = t.num(driver);
            let watched = if set == 0.0 {
                vec![(owner, Value::number(1.0)), (anchor, Value::number(0.0))]
            } else {
                vec![(owner, Value::number(0.0)), (anchor, Value::number(set * scale))]
            };
            check_step(&t, &step, &watched);
        }
    }
}

// End of File //
