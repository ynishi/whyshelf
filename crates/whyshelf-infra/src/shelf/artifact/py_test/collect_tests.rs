//! Tests of which collector of pytest takes a class and what it collects: each line of the
//! one table of each, over the least that is known of a class that comes to it.

use std::collections::HashMap;

use super::super::super::test_listing::WalkBound;
use super::super::Untellable;
use super::super::class::{DefAt, Lookup, Unread};
use super::super::index::{Maker, ModuleRef};
use super::*;

fn lookup<V: Ord + Clone>(values: &[V], none: bool) -> Lookup<V> {
    Lookup {
        values: values.iter().cloned().collect(),
        none,
        binds: false,
    }
}

/// What is known of a class that reaches `to`, with what `set` makes of it.
fn known(to: To, set: impl FnOnce(&mut Facts)) -> ClassFacts {
    let mut facts = match to {
        To::TestCase => Facts::trusted(),
        To::Plain => Facts::object(),
        To::Outside => Facts::outside(),
    };
    set(&mut facts);
    ClassFacts::Read(facts)
}

const ROWS: [Without; 7] = [
    Without::Off,
    Without::Trusted,
    Without::Named,
    Without::Constructed,
    Without::MayBe,
    Without::Unnamed,
    Without::NoName,
];

use TestValue::{False as F, MaySet as S, True as T, Unread as O};

#[test]
fn a_class_switched_off_is_collected_by_none() {
    for to in [To::TestCase, To::Plain, To::Outside] {
        let on = known(to, |_| {});
        assert_eq!(
            collector(Without::Off, &on),
            Collector::None(NotTestWhy::SwitchedOff)
        );
        let off = known(to, |facts| facts.switch = lookup(&[F], false));
        for row in ROWS.into_iter().filter(|row| *row != Without::Off) {
            assert_eq!(
                collector(row, &off),
                Collector::None(NotTestWhy::SwitchedOffByBases),
                "{row:?}"
            );
        }
    }
}

#[test]
fn a_class_with_a_base_not_read_is_not_told_but_where_nothing_could_collect_it() {
    let why = || BaseUntold::Unbound;
    let unread = |set: fn(&mut Unread)| {
        let mut unread = Unread::of(why());
        set(&mut unread);
        ClassFacts::Unread(unread)
    };
    let untold = || Collector::Untold(Why::Unread(why()));
    let nothing = unread(|_| {});
    for row in [
        Without::Trusted,
        Without::Named,
        Without::Constructed,
        Without::MayBe,
    ] {
        assert_eq!(collector(row, &nothing), untold(), "{row:?}");
    }
    let may: [fn(&mut Unread); 4] = [
        |unread| unread.project = true,
        |unread| unread.case = true,
        |unread| unread.made = true,
        |unread| unread.collects = true,
    ];
    for row in [Without::Unnamed, Without::NoName] {
        assert_eq!(
            collector(row, &nothing),
            Collector::None(NotTestWhy::Name),
            "{row:?}"
        );
        for set in may {
            assert_eq!(collector(row, &unread(set)), untold(), "{row:?}");
        }
    }
}

