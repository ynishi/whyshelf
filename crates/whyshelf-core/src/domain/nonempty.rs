//! Values that cannot be empty: a list with at least one element, a text with
//! at least one visible character.
//!
//! A rule such as "a refused document has at least one problem" is held by a
//! type, not by a check somebody must remember to call.

use std::collections::BTreeSet;
use std::fmt;
use std::ops::RangeInclusive;

use super::error::ValueError;

/// A list with at least one element.
///
/// Why: a refused document has at least one problem, and a stale judgement at
/// least one cause. With this type the empty case is impossible to represent.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NonEmptyVec<T> {
    head: T,
    tail: Vec<T>,
}

impl<T> NonEmptyVec<T> {
    /// A list of one element followed by more.
    pub fn new(head: T, tail: Vec<T>) -> Self {
        Self { head, tail }
    }

    /// A list from a vector, refused when the vector is empty.
    pub fn from_vec(items: Vec<T>) -> Result<Self, ValueError> {
        let mut iter = items.into_iter();
        let head = iter.next().ok_or(ValueError::EmptyList)?;
        Ok(Self {
            head,
            tail: iter.collect(),
        })
    }

    /// The first element.
    pub fn first(&self) -> &T {
        &self.head
    }

    /// The number of elements; at least 1.
    pub fn len(&self) -> usize {
        1 + self.tail.len()
    }

    /// Always `false`; present so the type reads like a collection.
    pub fn is_empty(&self) -> bool {
        false
    }

    /// The elements in order.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        std::iter::once(&self.head).chain(self.tail.iter())
    }

    /// The elements as a vector.
    pub fn into_vec(self) -> Vec<T> {
        let mut out = Vec::with_capacity(1 + self.tail.len());
        out.push(self.head);
        out.extend(self.tail);
        out
    }

    /// The list with `item` after the last element.
    pub fn push(&mut self, item: T) {
        self.tail.push(item);
    }

    /// The list with `more` after the last element.
    #[must_use]
    pub fn extended(mut self, more: impl IntoIterator<Item = T>) -> Self {
        self.tail.extend(more);
        self
    }

    /// Each element turned into another, in order: still at least one.
    pub fn map<U>(&self, mut f: impl FnMut(&T) -> U) -> NonEmptyVec<U> {
        NonEmptyVec {
            head: f(&self.head),
            tail: self.tail.iter().map(f).collect(),
        }
    }

    /// The elements of every list `f` gives, one after the other, in order: each
    /// list has at least one element, so the whole has.
    pub fn flat_map<'a, U: Clone + 'a>(
        &'a self,
        mut f: impl FnMut(&'a T) -> &'a NonEmptyVec<U>,
    ) -> NonEmptyVec<U> {
        let first = f(&self.head);
        let mut tail = first.tail.clone();
        for item in &self.tail {
            tail.extend(f(item).iter().cloned());
        }
        NonEmptyVec {
            head: first.head.clone(),
            tail,
        }
    }
}

/// A set with at least one element.
///
/// Why: a set of things that is only worth naming while it is not empty says
/// nothing when it is. Like [`NonEmptyVec`], the empty
/// case cannot be represented; unlike it, each element is held once, in its own
/// order.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NonEmptySet<T: Ord>(BTreeSet<T>);

impl<T: Ord> NonEmptySet<T> {
    /// A set of one element and more: each element is held once, so a `first` that
    /// `rest` repeats is one element.
    ///
    /// Why: a caller that gathers elements one at a time knows the first one before
    /// it knows the rest, and can make the set without a check that cannot fail
    /// ([`NonEmptySet::from_set`] is for a set that may be empty).
    pub fn new(first: T, rest: impl IntoIterator<Item = T>) -> Self {
        let mut items = BTreeSet::new();
        items.insert(first);
        items.extend(rest);
        Self(items)
    }

    /// Add `item`, which the set holds once; a set never becomes empty by it.
    pub fn insert(&mut self, item: T) {
        self.0.insert(item);
    }

