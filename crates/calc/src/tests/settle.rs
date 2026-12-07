//! Run until quiet (`Calc::run` in `recalc.rs`): a round that changed an array and left nothing
//! else to calculate is followed by one more round of every dynamic formula and what reads it, so
//! one that read the array's cells before they changed reads them again. A pass that stops before
//! the round limit is settled.

use super::*;
use crate::recalc::ROUNDS;

/// `reader` in A1 (dynamic) reads B3, which the array of A3 covers when `name_reader` (in D4)
/// gives a true value; `name_reader` reads F2, which the array of E2 covers once H1 is 1. `names`
/// are defined first. Returns the workbook calculated before H1 is set.
fn spill_tail_sheet(names: &[(&str, &str)], reader: &str, name_reader: &str) -> T {
    spill_tail_sheet_on(T::new(), names, reader, name_reader)
}

/// [`spill_tail_sheet`] on `t`, which may be set to iterative calculation.
fn spill_tail_sheet_on(mut t: T, names: &[(&str, &str)], reader: &str, name_reader: &str) -> T {
    for (name, body) in names {
        t.name(name, body);
    }
    t.set("J1", "3");
    t.set("A1", reader);
    t.set("E2", "=IF($H$1,SEQUENCE(1,2),0)");
    t.set("D4", name_reader);
    t.set("A3", "=IF(D4,SEQUENCE(1,2),0)");
    t
}

/// The cells of `t` that a full recalculation of a copy gives other values, and those that
/// calculating a copy again changes, after each of two times `touch` is entered again: empty when
/// the values are settled and a full recalculation agrees.
fn unsettled(t: &T, touch: &str) -> Vec<String> {
    let mut wrong = full_recalc_differences(t);
    let mut again = T { wb: t.wb.clone(), calc: t.calc.clone() };
    for time in ["once", "twice"] {
        again.calc.cells_changed(&mut again.wb, &[(0, c(touch))]);
        wrong.extend(value_differences(&t.wb, &again.wb, &format!("calculated again {time}")));
    }
    wrong
}

/// A shape of the loop tests: its label, the names it defines and the cells it enters.
type Shape<'a> = (&'a str, &'a [(&'a str, &'a str)], &'a [(&'a str, &'a str)]);

const READERS: [(&str, &str); 2] = [("INDIRECT", "=INDIRECT(\"B\"&$J$1)+0"), ("OFFSET", "=OFFSET(B1,2,0)+0")];

/// The formulas in D4 that read F2: through a defined name, a LET variable, a named LAMBDA, an
/// inline LAMBDA and MAP, and directly, with the names each needs.
const TAIL_READERS: [(&str, &[(&str, &str)]); 6] = [
    ("=SpillTail+0", &[("SpillTail", "=Sheet1!$F$2")]),
    ("=LET(tail,F2,tail+0)", &[]),
    ("=Ident(F2)+0", &[("Ident", "=LAMBDA(value,value)")]),
    ("=LAMBDA(value,value)(F2)+0", &[]),
    ("=MAP(F2,LAMBDA(value,value))+0", &[]),
    ("=F2+0", &[]),
];

/// A3's array is laid out in a round after the dynamic formulas' one retry, whatever leads D4 to
/// F2: A1 reads the cell it covers once H1 is set, and the empty cell once H1 is cleared and the
/// array removed. Each step is settled and agrees with a full recalculation.
#[test]
fn a_dynamic_reader_settles_on_an_array_laid_out_late() {
    for (kind, reader) in READERS {
        for (tail_reader, names) in TAIL_READERS {
            let mut t = spill_tail_sheet(names, reader, tail_reader);
            for (setting, covered) in [("2", true), ("0", false), ("5", true), ("1", true)] {
                t.set("H1", setting);
                let label = format!("{kind} reader, D4 {tail_reader}, H1 {setting}");
                assert_eq!(t.get("A1"), t.get("B3").as_f64().map_or(Value::number(0.0), Value::number), "{label}: A1 reads B3");
                assert_eq!(t.get("B3") != Value::Empty, covered, "{label}: A3's array");
                let wrong = unsettled(&t, "J1");
                assert!(wrong.is_empty(), "{label}: {wrong:#?}");
            }
        }
    }
}

/// The name reader D4 sits above E6, the array it reads: in row order it runs before E6 in the
/// first round, so A3's array is laid out a round later, after the retry. A1 settles on the cell
/// the array covers, after the edit and in a full recalculation alike.
#[test]
fn a_dynamic_reader_settles_whatever_the_row_order() {
    for (kind, reader) in READERS {
        for (tail_reader, names) in [("=SpillTail+0", &[("SpillTail", "=Sheet1!$F$6")][..]), ("=F6+0", &[])] {
            let mut t = T::new();
            for (name, body) in names {
                t.name(name, body);
            }
            t.set("J1", "3");
            t.set("A1", reader);
            t.set("E6", "=IF($H$1,SEQUENCE(1,2),0)");
            t.set("D4", tail_reader);
            t.set("A3", "=IF(D4,SEQUENCE(1,2),0)");
            t.set("H1", "1");
            let label = format!("{kind} reader, D4 {tail_reader}");
            assert!(t.get("B3") != Value::Empty, "{label}: A3's array");
            assert_eq!(t.get("A1"), t.get("B3"), "{label}: A1 reads B3");
            let wrong = unsettled(&t, "J1");
            assert!(wrong.is_empty(), "{label}: {wrong:#?}");
        }
    }
}

/// Clearing H2 removes F4's array. The reader of F5 through OFFSET reads the emptied cell, with
/// another array on the sheet (A5, through MAP) or none, and whether it sits in F1 or in A1, its
/// own base cell, which the graph lists as one of its references.
#[test]
fn a_dynamic_reader_settles_when_an_array_is_removed() {
    for at in ["F1", "A1"] {
        for beside in [None, Some("=IF(MAP(A2,LAMBDA(value,value)),SEQUENCE(1,2),0)")] {
            let label = format!("reader in {at}, A5 {beside:?}");
            let mut t = T::new();
            t.set("J2", "4");
            t.set("F4", "=IF(LET(held,$H$2,held),SEQUENCE(2,1),0)");
            if let Some(formula) = beside {
                t.set("A5", formula);
            }
            t.set(at, "=OFFSET(A1,$J$2,5)+0");
            t.set("H2", "1");
            assert!(t.get("F5") != Value::Empty, "{label}: F4's array");
            assert_eq!(t.get(at), t.get("F5"), "{label}: the reader reads F5");
            t.set("H2", "0");
            assert_eq!((t.get("F5"), t.get(at)), (Value::Empty, Value::number(0.0)), "{label}: the reader reads the emptied F5");
            let wrong = unsettled(&t, "J2");
            assert!(wrong.is_empty(), "{label}: {wrong:#?}");
        }
    }
}

/// A1 settles on A3's array and sizes C1's array, which G1 reads through INDIRECT: the array
/// changes in the round run until quiet, so one more such round follows, and G1 reads D1 as C1
/// leaves it, when H1 is set and again when it is cleared.
#[test]
fn a_second_round_until_quiet_follows_an_array_a_settled_formula_changes() {
    let mut t = spill_tail_sheet(&[], "=INDIRECT(\"B3\")+0", "=F2+0");
    t.set("C1", "=IF(A1>0,SEQUENCE(1,2),0)");
    t.set("G1", "=INDIRECT(\"D1\")+0");
    for (setting, covered) in [("1", true), ("0", false)] {
        t.set("H1", setting);
        assert_eq!(t.get("D1") != Value::Empty, covered, "H1 {setting}: C1's array");
        assert_eq!(t.get("G1"), t.get("D1").as_f64().map_or(Value::number(0.0), Value::number), "H1 {setting}: G1 reads D1");
        let wrong = unsettled(&t, "J1");
        assert!(wrong.is_empty(), "H1 {setting}: {wrong:#?}");
    }
}

/// A chain of `count` arrays on row 10 from column B, two columns each, each laid out once the
/// one before it is (the first once Y1 is true), so one is laid out per round. A1 reads the last
/// array's second cell through INDIRECT; `setup` is entered after A1 and before the chain.
fn array_chain_sheet(count: usize, setup: &[(&str, &str)]) -> T {
    let anchor = |column: usize| format!("{}10", gridcraft_core::col_to_letters(1 + 2 * column as u32));
    let tail = |column: usize| format!("{}10", gridcraft_core::col_to_letters(2 + 2 * column as u32));
    let mut t = T::new();
    t.set("A1", &format!("=INDIRECT(\"{}\")+0", tail(count - 1)));
    for (at, formula) in setup {
        t.set(at, formula);
    }
    for column in 0..count {
        let condition = if column == 0 { "$Y$1".to_string() } else { tail(column - 1) };
        t.set(&anchor(column), &format!("=IF({condition},SEQUENCE(1,2),0)"));
    }
    t
}

/// S1 reads A1 statically. With `ROUNDS - 2` arrays in the chain ([`array_chain_sheet`]) the
/// round until quiet that runs A1 is the last but one of the pass; with `ROUNDS - 1` it is the last, and S1 is
/// calculated in it, after A1, as no round follows. S1 is ten times A1 when Y1 lays out the chain
/// and when it removes it, and each step is settled and agrees with a full recalculation.
#[test]
fn a_reader_of_a_formula_settled_in_the_last_round_follows_it() {
    for count in [ROUNDS - 2, ROUNDS - 1] {
        let mut t = array_chain_sheet(count, &[("S1", "=A1*10")]);
        for setting in ["1", "0"] {
            t.set("Y1", setting);
            assert_eq!(t.get("S1").as_f64(), t.get("A1").as_f64().map(|value| value * 10.0), "{count} arrays, Y1 {setting}: S1 reads A1");
            let wrong = unsettled(&t, "Z9");
            assert!(wrong.is_empty(), "{count} arrays, Y1 {setting}: {wrong:#?}");
        }
    }
}

/// The same with two rounds run until quiet: C1's array is sized by A1, and G1 reads D1, which it
/// covers, through INDIRECT, so G1 settles a round after A1; with `ROUNDS - 3` arrays in the chain
/// that is the pass's last round, and S1, which reads G1 statically, follows it there.
#[test]
fn a_reader_of_a_second_round_until_quiet_in_the_last_round_follows_it() {
    for count in [ROUNDS - 4, ROUNDS - 3] {
        let mut t = array_chain_sheet(count, &[("C1", "=IF(A1>0,SEQUENCE(1,2),0)"), ("G1", "=INDIRECT(\"D1\")+0"), ("S1", "=G1*10")]);
        for setting in ["1", "0"] {
            t.set("Y1", setting);
            assert_eq!(t.get("S1").as_f64(), t.get("G1").as_f64().map(|value| value * 10.0), "{count} arrays, Y1 {setting}: S1 reads G1");
            let wrong = unsettled(&t, "Z9");
            assert!(wrong.is_empty(), "{count} arrays, Y1 {setting}: {wrong:#?}");
        }
    }
}

