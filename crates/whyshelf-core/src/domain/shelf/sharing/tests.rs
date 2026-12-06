//! Tests of the judgement of what the version control leaves out: readings an adapter
//! could give, made by hand.

use std::num::NonZeroU32;

use crate::domain::location::RelPath;
use crate::domain::nonempty::NonBlank;

use super::*;

fn path(text: &str) -> RelPath {
    text.parse().unwrap()
}

fn rule(file: &str, line: u32, pattern: &str) -> IgnoreRule {
    IgnoreRule::new(
        NonBlank::new(file).unwrap(),
        NonZeroU32::new(line).unwrap(),
        NonBlank::new(pattern).unwrap(),
    )
}

fn declaration() -> Asked {
    Asked::Declaration(path(".whyshelf/books.toml"))
}

fn new_records() -> Asked {
    Asked::NewRecords(path(".whyshelf/ledger"))
}

fn record(name: &str) -> Asked {
    Asked::Record(path(&format!(".whyshelf/ledger/{name}.json")))
}

fn kept(asked: Asked) -> PathReading {
    PathReading {
        asked,
        found: PathFound::Kept,
    }
}

fn ignored(asked: Asked, by: &IgnoreRule, reached: Reached) -> PathReading {
    PathReading {
        asked,
        found: PathFound::LeftOut(LeftOut::Ignored {
            rule: by.clone(),
            reached,
        }),
    }
}

fn beyond(asked: Asked, link: &str, leads: LinkLeads) -> PathReading {
    PathReading {
        asked,
        found: PathFound::LeftOut(LeftOut::BeyondLink {
            link: path(link),
            leads,
        }),
    }
}

fn check(readings: Vec<PathReading>) -> SharingCheck {
    SharingCheck::of(SharingReading::Read(readings))
}

#[test]
fn unasked_is_clean_and_says_why() {
    for why in [Unasked::NotARepository, Unasked::NoVersionControl] {
        let check = SharingCheck::of(SharingReading::Unasked(why));
        assert!(check.is_clean());
        assert!(check.unshared().is_empty());
        assert_eq!(check, SharingCheck::Unasked(why));
    }
}

#[test]
fn a_reading_with_every_path_kept_is_clean() {
    let check = check(vec![
        kept(declaration()),
        kept(new_records()),
        kept(record("a")),
    ]);
    assert!(check.is_clean());
    assert_eq!(check, SharingCheck::Asked(Vec::new()));
}

#[test]
fn an_ignored_declaration_is_one_unshared_naming_path_and_rule() {
    let whyshelf = rule(".gitignore", 1, ".whyshelf/");
    let check = check(vec![
        ignored(declaration(), &whyshelf, Reached::Itself),
        kept(new_records()),
    ]);
    assert!(!check.is_clean());
    let [one] = check.unshared() else {
        panic!("{check:?}");
    };
    assert_eq!(one.part(), SharedPart::Declaration);
    assert_eq!(one.reason(), &Reason::Rule(whyshelf));
    let asked: Vec<_> = one.asked().iter().cloned().collect();
    assert_eq!(asked, [(declaration(), Reached::Itself)]);
}

#[test]
fn new_records_and_records_left_out_by_one_rule_are_one_unshared_with_every_ask_in_order() {
    let whyshelf = rule(".gitignore", 1, ".whyshelf/");
    let check = check(vec![
        ignored(new_records(), &whyshelf, Reached::Itself),
        ignored(record("b"), &whyshelf, Reached::Itself),
        ignored(record("a"), &whyshelf, Reached::Itself),
    ]);
    let [one] = check.unshared() else {
        panic!("{check:?}");
    };
    assert_eq!(one.part(), SharedPart::Ledger);
    let asked: Vec<Asked> = one.asked().iter().map(|(a, _)| a.clone()).collect();
    assert_eq!(asked, [new_records(), record("b"), record("a")]);
    assert_eq!(one.records(), 2);
    assert!(one.new_records());
}