    /// A set from the elements given, refused when there are none.
    pub fn from_set(items: BTreeSet<T>) -> Result<Self, ValueError> {
        if items.is_empty() {
            Err(ValueError::EmptyList)
        } else {
            Ok(Self(items))
        }
    }

    /// The number of elements; at least 1.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Always `false`; present so the type reads like a collection.
    pub fn is_empty(&self) -> bool {
        false
    }

    /// The elements, smallest first.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.0.iter()
    }

    /// Whether `item` is in the set.
    pub fn contains(&self, item: &T) -> bool {
        self.0.contains(item)
    }

    /// The elements as a plain set.
    pub fn as_set(&self) -> &BTreeSet<T> {
        &self.0
    }
}

/// A list with at least two elements.
///
/// Why: a choice between alternatives is only a choice when there are two; one
/// alternative is the step itself. The type says so, so a view never has to print
/// "choose one of: a".
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TwoOrMore<T> {
    first: T,
    second: T,
    rest: Vec<T>,
}

impl<T> TwoOrMore<T> {
    /// A list of two elements followed by more.
    pub fn new(first: T, second: T, rest: Vec<T>) -> Self {
        Self {
            first,
            second,
            rest,
        }
    }

    /// The number of elements; at least 2.
    pub fn len(&self) -> usize {
        2 + self.rest.len()
    }

    /// Always `false`; present so the type reads like a collection.
    pub fn is_empty(&self) -> bool {
        false
    }

    /// The elements in order.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        [&self.first, &self.second]
            .into_iter()
            .chain(self.rest.iter())
    }

    /// The elements as a vector.
    pub fn into_vec(self) -> Vec<T> {
        let mut out = Vec::with_capacity(2 + self.rest.len());
        out.push(self.first);
        out.push(self.second);
        out.extend(self.rest);
        out
    }
}

/// Two or more are at least one: the same items, in the same order.
impl<T> From<TwoOrMore<T>> for NonEmptyVec<T> {
    fn from(two: TwoOrMore<T>) -> Self {
        let TwoOrMore {
            first,
            second,
            rest,
        } = two;
        let mut tail = Vec::with_capacity(1 + rest.len());
        tail.push(second);
        tail.extend(rest);
        Self::new(first, tail)
    }
}

/// How many items there were, with the items kept: none, one, or two or more.
///
/// Why: a lookup that finds nothing, one thing or several answers three different
/// questions, and the several are a [`TwoOrMore`], which cannot hold fewer. One
/// reader of "how many" (`Count::of`) serves every such lookup, so none of them
/// counts by hand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Count<T> {
    /// There were none.
    None,
    /// There was exactly one.
    One(T),
    /// There were two or more.
    Many(TwoOrMore<T>),
}

impl<T> Count<T> {
    /// The count of what `items` yields, in the order it yields them.
    pub fn of(items: impl IntoIterator<Item = T>) -> Self {
        let mut iter = items.into_iter();
        match (iter.next(), iter.next()) {
            (None, _) => Self::None,
            (Some(only), None) => Self::One(only),
            (Some(first), Some(second)) => {
                Self::Many(TwoOrMore::new(first, second, iter.collect()))
            }
        }
    }
}

/// The characters that say nothing: the white space of Unicode (the `White_Space`
/// property, the set `char::is_whitespace` reads), each once.
///
/// The one list of them: a text that is only these is blank ([`NonBlank`]), and an
/// opaque value or a line prefix holds none.
pub const WHITE_SPACE: [char; 25] = [
    '\u{9}', '\u{a}', '\u{b}', '\u{c}', '\u{d}', ' ', '\u{85}', '\u{a0}', '\u{1680}', '\u{2000}',
    '\u{2001}', '\u{2002}', '\u{2003}', '\u{2004}', '\u{2005}', '\u{2006}', '\u{2007}', '\u{2008}',
    '\u{2009}', '\u{200a}', '\u{2028}', '\u{2029}', '\u{202f}', '\u{205f}', '\u{3000}',
];

/// The characters that break a line of text: the two a [`OneLine`] refuses.
pub const LINE_BREAKS: [char; 2] = ['\n', '\r'];