/// C1 reads A1 and A1 reads B3, both through INDIRECT: A3's array covers B3 once D4 reads a
/// true value from F2, which E2's array covers once H1 is 1, so A3's array is laid out a round
/// after the retry. A1 settles on B3, and C1, which reads A1, follows: 2 and 2 with H1 = 1, and 0
/// and 0 once H1 is 0 again, as in Excel. Each step is settled and agrees with a full
/// recalculation.
#[test]
fn a_reader_of_a_settled_reader_follows_it() {
    let mut t = T::new();
    t.set("A1", "=INDIRECT(\"B3\")");
    t.set("C1", "=INDIRECT(\"A1\")");
    t.set("E2", "=IF($H$1,SEQUENCE(1,2),0)");
    t.set("D4", "=F2");
    t.set("A3", "=IF(D4,SEQUENCE(1,2),0)");
    for (setting, value) in [("1", 2.0), ("0", 0.0)] {
        t.set("H1", setting);
        assert_eq!((t.get("A1"), t.get("C1")), (Value::number(value), Value::number(value)), "H1 {setting}: A1 and C1");
        let wrong = unsettled(&t, "H1");
        assert!(wrong.is_empty(), "H1 {setting}: {wrong:#?}");
    }
}

/// L1 reads K1 through INDIRECT, and K1 (static) reads A1. A1 settles on A3's array, and K1
/// follows it in the round after, when C1's array, which also reads A1, changes as well, so one
/// more round of every dynamic formula follows. L1 last ran before K1 changed: only its value
/// changed, in no array's area, and L1 runs again with the dynamic formulas and reads K1 as it
/// ends.
#[test]
fn a_reader_of_a_value_changed_after_it_ran_settles() {
    let mut t = spill_tail_sheet(&[], "=INDIRECT(\"B3\")+0", "=F2+0");
    t.set("K1", "=A1*10");
    t.set("L1", "=INDIRECT(\"K1\")+0");
    t.set("C1", "=IF(A1>0,SEQUENCE(1,2),0)");
    for (setting, value) in [("1", 20.0), ("0", 0.0)] {
        t.set("H1", setting);
        assert_eq!((t.get("K1"), t.get("L1")), (Value::number(value), Value::number(value)), "H1 {setting}: K1 and L1");
        let wrong = unsettled(&t, "J1");
        assert!(wrong.is_empty(), "H1 {setting}: {wrong:#?}");
    }
}

/// The same without C1's array: K1 follows A1 in the round after the round until quiet and no array
/// changes after it. Only K1's value changed since L1 last ran, and L1 still runs again for it.
#[test]
fn a_reader_of_a_value_changed_after_the_round_until_quiet_settles_with_no_array_after() {
    let mut t = spill_tail_sheet(&[], "=INDIRECT(\"B3\")+0", "=F2+0");
    t.set("K1", "=A1*10");
    t.set("L1", "=INDIRECT(\"K1\")+0");
    for (setting, value) in [("1", 20.0), ("0", 0.0), ("1", 20.0)] {
        t.set("H1", setting);
        assert_eq!((t.get("K1"), t.get("L1")), (Value::number(value), Value::number(value)), "H1 {setting}: K1 and L1");
        let wrong = unsettled(&t, "J1");
        assert!(wrong.is_empty(), "H1 {setting}: {wrong:#?}");
    }
}

/// B9's array is laid out before and recalculated with the same values when D4 changes. A10's
/// new array wants B10 too and is blocked by the area B9 held before the round, though B9 is
/// recalculated in it, at evaluation as when written back, so its anchor turns to `#SPILL!` with
/// no area changed. Z1 reads A10 through INDIRECT in the same round, a round after the dynamic
/// formulas' retry, and reads `#SPILL!` once it settles, after the edit and in a full
/// recalculation alike.
#[test]
fn a_reader_of_an_anchor_blocked_when_written_back_settles() {
    let mut t = T::new();
    t.set("Z1", "=INDIRECT(\"A10\")");
    t.set("E2", "=IF($H$1,SEQUENCE(1,2),0)");
    t.set("D4", "=F2+0");
    t.set("B9", "=SEQUENCE(2,2)+D4*0");
    t.set("A10", "=IF(D4,SEQUENCE(1,3),0)");
    for (setting, blocked) in [("2", true), ("0", false), ("5", true), ("1", true)] {
        t.set("H1", setting);
        assert_eq!(t.get("A10") == Value::Error(CellError::Spill), blocked, "H1 {setting}: A10's array");
        assert_eq!(t.get("Z1"), t.get("A10"), "H1 {setting}: Z1 reads A10");
        let wrong = unsettled(&t, "Y9");
        assert!(wrong.is_empty(), "H1 {setting}: {wrong:#?}");
    }
}

/// GETPIVOTDATA reads a report's cell from the sheet itself, not through a reference the graph
/// holds. Here the report's one value cell is B3, which A3's array covers once it is laid out
/// late; C9 asks the report for it through INDIRECT (so it is dynamic) and reads it again in the
/// round that follows the array's change, as A1 does.
#[test]
fn a_getpivotdata_reader_settles_on_an_array_laid_out_late() {
    let mut t = spill_tail_sheet(&[], "=INDIRECT(\"B3\")+0", "=F2+0");
    let report = gridcraft_model::PivotTable { last_range: Some(gridcraft_core::RangeRef::new(c("A3"), c("B3"))), ..Default::default() };
    report.data_index.set_cells(vec![gridcraft_model::PivotDataCell {
        data_field: "Sales".into(),
        source_col: "Sales".into(),
        items: Vec::new(),
        row: 0,
        col: 1,
    }]);
    t.wb.sheet_mut(0).unwrap().pivots.push(report);
    t.set("C9", "=GETPIVOTDATA(\"Sales\",INDIRECT(\"A3\"))+0");
    for (setting, value) in [("1", 2.0), ("0", 0.0)] {
        t.set("H1", setting);
        assert_eq!((t.get("A1"), t.get("C9")), (Value::number(value), Value::number(value)), "H1 {setting}: A1 and C9 read B3");
        let wrong = unsettled(&t, "J1");
        assert!(wrong.is_empty(), "H1 {setting}: {wrong:#?}");
    }
}

/// An edit that changes no array runs no round until quiet. Y1, which no formula reads, evaluates what
/// every pass does (the dynamic formulas); H1 = 2 recalculates E2 besides, whose array is laid out
/// as it was, and nothing more.
#[test]
fn nothing_settles_when_no_array_changes() {
    let mut t = spill_tail_sheet(&[("SpillTail", "=Sheet1!$F$2")], READERS[0].1, "=SpillTail+0");
    t.set("H1", "1");
    let settled = t.calc.last_recalc_cells;
    t.set("Y1", "5");
    let quiet = t.calc.last_recalc_cells;
    assert!(quiet < settled, "a value no formula reads: {quiet} formulas, the edit that settled {settled}");
    t.set("H1", "2");
    assert_eq!(t.calc.last_recalc_cells, quiet + 1, "an array laid out as before: E2 and no retry");
    assert_eq!(t.get("A1"), t.get("B3"), "A1 as settled");
}

/// A sheet where `reader` in A1 reads B3, which A3 covers when it gives an array
/// (`array_formula`): D4 reads F6, which E6 covers once H1 is 1, so A3's array is laid out a round
/// after the retry and a round runs until quiet. G9 draws (RAND), and so do the `cells` given.
/// `names` are defined first. Returns the workbook calculated after H1 is set.
fn drawing_sheet(names: &[(&str, &str)], reader: &str, array_formula: &str, cells: &[(&str, &str)]) -> T {
    let mut t = T::new();
    for (name, body) in names {
        t.name(name, body);
    }
    t.set("J1", "3");
    t.set("A1", reader);
    t.set("E6", "=IF($H$1,SEQUENCE(1,2),0)");
    t.set("D4", "=F6+0");
    t.set("A3", array_formula);
    t.set("G9", "=RAND()");
    for (at, formula) in cells {
        t.set(at, formula);
    }
    t.set("H1", "1");
    t
}

/// A3 laying out its array a round after the retry, once D4 reads a true value.
const LATE_A3: &str = "=IF(D4,SEQUENCE(1,2),0)";

/// The cells of `t` a full recalculation of a copy gives other values, but for the cells in
/// `draws`, which draw anew in it.
fn full_but_draws(t: &T, draws: &[&str]) -> Vec<String> {
    full_recalc_differences(t).into_iter().filter(|w| !draws.iter().any(|at| w.starts_with(&format!("Sheet1!{at}:")))).collect()
}

/// A formula that draws runs in every round that runs the dynamic formulas, as every dynamic
/// formula does: G9 (RAND) and G10 (a name whose definition draws) beside an INDIRECT or OFFSET
/// reader of A3's late array. A1 settles on the array whichever way it reads it, as a full
/// recalculation gives.
#[test]
fn a_drawing_formula_runs_again_with_the_dynamic_formulas() {
    for (kind, reader) in READERS {
        let names = [("Noise", "=RAND()")];
        let cells = [("G10", "=Noise*1")];
        let settled = drawing_sheet(&names, reader, LATE_A3, &cells);
        assert_eq!(settled.get("A1"), settled.get("B3"), "{kind} reader: A1 reads A3's array");
        let wrong = full_but_draws(&settled, &["G9", "G10"]);
        assert!(wrong.is_empty(), "{kind} reader: {wrong:#?}");
    }
}

/// A dynamic reader that may draw settles as one that doesn't: it calls DSUM, whose computed
/// criterion (L2, `=RAND()>0.5`) is evaluated for each record, itself or through a defined name;
/// a named LAMBDA whose body calls RANDBETWEEN; INDIRECT of text from a cell (J7) or joined to a
/// constant that spells `Noise`, a name that draws; or RANDBETWEEN passed by name
/// (`MAKEARRAY(2,2,RANDBETWEEN)`). Each reads B3, which A3's array covers late, and holds its
/// value as a full recalculation gives.
#[test]
fn a_reader_that_may_draw_settles() {
    let cells = [("K1", "Amount"), ("K2", "1"), ("K3", "2"), ("L1", "Check"), ("L2", "=RAND()>0.5"), ("J7", "Noise"), ("J8", "oise")];
    let names = [("Total", "=DSUM(Sheet1!$K$1:$K$3,\"Amount\",Sheet1!$L$1:$L$2)"), ("Roll", "=LAMBDA(top,RANDBETWEEN(1,top))"), ("Noise", "=RAND()")];
    let readers = [
        "=DSUM($K$1:$K$3,\"Amount\",$L$1:$L$2)*0+OFFSET(B1,2,0)",
        "=Total*0+OFFSET(B1,2,0)",
        "=OFFSET(B1,2,0)+Roll(1000000)*0",
        "=IFERROR(INDIRECT($J$7),0)*0+OFFSET(B1,2,0)",
        "=IFERROR(INDIRECT(\"N\"&$J$8),0)*0+OFFSET(B1,2,0)",
        "=INDIRECT(\"B\"&$J$1)+SUM(IFERROR(MAKEARRAY(2,2,RANDBETWEEN),0))*0",
    ];
    for reader in readers {
        let settled = drawing_sheet(&names, reader, LATE_A3, &cells);
        assert!(settled.get("B3") != Value::Empty, "A1 {reader}: A3's array");
        assert_eq!(settled.get("A1"), settled.get("B3"), "A1 {reader}: A1 reads B3");
        let wrong = full_but_draws(&settled, &["G9", "L2"]);
        assert!(wrong.is_empty(), "A1 {reader}: {wrong:#?}");
    }
}

