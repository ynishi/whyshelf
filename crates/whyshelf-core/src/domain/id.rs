//! Identities: entity identifiers, document identifiers and their short forms.
//!
//! Every document has a surrogate identifier, a UUID v7, that never changes: not
//! when the file is renamed, not when the content is revised. The domain never
//! makes one (no clock, no randomness); the caller passes it in as a value. A path
//! is not an identity.
//!
//! A person typing a command may name a document by a [`ShortId`], the end of its
//! identifier.

use std::fmt;
use std::str::FromStr;

use uuid::Uuid;

use super::error::ValueError;
use super::hash::HEX_DIGITS;

/// How many digits each group of a written identifier has, in order.
pub const ID_GROUPS: [usize; 5] = [8, 4, 4, 4, 12];

/// What sets the groups of a written identifier apart.
pub const ID_SEPARATOR: char = '-';

/// The version of the UUID an identifier is.
pub const ID_VERSION: usize = 7;

/// Whether `text` is spelled as an identifier is written: groups of lowercase
/// hexadecimal digits of the lengths of `ID_GROUPS`, set apart by `ID_SEPARATOR`, and
/// nothing else around them.
fn is_written_form(text: &str) -> bool {
    let digits = |group: &str| group.bytes().all(|b| HEX_DIGITS.contains(&b));
    let mut groups = text.split(ID_SEPARATOR);
    let spelled = ID_GROUPS.iter().all(|&len| {
        groups
            .next()
            .is_some_and(|group| group.len() == len && digits(group))
    });
    spelled && groups.next().is_none()
}

/// The identifier of any entity: a UUID v7.
///
/// Why v7: it sorts roughly by creation time, so listings are stable, and it is
/// the surrogate key the architecture baseline asks of a persisted entity. The
/// constructor checks the version so that a random v4 cannot slip in.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntityId(Uuid);

impl EntityId {
    /// Wrap a UUID, checking that it is version 7.
    pub fn new(uuid: Uuid) -> Result<Self, ValueError> {
        match uuid.get_version_num() {
            ID_VERSION => Ok(Self(uuid)),
            version => Err(ValueError::IdNotV7 { version }),
        }
    }

    /// The UUID inside.
    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

impl fmt::Display for EntityId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0.hyphenated())
    }
}

impl fmt::Debug for EntityId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "EntityId({self})")
    }
}

impl FromStr for EntityId {
    type Err = ValueError;

    /// Only the form [`Display`](fmt::Display) writes: lowercase and hyphenated.
    ///
    /// A UUID has several spellings (without hyphens, in braces, as a URN, in
    /// capitals) and the parser of the `uuid` crate takes them all. An identifier
    /// has one, so that equal identifiers are equal texts.
    ///
    /// The text is looked at in this order: that it is a UUID at all, that it is spelled
    /// as an identifier is written, and then its version.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let uuid = Uuid::parse_str(s).map_err(ValueError::IdNotUuid)?;
        if !is_written_form(s) {
            return Err(ValueError::IdNotCanonical);
        }
        Self::new(uuid)
    }
}

/// The identity of a document file, written as `id:` in its front matter.
///
/// The same UUID v7 as an [`EntityId`]; a type of its own so that a document's
/// identifier cannot be swapped for another identifier by mistake.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DocId(EntityId);

impl DocId {
    /// Wrap an entity identifier as the identifier of a document.
    pub fn new(id: EntityId) -> Self {
        Self(id)
    }

    /// The identifier without its kind.
    pub fn entity(&self) -> EntityId {
        self.0
    }

    /// When the identity was made: the unix milliseconds a UUID v7 carries in its
    /// first 48 bits.
    ///
    /// Arithmetic on the identity alone, with no clock: the time is whatever the
    /// maker of the identity wrote there (a new document's, by `new`, is the time it
    /// was made; one written by hand may carry any time).
    pub fn made_at_millis(&self) -> i64 {
        // 48 bits always fit an i64.
        (self.0.as_uuid().as_u128() >> 80) as i64
    }
}

impl fmt::Display for DocId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl FromStr for DocId {
    type Err = ValueError;