/// The control characters (the `Cc` category, the set `char::is_control` reads), as the
/// two ranges that hold them.
pub const CONTROL: [RangeInclusive<char>; 2] = ['\u{0}'..='\u{1f}', '\u{7f}'..='\u{9f}'];

/// A free text that has at least one non-white-space character.
///
/// Used for explanatory texts (a reason, a summary), where any wording is allowed but silence is not. The text is kept
/// as given, including inner line breaks.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NonBlank(String);

impl NonBlank {
    /// A text, refused when it is empty or only white space.
    pub fn new(text: impl Into<String>) -> Result<Self, ValueError> {
        let text = text.into();
        if Self::is_blank(&text) {
            Err(ValueError::BlankText)
        } else {
            Ok(Self(text))
        }
    }

    /// Whether a text is empty or only white space: what [`NonBlank::new`] refuses,
    /// told without taking the text.
    pub fn is_blank(text: &str) -> bool {
        text.chars().all(|c| WHITE_SPACE.contains(&c))
    }

    /// The text.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The text, owned.
    pub fn into_string(self) -> String {
        self.0
    }
}

impl fmt::Display for NonBlank {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// How the command line reads a reason: the text as given, refused as
/// [`NonBlank::new`] refuses it.
impl std::str::FromStr for NonBlank {
    type Err = ValueError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::new(text)
    }
}

/// A set of texts is looked up by a `&str`: the order is the text's own.
impl std::borrow::Borrow<str> for NonBlank {
    fn borrow(&self) -> &str {
        &self.0
    }
}

/// A text written in the program, held to the rule of [`NonBlank`] when it is made:
/// made in a `const` item, a literal that says nothing fails the build, so the
/// [`NonBlank`] made of it needs no check at run time and no error.
///
/// The rule it holds is the stricter one a `const` can run: some ASCII character
/// that is neither white space nor a control character, which a text that is blank
/// never has.
///
/// ```
/// use whyshelf_core::domain::nonempty::{NonBlank, TextLiteral};
/// const WHY: TextLiteral = TextLiteral::new("no adapter offers the space");
/// assert_eq!(NonBlank::from(WHY).as_str(), "no adapter offers the space");
/// ```
///
/// ```compile_fail
/// use whyshelf_core::domain::nonempty::TextLiteral;
/// const BLANK: TextLiteral = TextLiteral::new("   ");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextLiteral(&'static str);

impl TextLiteral {
    /// The literal, held to the rule above. Made in a `const` item, as it is meant to
    /// be, a literal that breaks it fails the build; outside one it would stop the
    /// program.
    pub const fn new(text: &'static str) -> Self {
        let bytes = text.as_bytes();
        let mut i = 0;
        let mut says_something = false;
        while i < bytes.len() {
            says_something = says_something || (bytes[i] > b' ' && bytes[i] < 0x7F);
            i += 1;
        }
        assert!(says_something, "a text literal says something");
        Self(text)
    }
}

impl From<TextLiteral> for NonBlank {
    fn from(literal: TextLiteral) -> Self {
        Self(literal.0.to_owned())
    }
}

/// A text of one line: not empty or only white space (as [`NonBlank`]), and with no
/// line break (`\n` or `\r`).
///
/// What a field declared `line` holds. The text is kept as given, so a value that
/// begins or ends with spaces keeps them; only a line break, which a `|` block of
/// YAML leaves at its end, is refused.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OneLine(String);

impl OneLine {
    /// A text, refused when it is empty or only white space
    /// ([`ValueError::BlankText`]) or has a line break ([`ValueError::LineBreak`]).
    /// The one place a text is read as one line.
    pub fn new(text: impl Into<String>) -> Result<Self, ValueError> {
        let text = text.into();
        if NonBlank::is_blank(&text) {
            Err(ValueError::BlankText)
        } else if text.contains(LINE_BREAKS) {
            Err(ValueError::LineBreak)
        } else {
            Ok(Self(text))
        }
    }