/// A formula that may draw is dynamic, so it runs with the dynamic formulas in every round, never
/// as a static reader of what changed alone: random functions, database functions, and names reaching either, by a
/// chain of names, in a LAMBDA or with a body that doesn't parse. A name over a plain sum leaves
/// its reader static.
#[test]
fn a_formula_that_may_draw_is_dynamic() {
    let names = [
        ("Pick", "=RANDBETWEEN(1,6)"),
        ("Deeper", "=Pick+0"),
        ("Tally", "=LAMBDA(scale,DSUM(Sheet1!$K$1:$K$3,\"Amount\",Sheet1!$L$1:$L$2)*scale)"),
        ("Broken", "=SUM(1,"),
        ("Plain", "=SUM(Sheet1!$K$1:$K$3)"),
    ];
    let readers = [
        ("=A1*1+RAND()*0", true),
        ("=A1*1+DSUM($K$1:$K$3,\"Amount\",$L$1:$L$2)*0", true),
        ("=LET(drawn,RANDARRAY(1,1),A1+drawn*0)", true),
        ("=A1*1+Deeper*0", true),
        ("=A1*1+Tally(0)", true),
        ("=A1*1+Broken*0", true),
        ("=A1*1+Plain*0", false),
    ];
    for (reader, dynamic) in readers {
        let mut t = T::new();
        for (name, body) in names {
            t.name(name, body);
        }
        for (at, text) in [("K1", "Amount"), ("K2", "1"), ("K3", "2"), ("L1", "Amount"), ("L2", ">0"), ("A1", "=INDIRECT(\"B3\")+0")] {
            t.set(at, text);
        }
        t.set("P5", reader);
        assert_eq!(t.calc.graph.is_dynamic((0, c("P5"))), dynamic, "{reader}");
    }
}

/// Defined names whose name or text only holds the letters of RAND (`Brands`, `Grand Total`,
/// `OperandList`) draw nothing: an INDIRECT or OFFSET reader through a name in A1 settles on the
/// cell A3's array covers, laid out late through a name reader in D4, and on the empty cell once
/// the array is removed.
#[test]
fn a_reader_through_a_name_settles_beside_names_spelled_with_rand() {
    let names: &[(&str, &str)] = &[
        ("SpillTail", "=Sheet1!$F$2"),
        ("Where", "=\"B\"&Sheet1!$J$1"),
        ("Heading", "=\"Brands\""),
        ("Footer", "=\"Grand Total\""),
        ("OperandList", "=Sheet1!$J$1"),
    ];
    for reader in ["=INDIRECT(Where)+0", "=INDIRECT(\"B\"&OperandList)+0", "=OFFSET(B1,OperandList-1,0)+0"] {
        let mut t = spill_tail_sheet(names, reader, "=SpillTail+0");
        for (setting, covered) in [("2", true), ("0", false), ("5", true), ("1", true)] {
            t.set("H1", setting);
            let label = format!("A1 {reader}, H1 {setting}");
            assert_eq!(t.get("B3") != Value::Empty, covered, "{label}: A3's array");
            assert_eq!(t.get("A1"), t.get("B3").as_f64().map_or(Value::number(0.0), Value::number), "{label}: A1 reads B3");
            let wrong = unsettled(&t, "J1");
            assert!(wrong.is_empty(), "{label}: {wrong:#?}");
        }
    }
}

/// A1 reads B3 through INDIRECT and A3, which spills over B3 while A1 is 0, reads A1: a loop
/// through INDIRECT that never settles. The rounds leave A1 as a full recalculation does, with or
/// without another array settling beside it (G5 reads E7, which C7 covers through a name reader
/// in D4 above E6): A1 keeps the value it read before A3's array was removed in the last round.
#[test]
fn a_loop_through_indirect_is_left_as_the_rounds_left_it() {
    for beside in [false, true] {
        let mut t = T::new();
        t.name("SpillTail", "=Sheet1!$F$6");
        t.set("A1", "=INDIRECT(\"B3\")+0");
        if beside {
            t.set("G5", "=INDIRECT(\"D7\")+0");
            t.set("E6", "=IF($H$1,SEQUENCE(1,2),0)");
            t.set("D4", "=SpillTail+0");
            t.set("C7", "=IF(D4,SEQUENCE(1,2),0)");
        }
        t.set("A3", "=IF(A1=0,SEQUENCE(1,2),0)");
        assert_eq!((t.get("A1"), t.num("A3"), t.get("B3")), (Value::number(2.0), 0.0, Value::Empty), "beside {beside}: after loading");
        if beside {
            t.set("H1", "1");
            assert_eq!(t.get("G5"), t.get("D7"), "the array beside settles");
            assert!(t.get("D7") != Value::Empty, "C7's array");
            assert_eq!((t.get("A1"), t.num("A3"), t.get("B3")), (Value::number(2.0), 0.0, Value::Empty), "after H1 = 1");
        }
    }
}

/// A loop of values through INDIRECT (M1 reads N1, N1 is M1+1) beside a formula that settles:
/// the rounds run until quiet leave M1 and N1 `#CIRC!`.
#[test]
fn a_value_loop_through_indirect_stays_circular_beside_a_round_until_quiet() {
    let mut t = spill_tail_sheet(&[], "=INDIRECT(\"B3\")+0", "=F2+0");
    t.set("M1", "=INDIRECT(\"N1\")+0");
    t.set("N1", "=M1+1");
    for setting in ["2", "0", "5", "1"] {
        t.set("H1", setting);
        let circular = Value::Error(CellError::Circ);
        assert_eq!((t.get("M1"), t.get("N1")), (circular.clone(), circular), "H1 {setting}: M1 and N1");
    }
}

/// A3 reads A1 through INDIRECT (or another dynamic reader) and A1 reads A3's array: a loop the
/// graph can't see, which A1, calculated first in row order, finds in progress, so A3 is
/// `#CIRC!`. Removing E2's array then starts a round until quiet; A3, whose evaluation met A1 in
/// progress, runs with A1 again, so it meets A1 in progress again rather than reading its stored
/// value. A3 stays `#CIRC!`, as a full recalculation gives, and the loop stays listed;
/// likewise when the loop is entered from a formula outside it.
#[test]
fn a_formula_that_met_a_loop_runs_with_the_formula_it_met() {
    for reader in ["=INDIRECT(\"A1\")+0", "=SUM(INDIRECT(\"A1\"))", "=LAMBDA(ref,INDIRECT(ref)+0)(\"A1\")"] {
        let mut t = T::new();
        t.set("H1", "1");
        t.set("E2", "=IF($H$1,SEQUENCE(1,$H$1+1),0)");
        t.set("A1", "=SUM(A3#)");
        t.set("A3", reader);
        for setting in ["0", "1", "0"] {
            t.set("H1", setting);
            let label = format!("A3 {reader}, H1 {setting}");
            assert_eq!(t.get("A3"), Value::Error(CellError::Circ), "{label}: A3");
            assert!(!t.calc.circular.is_empty(), "{label}: the loop is listed");
            let wrong = unsettled(&t, "J1");
            assert!(wrong.is_empty(), "{label}: {wrong:#?}");
        }
    }
    // The loop entered from outside it: A1 reads B3, which reads A3's array, and A3 reads B3, so
    // A3 meets B3 in progress below A1. The round until quiet runs A1 with them, so the loop starts
    // from A1 again and A3 meets B3 in progress as before.
    let mut t = T::new();
    t.set("H1", "1");
    t.set("E2", "=IF($H$1,SEQUENCE(1,$H$1+1),0)");
    t.set("A1", "=INDIRECT(\"B3\")+0");
    t.set("A3", "=INDIRECT(\"B3\")+0");
    t.set("B3", "=SUM(A3#)");
    for setting in ["0", "1", "0"] {
        t.set("H1", setting);
        assert_eq!(t.get("A3"), Value::Error(CellError::Circ), "entered from A1, H1 {setting}: A3");
        let wrong = unsettled(&t, "J1");
        assert!(wrong.is_empty(), "entered from A1, H1 {setting}: {wrong:#?}");
    }
}

/// A1 reads B1 statically, B1 reads C1 through INDIRECT and draws, and C1 reads A1 through
/// INDIRECT: a loop the graph can't see, which C1 meets in progress below A1 and B1. Removing E2's
/// array starts a round until quiet: the loop keeps its `#CIRC!` values and stays listed, as a full
/// recalculation gives, and the draw doesn't keep the rounds going to the limit: no more rounds
/// until quiet than with the loop through a formula that doesn't draw (both counted with the same
/// edit).
#[test]
fn a_loop_through_a_formula_that_may_draw_stays_listed() {
    let edit = |input: &str| {
        let mut t = T::new();
        t.set("H1", "1");
        t.set("E2", "=IF($H$1,SEQUENCE(1,$H$1+1),0)");
        t.set("A1", "=B1+0");
        t.set("B1", input);
        t.set("C1", "=INDIRECT(\"A1\")+0");
        t.set("H1", "0");
        let acts = crate::recalc::LAST_ROUNDS.with(std::cell::Cell::get).1;
        (t, acts)
    };
    let (t, acts) = edit("=INDIRECT(\"C1\")+RAND()*0");
    assert_eq!(t.get("A1"), Value::Error(CellError::Circ), "A1");
    assert!(!t.calc.circular.is_empty(), "the loop is listed");
    assert!(!circular_differs(&t), "the loop as a full recalculation lists it");
    assert!(full_recalc_differences(&t).is_empty(), "values as a full recalculation gives");
    let (_, settles) = edit("=INDIRECT(\"C1\")+0");
    assert!(acts < ROUNDS - 1, "{acts} rounds until quiet in a pass of at most {ROUNDS} rounds");
    assert!(acts <= settles, "{acts} rounds until quiet, {settles} where the loop doesn't draw");
}

