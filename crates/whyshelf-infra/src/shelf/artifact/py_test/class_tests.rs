//! Tests of what the lookup of an attribute finds through a class: past it, over it, and
//! what is known of a class built on bases, in either order of them.

use super::*;

fn lookup<V: Ord + Clone>(values: &[V], none: bool, binds: bool) -> Lookup<V> {
    Lookup {
        values: values.iter().cloned().collect(),
        none,
        binds,
    }
}

use TestValue::{False as F, MaySet as S, True as T, Unread as O};

/// A class that certainly binds one of `values` itself.
fn binds(values: &[TestValue]) -> Lookup<TestValue> {
    lookup(values, false, true)
}

/// A class through which any of `values` may be found, and nothing beside them.
fn through(values: &[TestValue]) -> Lookup<TestValue> {
    lookup(values, false, false)
}

/// The same, or no binding.
fn or_none(values: &[TestValue]) -> Lookup<TestValue> {
    lookup(values, true, false)
}

#[test]
fn what_lookup_finds_past_a_class_is_its_first_base_that_binds_or_the_union() {
    // The first base binds it, whatever comes after it.
    assert_eq!(past(&[&binds(&[F]), &binds(&[T])]), through(&[F]));
    assert_eq!(past(&[&binds(&[F]), &or_none(&[])]), through(&[F]));
    // Else the union: no binding only where each base may give none.
    for (bases, found) in [
        ([or_none(&[]), binds(&[F])], through(&[F])),
        ([or_none(&[]), or_none(&[F])], or_none(&[F])),
        ([through(&[T]), or_none(&[])], through(&[T])),
        ([through(&[T]), binds(&[F])], through(&[F, T])),
    ] {
        assert_eq!(past(&[&bases[0], &bases[1]]), found, "{bases:?}");
        // In the other order too, but where the one first binds it.
        if !bases[1].binds {
            assert_eq!(past(&[&bases[1], &bases[0]]), found, "{bases:?}");
        }
    }
    assert_eq!(past::<TestValue>(&[]), or_none(&[]));
}

#[test]
fn a_binding_of_the_class_itself_is_over_what_is_past_it() {
    let own = |values: &[TestValue]| values.iter().copied().collect::<BTreeSet<_>>();
    assert_eq!(over(&Own::Certain(own(&[T])), through(&[F])), binds(&[T]));
    assert_eq!(
        over(&Own::Maybe(own(&[T])), through(&[F])),
        through(&[F, T])
    );
    assert_eq!(over(&Own::Maybe(own(&[T])), or_none(&[])), or_none(&[T]));
    // Nothing of its own: what is past it, which it does not bind.
    assert_eq!(over(&Own::Unbound, binds(&[F])), through(&[F]));
}

#[test]
fn what_may_set_test_keeps_a_false_past_the_class_in_sight() {
    let certain = |value| Own::Certain(BTreeSet::from([value]));
    let quiet = Sets::default();
    let may_set = Sets {
        may_set: true,
        hooks: false,
    };
    for (own, sets, past, hooks_in, found) in [
        (certain(T), quiet, through(&[F]), false, binds(&[T])),
        (Own::Unbound, quiet, through(&[F]), false, through(&[F])),
        // A value not read may copy the `False` past it.
        (certain(O), quiet, through(&[F]), false, binds(&[F, O])),
        (certain(O), quiet, or_none(&[]), false, binds(&[O])),
        // A hook of a base may set it over a `True` of its own.
        (certain(T), quiet, through(&[F]), true, through(&[F, T, S])),
        // Anything that may set it: no certain binding.
        (certain(F), may_set, or_none(&[]), false, through(&[F, S])),
        (Own::Unbound, may_set, or_none(&[]), false, or_none(&[S])),
    ] {
        assert_eq!(
            switched(&own, sets, past.clone(), hooks_in),
            found,
            "{own:?} over {past:?}"
        );
    }
}

/// What is known of a class with nothing but what `set` makes of it, built on `bases`.
fn built(set: impl FnOnce(&mut OwnFacts), bases: &[&ClassFacts]) -> ClassFacts {
    let mut own = OwnFacts::bare(Without::Named);
    set(&mut own);
    let bases: Vec<Base<'_>> = bases
        .iter()
        .map(|facts| Base {
            facts,
            apart: false,
        })
        .collect();
    facts(&own, &bases)
}

fn read(facts: &ClassFacts) -> &Facts {
    match facts {
        ClassFacts::Read(facts) => facts,
        ClassFacts::Unread(unread) => panic!("{unread:?}"),
    }
}

fn certain<V: Ord>(value: V) -> Own<V> {
    Own::Certain(BTreeSet::from([value]))
}