    /// Only the form [`Display`](fmt::Display) writes, as for [`EntityId`].
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.parse::<EntityId>().map(Self)
    }
}

impl From<DocId> for EntityId {
    fn from(id: DocId) -> Self {
        id.0
    }
}

/// The short form of an identifier: the last 8 or more hexadecimal characters of a
/// UUID, which is its random part.
///
/// The first characters of a UUID v7 are a time in milliseconds, so the first few
/// of two identifiers made together are the same; the end is not. A short id is
/// therefore matched against the end of an identifier, never the start. Eight
/// characters are 32 bits, so two identifiers of one project ending alike is rare, and
/// when it happens the lookup lists the candidates instead of choosing.
///
/// A short id is a convenience for a person typing a command. It is not an identity,
/// and no file keeps one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ShortId(String);

impl ShortId {
    /// The fewest characters of a short id.
    pub const MIN_LEN: usize = 8;

    /// The most characters of a short id: the 32 hexadecimal digits of a UUID.
    pub const MAX_LEN: usize = 32;

    /// Whether `text` has the shape of a short id: 8 to 32 hexadecimal digits, of
    /// either case. Uppercase is refused by parsing, but it is still this shape, so it
    /// is not read as a key or a path.
    pub fn looks_like(text: &str) -> bool {
        (Self::MIN_LEN..=Self::MAX_LEN).contains(&text.len())
            && text.bytes().all(|b| b.is_ascii_hexdigit())
    }

    /// The short form of an identifier, as it is shown: its last 8 characters.
    pub fn of(id: EntityId) -> Self {
        let mut buffer = Uuid::encode_buffer();
        let hex = id.as_uuid().simple().encode_lower(&mut buffer);
        Self(hex[hex.len() - Self::MIN_LEN..].to_owned())
    }

    /// The short id as text: lowercase hexadecimal.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether the identifier ends with these characters.
    pub fn matches(&self, id: EntityId) -> bool {
        // Called for every document of a lookup: no allocation.
        let mut buffer = Uuid::encode_buffer();
        id.as_uuid()
            .simple()
            .encode_lower(&mut buffer)
            .ends_with(self.0.as_str())
    }
}

impl fmt::Display for ShortId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for ShortId {
    type Err = ValueError;