#[test]
fn the_count_of_records_and_whether_new_records_are_left_out_come_from_the_asks() {
    let whyshelf = rule(".gitignore", 1, ".whyshelf/");
    let sentence = |readings: Vec<PathReading>| {
        let check = check(readings);
        let [one] = check.unshared() else {
            panic!("{check:?}");
        };
        (one.records(), one.new_records(), one.to_string())
    };

    // The place of new records alone.
    let (records, new, text) = sentence(vec![ignored(new_records(), &whyshelf, Reached::Itself)]);
    assert_eq!((records, new), (0, true));
    assert!(
        text.starts_with("the ledger .whyshelf/ledger is left out of version control by the rule `.whyshelf/` (.gitignore line 1): a record judge writes there is not committed, so a clone"),
        "{text}"
    );
    assert!(!text.contains("already"), "{text}");

    // Records alone: a rule on some records, not on the place of new ones.
    let some = rule(".gitignore", 4, "*-old.json");
    let (records, new, text) = sentence(vec![
        kept(new_records()),
        ignored(record("a-old"), &some, Reached::Itself),
        ignored(record("b-old"), &some, Reached::Itself),
    ]);
    assert_eq!((records, new), (2, false));
    assert!(
        text.starts_with("2 records of the ledger, the first .whyshelf/ledger/a-old.json, are left out of version control by the rule `*-old.json` (.gitignore line 4)"),
        "{text}"
    );
    let (_, _, one) = sentence(vec![ignored(record("a-old"), &some, Reached::Itself)]);
    assert!(
        one.starts_with("the record .whyshelf/ledger/a-old.json of the ledger is left out"),
        "{one}"
    );

    // Both.
    let (records, new, text) = sentence(vec![
        ignored(new_records(), &whyshelf, Reached::Itself),
        ignored(record("a"), &whyshelf, Reached::Itself),
        ignored(record("b"), &whyshelf, Reached::Itself),
        ignored(record("c"), &whyshelf, Reached::Itself),
    ]);
    assert_eq!((records, new), (3, true));
    assert!(
        text.contains(
            "a record judge writes there is not committed, and 3 records there are left out already"
        ),
        "{text}"
    );
}

#[test]
fn two_rules_on_one_part_are_two_unshared() {
    let first = rule(".gitignore", 1, ".whyshelf/ledger/");
    let second = rule(".git/info/exclude", 2, "*.json");
    let check = check(vec![
        ignored(new_records(), &first, Reached::Itself),
        ignored(record("a"), &second, Reached::Itself),
        ignored(record("b"), &first, Reached::Itself),
    ]);
    let reasons: Vec<&Reason> = check.unshared().iter().map(Unshared::reason).collect();
    assert_eq!(reasons, [&Reason::Rule(first), &Reason::Rule(second)]);
    assert_eq!(check.unshared()[0].asked().len(), 2);
    assert_eq!(check.unshared()[1].asked().len(), 1);
}

#[test]
fn a_link_out_of_the_tree_is_its_own_unshared_apart_from_a_rule() {
    let whyshelf = rule(".gitignore", 1, ".whyshelf/");
    let check = check(vec![
        beyond(declaration(), ".whyshelf", LinkLeads::Outside),
        beyond(new_records(), ".whyshelf/ledger", LinkLeads::Nowhere),
        ignored(record("a"), &whyshelf, Reached::Itself),
    ]);
    let reasons: Vec<&Reason> = check.unshared().iter().map(Unshared::reason).collect();
    assert_eq!(
        reasons,
        [
            &Reason::Link {
                link: path(".whyshelf"),
                leads: LinkLeads::Outside
            },
            &Reason::Link {
                link: path(".whyshelf/ledger"),
                leads: LinkLeads::Nowhere
            },
            &Reason::Rule(whyshelf),
        ]
    );
    // A link carries no place a rule reached.
    assert_eq!(check.unshared()[0].asked().first().1, Reached::Itself);
    assert!(
        check.unshared()[0]
            .to_string()
            .starts_with("the declaration .whyshelf/books.toml is behind the symbolic link .whyshelf, which leads out of the project")
    );
    assert!(
        check.unshared()[1]
            .to_string()
            .starts_with("the ledger .whyshelf/ledger is behind the symbolic link .whyshelf/ledger, which leads nowhere a clone can follow")
    );
}

#[test]
fn the_reached_the_adapter_gave_is_carried_as_it_is() {
    let conf = rule(".gitignore", 3, "conf/");
    let check = check(vec![
        ignored(
            declaration(),
            &conf,
            Reached::At(path("conf/ws/books.toml")),
        ),
        // The same text as the path asked, given as `At`: carried as `At`, not compared.
        ignored(new_records(), &conf, Reached::At(path(".whyshelf/ledger"))),
        ignored(record("a"), &conf, Reached::Itself),
    ]);
    let reached: Vec<Reached> = check
        .unshared()
        .iter()
        .flat_map(|u| u.asked().iter().map(|(_, r)| r.clone()).collect::<Vec<_>>())
        .collect();
    assert_eq!(
        reached,
        [
            Reached::At(path("conf/ws/books.toml")),
            Reached::At(path(".whyshelf/ledger")),
            Reached::Itself,
        ]
    );
    assert!(
        check.unshared()[0].to_string().starts_with(
            "the declaration .whyshelf/books.toml (through a link, at conf/ws/books.toml) is left out of version control by the rule `conf/` (.gitignore line 3)"
        ),
        "{}",
        check.unshared()[0]
    );
}