#[test]
fn a_base_not_read_leaves_nothing_told_whatever_the_others_are() {
    let off = built(|own| own.switch = certain(F), &[]);
    let case = ClassFacts::Read(Facts::trusted());
    let broken = ClassFacts::Unread(Unread::of(BaseUntold::Starred));
    let unbound = ClassFacts::Unread(Unread::of(BaseUntold::Unbound));
    for (bases, why, project, reached) in [
        ([&broken, &off], BaseUntold::Starred, true, false),
        ([&off, &broken], BaseUntold::Starred, true, false),
        ([&unbound, &case], BaseUntold::Unbound, false, true),
        ([&case, &unbound], BaseUntold::Unbound, false, true),
        // The words are of the first; the rest is folded over both.
        ([&unbound, &broken], BaseUntold::Unbound, true, false),
        ([&broken, &unbound], BaseUntold::Starred, true, false),
    ] {
        let ClassFacts::Unread(unread) = built(|_| {}, &bases) else {
            panic!("{bases:?}");
        };
        assert_eq!(unread.why, why);
        assert_eq!((unread.project, unread.case), (project, reached), "{why}");
        assert!(!unread.collects);
    }
    // A `__test__` of its own that may be true is kept.
    for value in [T, O] {
        let ClassFacts::Unread(unread) = built(|own| own.switch = certain(value), &[&unbound])
        else {
            panic!("a base is not read");
        };
        assert!(unread.collects, "{value:?}");
    }
    // So is one of a base, read or not, but under a certain binding of the class itself.
    let on = built(|own| own.switch = certain(T), &[]);
    let on_unread = built(|own| own.switch = certain(T), &[&unbound]);
    for bases in [[&on, &unbound], [&unbound, &on_unread]] {
        for (own_switch, collects) in [
            (Own::Unbound, true),
            (Own::Maybe(BTreeSet::from([F])), true),
            (certain(F), false),
        ] {
            let ClassFacts::Unread(unread) = built(|own| own.switch = own_switch, &bases) else {
                panic!("a base is not read");
            };
            assert_eq!(unread.collects, collects, "{bases:?}");
        }
    }
    let ClassFacts::Unread(either) = ClassFacts::one_of(&[&on, &off]) else {
        panic!("one of two is not read");
    };
    assert!(either.collects);
}

/// Whether a class not read to its end reached a class of a library, and whether it may
/// find a literal `False`.
fn library_and_off(facts: &ClassFacts) -> (bool, bool) {
    match facts {
        ClassFacts::Unread(unread) => (unread.library, unread.off),
        ClassFacts::Read(facts) => panic!("{facts:?}"),
    }
}

#[test]
fn a_library_and_a_false_on_the_way_are_folded_over_every_base_in_either_order() {
    let outside = ClassFacts::Read(Facts::outside());
    let plain = built(|_| {}, &[]);
    let off = built(|own| own.switch = certain(F), &[]);
    let unbound = ClassFacts::Unread(Unread::of(BaseUntold::Unbound));
    let library_unread = built(|_| {}, &[&outside, &unbound]);
    let off_unread = built(|own| own.switch = certain(F), &[&unbound]);
    for (a, b, folded) in [
        (&outside, &unbound, (true, false)),
        (&plain, &unbound, (false, false)),
        (&off, &unbound, (false, true)),
        // Of a base that was not read itself.
        (&library_unread, &plain, (true, false)),
        (&off_unread, &plain, (false, true)),
        (&library_unread, &off, (true, true)),
        (&off_unread, &outside, (true, true)),
    ] {
        for bases in [[a, b], [b, a]] {
            assert_eq!(library_and_off(&built(|_| {}, &bases)), folded, "{bases:?}");
        }
    }
    // Either of two things a name may be.
    for (a, b, folded) in [
        (&outside, &plain, (true, false)),
        (&off, &plain, (false, true)),
        (&library_unread, &off_unread, (true, true)),
    ] {
        for either in [[a, b], [b, a]] {
            assert_eq!(
                library_and_off(&ClassFacts::one_of(&either)),
                folded,
                "{either:?}"
            );
        }
    }
    // Its own `__test__` over that of a base: a certain `True` alone is found before it.
    for (own_switch, base, is_off) in [
        (certain(T), &off, false),
        (certain(T), &off_unread, false),
        (Own::Maybe(BTreeSet::from([T])), &off, true),
        (certain(O), &off, true),
        (certain(F), &plain, true),
        (Own::Maybe(BTreeSet::from([F])), &plain, true),
        (certain(O), &plain, false),
    ] {
        let case = format!("{own_switch:?} over {base:?}");
        let facts = built(|own| own.switch = own_switch, &[base, &unbound]);
        assert_eq!(library_and_off(&facts), (false, is_off), "{case}");
    }
}