    /// 8 to 32 characters of lowercase hexadecimal. A shorter text is refused rather
    /// than guessed at, so that a lookup cannot match half the project.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if let Some(ch) = s.chars().find(|c| !matches!(c, '0'..='9' | 'a'..='f')) {
            return Err(ValueError::ShortIdBadChar { ch });
        }
        let len = s.len();
        if len < Self::MIN_LEN {
            return Err(ValueError::ShortIdTooShort {
                len,
                min: Self::MIN_LEN,
            });
        }
        if len > Self::MAX_LEN {
            return Err(ValueError::ShortIdTooLong {
                len,
                max: Self::MAX_LEN,
            });
        }
        Ok(Self(s.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A valid UUID v7 built from a small number.
    fn eid(n: u128) -> EntityId {
        let bits = (n & 0x0fff_ffff_ffff_ffff) | (0x7u128 << 76) | (0b10u128 << 62);
        EntityId::new(Uuid::from_u128(bits)).unwrap()
    }

    #[test]
    fn entity_id_requires_version_7() {
        let v4 = Uuid::from_u128(0x1234_5678_9abc_4def_8123_4567_89ab_cdef);
        assert_eq!(v4.get_version_num(), 4);
        assert_eq!(EntityId::new(v4), Err(ValueError::IdNotV7 { version: 4 }));
        assert!(EntityId::new(eid(1).as_uuid()).is_ok());
    }

    #[test]
    fn entity_id_text_round_trip() {
        let id = eid(42);
        assert_eq!(id.to_string().parse::<EntityId>().unwrap(), id);
        assert!(matches!(
            "not-a-uuid".parse::<EntityId>(),
            Err(ValueError::IdNotUuid(_))
        ));
    }

    #[test]
    fn an_entity_id_is_read_only_in_its_one_written_form() {
        let id = eid(42);
        let hyphenated = id.to_string();
        let simple = hyphenated.replace('-', "");
        for other in [
            simple.clone(),
            hyphenated.to_uppercase(),
            format!("{{{hyphenated}}}"),
            format!("urn:uuid:{hyphenated}"),
        ] {
            assert_eq!(
                other.parse::<EntityId>(),
                Err(ValueError::IdNotCanonical),
                "{other}"
            );
        }
        // A text that is no UUID at all stays what it was.
        assert!(matches!(
            "42".parse::<EntityId>(),
            Err(ValueError::IdNotUuid(_))
        ));
        assert_eq!(hyphenated.parse::<EntityId>(), Ok(id));
    }

    #[test]
    fn a_doc_id_is_read_in_the_one_form_it_is_written() {
        let id = DocId::new(eid(0xabc));
        assert_eq!(id.to_string().parse::<DocId>(), Ok(id));
        assert_eq!(
            id.to_string().to_uppercase().parse::<DocId>(),
            Err(ValueError::IdNotCanonical)
        );
        assert!(matches!(
            "nonsense".parse::<DocId>(),
            Err(ValueError::IdNotUuid(_))
        ));
    }

    #[test]
    fn a_doc_id_converts_back_to_the_entity_id() {
        let d = DocId::new(eid(5));
        assert_eq!(EntityId::from(d), eid(5));
        assert_eq!(d.entity(), eid(5));
        assert_eq!(d.to_string(), eid(5).to_string());
    }

    #[test]
    fn a_doc_id_carries_the_time_it_was_made() {
        // 2025-01-01T00:00:00Z is 1735689600000 ms, 0x0194_1f29_7c00.
        let id: DocId = "01941f29-7c00-7000-8000-000000000001".parse().unwrap();
        assert_eq!(id.made_at_millis(), 1_735_689_600_000);
        assert_eq!(DocId::new(eid(7)).made_at_millis(), 0);
    }

    #[test]
    fn a_short_id_is_the_end_of_an_identifier_and_not_its_start() {
        let id = eid(0xabcd_ef01_2345);
        let hex = id.to_string().replace('-', "");
        let short = ShortId::of(id);
        assert_eq!(short.as_str().len(), 8);
        assert!(hex.ends_with(short.as_str()));
        assert!(short.matches(id));
        // The end tells two identifiers made together apart.
        assert!(!short.matches(eid(0xabcd_ef01_2346)));
        // A longer end still matches; the start does not.
        assert!(hex[20..].parse::<ShortId>().unwrap().matches(id));
        assert!(!hex[..12].parse::<ShortId>().unwrap().matches(id));
    }

    #[test]
    fn a_short_id_has_a_length_and_an_alphabet() {
        assert_eq!(
            "9f3c21a".parse::<ShortId>(),
            Err(ValueError::ShortIdTooShort { len: 7, min: 8 })
        );
        assert_eq!(
            "9F3C21A7".parse::<ShortId>(),
            Err(ValueError::ShortIdBadChar { ch: 'F' })
        );
        assert_eq!(
            "9f3c21ag".parse::<ShortId>(),
            Err(ValueError::ShortIdBadChar { ch: 'g' })
        );
        assert!(matches!(
            "0".repeat(33).parse::<ShortId>(),
            Err(ValueError::ShortIdTooLong { len: 33, max: 32 })
        ));
        assert_eq!(
            "12345678".parse::<ShortId>().unwrap().to_string(),
            "12345678"
        );
    }

    // The tests below pin which text an identifier reads and which problem a text that
    // is none is told with, so that a change in how the text is read keeps every answer.
    // They are not the source of the rule: `EntityId::from_str` is.

    /// The text of `eid(42)` with the version digit replaced by `version`.
    fn with_version(version: char) -> String {
        let mut text = eid(42).to_string();
        text.replace_range(14..15, &version.to_string());
        text
    }

    #[test]
    fn a_text_that_is_no_uuid_is_told_so_whatever_it_looks_like() {
        let text = eid(42).to_string();
        for other in [
            String::new(),
            " ".to_owned(),
            "x".to_owned(),
            text[..35].to_owned(),
            format!("{text}0"),
            format!(" {text}"),
            format!("{text} "),
            format!("{text}\n"),
            text.replace('-', "_"),
            text.replacen('0', "g", 1),
        ] {
            assert!(
                matches!(other.parse::<EntityId>(), Err(ValueError::IdNotUuid(_))),
                "{other:?}"
            );
        }
    }

    #[test]
    fn a_uuid_in_another_spelling_is_not_canonical_before_its_version_is_looked_at() {
        let text = eid(42).to_string();
        let simple = text.replace('-', "");
        for other in [
            simple.clone(),
            simple.to_uppercase(),
            text.to_uppercase(),
            format!("{{{text}}}"),
            format!("{{{}}}", text.to_uppercase()),
            format!("urn:uuid:{text}"),
        ] {
            assert_eq!(
                other.parse::<EntityId>(),
                Err(ValueError::IdNotCanonical),
                "{other}"
            );
        }
        // Capitals of a version that is not 7 are told as not canonical: the spelling is
        // looked at first.
        assert_eq!(
            with_version('4').to_uppercase().parse::<EntityId>(),
            Err(ValueError::IdNotCanonical)
        );
        // A text with only some capitals is not canonical either.
        let mut mixed = text.clone();
        mixed.replace_range(0..1, "A");
        mixed.replace_range(1..2, "B");
        assert_eq!(mixed.parse::<EntityId>(), Err(ValueError::IdNotCanonical));
    }

    #[test]
    fn a_canonical_text_of_a_version_other_than_7_is_told_its_version() {
        for (version, number) in [('0', 0), ('1', 1), ('4', 4), ('6', 6), ('8', 8), ('f', 15)] {
            assert_eq!(
                with_version(version).parse::<EntityId>(),
                Err(ValueError::IdNotV7 { version: number }),
                "{version}"
            );
        }
        assert_eq!(
            "00000000-0000-0000-0000-000000000000".parse::<EntityId>(),
            Err(ValueError::IdNotV7 { version: 0 })
        );
        assert_eq!(
            "ffffffff-ffff-ffff-ffff-ffffffffffff".parse::<EntityId>(),
            Err(ValueError::IdNotV7 { version: 15 })
        );
    }

    #[test]
    fn the_variant_of_a_uuid_v7_is_not_looked_at() {
        let text = eid(42).to_string();
        for variant in ['0', '3', '7', '8', 'b', 'c', 'f'] {
            let mut other = text.clone();
            other.replace_range(19..20, &variant.to_string());
            let read = other.parse::<EntityId>();
            assert_eq!(read.map(|id| id.to_string()), Ok(other), "{variant}");
        }
    }

    /// The constants of the spelling say what `Display` writes: the groups, the digits and
    /// the place of the version.
    #[test]
    fn the_spelling_of_an_identifier_is_what_display_writes() {
        for n in [1, 42, 0xabc, 0xabcd_ef01_2345] {
            let text = eid(n).to_string();
            assert!(is_written_form(&text), "{text}");
            let groups: Vec<usize> = text.split(ID_SEPARATOR).map(str::len).collect();
            assert_eq!(groups, ID_GROUPS, "{text}");
            let third = text.split(ID_SEPARATOR).nth(2).unwrap();
            let version = third.chars().next().and_then(|c| c.to_digit(16));
            assert_eq!(version, Some(ID_VERSION as u32));
        }
    }

    #[test]
    fn a_text_is_in_the_written_form_only_when_every_group_is_lowercase_hex_of_its_length() {
        let text = eid(0xabc).to_string();
        let hyphenless = text.replace('-', "");
        for other in [
            String::new(),
            "-".to_owned(),
            hyphenless.clone(),
            text.to_uppercase(),
            format!("{{{text}}}"),
            format!("urn:uuid:{text}"),
            format!("{text}-"),
            format!("{text}0"),
            format!("0{text}"),
            format!("{}-{}", &hyphenless[..9], &hyphenless[9..]),
            text.replacen('0', "g", 1),
            text.replacen('0', "é", 1),
            text.replacen('-', "_", 1),
        ] {
            assert!(!is_written_form(&other), "{other:?}");
        }
        assert!(is_written_form(&text));
    }
}