#[test]
fn outside_and_nowhere_links_have_their_own_sentences() {
    let told = |leads| {
        let check = check(vec![beyond(declaration(), ".whyshelf", leads)]);
        check.unshared()[0].to_string()
    };
    let outside = told(LinkLeads::Outside);
    let nowhere = told(LinkLeads::Nowhere);
    assert!(
        outside.contains("which leads out of the project:"),
        "{outside}"
    );
    assert!(
        nowhere.contains("which leads nowhere a clone can follow (broken, a loop or too long a chain, or a part that is no directory):"),
        "{nowhere}"
    );
    for text in [&outside, &nowhere] {
        assert!(
            text.ends_with("put the directory in place of the link, or point the link inside the project and commit what it points to"),
            "{text}"
        );
    }
}

#[test]
fn the_declaration_comes_before_the_ledger() {
    let whyshelf = rule(".gitignore", 1, ".whyshelf/");
    // Read with the ledger first.
    let check = check(vec![
        ignored(new_records(), &whyshelf, Reached::Itself),
        ignored(declaration(), &whyshelf, Reached::Itself),
    ]);
    let parts: Vec<SharedPart> = check.unshared().iter().map(Unshared::part).collect();
    assert_eq!(parts, [SharedPart::Declaration, SharedPart::Ledger]);
    assert_eq!(parts, SharedPart::GATE[..2]);
}

#[test]
fn an_ignored_map_of_committers_is_one_unshared_after_the_declaration_and_the_ledger() {
    let toml = rule(".gitignore", 2, "*.toml");
    let whyshelf = rule(".gitignore", 1, ".whyshelf/ledger/");
    let commits = Asked::Commits(path(".whyshelf/commits.toml"));
    // Read with the map first.
    let check = check(vec![
        ignored(commits.clone(), &toml, Reached::Itself),
        ignored(new_records(), &whyshelf, Reached::Itself),
        ignored(declaration(), &toml, Reached::Itself),
    ]);
    let parts: Vec<SharedPart> = check.unshared().iter().map(Unshared::part).collect();
    assert_eq!(parts, SharedPart::GATE);
    let one = &check.unshared()[2];
    assert_eq!(one.part(), SharedPart::Commits);
    assert_eq!(one.reason(), &Reason::Rule(toml));
    let asked: Vec<_> = one.asked().iter().cloned().collect();
    assert_eq!(asked, [(commits.clone(), Reached::Itself)]);
    assert_eq!(commits.part(), SharedPart::Commits);
    assert_eq!(commits.path(), &path(".whyshelf/commits.toml"));
    assert_eq!(
        one.to_string(),
        "the map of committers .whyshelf/commits.toml is left out of version control by the rule `*.toml` (.gitignore line 2), so a clone has no rule of who commits under which name and its gate asks nothing of who wrote a record: change the rule so that it leaves the file in, and commit the file"
    );
}

#[test]
fn the_part_is_read_from_the_ask() {
    assert_eq!(declaration().part(), SharedPart::Declaration);
    assert_eq!(new_records().part(), SharedPart::Ledger);
    assert_eq!(record("a").part(), SharedPart::Ledger);
    assert_eq!(new_records().path(), &path(".whyshelf/ledger"));
}

#[test]
fn the_sentence_names_the_path_the_rule_its_file_and_line_and_the_mend() {
    let whyshelf = rule(".gitignore", 1, ".whyshelf/");
    let check = check(vec![
        ignored(declaration(), &whyshelf, Reached::Itself),
        ignored(new_records(), &whyshelf, Reached::Itself),
    ]);
    let texts: Vec<String> = check.unshared().iter().map(ToString::to_string).collect();
    assert_eq!(
        texts[0],
        "the declaration .whyshelf/books.toml is left out of version control by the rule `.whyshelf/` (.gitignore line 1), so a clone has no declaration: change the rule so that it leaves the file in, and commit the file"
    );
    assert_eq!(
        texts[1],
        "the ledger .whyshelf/ledger is left out of version control by the rule `.whyshelf/` (.gitignore line 1): a record judge writes there is not committed, so a clone has none of the decisions this tree reads; change the rule so that it leaves the ledger in, and commit its records"
    );
    for text in &texts {
        assert!(!text.contains("add -f"), "{text}");
        assert!(!text.contains("--force"), "{text}");
    }
}