    /// The text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for OneLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_vec_is_refused() {
        assert_eq!(
            NonEmptyVec::<u8>::from_vec(vec![]),
            Err(ValueError::EmptyList)
        );
    }

    #[test]
    fn order_and_length_are_kept() {
        let v = NonEmptyVec::from_vec(vec![3, 1, 2]).unwrap();
        assert_eq!(v.len(), 3);
        assert!(!v.is_empty());
        assert_eq!(*v.first(), 3);
        assert_eq!(v.iter().copied().collect::<Vec<_>>(), vec![3, 1, 2]);
        assert_eq!(v.into_vec(), vec![3, 1, 2]);
    }

    #[test]
    fn an_empty_set_is_refused_and_the_elements_are_kept_once_in_order() {
        assert_eq!(
            NonEmptySet::<u8>::from_set(BTreeSet::new()),
            Err(ValueError::EmptyList)
        );
        let set = NonEmptySet::from_set(BTreeSet::from([3, 1, 3, 2])).unwrap();
        assert_eq!(set.len(), 3);
        assert!(!set.is_empty());
        assert!(set.contains(&2) && !set.contains(&9));
        assert_eq!(set.iter().copied().collect::<Vec<_>>(), vec![1, 2, 3]);
    }

    #[test]
    fn a_set_made_of_a_first_and_the_rest_holds_a_repeated_element_once_in_order() {
        let one = NonEmptySet::new(5, []);
        assert_eq!(one.len(), 1);
        assert_eq!(one.iter().copied().collect::<Vec<_>>(), vec![5]);
        let set = NonEmptySet::new(3, [1, 3, 2, 1]);
        assert_eq!(set.len(), 3);
        assert_eq!(set.iter().copied().collect::<Vec<_>>(), vec![1, 2, 3]);
        assert_eq!(
            set,
            NonEmptySet::from_set(BTreeSet::from([1, 2, 3])).unwrap()
        );
    }

    #[test]
    fn two_or_more_keeps_the_order_and_has_no_shorter_form() {
        let two = TwoOrMore::new('a', 'b', vec![]);
        assert_eq!(two.len(), 2);
        assert!(!two.is_empty());
        assert_eq!(two.iter().copied().collect::<String>(), "ab");
        let three = TwoOrMore::new('a', 'b', vec!['c']);
        assert_eq!(three.len(), 3);
        assert_eq!(three.into_vec(), vec!['a', 'b', 'c']);
    }

    #[test]
    fn a_list_can_be_extended_mapped_and_flattened_and_stays_in_order() {
        let mut v = NonEmptyVec::new(1, vec![2]);
        v.push(3);
        let v = v.extended([4, 5]);
        assert_eq!(v.iter().copied().collect::<Vec<_>>(), vec![1, 2, 3, 4, 5]);
        let doubled = v.map(|n| n * 2);
        assert_eq!(doubled.into_vec(), vec![2, 4, 6, 8, 10]);
        let lists = NonEmptyVec::new(
            NonEmptyVec::new('a', vec!['b']),
            vec![NonEmptyVec::new('c', vec![])],
        );
        assert_eq!(lists.flat_map(|l| l).into_vec(), vec!['a', 'b', 'c']);
    }

    #[test]
    fn a_count_tells_none_one_and_many_and_keeps_the_order() {
        assert_eq!(Count::of(Vec::<u8>::new()), Count::None);
        assert_eq!(Count::of([7]), Count::One(7));
        assert_eq!(
            Count::of([3, 1, 2]),
            Count::Many(TwoOrMore::new(3, 1, vec![2]))
        );
    }

    #[test]
    fn a_blank_text_is_refused() {
        assert_eq!(NonBlank::new(""), Err(ValueError::BlankText));
        assert_eq!(NonBlank::new(" \n\t"), Err(ValueError::BlankText));
        assert_eq!(NonBlank::new(" a ").unwrap().as_str(), " a ");
    }

    #[test]
    fn one_line_refuses_blank_and_line_breaks_and_keeps_the_text_as_given() {
        assert_eq!(OneLine::new(""), Err(ValueError::BlankText));
        assert_eq!(OneLine::new("  "), Err(ValueError::BlankText));
        assert_eq!(OneLine::new("\n"), Err(ValueError::BlankText));
        for text in ["a\nb", "a\n", "a\r\nb", "a\rb"] {
            assert_eq!(OneLine::new(text), Err(ValueError::LineBreak), "{text:?}");
        }
        assert_eq!(OneLine::new(" a b ").unwrap().as_str(), " a b ");
    }

    // The tests below pin what these two read of every character of Unicode as it is
    // today, so that a rewrite of how they decide keeps every answer. They are not the
    // source of the rule: the code above is.

    /// Every character of Unicode.
    fn every_char() -> impl Iterator<Item = char> {
        (0..=0x10_FFFF_u32).filter_map(char::from_u32)
    }

    /// A text of one character is blank exactly when `char::is_whitespace` says so.
    #[test]
    fn a_text_of_one_character_is_blank_when_the_character_is_white_space() {
        for c in every_char() {
            let read = NonBlank::new(c.to_string());
            if c.is_whitespace() {
                assert_eq!(read, Err(ValueError::BlankText), "{c:?}");
            } else {
                assert_eq!(read.map(NonBlank::into_string), Ok(c.to_string()), "{c:?}");
            }
            assert_eq!(
                NonBlank::is_blank(&c.to_string()),
                c.is_whitespace(),
                "{c:?}"
            );
        }
    }

    /// A text with a character after a letter has a line break exactly when the
    /// character is `\n` or `\r`: no other line separator counts as one.
    #[test]
    fn one_line_refuses_only_the_two_characters_a_line_break_is() {
        for c in every_char() {
            let alone = OneLine::new(c.to_string());
            if c.is_whitespace() {
                assert_eq!(alone, Err(ValueError::BlankText), "{c:?}");
            } else {
                assert_eq!(
                    alone.map(|l| l.as_str().to_owned()),
                    Ok(c.to_string()),
                    "{c:?}"
                );
            }
            let text = format!("a{c}");
            let after = OneLine::new(text.clone());
            if c == '\n' || c == '\r' {
                assert_eq!(after, Err(ValueError::LineBreak), "{c:?}");
            } else {
                assert_eq!(after.map(|l| l.as_str().to_owned()), Ok(text), "{c:?}");
            }
        }
    }

    #[test]
    fn the_characters_that_look_blank_but_are_not_white_space_are_text() {
        // Next line, no-break space and the line and paragraph separators are white
        // space; the zero width characters and the byte order mark are not.
        for blank in ['\u{85}', '\u{a0}', '\u{2028}', '\u{2029}', '\u{3000}'] {
            assert_eq!(NonBlank::new(blank.to_string()), Err(ValueError::BlankText));
        }
        for text in ['\u{200b}', '\u{feff}', '\u{2060}', '\0'] {
            assert!(NonBlank::new(text.to_string()).is_ok(), "{text:?}");
            assert!(OneLine::new(text.to_string()).is_ok(), "{text:?}");
        }
        // The other line separators do not break a line for a text of one line.
        for kept in ["a\u{85}b", "a\u{2028}b", "a\u{2029}b", "a\u{b}b", "a\u{c}b"] {
            assert!(OneLine::new(kept).is_ok(), "{kept:?}");
        }
    }

    /// The constants hold the sets the standard library reads, for every character of
    /// Unicode: the white space and the control characters are what `char` says, and
    /// the line breaks are the two a line of text ends at.
    #[test]
    fn the_constants_of_white_space_and_control_characters_are_the_sets_char_reads() {
        for c in every_char() {
            assert_eq!(WHITE_SPACE.contains(&c), c.is_whitespace(), "{c:?}");
            assert_eq!(
                CONTROL.iter().any(|range| range.contains(&c)),
                c.is_control(),
                "{c:?}"
            );
            assert_eq!(LINE_BREAKS.contains(&c), c == '\n' || c == '\r', "{c:?}");
        }
    }

    #[test]
    fn each_character_of_white_space_is_listed_once() {
        let listed: BTreeSet<char> = WHITE_SPACE.into_iter().collect();
        assert_eq!(listed.len(), WHITE_SPACE.len());
        let white: BTreeSet<char> = every_char().filter(|c| c.is_whitespace()).collect();
        assert_eq!(listed, white);
    }
}