/// B1 reads A1:B1 through INDIRECT, its own cell among them (a loop through itself only, which
/// it meets again whenever it runs), and A1 follows E4's late array through D3 and D5. B1 settles
/// with A1, as a full recalculation gives, when E2's array is removed and when it comes back.
#[test]
fn a_formula_reading_itself_still_settles() {
    let mut t = T::new();
    t.set("H1", "1");
    t.set("E2", "=IF($H$1,SEQUENCE(1,$H$1+1),0)");
    t.set("E4", "=IF($F$2,SEQUENCE(1,2),0)");
    t.set("D3", "=INDIRECT(\"F4\")+0");
    t.set("D5", "=D3+0");
    t.set("A1", "=INDIRECT(\"D5\")+0");
    t.set("B1", "=MAP(INDIRECT(\"A1:B1\"),LAMBDA(value,value+1))");
    for setting in ["0", "2", "1"] {
        t.set("H1", setting);
        let label = format!("H1 {setting}");
        assert_eq!(t.get("C1"), Value::Error(CellError::Circ), "{label}: B1's own cell in its array");
        let wrong = unsettled(&t, "J1");
        assert!(wrong.is_empty(), "{label}: {wrong:#?}");
    }
}

/// A1 reads B3 through INDIRECT, and B3 maps A1:B1, so B3, calculated on demand inside A1, meets
/// A1 in progress; B1 follows E4's late array through D3. A round until quiet that runs B3 runs A1
/// with it (A1 reads B3), so B3 meets A1 in progress again and takes B1's new value, as a full
/// recalculation gives.
#[test]
fn a_formula_that_met_a_loop_takes_a_new_value_with_its_loop() {
    let mut t = T::new();
    t.set("H1", "1");
    t.set("E2", "=IF($H$1,SEQUENCE(1,$H$1+1),0)");
    t.set("E4", "=IF($F$2,SEQUENCE(1,2),0)");
    t.set("D3", "=INDIRECT(\"F4\")+0");
    t.set("A1", "=INDIRECT(\"B3\")+0");
    t.set("B1", "=INDIRECT(\"D3\")+0");
    t.set("B3", "=MAP(INDIRECT(\"A1:B1\"),LAMBDA(value,value+1))");
    for setting in ["0", "2", "1"] {
        t.set("H1", setting);
        let label = format!("H1 {setting}");
        assert_eq!(t.get("C3"), Value::number(t.num("B1") + 1.0), "{label}: C3 maps B1");
        let wrong = unsettled(&t, "J1");
        assert!(wrong.is_empty(), "{label}: {wrong:#?}");
    }
}

/// D3 reads F4 through INDIRECT, which E4's array covers once F2 (E2's array) is set, and C1
/// reads D3 statically and lays out an array from F2 too. C1's array changes in the same round as
/// E4's, but nothing reads C1:D1, so D3 leads to no loop: it settles on F4 as a full
/// recalculation does, when E2's array is removed and when it comes back.
#[test]
fn a_reader_leading_to_an_array_nothing_reads_back_settles() {
    let mut t = T::new();
    t.set("H1", "1");
    t.set("E2", "=IF($H$1,SEQUENCE(1,$H$1+1),0)");
    t.set("E4", "=IF($F$2,SEQUENCE(1,2),0)");
    t.set("D3", "=INDIRECT(\"F4\")+0");
    t.set("C1", "=IF($F$2,SEQUENCE(1,2),0)+$D$3*0");
    for setting in ["0", "2", "1"] {
        t.set("H1", setting);
        let label = format!("H1 {setting}");
        assert_eq!(t.get("D3"), t.get("F4").as_f64().map_or(Value::number(0.0), Value::number), "{label}: D3 reads F4");
        let wrong = unsettled(&t, "J1");
        assert!(wrong.is_empty(), "{label}: {wrong:#?}");
    }
}

/// The scaffold of the loop tests below: once H1 is 1, E2's array covers F2, D4 reads it, and
/// A3's array covers B3 a round after the dynamic formulas' retry, so a round runs until quiet and
/// B3 is 2.
const LATE_ARRAY: &[(&str, &str)] = &[("E2", "=IF($H$1,SEQUENCE(1,2),0)"), ("D4", "=F2+0"), ("A3", "=IF(D4,SEQUENCE(1,2),0)")];

/// A varied scaffold: three arrays, one as wide as a value another lays out, and a fourth on a
/// later row that only a covered cell lays out, so B3 is 4.
const LATE_ARRAYS: &[(&str, &str)] =
    &[("E2", "=IF($H$1,SEQUENCE(1,3),0)"), ("D4", "=G2+0"), ("A3", "=IF(D4,SEQUENCE(1,D4)*2,0)"), ("M6", "=IF(C3>5,SEQUENCE(2,1)+10,0)")];

/// Sets `at` on the sheet named `sheet`, as `T::set` does on the first.
fn set_on(t: &mut T, sheet: &str, at: &str, input: &str) {
    let index = t.wb.sheet_index(sheet).unwrap_or_else(|| {
        t.wb.sheets.push(std::sync::Arc::new(gridcraft_model::Sheet::new(sheet)));
        t.wb.sheets.len() - 1
    });
    let cell = if input.starts_with('=') {
        gridcraft_model::Cell::formula(gridcraft_model::Formula::new(input))
    } else {
        gridcraft_model::Cell::value(gridcraft_core::parse::parse_input(input, t.wb.date_system).value)
    };
    t.wb.sheet_mut(index).unwrap().cells.set(c(at), cell);
    t.calc.cells_changed(&mut t.wb, &[(index, c(at))]);
}

/// Enters `names`, then `cells` (an `at` of `Sheet!A1` on that sheet) and `scaffold`, sets H1 to
/// 1, then makes each edit of `edits`. After each step the values and the list of loops are a
/// full recalculation's. Returns the values of `watch` after each step.
fn settles_each_step(
    label: &str,
    names: &[(&str, &str)],
    scaffold: &[(&str, &str)],
    cells: &[(&str, &str)],
    edits: &[(&str, &str)],
    watch: &[&str],
) -> Vec<Vec<Value>> {
    let mut t = T::new();
    for (name, body) in names {
        t.name(name, body);
    }
    for (at, input) in cells.iter().chain(scaffold) {
        match at.split_once('!') {
            Some((sheet, cell)) => set_on(&mut t, sheet, cell, input),
            None => t.set(at, input),
        }
    }
    let mut seen = Vec::new();
    for (at, input) in std::iter::once(&("H1", "1")).chain(edits) {
        t.set(at, input);
        let step = format!("{label}, {at} = {input}");
        let wrong = full_recalc_differences(&t);
        assert!(wrong.is_empty(), "{step}: {wrong:#?}");
        assert!(!circular_differs(&t), "{step}: the loops listed {:?}", t.calc.circular);
        seen.push(watch.iter().map(|at| t.get(at)).collect());
    }
    seen
}

/// The edits of the loop tests: a value the loop reads, entered again after a gap, then the
/// late array removed and laid out again.
const LOOP_EDITS: &[(&str, &str)] = &[("J1", "5"), ("J1", "7"), ("K20", "3"), ("J1", "5"), ("H1", "0"), ("H1", "1")];

/// A1 settles on B3, which A3's array covers late, and then reads C9 through INDIRECT, and C9
/// reads A1: a loop through one of A1's own readers, statically, through LET, or through
/// INDIRECT. A round until quiet runs A1 with its readers pending, so A1 calculates C9 on demand and
/// meets itself in progress, as a full recalculation does. Varied: a loop of three with its static
/// link (C5) above the member (A12), on both scaffolds; and the loop through OFFSET, a name the
/// INDIRECT text spells, a name holding the INDIRECT, a name C9 reads A1 through, two and three
/// static links, and a dynamic reader. Each step agrees with a full recalculation, the loop
/// listed, and J1 entered again gives the values it gave before.
#[test]
fn a_round_until_quiet_meets_a_loop_through_its_own_reader() {
    let member = "=INDIRECT(IF(INDIRECT(\"B3\")>1,\"C9\",\"Z1\"))+0";
    for (scaffold_label, scaffold) in [("one array", LATE_ARRAY), ("three arrays", LATE_ARRAYS)] {
        for reader in ["=A1+J1", "=LET(base,A1,base+J1)", "=INDIRECT(\"A1\")+J1"] {
            let label = format!("{scaffold_label}, C9 {reader}");
            let seen = settles_each_step(&label, &[], scaffold, &[("A1", member), ("C9", reader)], LOOP_EDITS, &["A1", "C9"]);
            assert_eq!(seen[1], seen[4], "{label}: J1 entered again");
            assert_eq!(seen[1][0], Value::Error(CellError::Circ), "{label}: A1 meets its loop");
        }
        let three = [("A12", "=INDIRECT(IF(INDIRECT(\"B3\")>1,\"C5\",\"Z1\"))+0"), ("C5", "=D7*2+J1"), ("D7", "=A12+1")];
        let seen = settles_each_step(&format!("{scaffold_label}, three"), &[], scaffold, &three, LOOP_EDITS, &["A12", "C5", "D7"]);
        assert_eq!(seen[1], seen[4], "{scaffold_label}, three: J1 entered again");
    }
    let shapes: [Shape; 7] = [
        ("offset", &[], &[("A1", "=OFFSET(C1,IF(OFFSET(B1,2,0)>1,8,0),0)+0"), ("C9", "=A1+1")]),
        ("name text", &[("loop_spot", "=Sheet1!$C$9")], &[("A1", "=INDIRECT(IF(INDIRECT(\"B3\")>1,\"loop_spot\",\"Z1\"))+0"), ("C9", "=A1+1")]),
        ("name body", &[("loop_value", "=INDIRECT(IF(INDIRECT(\"B3\")>1,\"C9\",\"Z1\"))")], &[("A1", "=loop_value+0"), ("C9", "=A1+1")]),
        ("name reader", &[("back_ref", "=Sheet1!$A$1")], &[("A1", member), ("C9", "=back_ref+1")]),
        ("two static", &[], &[("A1", member), ("C9", "=D9+1"), ("D9", "=A1+1")]),
        ("three static", &[], &[("A1", member), ("C9", "=D9+1"), ("D9", "=E9*2"), ("E9", "=A1+1")]),
        ("two dynamic", &[], &[("A1", "=INDIRECT(IF(INDIRECT(\"B3\")>1,\"C1\",\"Z1\"))+0"), ("C1", "=INDIRECT(\"A1\")+1")]),
    ];
    for (label, names, cells) in shapes {
        settles_each_step(label, names, LATE_ARRAY, cells, LOOP_EDITS, &[]);
    }
}