#[test]
fn a_constructor_is_the_one_python_finds_first() {
    let case = ClassFacts::Read(Facts::trusted());
    let refuses = built(
        |own| {
            own.row = Without::NoName;
            own.init = certain(Ctor::RefusesName);
        },
        &[],
    );
    // The mixin before the test case decides; the test case itself, first, decides too.
    let mixin_first = built(|_| {}, &[&refuses, &case]);
    assert!(read(&mixin_first).init.only(&Ctor::RefusesName));
    let case_first = built(|_| {}, &[&case, &refuses]);
    assert!(read(&case_first).init.only(&Ctor::TakesName));
    // A test case of the project that takes it from its own base is followed by the mixin
    // in no order told here.
    let project = built(|_| {}, &[&case]);
    let mixed = built(|_| {}, &[&project, &refuses]);
    assert_eq!(
        read(&mixed).init,
        lookup(&[Ctor::TakesName, Ctor::RefusesName], false, false)
    );
    // A base outside the project binds nothing read.
    let outside = ClassFacts::Read(Facts::outside());
    let beside = built(|_| {}, &[&outside, &case]);
    assert!(read(&beside).init.only(&Ctor::TakesName));
    assert!(!read(&built(|_| {}, &[&outside])).ctor.may_be_found());
}

#[test]
fn the_constructor_the_plain_collector_sees_is_told_by_the_row() {
    let found = |row: Without| {
        read(&built(
            |own| {
                own.row = row;
                own.init = Own::Maybe(BTreeSet::from([Ctor::Unread]));
            },
            &[],
        ))
        .ctor
        .clone()
    };
    assert!(found(Without::Constructed).is_found());
    // A name that starts with `Test` and no `def` of one: as before.
    assert!(!found(Without::Named).may_be_found());
    for row in [Without::MayBe, Without::Unnamed, Without::NoName] {
        assert!(
            found(row).may_be_found() && !found(row).is_found(),
            "{row:?}"
        );
    }
    // One of a base counts for any of them.
    let base = built(
        |own| {
            own.row = Without::NoName;
            own.new = certain(Ctor::TakesName);
        },
        &[],
    );
    assert!(read(&built(|_| {}, &[&base])).ctor.is_found());
}

#[test]
fn the_constructor_of_a_base_is_told_by_what_binds_it_and_not_by_the_row_of_the_base() {
    // A `def` in a block: the base itself is out, and a class built on it may have none.
    let in_block = built(
        |own| {
            own.row = Without::Constructed;
            own.init = Own::Maybe(BTreeSet::from([Ctor::RefusesName]));
        },
        &[],
    );
    assert!(read(&in_block).ctor.is_found());
    let on_block = built(|_| {}, &[&in_block]);
    assert!(read(&on_block).ctor.may_be_found() && !read(&on_block).ctor.is_found());
    // An assignment: the base itself is read as before, and a class built on it has one.
    let assigned = built(|own| own.init = certain(Ctor::Unread), &[]);
    assert!(!read(&assigned).ctor.may_be_found());
    assert!(read(&built(|_| {}, &[&assigned])).ctor.is_found());
}

#[test]
fn the_names_of_a_class_are_looked_up_as_any_attribute() {
    let with = |member: Member, sure: bool| {
        built(
            |own| {
                let members = BTreeSet::from([member]);
                let own_test = if sure {
                    Own::Certain(members)
                } else {
                    Own::Maybe(members)
                };
                own.tests.insert("test_x".to_owned(), own_test);
            },
            &[],
        )
    };
    let test = with(Member::Test, true);
    let property = with(Member::NotCallable, true);
    let found = |facts: &ClassFacts| read(facts).tests["test_x"].clone();
    // Over a test of a base, its own property decides; in a block, either may be found.
    let over_it = |sure| {
        built(
            |own| {
                let members = BTreeSet::from([Member::NotCallable]);
                let own_test = if sure {
                    Own::Certain(members)
                } else {
                    Own::Maybe(members)
                };
                own.tests.insert("test_x".to_owned(), own_test);
            },
            &[&test],
        )
    };
    assert!(found(&over_it(true)).only(&Member::NotCallable));
    assert_eq!(
        found(&over_it(false)),
        lookup(&[Member::Test, Member::NotCallable], false, false)
    );
    // A name a base gives only as no callable is none it may give.
    let on_property = built(|_| {}, &[&property]);
    assert!(read(&on_property).inherited.is_empty());
    let on_test = built(|_| {}, &[&test]);
    assert_eq!(
        read(&on_test).inherited,
        BTreeSet::from(["test_x".to_owned()])
    );
    assert!(read(&on_test).own_tests.is_empty());
}

#[test]
fn a_trusted_base_of_a_class_tested_is_past_its_switch_and_not_its_constructor() {
    let on = built(|own| own.switch = certain(T), &[]);
    let off = built(|own| own.switch = certain(F), &[]);
    let trusted = ClassFacts::Read(Facts::trusted());
    let own = OwnFacts::bare(Without::Trusted);
    let base = |facts, apart| Base { facts, apart };
    let told = facts(
        &own,
        &[base(&trusted, true), base(&on, false), base(&off, false)],
    );
    let told = read(&told);
    assert!(told.switch.only(&T));
    assert!(told.init.only(&Ctor::TakesName));
    assert_eq!((told.reaches, told.others), (To::TestCase, To::Plain));
}
