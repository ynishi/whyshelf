//! What the adapters share in answering a move of a prefix
//! ([`NamePrefixes`](whyshelf_core::app::shelf::NamePrefixes)): a name built under the
//! new prefix as a name of the space, and the one shape the two spaces of tests
//! (`rust-test`, `js-test`, `py-test`) answer in, each by its own grammar. It also
//! holds the one way a name is split into its parts (`::`) and each part is written
//! and read (`\:` and `\\`), for the spaces whose names are a file and the parts of a
//! path in it.

use std::collections::BTreeSet;

use whyshelf_core::domain::error::ValueError;
use whyshelf_core::domain::nonempty::NonBlank;
use whyshelf_core::domain::shelf::artifact::{
    ArtifactName, PrefixMove, Renamed, SpacePrefixes, SpaceRenamed,
};

/// Why a part of a name, between the `::` that no `\` escapes, does not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum EscapeProblem {
    /// The part is empty.
    Empty,
    /// The part holds a `\` that is followed by neither `:` nor `\` (or by nothing),
    /// with the `\` and the character after it as written.
    BadEscape(String),
}

/// The parts of a name between the `::` that no `\` escapes, as written: the one place
/// a name is split into its parts, for the spaces whose names are `<file>::<part>…`.
pub(super) fn split_parts(text: &str) -> Vec<&str> {
    let b = text.as_bytes();
    let mut parts = Vec::new();
    let mut from = 0;
    let mut i = 0;
    // Only ASCII bytes are compared, and a part is cut only at a `:`, so every cut
    // is at a character's boundary, even after an escape of a wider character.
    while i < b.len() {
        if b[i] == b'\\' {
            i += 2;
        } else if b[i] == b':' && b.get(i + 1) == Some(&b':') {
            parts.push(&text[from..i]);
            i += 2;
            from = i;
        } else {
            i += 1;
        }
    }
    parts.push(&text[from.min(text.len())..]);
    parts
}

/// A part of a name as written, its escapes read: `\:` is `:` and `\\` is `\`, and a
/// part is not empty. The one place the escapes of a part are read.
pub(super) fn unescape_part(raw: &str) -> Result<String, EscapeProblem> {
    if raw.is_empty() {
        return Err(EscapeProblem::Empty);
    }
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some(':') => out.push(':'),
            Some('\\') => out.push('\\'),
            Some(other) => return Err(EscapeProblem::BadEscape(format!("\\{other}"))),
            None => return Err(EscapeProblem::BadEscape("\\".to_owned())),
        }
    }
    Ok(out)
}