/// A1 reads B3, which A3's array covers late, and C9, which reads A1: C9 meets A1 in progress,
/// so both are `#CIRC!` and the loop is listed. A round until quiet that runs A1 keeps it listed, as a
/// full recalculation does, whether C9 is on the same sheet, on `Data!`, reads A1 through a name
/// (`Back`), a LAMBDA, or a chain of two, and whether A1 reads C9 through a LAMBDA or a named one.
/// Varied: a second loop beside it (M2 and K900) on the three-array scaffold.
#[test]
fn a_round_until_quiet_keeps_its_loop_listed() {
    let shapes: [Shape; 7] = [
        ("same sheet", &[], &[("A1", "=INDIRECT(\"B3\")+INDIRECT(\"C9\")*0"), ("C9", "=A1*0")]),
        ("Data!", &[], &[("A1", "=INDIRECT(\"B3\")+INDIRECT(\"Data!C9\")*0"), ("Data!C9", "=Sheet1!A1*0")]),
        ("through Back", &[("Back", "=Sheet1!$A$1")], &[("A1", "=INDIRECT(\"B3\")+INDIRECT(\"C9\")*0"), ("C9", "=Back*0")]),
        ("two static", &[], &[("A1", "=INDIRECT(\"B3\")+INDIRECT(\"C9\")*0"), ("C9", "=D9*0"), ("D9", "=A1")]),
        ("lambda reader", &[], &[("A1", "=INDIRECT(\"B3\")+INDIRECT(\"C9\")*0"), ("C9", "=LAMBDA(input,input*0)(A1)")]),
        ("lambda member", &[], &[("A1", "=INDIRECT(\"B3\")+LAMBDA(address,INDIRECT(address)*0)(\"C9\")"), ("C9", "=A1*0")]),
        ("named lambda", &[("zero_of", "=LAMBDA(address,INDIRECT(address)*0)")], &[("A1", "=INDIRECT(\"B3\")+zero_of(\"C9\")"), ("C9", "=A1*0")]),
    ];
    for (label, names, cells) in shapes {
        let seen = settles_each_step(label, names, LATE_ARRAY, cells, LOOP_EDITS, &["A1"]);
        assert_eq!(seen[0][0], Value::Error(CellError::Circ), "{label}: A1 is on its loop");
    }
    let two = [
        ("A1", "=INDIRECT(\"B3\")+INDIRECT(\"C9\")*0"),
        ("C9", "=A1*0+7"),
        ("M2", "=INDIRECT(\"B3\")*2+INDIRECT(\"K900\")*0"),
        ("K900", "=M2*0+7"),
        ("L2", "=K900+1"),
    ];
    settles_each_step("a second loop", &[], LATE_ARRAYS, &two, LOOP_EDITS, &[]);
}

/// How many rounds the calculation an edit of `at` to `input` starts ran until quiet: rounds that
/// followed a round changing an array and leaving nothing else to calculate.
fn quiet_rounds(t: &mut T, at: &str, input: &str) -> usize {
    t.set(at, input);
    crate::recalc::LAST_ROUNDS.with(std::cell::Cell::get).1
}

/// C5 reads A1 through INDIRECT and A1 reads B1 statically; B1 reads C5 through INDIRECT and
/// draws (RAND, or a named LAMBDA calling RANDBETWEEN), or leads to G1's array, which K1 reads
/// back: a loop through INDIRECT that draws or feeds an array. An edit takes at most two rounds
/// until quiet, and the values and the loop are a full recalculation's.
#[test]
fn a_loop_that_draws_or_feeds_an_array_takes_no_more_rounds() {
    let partners: [Shape; 3] = [
        ("RAND", &[], &[("B1", "=INDIRECT(\"C5\")+RAND()*0")]),
        ("named LAMBDA", &[("Roll", "=LAMBDA(top,RANDBETWEEN(1,top))")], &[("B1", "=INDIRECT(\"C5\")+Roll(9)*0")]),
        ("read-back array", &[], &[("B1", "=INDIRECT(\"C5\")+0"), ("G1", "=IF(B1>=0,SEQUENCE(1,1+$H$1),0)"), ("K1", "=SUM(G1#)")]),
    ];
    for (label, names, cells) in partners {
        let mut t = T::new();
        for (name, body) in names {
            t.name(name, body);
        }
        t.set("H1", "1");
        t.set("E2", "=IF($H$1,SEQUENCE(1,$H$1+1),0)");
        t.set("A1", "=B1+0");
        for (at, formula) in cells {
            t.set(at, formula);
        }
        t.set("C5", "=INDIRECT(\"A1\")+0");
        for setting in ["0", "2", "1"] {
            let steps = quiet_rounds(&mut t, "H1", setting);
            assert!(steps <= 2, "{label}, H1 {setting}: {steps} rounds until quiet");
            let wrong = full_recalc_differences(&t);
            assert!(wrong.is_empty(), "{label}, H1 {setting}: {wrong:#?}");
            assert!(!circular_differs(&t), "{label}, H1 {setting}: the loops listed {:?}", t.calc.circular);
        }
    }
}

/// D2 lays out an array over D3, which it reads through a LET name, while A1, which settles on
/// A3's late array, is above 1. A formula reading its own array is static, as with plain
/// references: the round until quiet changes A1, D2 follows and lays out an array or none, and
/// is not run again on account of its own array: at most two rounds until quiet in an edit.
/// Varied: D2 reading its area through a named LAMBDA, and a second such formula (F8) whose
/// condition reads A1 through C9.
#[test]
fn a_formula_reading_its_own_array_through_a_name_below_a_settling_formula_takes_no_more_rounds() {
    let shapes: [Shape; 3] = [
        ("LET", &[], &[("D2", "=LET(below,D3,IF(A1>1,SEQUENCE(2,1),5)+below*0)")]),
        ("named LAMBDA", &[("Twice", "=LAMBDA(amount,amount*2)")], &[("D2", "=IF(A1>1,SEQUENCE(2,1),5)+Twice(D3)*0")]),
        (
            "two",
            &[],
            &[("D2", "=LET(below,D3,IF(A1>1,SEQUENCE(2,1),5)+below*0)"), ("C9", "=A1*3"), ("F8", "=LET(next,F9,IF(C9>3,SEQUENCE(3,1),7)+next*0)")],
        ),
    ];
    for (label, names, cells) in shapes {
        let mut t = T::new();
        for (name, body) in names {
            t.name(name, body);
        }
        t.set("A1", "=INDIRECT(\"B3\")+0");
        for (at, formula) in LATE_ARRAY.iter().chain(cells) {
            t.set(at, formula);
        }
        for setting in ["2", "0", "5", "1", "0"] {
            let steps = quiet_rounds(&mut t, "H1", setting);
            assert!(steps <= 2, "{label}, H1 {setting}: {steps} rounds until quiet");
            let wrong = full_recalc_differences(&t);
            assert!(wrong.is_empty(), "{label}, H1 {setting}: {wrong:#?}");
        }
    }
}

/// A1 settles on B3 and reads `Data!B2` through INDIRECT; `Data!B2` (static) reads G7, which
/// draws (RAND, a named LAMBDA calling RANDBETWEEN, RANDBETWEEN) and reads through INDIRECT a
/// static formula that reads A1, directly or through another static one, on Sheet1 or `Data!`.
/// That static formula meets A1 in progress inside G7: the loop listed is a full recalculation's.
#[test]
fn a_loop_met_inside_a_static_formula_stays_listed() {
    let partners: [Shape; 3] = [
        ("RAND", &[], &[("G7", "=INDIRECT(\"Q1\")+RAND()*0"), ("Q1", "=A1*0+2")]),
        (
            "named LAMBDA",
            &[("Roll", "=LAMBDA(top,RANDBETWEEN(1,top))")],
            &[("G7", "=INDIRECT(\"Data!Q1\")+Roll(9)*0"), ("Data!Q1", "=Sheet1!A1*0+1")],
        ),
        ("two static links", &[], &[("G7", "=INDIRECT(\"Q1\")*0+RANDBETWEEN(1,4)*0"), ("Q1", "=R5+1"), ("R5", "=A1*3")]),
    ];
    for (label, names, cells) in partners {
        let reader = "=INDIRECT(\"B3\")+INDIRECT(\"Data!B2\")*0";
        let mut with_cells: Vec<(&str, &str)> = cells.to_vec();
        with_cells.push(("Data!B2", "=Sheet1!G7+0"));
        let settled = {
            let array_formula = LATE_A3;
            let mut t = T::new();
            for (name, body) in names {
                t.name(name, body);
            }
            t.set("J1", "3");
            t.set("A1", reader);
            t.set("E6", "=IF($H$1,SEQUENCE(1,2),0)");
            t.set("D4", "=F6+0");
            t.set("A3", array_formula);
            t.set("G9", "=RAND()");
            for (at, formula) in &with_cells {
                match at.split_once('!') {
                    Some((sheet, cell)) => set_on(&mut t, sheet, cell, formula),
                    None => t.set(at, formula),
                }
            }
            t.set("H1", "1");
            t
        };
        assert!(settled.get("B3") != Value::Empty, "{label}: A3's array");
        assert!(!circular_differs(&settled), "{label}: the loops listed {:?}", settled.calc.circular);
    }
}

/// A1 settles on B3, and Q1 reads A1. A formula that draws reads Q1 (G7: through INDIRECT, OFFSET
/// on `Data!`, a named LAMBDA, statically two links down, or with CELL, which reads the workbook
/// past its references): it runs with A1 and holds the value of what it reads, and A1 settles on
/// B3. A reader that doesn't draw settles with A1, as a full recalculation gives.
#[test]
fn a_reader_of_the_round_that_draws_runs_with_it() {
    let readers: [(Shape, &str); 5] = [
        (("INDIRECT", &[], &[("Q1", "=A1+2"), ("G7", "=INDIRECT(\"Q1\")+RAND()*0")]), "Q1"),
        (("OFFSET on Data!", &[], &[("Data!C2", "=Sheet1!A1*5"), ("G7", "=OFFSET(Data!C1,1,0)+RANDBETWEEN(1,3)*0")]), "Data!C2"),
        (("named LAMBDA", &[("Roll", "=LAMBDA(at,INDIRECT(at)+RAND()*0)")], &[("Q1", "=A1-1"), ("G7", "=Roll(\"Q1\")")]), "Q1"),
        (("two links", &[], &[("Q1", "=A1+2"), ("R2", "=Q1*3"), ("G7", "=R2+RAND()*0")]), "R2"),
        (("reads unknown", &[], &[("Q1", "=A1+4"), ("G7", "=INDIRECT(\"Q1\")+LEN(CELL(\"address\",K3))*0+RAND()*0")]), "Q1"),
    ];
    let book = |names: &[(&str, &str)], cells: &[(&str, &str)], array_formula: &str| {
        let mut t = T::new();
        for (name, body) in names {
            t.name(name, body);
        }
        t.set("A1", "=INDIRECT(\"B3\")+0");
        t.set("E6", "=IF($H$1,SEQUENCE(1,2),0)");
        t.set("D4", "=F6+0");
        t.set("A3", array_formula);
        t.set("G9", "=RAND()");
        for (at, formula) in cells {
            match at.split_once('!') {
                Some((sheet, cell)) => set_on(&mut t, sheet, cell, formula),
                None => t.set(at, formula),
            }
        }
        t.set("H1", "1");
        t
    };
    for ((label, names, cells), read) in readers {
        let settled = book(names, cells, LATE_A3);
        assert!(settled.get("B3") != Value::Empty, "{label}: A3's array");
        let read = match read.split_once('!') {
            Some((sheet, at)) => settled.wb.sheet_index(sheet).and_then(|i| settled.wb.sheet(i)).map(|s| s.value(c(at))).expect("the sheet"),
            None => settled.get(read),
        };
        assert_eq!(settled.get("G7"), read, "{label}: G7 holds what it reads");
        assert_eq!(settled.get("A1"), settled.get("B3"), "{label}: A1 settles on B3");
    }
    let t = book(&[], &[("Q1", "=A1+2"), ("G7", "=INDIRECT(\"Q1\")*2")], "=IF(D4,SEQUENCE(1,2),0)");
    assert_eq!((t.get("A1"), t.get("G7")), (Value::number(2.0), Value::number(8.0)), "a reader that doesn't draw settles");
    // G9 draws anew in the full recalculation.
    let wrong: Vec<String> = full_recalc_differences(&t).into_iter().filter(|w| !w.starts_with("Sheet1!G9:")).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A sheet like [`drawing_sheet`] with the sheets `Sheet2` and `Plan!Draft` beside the first, and
/// `names` defined first, each scoped to the sheet named, or to the workbook.
fn scoped_sheet(names: &[ScopedName], reader: &str, array_formula: &str) -> T {
    let mut t = T::new();
    for sheet in ["Sheet2", "Plan!Draft"] {
        t.wb.sheets.push(std::sync::Arc::new(gridcraft_model::Sheet::new(sheet)));
    }
    for (name, scope, body) in names {
        let scope = scope.map(|sheet| t.wb.sheet_index(sheet).expect("the scope's sheet"));
        t.wb.names_mut().push(gridcraft_model::DefinedName {
            name: (*name).into(),
            scope,
            formula: (*body).into(),
            comment: String::new(),
            hidden: false,
        });
    }
    t.set("J1", "3");
    t.set("A1", reader);
    t.set("E6", "=IF($H$1,SEQUENCE(1,2),0)");
    t.set("D4", "=F6+0");
    t.set("A3", array_formula);
    t.set("G9", "=RAND()");
    t.set("Q1", "=Sheet2!Pick+0");
    t.set("H1", "1");
    t
}

/// A name, the sheet it is scoped to (none for the workbook), and its definition.
type ScopedName<'a> = (&'a str, Option<&'a str>, &'a str);