#[test]
fn a_unittest_test_case_is_told_by_its_switch_and_then_its_constructors() {
    let case = |set: fn(&mut Facts)| known(To::TestCase, set);
    for row in ROWS.into_iter().filter(|row| *row != Without::Off) {
        for (facts, by) in [
            (case(|_| {}), Collector::Case),
            (
                case(|facts| facts.switch = lookup(&[F], true)),
                Collector::Untold(Why::Mixed),
            ),
            (
                case(|facts| facts.switch = lookup(&[F, S], false)),
                Collector::Untold(Why::MaySet),
            ),
            (
                case(|facts| facts.init = lookup(&[Ctor::RefusesName], false)),
                Collector::None(NotTestWhy::ConstructorRefuses),
            ),
            (
                case(|facts| facts.new = lookup(&[Ctor::RefusesName], false)),
                Collector::None(NotTestWhy::ConstructorRefuses),
            ),
            (
                case(|facts| facts.new = lookup(&[Ctor::RefusesName], true)),
                Collector::Untold(Why::MayRefuse),
            ),
            (
                case(|facts| {
                    facts.init = lookup(&[Ctor::RefusesName, Ctor::TakesName], false);
                }),
                Collector::Untold(Why::MayRefuse),
            ),
            (
                case(|facts| facts.init = lookup(&[Ctor::Unread], false)),
                Collector::Untold(Why::MayRefuse),
            ),
            // Its `__test__` true, or a value not read, changes nothing.
            (
                case(|facts| facts.switch = lookup(&[T, O], false)),
                Collector::Case,
            ),
        ] {
            assert_eq!(collector(row, &facts), by, "{row:?}: {facts:?}");
        }
    }
}

#[test]
fn the_plain_collector_takes_a_class_by_its_name_or_a_true_switch_with_no_constructor() {
    let on: fn(&mut Facts) = |facts| facts.switch = lookup(&[T], false);
    for (row, set) in [
        (Without::Named, None),
        (Without::Constructed, None),
        (Without::Unnamed, Some(on)),
        (Without::NoName, Some(on)),
        (Without::MayBe, Some(on)),
    ] {
        let of = |to: To, ctor: Lookup<()>| {
            known(to, |facts| {
                if let Some(set) = set {
                    set(facts);
                }
                facts.ctor = ctor;
            })
        };
        let absent = || lookup(&[], true);
        assert_eq!(
            collector(row, &of(To::Plain, absent())),
            Collector::Plain,
            "{row:?}"
        );
        assert_eq!(
            collector(row, &of(To::Outside, absent())),
            Collector::Plain,
            "{row:?}"
        );
        // One it certainly has, its own or a base's.
        assert_eq!(
            collector(row, &of(To::Plain, lookup(&[()], false))),
            Collector::None(NotTestWhy::Constructor),
            "{row:?}"
        );
        assert_eq!(
            collector(row, &of(To::Outside, lookup(&[()], false))),
            Collector::Untold(Why::Outside),
            "{row:?}"
        );
        // One it may have.
        assert_eq!(
            collector(row, &of(To::Plain, lookup(&[()], true))),
            Collector::Untold(Why::MayConstruct),
            "{row:?}"
        );
    }
    // A `False` on the way comes before the constructor.
    let mixed = known(To::Plain, |facts| {
        facts.switch = lookup(&[F, T], false);
        facts.ctor = lookup(&[()], false);
    });
    assert_eq!(
        collector(Without::Named, &mixed),
        Collector::Untold(Why::Mixed)
    );
}

#[test]
fn a_class_of_another_name_is_not_told_where_its_switch_may_be_true() {
    for row in [Without::Unnamed, Without::NoName, Without::MayBe] {
        for values in [&[T, S][..], &[O, S], &[O], &[T, F]] {
            let facts = known(To::Plain, |facts| facts.switch = lookup(values, false));
            assert_eq!(
                collector(row, &facts),
                Collector::Untold(Why::MayCollect),
                "{row:?}: {values:?}"
            );
        }
        // `True`, or no binding.
        let maybe = known(To::Plain, |facts| facts.switch = lookup(&[T], true));
        assert_eq!(collector(row, &maybe), Collector::Untold(Why::MayCollect));
        // A constructor leaves it out whatever the switch; beside a base outside the
        // project, that is not told.
        let set = |facts: &mut Facts| {
            facts.switch = lookup(&[O], false);
            facts.ctor = lookup(&[()], false);
        };
        assert_eq!(
            collector(row, &known(To::Plain, set)),
            Collector::None(NotTestWhy::Constructor)
        );
        assert_eq!(
            collector(row, &known(To::Outside, set)),
            Collector::Untold(Why::MayCollect)
        );
        // Something that may set it, alone, makes no class of the file one that may be.
        let quiet = known(To::Plain, |facts| facts.switch = lookup(&[S], true));
        let expected = if row == Without::MayBe {
            Collector::MayBe
        } else {
            Collector::None(NotTestWhy::Name)
        };
        assert_eq!(collector(row, &quiet), expected, "{row:?}");
    }
    let off = known(To::Plain, |facts| facts.switch = lookup(&[F, S], false));
    assert_eq!(
        collector(Without::MayBe, &off),
        Collector::Untold(Why::MaySet)
    );
    assert_eq!(
        collector(Without::Unnamed, &off),
        Collector::None(NotTestWhy::Name)
    );
}

