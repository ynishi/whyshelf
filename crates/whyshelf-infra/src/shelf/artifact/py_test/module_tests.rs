//! Tests of the files a module an import names may be: under the basedir and the root,
//! relative to the file that imports it, and what the files looked for make of it.

use super::*;

fn p(text: &str) -> RelPath {
    text.parse().unwrap()
}

fn module(dots: usize, names: &[&str]) -> ModuleRef {
    ModuleRef {
        dots,
        names: names.iter().map(|n| (*n).to_owned()).collect(),
    }
}

fn dir(parts: &[&str]) -> Dir {
    Dir(parts.iter().map(|part| (*part).to_owned()).collect())
}

/// What `seen` tells of each `__init__.py`: there when it is one of `there`, no file
/// otherwise.
fn packages(there: &'static [&'static str]) -> impl Fn(&RelPath) -> Option<Probe> {
    move |path: &RelPath| {
        Some(if there.contains(&path.as_str()) {
            Probe::There
        } else {
            Probe::NoFile
        })
    }
}

#[test]
fn a_module_name_maps_to_its_files_under_the_basedir_and_the_root() {
    let test = p("tests/unit/test_a.py");
    // Absolute: under the basedir, then under the root.
    assert_eq!(
        candidates(&test, &dir(&["tests"]), &module(0, &["a", "b"])),
        Ok(vec![
            p("tests/a/b.py"),
            p("tests/a/b/__init__.py"),
            p("a/b.py"),
            p("a/b/__init__.py"),
        ])
    );
    // A basedir that is the root is one root.
    assert_eq!(
        candidates(&test, &Dir::default(), &module(0, &["a"])),
        Ok(vec![p("a.py"), p("a/__init__.py")])
    );
    // Relative: from the directory of the file that imports it, a directory up for
    // each dot after the first; the package itself for no name.
    assert_eq!(
        candidates(&test, &dir(&["tests"]), &module(1, &["support"])),
        Ok(vec![
            p("tests/unit/support.py"),
            p("tests/unit/support/__init__.py")
        ])
    );
    assert_eq!(
        candidates(&test, &dir(&["tests"]), &module(2, &["support"])),
        Ok(vec![p("tests/support.py"), p("tests/support/__init__.py")])
    );
    assert_eq!(
        candidates(&test, &Dir::default(), &module(1, &[])),
        Ok(vec![p("tests/unit/__init__.py")])
    );
    assert_eq!(
        candidates(
            &p("pkg/__init__.py"),
            &Dir::default(),
            &module(1, &["cases"])
        ),
        Ok(vec![p("pkg/cases.py"), p("pkg/cases/__init__.py")])
    );
    assert_eq!(
        candidates(&test, &Dir::default(), &module(3, &["x"])),
        Ok(vec![p("x.py"), p("x/__init__.py")])
    );
    // Above the root.
    assert_eq!(
        candidates(&test, &Dir::default(), &module(4, &["x"])),
        Err(Unlocated::PastRoot)
    );

    // What the files looked for make of it.
    let files = |a: Probe, b: Probe| [(p("a.py"), a), (p("a/__init__.py"), b)];
    assert_eq!(
        located(&files(Probe::NoFile, Probe::NoFile)),
        Located::Untold(Unlocated::NotInProject)
    );
    assert_eq!(
        located(&files(Probe::There, Probe::NoFile)),
        Located::File(p("a.py"))
    );
    assert_eq!(
        located(&files(Probe::NoFile, Probe::There)),
        Located::File(p("a/__init__.py"))
    );
    assert_eq!(
        located(&files(Probe::There, Probe::There)),
        Located::Untold(Unlocated::Ambiguous)
    );
    assert_eq!(
        located(&files(Probe::There, Probe::Unread(ReadFault::Outside))),
        Located::Untold(Unlocated::Unread {
            path: p("a/__init__.py"),
            fault: ReadFault::Outside
        })
    );
    let past = WalkBound::Fetches { max: 1 };
    assert_eq!(
        located(&files(Probe::NoFile, Probe::PastBound(past))),
        Located::Untold(Unlocated::PastBound(past))
    );

    // The basedir: the first directory upward with no `__init__.py`.
    assert_eq!(
        basedir(&test, packages(&[])),
        Basedir::Found(dir(&["tests", "unit"]))
    );
    assert_eq!(
        basedir(&test, packages(&["tests/unit/__init__.py"])),
        Basedir::Found(dir(&["tests"]))
    );
    assert_eq!(
        basedir(
            &test,
            packages(&["tests/unit/__init__.py", "tests/__init__.py"])
        ),
        Basedir::Found(Dir::default())
    );
    assert_eq!(
        basedir(&p("test_a.py"), |_| None),
        Basedir::Found(Dir::default())
    );
    assert_eq!(
        basedir(&test, |_| None),
        Basedir::Ask(p("tests/unit/__init__.py"))
    );
    assert_eq!(
        basedir(&test, |_| Some(Probe::PastBound(past))),
        Basedir::Untold(Unlocated::PastBound(past))
    );

    assert_eq!(kind(&p("pkg/__init__.py")), ModuleKind::Package);
    assert_eq!(kind(&p("__init__.py")), ModuleKind::Package);
    assert_eq!(kind(&p("pkg/cases.py")), ModuleKind::Module);
}