/// A case of the draw check's name look-up: its label, the names, A1's formula and whether the
/// name A1 reaches draws.
type NameCase<'a> = (&'a str, &'a [ScopedName<'a>], &'a str, bool);

/// A reader of a scoped name settles whether the name it reaches draws or not: the name scoped to
/// the formula's sheet before the workbook's, `Sheet2!Pick` on Sheet2, `'Plan!Draft'!Pick` split
/// at its last `!`, and a name's own words on the sheet it is scoped to. Q1 reads `Sheet2!Pick`,
/// whose word `Inner` is Sheet2's.
#[test]
fn a_reader_of_a_scoped_name_settles_whether_it_draws_or_not() {
    let cases: [NameCase; 5] = [
        (
            "scoped first",
            &[("Pick", None, "=RAND()"), ("Pick", Some("Sheet1"), "=7"), ("Pick", Some("Sheet2"), "=8")],
            "=OFFSET(B1,2,0)+Pick*0",
            false,
        ),
        ("reversed", &[("Pick", None, "=7"), ("Pick", Some("Sheet1"), "=RAND()"), ("Pick", Some("Sheet2"), "=8")], "=OFFSET(B1,2,0)+Pick*0", true),
        (
            "Sheet2!Pick",
            &[("Pick", None, "=7"), ("Pick", Some("Sheet1"), "=9"), ("Pick", Some("Sheet2"), "=RANDBETWEEN(1,9)")],
            "=OFFSET(B1,2,0)+Sheet2!Pick*0",
            true,
        ),
        (
            "inner word",
            &[("Pick", Some("Sheet2"), "=Inner*1"), ("Inner", Some("Sheet2"), "=RAND()+40"), ("Inner", Some("Sheet1"), "=4"), ("Inner", None, "=5")],
            "=OFFSET(B1,2,0)+Sheet2!Pick*0",
            true,
        ),
        (
            "split at the last",
            &[("Pick", Some("Plan!Draft"), "=RAND()"), ("Pick", Some("Sheet2"), "=8"), ("Pick", None, "=6")],
            "=OFFSET(B1,2,0)+'Plan!Draft'!Pick*0",
            true,
        ),
    ];
    for (label, names, reader, _draws) in cases {
        let settled = scoped_sheet(names, reader, LATE_A3);
        assert!(settled.get("B3") != Value::Empty, "{label}: A3's array");
        assert_eq!(settled.get("A1"), settled.get("B3"), "{label}: A1 settles");
    }
    // Q1 reads Sheet2's `Inner` through `Sheet2!Pick`, whatever the formula's own sheet holds.
    let t = scoped_sheet(
        &[("Pick", Some("Sheet2"), "=Inner*1"), ("Inner", Some("Sheet2"), "=40"), ("Inner", Some("Sheet1"), "=4"), ("Inner", None, "=5")],
        "=OFFSET(B1,2,0)+0",
        "=IF(D4,7,0)",
    );
    assert_eq!(t.get("Q1"), Value::number(40.0), "Q1");
}

/// A formula that reads the sheet in ways no reference shows (CELL, ISFORMULA) reads A1 through
/// INDIRECT and leads to a formula that draws (G7, or Data!C5 through a named LAMBDA). It runs with
/// the dynamic formulas, and Q1 holds what it reads from the A1 shown.
#[test]
fn a_reader_of_unshown_reads_holds_the_value_shown() {
    let shapes: [Shape; 3] = [
        ("CELL", &[], &[("Q1", "=INDIRECT(\"A1\")+LEN(CELL(\"address\",K3))*0"), ("G7", "=Q1+RAND()*0")]),
        ("ISFORMULA", &[], &[("Q1", "=INDIRECT(\"A1\")*1+ISFORMULA(K3)"), ("G7", "=Q1+RANDBETWEEN(1,3)*0")]),
        (
            "drawer on Data!",
            &[("Roll", "=LAMBDA(value,value+RAND()*0)")],
            &[("Q1", "=INDIRECT(\"A1\")+LEN(CELL(\"address\",K3))*0+2"), ("Data!C5", "=Roll(Sheet1!Q1)")],
        ),
    ];
    for (label, names, cells) in shapes {
        let mut t = T::new();
        for (name, body) in names {
            t.name(name, body);
        }
        t.set("A1", "=INDIRECT(\"B3\")+0");
        t.set("E6", "=IF($H$1,SEQUENCE(1,2),0)");
        t.set("D4", "=F6+0");
        t.set("A3", "=IF(D4,SEQUENCE(1,2),0)");
        for (at, formula) in cells {
            match at.split_once('!') {
                Some((sheet, cell)) => set_on(&mut t, sheet, cell, formula),
                None => t.set(at, formula),
            }
        }
        for setting in ["2", "0", "5", "1"] {
            t.set("H1", setting);
            let offset = if label == "drawer on Data!" { 2.0 } else { 0.0 };
            assert_eq!(t.num("Q1"), t.num("A1") + offset, "{label}, H1 {setting}: Q1 reads the A1 shown");
        }
    }
}

/// The sheet of `a_reader_leading_to_an_array_nothing_reads_back_settles` with a formula beside
/// it that reads the time or draws: it reads nothing of C1's array, so D3 still settles on F4, as a full recalculation does.
#[test]
fn a_volatile_formula_beside_leaves_an_unread_array_unread() {
    for (at, volatile) in [("K9", "=TODAY()"), ("B1", "=NOW()*0+1"), ("Z30", "=RAND()"), ("M2", "=SUM(INDIRECT(\"K2:K4\"))+NOW()*0")] {
        let mut t = T::new();
        t.set("K3", "5");
        t.set(at, volatile);
        t.set("H1", "1");
        t.set("E2", "=IF($H$1,SEQUENCE(1,$H$1+1),0)");
        t.set("E4", "=IF($F$2,SEQUENCE(1,2),0)");
        t.set("D3", "=INDIRECT(\"F4\")+0");
        t.set("C1", "=IF($F$2,SEQUENCE(1,2),0)+$D$3*0");
        for setting in ["0", "2", "1"] {
            t.set("H1", setting);
            let label = format!("{volatile} in {at}, H1 {setting}");
            assert_eq!(t.get("D3"), t.get("F4").as_f64().map_or(Value::number(0.0), Value::number), "{label}: D3 reads F4");
            let skip = format!("Sheet1!{at}:");
            let wrong: Vec<String> = unsettled(&t, "J1").into_iter().filter(|w| !w.starts_with(&skip)).collect();
            assert!(wrong.is_empty(), "{label}: {wrong:#?}");
        }
    }
}

/// The rounds the last calculation on this thread ran, and how many of them ran until quiet.
fn last_rounds() -> (usize, usize) {
    crate::recalc::LAST_ROUNDS.with(std::cell::Cell::get)
}

/// A round until quiet is counted when it runs. Each array here reads one of its own cells through
/// INDIRECT or OFFSET and adds to it, so it changes in every round and nothing else is left to
/// calculate: every round after the first runs until quiet, and the last round the limit allows
/// schedules one more that never runs. Varied: a column, a column through OFFSET, and a row whose
/// middle cell reads itself; the edits take a cell nothing reads to values out of order, then
/// another cell.
#[test]
fn a_round_scheduled_at_the_limit_is_not_counted() {
    for (anchor, array) in
        [("A1", "=SEQUENCE(2)+INDIRECT(\"A2\")"), ("C1", "=OFFSET(D1,1,-1)+SEQUENCE(3)*2"), ("A1", "=HSTACK(4,INDIRECT(\"B1\")+1,9)")]
    {
        let mut t = T::new();
        t.set(anchor, array);
        for (at, input) in [("Y9", "5"), ("Y9", "2"), ("Y9", "8"), ("X3", "1")] {
            t.set(at, input);
            let (rounds, quiet) = last_rounds();
            assert_eq!(rounds, ROUNDS, "{array}, {at} {input}: it runs to the limit");
            assert!(quiet < rounds, "{array}, {at} {input}: {quiet} rounds until quiet counted in {rounds} rounds");
        }
    }
}