/// A part as a name writes it: every `\` and every `:` escaped, so that
/// [`unescape_part`] reads it back and [`split_parts`] never cuts inside it. The one
/// place a part is written; the inverse of [`unescape_part`].
pub(super) fn escape_part(part: &str) -> String {
    let mut out = String::with_capacity(part.len());
    for c in part.chars() {
        if c == '\\' || c == ':' {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The name an adapter built under the new prefix, as the text of a name of its
/// space: [`Renamed::Under`] when it is one (the checks every name has: not empty, at
/// most [`NAME_MAX`](whyshelf_core::domain::shelf::artifact::NAME_MAX) bytes, no
/// control character), else [`Renamed::Unbuildable`] with why.
pub(super) fn built(text: &str) -> Result<Renamed, ValueError> {
    Ok(match ArtifactName::new(text) {
        Ok(name) => Renamed::Under(name),
        Err(problem) => Renamed::Unbuildable(NonBlank::new(format!(
            "the name built under the new prefix is no name: {problem}"
        ))?),
    })
}

/// A name under the prefix of which the adapter can build no name under the new one,
/// with why.
pub(super) fn unbuildable(why: String) -> Result<Renamed, ValueError> {
    Ok(Renamed::Unbuildable(NonBlank::new(why)?))
}

/// One part of a name of a space of tests (a segment, a title) as it was written, with
/// the value the grammar of the space reads it as. A prefix is compared on the values
/// (`r#type` and `type` are the one segment) and a name is built of the texts, so that
/// a part keeps the spelling it was written in: the one a person typed in `to`, and the
/// one a name already has after `from`. The boundaries are the ones the adapter's own
/// parse found; no text is searched for one.
#[derive(Debug, Clone)]
pub(super) struct Spelled<V> {
    pub(super) value: V,
    pub(super) text: String,
}

impl<V> Spelled<V> {
    /// The part `text` writes, which reads as `value`.
    pub(super) fn new(value: V, text: &str) -> Self {
        Self {
            value,
            text: text.to_owned(),
        }
    }
}

/// The parts of `items` after `prefix`, when `items` start with all of the prefix's
/// parts, compared on the values (not on how each is written).
pub(super) fn after<'a, 'p, V: PartialEq + 'p>(
    items: &'a [Spelled<V>],
    prefix: impl IntoIterator<Item = &'p Spelled<V>>,
) -> Option<&'a [Spelled<V>]> {
    let mut taken = 0;
    for part in prefix {
        if items.get(taken)?.value != part.value {
            return None;
        }
        taken += 1;
    }
    Some(&items[taken..])
}

/// What a name of a space of tests under a prefix comes to under the other: the same
/// test there, a `to` that is no prefix of the space (why), or one of the other form
/// than `from`.
pub(super) enum Rename {
    /// The text of the name, built of the parts as written, and the parts it is to be
    /// read back as (the file's path, then each segment or title as written): a name
    /// that reads as other parts is none of the test.
    Built {
        text: String,
        parts: Vec<String>,
    },
    NoPrefix(String),
    OtherForm,
}

/// What an adapter of a space of tests (`rust-test`, `js-test`) says of a move of a
/// prefix, for the `names` of its space asked about: the one shape both answer in,
/// each by its own grammar. `parse_prefix` reads a prefix of the space (one that
/// cannot be read as `from` is no prefix of the space's names), `rename` says what one
/// name comes to under `to` (none when it is not under `from`, or is no name), and
/// `read_back` reads a name built back by the grammar of the space, into the parts it
/// reads as (one it refuses, or that reads as other parts than were joined, is
/// unbuildable). `forms` names the two forms of a prefix, for a `to` of the other one.
pub(super) fn renamed_tests<P, E: std::fmt::Display>(
    names: &BTreeSet<ArtifactName>,
    of: &PrefixMove,
    forms: &str,
    parse_prefix: impl Fn(&str) -> Result<P, E>,
    rename: impl Fn(&P, &str, &Result<P, E>) -> Option<Rename>,
    read_back: impl Fn(&str) -> Result<Vec<String>, E>,
) -> Result<(SpacePrefixes, SpaceRenamed), ValueError> {
    let from = match parse_prefix(of.from().as_str()) {
        Ok(from) => from,
        Err(why) => {
            let why = NonBlank::new(format!(
                "`{}` is no prefix of a test name: {why}",
                of.from()
            ))?;
            return Ok((SpacePrefixes::NotUnder(why), SpaceRenamed::new()));
        }
    };
    let to = parse_prefix(of.to().as_str());
    let mut answers = SpaceRenamed::new();
    for name in names {
        let answer = match rename(&from, name.as_str(), &to) {
            None => Renamed::Outside,
            Some(Rename::OtherForm) => unbuildable(format!(
                "the new prefix `{}` is of another form than `{}` ({forms})",
                of.to(),
                of.from()
            ))?,
            Some(Rename::NoPrefix(why)) => {
                unbuildable(format!("`{}` is no prefix of a test name: {why}", of.to()))?
            }
            Some(Rename::Built { text, parts }) => match read_back(&text) {
                Ok(read) if read == parts => built(&text)?,
                Ok(_) => unbuildable(
                    "the name built under the new prefix reads as other parts than the ones \
                     joined (the new prefix does not end where a part of a name ends)"
                        .to_owned(),
                )?,
                Err(why) => unbuildable(format!(
                    "the name built under the new prefix is no test name: {why}"
                ))?,
            },
        };
        answers.insert(name.clone(), answer);
    }
    Ok((SpacePrefixes::Answered, answers))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_split_at_the_colons_no_backslash_escapes() {
        assert_eq!(split_parts("a.md"), ["a.md"]);
        assert_eq!(split_parts("a.md::b::c"), ["a.md", "b", "c"]);
        // An escaped colon is inside a part, and so is an escaped backslash before one.
        assert_eq!(split_parts(r"a.md::b\:\:c"), ["a.md", r"b\:\:c"]);
        assert_eq!(split_parts(r"a.md::b\\::c"), ["a.md", r"b\\", "c"]);
        // A single colon cuts nothing, and an empty part is a part.
        assert_eq!(split_parts("a.md::b:c"), ["a.md", "b:c"]);
        assert_eq!(split_parts("a.md::::b"), ["a.md", "", "b"]);
        assert_eq!(split_parts(""), [""]);
        // A wider character after a backslash is cut whole.
        assert_eq!(split_parts("a.md::\\é::b"), ["a.md", "\\é", "b"]);
    }

    #[test]
    fn a_part_is_read_with_its_escapes_and_is_not_empty() {
        assert_eq!(unescape_part("plain").as_deref(), Ok("plain"));
        assert_eq!(unescape_part(r"a\:b\\c").as_deref(), Ok(r"a:b\c"));
        assert_eq!(unescape_part("a:b").as_deref(), Ok("a:b"));
        assert_eq!(unescape_part(""), Err(EscapeProblem::Empty));
        assert_eq!(
            unescape_part(r"a\[b"),
            Err(EscapeProblem::BadEscape(r"\[".to_owned()))
        );
        assert_eq!(
            unescape_part("a\\"),
            Err(EscapeProblem::BadEscape("\\".to_owned()))
        );
    }

    #[test]
    fn a_part_written_is_read_back_and_never_cut() {
        for part in ["plain", "a:b", "a::b", r"a\b", r"\:", ":::", "é: ü", "x\\"] {
            let written = escape_part(part);
            assert_eq!(
                unescape_part(&written).as_deref(),
                Ok(part),
                "{part:?} written as {written:?}"
            );
            assert_eq!(
                split_parts(&format!("f::{written}::g")),
                ["f", written.as_str(), "g"],
                "{part:?}"
            );
        }
        assert_eq!(escape_part(r"a:b\c"), r"a\:b\\c");
    }
}
