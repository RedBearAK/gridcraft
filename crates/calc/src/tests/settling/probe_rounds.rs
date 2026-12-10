//! Scratch probe (not for commit): rounds and agreement with a full recalculation for overlapping
//! arrays, dynamic (#5232's shapes) and static.

use super::*;

fn full_differs(t: &T) -> Vec<String> {
    full_recalc_differences(t)
}

type Shape<'a> = (&'a str, &'a [(&'a str, &'a str)], &'a str);

#[test]
#[ignore = "settling record: run with --ignored"]
fn probe_rounds_overlaps() {
    let shapes: [Shape; 8] = [
        ("INDIRECT column over an INDIRECT block", &[("B1", "=INDIRECT(\"Z1\")*SEQUENCE(3,1)"), ("A2", "=INDIRECT(\"Z1\")*SEQUENCE(2,3)")], "A2"),
        ("OFFSET column over an INDIRECT row", &[("C4", "=OFFSET(Z1,0,0)+SEQUENCE(4,1)*2"), ("A6", "=HSTACK(7,INDIRECT(\"Z1\"),3,5)")], "A6"),
        ("RANDARRAY block over an INDIRECT column", &[("H2", "=RANDARRAY(3,2)"), ("I1", "=INDIRECT(\"Z1\")*SEQUENCE(4,1)")], "I1"),
        ("two plain arrays reading NOW()", &[("K1", "=NOW()"), ("B1", "=K1*0+SEQUENCE(3,1)"), ("A2", "=K1*0+SEQUENCE(2,3)")], "A2"),
        ("static column over a static block, both on Z1", &[("B1", "=Z1*SEQUENCE(3,1)"), ("A2", "=Z1*SEQUENCE(2,3)")], "A2"),
        ("static row over a static column, loser first", &[("A5", "=SEQUENCE(1,4)+Z1"), ("C4", "=SEQUENCE(3)*Z1")], "C4"),
        ("static winner, dynamic loser", &[("E1", "=SEQUENCE(5,1,10)*Z1"), ("D3", "=INDIRECT(\"Z1\")+{4,1,9}")], "D3"),
        ("dynamic winner, static loser before it", &[("G2", "=INDIRECT(\"Z1\")*SEQUENCE(1,3)"), ("H1", "=SEQUENCE(4)+Z1")], "H1"),
    ];
    for (label, cells, loser) in shapes {
        let mut t = T::new();
        t.set("Z1", "1");
        for (at, input) in cells {
            t.set(at, input);
        }
        t.set("Z5", &format!("={loser}"));
        t.set("Z6", &format!("=INDIRECT(\"{loser}\")"));
        for (at, input) in [("Y9", "5"), ("Z1", "3"), ("Y9", "2"), ("Z1", "1"), ("X3", "8"), ("Z1", "4")] {
            t.set(at, input);
            let rounds = crate::recalc::LAST_ROUNDS.with(std::cell::Cell::get);
            let differs = full_differs(&t);
            eprintln!(
                "PROBE rounds [{label}] {at}={input}: rounds {rounds:?} loser {:?} Z5 {:?} Z6 {:?} differs {}",
                t.get(loser),
                t.get("Z5"),
                t.get("Z6"),
                differs.len()
            );
            if !differs.is_empty() {
                eprintln!("PROBE rounds [{label}] {at}={input}: {differs:?}");
            }
        }
    }
}

// End of File //