/// A calculation that stops before the round limit is settled, whatever the edit: two INDIRECT
/// and OFFSET readers sit above the arrays they read, each array laid out late through a name
/// reader or a dynamic one, and a static formula reads both readers. H1 takes values out of
/// order, a repeat after a gap and a clear, and J1, which A1's text reads, changes once. Each
/// calculation ends before the limit, at least one runs until quiet, and every value is a full
/// recalculation's and stays as it is when calculated again.
#[test]
fn a_calculation_that_stops_before_the_limit_is_settled() {
    let mut t = T::new();
    t.name("Width", "=Sheet1!$F$2");
    t.set("J1", "3");
    t.set("A1", "=INDIRECT(\"B\"&$J$1)+0");
    t.set("L1", "=OFFSET(K1,2,0)+1");
    t.set("S1", "=A1*10+L1");
    t.set("E2", "=IF($H$1,SEQUENCE(1,$H$1+1),0)");
    t.set("D4", "=LET(width,Width,width+0)");
    t.set("A3", "=IF(D4,SEQUENCE(1,D4+1),0)");
    t.set("G5", "=INDIRECT(\"C3\")*2");
    t.set("K2", "=IF(G5>2,SEQUENCE(2,1),0)");
    let mut until_quiet = 0;
    for (at, input) in [
        ("H1", Some("2")),
        ("H1", Some("0")),
        ("H1", Some("3")),
        ("J1", Some("2")),
        ("H1", Some("1")),
        ("H1", None),
        ("H1", Some("2")),
        ("H1", Some("5")),
    ] {
        match input {
            Some(text) => t.set(at, text),
            None => {
                t.wb.sheet_mut(0).unwrap().remove_cell(c(at));
                t.calc.cells_changed(&mut t.wb, &[(0, c(at))]);
            }
        }
        let label = format!("{at} {input:?}");
        let (rounds, quiet) = last_rounds();
        assert!(rounds < ROUNDS, "{label}: {rounds} rounds");
        until_quiet += quiet;
        let wrong = unsettled(&t, "Z9");
        assert!(wrong.is_empty(), "{label}: {wrong:#?}");
    }
    assert!(until_quiet > 0, "no calculation ran until quiet");
}

/// The clock is read once in a calculation, however many rounds it runs, so every round reads
/// the same time: A7 reads through INDIRECT the last cell of C7's array of times beside it, and
/// A1 a late array's cell, through the system clock. Each edit reads the clock once, and A7 holds
/// E7's time.
#[test]
fn the_clock_is_read_once_per_calculation() {
    let mut t = T::new();
    t.calc.fixed_now = None;
    t.set("A1", "=INDIRECT(\"B3\")+0");
    t.set("E2", "=IF($H$1,SEQUENCE(1,$H$1+1),0)");
    t.set("D4", "=LET(cell,F2,cell+0)");
    t.set("A3", "=IF(D4,NOW()*0+SEQUENCE(1,2),0)");
    t.set("A7", "=INDIRECT(\"E7\")");
    t.set("C7", "=NOW()+SEQUENCE(1,3)");
    for setting in ["1", "0", "2", "1"] {
        let before = crate::recalc::CLOCK_READS.with(std::cell::Cell::get);
        t.set("H1", setting);
        let reads = crate::recalc::CLOCK_READS.with(std::cell::Cell::get) - before;
        let (rounds, _) = last_rounds();
        assert!(rounds > 1, "H1 {setting}: {rounds} rounds");
        assert_eq!(reads, 1, "H1 {setting}: clock reads in a calculation of {rounds} rounds");
        assert_eq!(t.get("A7"), t.get("E7"), "H1 {setting}: A7 reads E7");
    }
}

/// Not in manual calculation's edit pass: A3's array, entered there, makes D1 (dynamic, through
/// INDIRECT) lay out an array in the retry after it, and no round until quiet follows, where in
/// automatic calculation the same edit takes one. Varied: three arrays in A3.
#[test]
fn manual_calculations_edit_pass_does_not_run_until_quiet() {
    for array in ["=SEQUENCE(1,2)", "=SEQUENCE(1,3)*2", "=HSTACK(5,7,1,4)"] {
        for manual in [false, true] {
            let mut t = T::new();
            t.set("D1", "=IF(INDIRECT(\"B3\")>0,SEQUENCE(1,2),0)");
            if manual {
                t.wb.calc.mode = gridcraft_model::CalcMode::Manual;
            }
            t.set("A3", array);
            let (_, quiet) = last_rounds();
            assert_eq!(quiet == 0, manual, "{array}, manual {manual}: {quiet} rounds until quiet");
        }
    }
}

/// Under iterative calculation too: A3's array is laid out late, whatever leads D4 to F2 (a name,
/// LET, a named LAMBDA, an inline LAMBDA, MAP, a direct reference), and A1 reads the cell it
/// covers. H1 takes values out of order, a zero and a repeat after a gap; each step agrees with a
/// full recalculation and stays as it is when calculated again.
#[test]
fn a_dynamic_reader_settles_on_a_late_array_under_iterative_calculation() {
    for (kind, reader) in READERS {
        for (tail_reader, names) in TAIL_READERS {
            let mut t = spill_tail_sheet_on(T::iterative(100, 0.001), names, reader, tail_reader);
            for setting in ["2", "5", "3", "0", "5"] {
                t.set("H1", setting);
                let label = format!("{kind} reader, D4 {tail_reader}, H1 {setting}");
                assert_eq!(t.get("A1"), t.get("B3").as_f64().map_or(Value::number(0.0), Value::number), "{label}: A1 reads B3");
                let wrong = unsettled(&t, "J1");
                assert!(wrong.is_empty(), "{label}: {wrong:#?}");
            }
        }
    }
}

/// What iterative calculation gives `x = (x + target) / 2` from `start`: each iteration against
/// the one before, until one changes it by less than `max_change` or after `max_iterations`.
fn halving(start: f64, target: f64, max_iterations: u32, max_change: f64) -> f64 {
    let (mut before, mut x, mut passes) = (start, (start + target) / 2.0, 1);
    while passes < max_iterations && (x - before).abs() >= max_change {
        before = x;
        x = (x + target) / 2.0;
        passes += 1;
    }
    x
}

/// Iterative calculation still converges where rounds run until quiet. M1 reads itself and H1,
/// and nothing dynamic: it takes what iterating by hand from the value it held gives. K1 reads
/// itself and A1, which reads through INDIRECT the cell of A3's late array, so the rounds that run
/// until quiet reach it: it ends within the maximum change of A1 + H1, and so does a full
/// recalculation, which starts from it. H1 takes values out of order, a zero and a repeat after a gap, so
/// each step starts from another value. Three settings of the maximum count and change.
#[test]
fn a_converging_loop_converges_where_rounds_run_until_quiet() {
    for (max_iterations, max_change) in [(100, 0.001), (40, 0.02), (24, 0.01)] {
        let mut t = spill_tail_sheet_on(T::iterative(max_iterations, max_change), TAIL_READERS[0].1, READERS[0].1, TAIL_READERS[0].0);
        t.set("M1", "=(M1+$H$1*3)/2");
        t.set("K1", "=(K1+A1+$H$1)/2");
        let mut until_quiet = 0;
        for setting in ["2", "5", "3", "0", "5"] {
            let (looped, other_looped) = (t.num("M1"), t.num("K1"));
            t.set("H1", setting);
            until_quiet += last_rounds().1;
            let label = format!("{max_iterations} iterations, {max_change}, H1 {setting}");
            let h = t.num("H1");
            assert_eq!(t.num("M1"), halving(looped, h * 3.0, max_iterations, max_change), "{label}: M1 from {looped}");
            let target = t.num("A1") + h;
            assert!((t.num("K1") - target).abs() < max_change, "{label}: K1 {} from {other_looped}, toward {target}", t.num("K1"));
            let mut full = t.wb.clone();
            Calc::new().recalc_all(&mut full);
            let again = full.sheet(0).unwrap().value(c("K1")).as_f64().unwrap_or(f64::NAN);
            assert!((again - target).abs() < max_change, "{label}: K1 recalculated {again}, toward {target}");
        }
        assert!(until_quiet > 0, "{max_iterations} iterations, {max_change}: no calculation ran until quiet");
    }
}

/// An array laid out as it was takes no round after the one that laid it out: E2 (static) and L2
/// (dynamic, through INDIRECT) recalculate with H1 and hold the same arrays, with and without
/// iterative calculation. H1 takes values out of order and a repeat after a gap.
#[test]
fn an_array_laid_out_as_before_takes_no_more_rounds() {
    for iterative in [false, true] {
        let mut t = if iterative { T::iterative(100, 0.001) } else { T::new() };
        t.set("A1", "=INDIRECT(\"F2\")+0");
        t.set("E2", "=IF($H$1,SEQUENCE(1,2),0)");
        t.set("L2", "=IF(INDIRECT(\"H1\"),HSTACK(4,1,7),0)");
        t.set("H1", "2");
        for setting in ["7", "3", "9", "7"] {
            t.set("H1", setting);
            let (rounds, quiet) = last_rounds();
            assert_eq!((rounds, quiet), (1, 0), "iterative {iterative}, H1 {setting}: rounds, and rounds until quiet");
            assert_eq!(t.num("A1"), 2.0, "iterative {iterative}, H1 {setting}: A1 reads F2");
        }
    }
}
/// The value M1 takes in a full recalculation of a copy of `t`.
fn looped_recalculated(t: &T) -> f64 {
    let mut full = t.wb.clone();
    Calc::new().recalc_all(&mut full);
    full.sheet(0).unwrap().value(c("M1")).as_f64().unwrap_or(f64::NAN)
}

/// [`spill_tail_sheet`] under iterative calculation with two loops behind A1, the dynamic reader
/// of A3's late array: K1 never converges (it adds one per iteration), and M1 converges on A1 + H1.
fn mixed_loops_sheet(max_iterations: u32, max_change: f64) -> T {
    let mut t = spill_tail_sheet_on(T::iterative(max_iterations, max_change), TAIL_READERS[0].1, READERS[0].1, TAIL_READERS[0].0);
    t.set("K1", "=K1+1+A1*0");
    t.set("M1", "=(M1+A1+$H$1)/2");
    t
}

/// A loop that never converges takes nothing from a converging loop beside it: each round that
/// reaches the loops iterates them with the full count from the values before the calculation, so
/// M1 ends on the final value of A1, as a full recalculation gives it, wherever K1 spent the count,
/// and K1 moves by the count once per edit. H1 takes values out of order, a repeat after a gap and
/// a zero that removes the arrays; two settings of the count and change.
#[test]
fn a_converging_loop_beside_one_that_never_converges_ends_on_final_inputs() {
    for (max_iterations, max_change) in [(100, 0.001), (37, 0.004)] {
        let mut t = mixed_loops_sheet(max_iterations, max_change);
        let count = f64::from(max_iterations);
        for setting in ["2", "5", "3", "0", "5"] {
            let before = t.num("K1");
            t.set("H1", setting);
            let label = format!("{max_iterations} iterations, H1 {setting}, {} rounds", last_rounds().0);
            let (looped, target) = (t.num("M1"), t.num("A1") + t.num("H1"));
            assert!((looped - target).abs() < max_change, "{label}: M1 {looped}, toward {target}");
            let again = looped_recalculated(&t);
            assert!((looped - again).abs() < max_change, "{label}: M1 {looped}, recalculated {again}");
            let moved = t.num("K1") - before;
            assert_eq!(moved, count, "{label}: K1 moved {moved}");
        }
    }
}

/// Sets this thread's bound on iteration work (`MAX_ITERATION_WORK`) and puts the old one back
/// when dropped.
struct IterationWork(usize);