#[test]
fn only_the_plain_collector_enters_the_classes_of_a_class() {
    for (by, enters, classes) in [
        (Collector::Case, true, false),
        (Collector::Plain, true, true),
        (Collector::MayBe, true, true),
        (Collector::None(NotTestWhy::Name), false, false),
        (Collector::Untold(Why::MayCollect), false, false),
    ] {
        assert_eq!((by.enters(), by.enters_classes()), (enters, classes));
    }
}

/// The answers of a walk, by hand.
struct Told {
    members: HashMap<DefAt, Member>,
    nested: HashMap<NestedAt, ClassFacts>,
    around: Around,
}

impl Default for Told {
    /// Nothing told, and no file loaded beside the test file sets a switch.
    fn default() -> Self {
        Self {
            members: HashMap::new(),
            nested: HashMap::new(),
            around: Around::Quiet,
        }
    }
}

impl Answers for Told {
    fn member(&self, member: &Member) -> Member {
        match member {
            Member::Under(at) => self.members.get(at).cloned().unwrap_or(Member::MayNotRun),
            other => other.clone(),
        }
    }

    fn nested(&self, at: &NestedAt) -> Option<&ClassFacts> {
        self.nested.get(at)
    }

    fn around(&self) -> &Around {
        &self.around
    }
}

/// A class that reaches `to`, whose bases give each of `names`.
fn giving(to: To, names: &[(&str, &[Member])]) -> ClassFacts {
    known(to, |facts| {
        for (name, members) in names {
            facts
                .tests
                .insert((*name).to_owned(), lookup(members, false));
            facts.inherited.insert((*name).to_owned());
        }
    })
}

