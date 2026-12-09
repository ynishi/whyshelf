//! The bounds of a count of a link: the one table `admits` and the shape of a link
//! are made from. The table is written out here, as literals, so that a change of it is
//! a change of this test.

use super::Cardinality;

/// Each count, with the fewest and the most items it admits.
const BOUNDS: [(Cardinality, usize, Option<usize>); 4] = [
    (Cardinality::One, 1, Some(1)),
    (Cardinality::Optional, 0, Some(1)),
    (Cardinality::Many, 0, None),
    (Cardinality::AtLeastOne, 1, None),
];

#[test]
fn each_count_has_the_bounds_the_table_says() {
    for (cardinality, least, most) in BOUNDS {
        assert_eq!(cardinality.bounds(), (least, most), "{cardinality:?}");
    }
    // Every count is in the table.
    assert_eq!(BOUNDS.len(), Cardinality::ALL.len());
    for cardinality in Cardinality::ALL {
        assert!(
            BOUNDS.iter().any(|(listed, _, _)| *listed == cardinality),
            "{cardinality:?}"
        );
    }
}

/// What `admits` answered before it was made from `bounds`, for 0 to 3 links, written
/// out from the match it was (`One` is 1, `Optional` 1 or fewer, `Many` any number,
/// `AtLeastOne` 1 or more).
const ADMITTED_BEFORE: [(Cardinality, [bool; 4]); 4] = [
    (Cardinality::One, [false, true, false, false]),
    (Cardinality::Optional, [true, true, false, false]),
    (Cardinality::Many, [true, true, true, true]),
    (Cardinality::AtLeastOne, [false, true, true, true]),
];

#[test]
fn a_count_admits_what_it_admitted_before_it_was_made_from_its_bounds() {
    for (cardinality, admitted) in ADMITTED_BEFORE {
        for (count, before) in admitted.into_iter().enumerate() {
            assert_eq!(cardinality.admits(count), before, "{cardinality:?} {count}");
        }
    }
}

#[test]
fn a_count_admits_exactly_the_numbers_within_its_bounds() {
    for (cardinality, least, most) in BOUNDS {
        for count in 0..=4 {
            let within = count >= least && most.is_none_or(|most| count <= most);
            assert_eq!(cardinality.admits(count), within, "{cardinality:?} {count}");
        }
    }
}