impl IterationWork {
    fn set(work: usize) -> IterationWork {
        IterationWork(crate::recalc::ITERATION_WORK.with(|w| w.replace(work)))
    }
}

impl Drop for IterationWork {
    fn drop(&mut self) {
        crate::recalc::ITERATION_WORK.with(|w| w.set(self.0));
    }
}

/// The bound on iteration work is per round too: with it set so low that K1 and M1 of
/// [`mixed_loops_sheet`] reach it before the count in the first round, a later round still
/// iterates them, and M1 ends on the final value of A1, as a full recalculation gives it. H1 as in
/// the mixed loops; two bounds.
#[test]
fn a_round_that_reached_the_work_bound_leaves_the_next_round_its_own() {
    for work in [90, 61] {
        let _work = IterationWork::set(work);
        let mut t = mixed_loops_sheet(1000, 0.001);
        let mut rounds_seen = std::collections::BTreeSet::new();
        for setting in ["2", "5", "3", "0", "5"] {
            let before = t.num("K1");
            t.set("H1", setting);
            let rounds = last_rounds().0;
            rounds_seen.insert(rounds);
            let label = format!("work {work}, H1 {setting}, {rounds} rounds");
            let moved = t.num("K1") - before;
            assert!(moved > 0.0 && moved < 1000.0, "{label}: K1 moved {moved}, the work bound stops it before the count");
            let (looped, target) = (t.num("M1"), t.num("A1") + t.num("H1"));
            assert!((looped - target).abs() < 0.001, "{label}: M1 {looped}, toward {target}");
            let again = looped_recalculated(&t);
            assert!((looped - again).abs() < 0.001, "{label}: M1 {looped}, recalculated {again}");
        }
        assert!(rounds_seen.iter().any(|&n| n > 1), "work {work}: rounds {rounds_seen:?}");
    }
}

/// What iterative calculation gives the slow loop `x = (x*49 + reader + growth)/50` from `start`: each
/// iteration against the one before, until one changes it by less than `max_change` or after
/// `max_iterations`.
fn slow_loop(start: f64, reader: f64, growth: f64, max_iterations: u32, max_change: f64) -> f64 {
    let (mut before, mut x, mut passes) = (start, (start * 49.0 + reader + growth) / 50.0, 1);
    while passes < max_iterations && (x - before).abs() >= max_change {
        before = x;
        x = (x * 49.0 + reader + growth) / 50.0;
        passes += 1;
    }
    x
}

/// One batch per calculation, however many rounds reach a loop: M1 converges so slowly
/// (`=(M1*49+A1+$G$9)/50`) that it needs more than the count after each edit of G9, and A1
/// (INDIRECT) puts it downstream of the dynamic formulas, so the rounds until quiet that P1's
/// array (one column per unit of G9) starts reach it again. Each calculation moves M1 by one
/// count from the value it held before, as iterating by hand gives, and the next calculation (of
/// H2, which A1 reads and which lays out no array) by one more. G9 takes values out of order and
/// a repeat after a gap; two settings of the count and change.
#[test]
fn iterative_calculation_moves_a_loop_one_batch_per_calculation_after_an_array() {
    for (max_iterations, max_change) in [(150, 0.001), (130, 0.002)] {
        let mut t = T::iterative(max_iterations, max_change);
        t.set("H2", "1");
        t.set("A1", "=INDIRECT(\"H2\")+0");
        t.set("G9", "1");
        t.set("P1", "=IF($G$9,SEQUENCE(1,$G$9),0)");
        t.set("M1", "=(M1*49+A1+$G$9)/50");
        let mut rounds_seen = std::collections::BTreeSet::new();
        for growth in ["6", "3", "7", "4", "7"] {
            let before = t.num("M1");
            t.set("G9", growth);
            rounds_seen.insert(last_rounds().0);
            let label = format!("{max_iterations} iterations, {max_change}, G9 {growth}, {:?} rounds", last_rounds());
            assert_eq!(t.num("Q1"), 2.0, "{label}: P1's array");
            let g = t.num("G9");
            let expected = slow_loop(before, 1.0, g, max_iterations, max_change);
            let looped = t.num("M1");
            assert!((looped - expected).abs() < 1e-9, "{label}: M1 {looped} from {before}, one count gives {expected}");
            let mut again = T { wb: t.wb.clone(), calc: t.calc.clone() };
            again.calc.cells_changed(&mut again.wb, &[(0, c("H2"))]);
            let (second, expected) = (again.num("M1"), slow_loop(looped, 1.0, g, max_iterations, max_change));
            assert!((second - expected).abs() < 1e-9, "{label}: M1 calculated again {second} from {looped}, one count gives {expected}");
        }
        assert!(rounds_seen.iter().any(|&n| n > 1), "{max_iterations} iterations: rounds {rounds_seen:?}");
    }
}

/// One batch per calculation beside arrays that change: K1 (`=K1+1+A1*0`) never converges and
/// reads A1, the INDIRECT reader of A3's late array, so the rounds until quiet reach it. Each edit
/// moves K1 by exactly the count, at 100 and at 1: arrays set up, the same value again, a cell
/// nothing reads, the arrays removed, an error in H1, the text A1 reads changed, and the arrays
/// set up again with another value. At least one edit runs more than one round.
#[test]
fn a_loop_moves_one_batch_per_calculation_beside_arrays_that_change() {
    for max_iterations in [100, 1] {
        let mut t = spill_tail_sheet_on(T::iterative(max_iterations, 0.001), TAIL_READERS[0].1, READERS[0].1, TAIL_READERS[0].0);
        t.set("K1", "=K1+1+A1*0");
        let mut rounds_seen = std::collections::BTreeSet::new();
        for (at, input) in [("H1", "2"), ("H1", "2"), ("Z9", "7"), ("H1", "0"), ("H1", "=1/0"), ("J1", "1"), ("H1", "5")] {
            let before = t.num("K1");
            t.set(at, input);
            rounds_seen.insert(last_rounds().0);
            let label = format!("{max_iterations} iterations, {at} {input}, {:?} rounds", last_rounds());
            assert_eq!(t.num("K1") - before, f64::from(max_iterations), "{label}: K1 moved from {before}");
        }
        assert!(rounds_seen.iter().any(|&n| n > 1), "{max_iterations} iterations: rounds {rounds_seen:?}");
    }
}

/// A loop that feeds an array moves by one batch per calculation, and the array it lays out is
/// the same in each round that reaches it, so the calculation goes quiet before [`ROUNDS`]: X1
/// (`=X1+1+A1*0`) never converges, reads A1 (INDIRECT) and starts Y5's array, and U1 converges on
/// A1 + 4 and starts V1's. Edits as in the loop beside changing arrays, in another order; at 100
/// and at 1.
#[test]
fn a_loop_feeding_an_array_moves_one_batch_and_goes_quiet() {
    for max_iterations in [100, 1] {
        let mut t = spill_tail_sheet_on(T::iterative(max_iterations, 0.001), TAIL_READERS[0].1, READERS[0].1, TAIL_READERS[0].0);
        t.set("X1", "=X1+1+A1*0");
        t.set("Y5", "=SEQUENCE(2,1,X1)");
        t.set("U1", "=(U1+A1+4)/2");
        t.set("V1", "=SEQUENCE(1,2,U1)");
        for (at, input) in [("H1", "2"), ("Z9", "1"), ("H1", "0"), ("H1", "0"), ("J1", "1"), ("H1", "=NA()"), ("H1", "7")] {
            let before = t.num("X1");
            t.set(at, input);
            let label = format!("{max_iterations} iterations, {at} {input}, {:?} rounds", last_rounds());
            assert!(last_rounds().0 < ROUNDS, "{label}: the calculation goes quiet");
            assert_eq!(t.num("X1") - before, f64::from(max_iterations), "{label}: X1 moved from {before}");
            assert_eq!(t.num("Y6"), t.num("X1") + 1.0, "{label}: Y5's array starts at X1");
            assert_eq!(t.num("W1"), t.num("U1") + 1.0, "{label}: V1's array starts at U1");
        }
    }
}

/// A loop first met in a later round starts from the values before the calculation: B1 reads
/// through INDIRECT the reference text in D2, which D1's array holds, and A1 is B1 + 1. With G9
/// at 0 the text is Z9 (G9 * 10) and there is no loop; once G9 is positive it is A1, but the first
/// round reads D2 before the array changes, so A1 is written from Z9 first and the loop is met
/// only in the next round. A1 then ends one count from the value it held before the edit, not
/// from the first round's. G9 goes positive, stays positive, back to 0 and positive again; at 100
/// and at 1. Excel (measured at 100) shows B1 = 100 after G9 goes to 1, as here, and A1 = 100
/// where this gives 101: it evaluates A1 from B1's previous value, where A1 here calculates B1 on
/// demand and B1 takes A1's previous value, an order of evaluation the start doesn't change.
#[test]
fn a_loop_met_in_a_later_round_starts_from_the_values_before_the_calculation() {
    for max_iterations in [100, 1] {
        let mut t = T::iterative(max_iterations, 0.001);
        t.set("Z9", "=G9*10");
        t.set("D1", "=VSTACK(\"x\",IF(G9>0,\"A1\",\"Z9\"))");
        t.set("B1", "=INDIRECT(D2)");
        t.set("A1", "=B1+1");
        assert_eq!(t.num("A1"), 1.0, "{max_iterations} iterations: no loop while G9 is empty");
        for growth in ["1", "2", "0", "3"] {
            let before = t.num("A1");
            t.set("G9", growth);
            let label = format!("{max_iterations} iterations, G9 {growth}, {:?} rounds", last_rounds());
            let expected = if growth == "0" { 1.0 } else { before + f64::from(max_iterations) };
            assert_eq!(t.num("A1"), expected, "{label}: A1 from {before}");
            if max_iterations == 100 && growth == "1" {
                assert_eq!(t.num("B1"), 100.0, "{label}: B1 as Excel shows it");
            }
        }
    }
}

/// Manual calculation's edit pass evaluates the edited formula and, when it lays out an array,
/// the dynamic formulas once more, as main does: D1 reads B3 through INDIRECT and holds what the
/// array entered in A3 puts there, in the same edit. Arrays of three widths and one of two rows,
/// with a repeat after a gap.
#[test]
fn manual_calculations_edit_pass_reads_an_array_it_lays_out() {
    let mut t = T::new();
    t.set("D1", "=INDIRECT(\"B3\")+0");
    t.wb.calc.mode = gridcraft_model::CalcMode::Manual;
    for (array, expected) in
        [("=SEQUENCE(1,3)*2", 4.0), ("=HSTACK(5,7,1,4)", 7.0), ("=SEQUENCE(1,2)", 2.0), ("=SEQUENCE(2,3,9,-1)", 8.0), ("=SEQUENCE(1,3)*2", 4.0)]
    {
        t.set("A3", array);
        assert_eq!(t.num("B3"), expected, "{array}: B3");
        assert_eq!(t.num("D1"), expected, "{array}: D1 reads B3 in the edit pass");
    }
}