fn names(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn a_test_case_takes_by_name_what_its_bases_give_as_tests() {
    let at = DefAt {
        file: None,
        level: 1,
        unit: 0,
    };
    let facts = giving(
        To::TestCase,
        &[
            ("test_plain", &[Member::Test]),
            ("test_untold", &[Member::MayNotRun]),
            ("test_mixed", &[Member::Test, Member::NotCallable]),
            ("test_class", &[Member::Class]),
            ("test_followed", &[Member::Under(at.clone())]),
        ],
    );
    let mut told = Told::default();
    let got = items(&Collector::Case, &facts, false, &told);
    assert_eq!(got.taken, names(&["test_plain"]));
    // A decorator not read to its end is never read as one that does nothing.
    assert_eq!(
        got.untold,
        names(&["test_followed", "test_mixed", "test_untold"])
    );
    assert_eq!(got.header, None);
    for (member, taken) in [(Member::Test, true), (Member::NotCallable, false)] {
        told.members.insert(at.clone(), member);
        let got = items(&Collector::Case, &facts, false, &told);
        assert_eq!(got.taken.contains("test_followed"), taken);
        assert!(!got.untold.contains("test_followed"));
    }
    // Bases that may add what is not told by name keep the header, which covers them.
    let adds = known(To::TestCase, |facts| {
        facts.adds = true;
        facts
            .tests
            .insert("test_x".to_owned(), lookup(&[Member::Test], false));
        facts.inherited.insert("test_x".to_owned());
    });
    let got = items(&Collector::Case, &adds, true, &Told::default());
    assert_eq!(got.header, Some(Why::MayAdd));
    assert!(got.taken.is_empty() && got.run_test.is_none());
}

#[test]
fn run_test_is_run_only_where_no_name_is_certainly_one_unittest_finds() {
    let with = |members: &[Member], others: To| {
        let facts = known(To::TestCase, |facts| {
            facts.others = others;
            facts.run_test = lookup(&[()], false);
            if !members.is_empty() {
                facts
                    .tests
                    .insert("test_x".to_owned(), lookup(members, false));
                facts.own_tests.insert("test_x".to_owned());
            }
        });
        items(&Collector::Case, &facts, false, &Told::default()).run_test
    };
    for members in [&[Member::Test][..], &[Member::Class], &[Member::Fixture]] {
        assert_eq!(with(members, To::TestCase), None, "{members:?}");
    }
    for members in [
        &[][..],
        &[Member::NotCallable],
        &[Member::MayNotRun],
        &[Member::Test, Member::NotCallable],
    ] {
        assert_eq!(
            with(members, To::TestCase),
            Some(RunTest::Bases(Why::RunTest)),
            "{members:?}"
        );
    }
    assert_eq!(
        with(&[], To::Plain),
        Some(RunTest::Bases(Why::PlainRunTest))
    );
    // Its own binding is the one Python finds first; a plain class runs none.
    let runs = known(To::TestCase, |facts| facts.run_test = lookup(&[()], false));
    assert_eq!(
        items(&Collector::Case, &runs, true, &Told::default()).run_test,
        Some(RunTest::Own)
    );
    let plain = known(To::Plain, |facts| facts.run_test = lookup(&[()], false));
    assert_eq!(
        items(&Collector::Plain, &plain, true, &Told::default()),
        Items::default()
    );
}

#[test]
fn a_plain_class_keeps_its_header_for_what_its_bases_give() {
    let none = Told::default();
    let header = |by: &Collector, facts: &ClassFacts| items(by, facts, false, &none).header;
    assert_eq!(header(&Collector::Plain, &known(To::Plain, |_| {})), None);
    assert_eq!(
        header(
            &Collector::Plain,
            &giving(To::Plain, &[("test_x", &[Member::Test])])
        ),
        Some(Why::MayAdd)
    );
    assert_eq!(
        header(&Collector::Plain, &known(To::Outside, |_| {})),
        Some(Why::Outside)
    );
    // One that may be a test class keeps it whatever they give.
    assert_eq!(
        header(&Collector::MayBe, &known(To::Plain, |_| {})),
        Some(Why::NoCase)
    );
    assert_eq!(
        header(
            &Collector::Untold(Why::MayCollect),
            &known(To::Plain, |_| {})
        ),
        Some(Why::MayCollect)
    );
}

#[test]
fn an_import_in_the_body_of_a_base_counts_where_it_gives_a_test() {
    let at = NestedAt {
        file: "tests/base.py".parse().unwrap(),
        local: "Cases".to_owned(),
        module: ModuleRef {
            dots: 0,
            names: vec!["cases".to_owned()],
        },
        name: "Cases".to_owned(),
    };
    let holder = known(To::Plain, |facts| facts.nested.push(at.clone()));
    let header = |by: &Collector, base: Option<ClassFacts>| {
        let told = Told {
            nested: base.into_iter().map(|base| (at.clone(), base)).collect(),
            ..Told::default()
        };
        items(by, &holder, false, &told).header
    };
    let adds = || giving(To::TestCase, &[("test_total", &[Member::Test])]);
    assert_eq!(header(&Collector::Plain, Some(adds())), Some(Why::Imports));
    assert_eq!(
        header(&Collector::Plain, Some(known(To::Plain, |_| {}))),
        None
    );
    // Not read: it may.
    assert_eq!(header(&Collector::Plain, None), Some(Why::Imports));
    // A class whose base imports itself in its body ends: the import counts.
    assert_eq!(
        header(
            &Collector::Plain,
            Some(known(To::Plain, |facts| {
                facts.switch = lookup(&[T], false);
                facts.nested.push(at.clone());
            }))
        ),
        Some(Why::Imports)
    );
    // A unittest test case collects no class of a base.
    let case = known(To::TestCase, |facts| facts.nested.push(at.clone()));
    assert_eq!(
        items(&Collector::Case, &case, false, &Told::default()),
        Items::default()
    );
}

#[test]
fn an_import_is_read_as_the_class_of_its_one_base() {
    let none = Told::default();
    let made = ClassFacts::Unread(Unread {
        made: true,
        ..Unread::of(BaseUntold::NotAClass)
    });
    // What a call made is a name not followed: no file that imports one is a part.
    assert_eq!(
        import("client", Some(&made), &none),
        (Collector::None(NotTestWhy::Name), Items::default())
    );
    let (by, items) = import("TestClient", Some(&made), &none);
    assert!(matches!(by, Collector::Untold(_)) && items.gives());
    // Not read: a name that starts with `Test` may make a test, another is nothing.
    let (by, items) = import("TestOrders", None, &none);
    assert_eq!((by, items.header), (Collector::Plain, Some(Why::NotRead)));
    assert!(!import("Orders", None, &none).1.gives());
    let adds = giving(To::TestCase, &[("test_total", &[Member::Test])]);
    let (by, items) = import("Orders", Some(&adds), &none);
    assert_eq!((by, items.taken), (Collector::Case, names(&["test_total"])));
}

/// What is kept of a class none takes by its name: whether a class of a library may define
/// a test of it, and whether a literal `False` is on its way.
fn unnamed(library: bool, off: bool) -> Items {
    Items {
        library,
        off,
        ..Items::default()
    }
}

#[test]
fn a_class_none_takes_by_its_name_keeps_a_library_or_a_false_on_its_way_and_never_both() {
    let none = Told::default();
    let of = |facts: &ClassFacts| items(&Collector::None(NotTestWhy::Name), facts, false, &none);
    let unread = |library: bool, off: bool| {
        ClassFacts::Unread(Unread {
            library,
            off,
            ..Unread::of(BaseUntold::Dynamic)
        })
    };
    let switch =
        |to: To, values: &[TestValue]| known(to, |facts| facts.switch = lookup(values, false));
    for (facts, kept) in [
        (known(To::Outside, |_| {}), unnamed(true, false)),
        (switch(To::Outside, &[S]), unnamed(true, false)),
        (switch(To::Outside, &[F, S]), unnamed(false, true)),
        (known(To::Plain, |_| {}), unnamed(false, false)),
        (switch(To::Plain, &[F, S]), unnamed(false, true)),
        (unread(false, false), unnamed(false, false)),
        (unread(true, false), unnamed(true, false)),
        (unread(false, true), unnamed(false, true)),
        (unread(true, true), unnamed(false, true)),
    ] {
        let got = of(&facts);
        assert_eq!(got, kept, "{facts:?}");
        // Neither gives a test to a listing.
        assert!(!got.gives(), "{facts:?}");
    }
    // Of any other reason, nothing is kept.
    for why in [
        NotTestWhy::SwitchedOff,
        NotTestWhy::SwitchedOffByBases,
        NotTestWhy::Constructor,
        NotTestWhy::ConstructorRefuses,
    ] {
        assert_eq!(
            items(
                &Collector::None(why),
                &known(To::Outside, |_| {}),
                false,
                &none
            ),
            Items::default(),
            "{why:?}"
        );
    }
    // An import is read alike; under a `Test` name it keeps its header, as before.
    let outside = known(To::Outside, |_| {});
    assert_eq!(
        import("Orders", Some(&outside), &none),
        (Collector::None(NotTestWhy::Name), unnamed(true, false))
    );
    let (by, items) = import("TestOrders", Some(&outside), &none);
    assert_eq!((by, items.header), (Collector::Plain, Some(Why::Outside)));
    assert!(!items.library);
}

/// Each reason a file loaded beside a test file may set a switch.
fn arounds() -> Vec<AroundWhy> {
    let path = || "conftest.py".parse().unwrap();
    vec![
        AroundWhy::NotRead,
        AroundWhy::Sets {
            file: path(),
            by: Maker {
                line: 1,
                column: 1,
                text: "TestA . __test__ = True".to_owned(),
            },
        },
        AroundWhy::Unread {
            path: path(),
            why: Untellable::NotUtf8(path()),
        },
        AroundWhy::Dynamic {
            path: path(),
            place: (1, 1),
        },
        AroundWhy::PastRoot { path: path() },
        AroundWhy::PastBound(WalkBound::Fetches { max: 1 }),
        AroundWhy::Unsettled,
    ]
}

#[test]
fn only_a_class_switched_off_is_not_told_where_a_file_around_may_set_it() {
    let untouched = [
        (Collector::None(NotTestWhy::Name), unnamed(false, false)),
        (Collector::None(NotTestWhy::Name), unnamed(true, false)),
        (Collector::None(NotTestWhy::Constructor), Items::default()),
        (
            Collector::None(NotTestWhy::ConstructorRefuses),
            Items::default(),
        ),
        (
            Collector::Case,
            Items {
                taken: names(&["test_total"]),
                ..Items::default()
            },
        ),
        (Collector::Plain, Items::default()),
        (Collector::MayBe, Items::default()),
        (Collector::Untold(Why::MayCollect), Items::default()),
    ];
    let off = [
        (Collector::None(NotTestWhy::SwitchedOff), Items::default()),
        (
            Collector::None(NotTestWhy::SwitchedOffByBases),
            Items::default(),
        ),
        (Collector::None(NotTestWhy::Name), unnamed(false, true)),
    ];
    for read in untouched.iter().chain(&off) {
        assert_eq!(within(read.clone(), &Around::Quiet), *read);
    }
    for why in arounds() {
        let around = Around::May(why.clone());
        for read in &untouched {
            assert_eq!(within(read.clone(), &around), *read, "{why:?}");
        }
        let why = Why::Around(why);
        for read in &off {
            assert_eq!(
                within(read.clone(), &around),
                (
                    Collector::Untold(why.clone()),
                    Items {
                        header: Some(why.clone()),
                        ..Items::default()
                    }
                ),
                "{read:?}"
            );
        }
    }
}

#[test]
fn an_import_of_a_class_switched_off_is_told_by_the_files_around() {
    let sure = known(To::Plain, |facts| facts.switch = lookup(&[F], false));
    let beside = known(To::Plain, |facts| facts.switch = lookup(&[F, S], false));
    let may = Told {
        around: Around::May(AroundWhy::Unsettled),
        ..Told::default()
    };
    let untold = || Collector::Untold(Why::Around(AroundWhy::Unsettled));
    for (local, base) in [
        ("Orders", &sure),
        ("TestOrders", &sure),
        ("Orders", &beside),
    ] {
        let (by, items) = import(local, Some(base), &Told::default());
        assert!(matches!(by, Collector::None(_)), "{local}: {base:?}");
        assert!(!items.gives(), "{local}: {base:?}");
        let (by, items) = import(local, Some(base), &may);
        assert_eq!(by, untold(), "{local}: {base:?}");
        assert!(items.gives(), "{local}: {base:?}");
    }
    // One not switched off is as it is.
    let plain = known(To::Plain, |_| {});
    assert_eq!(
        import("Orders", Some(&plain), &may),
        import("Orders", Some(&plain), &Told::default())
    );
}
