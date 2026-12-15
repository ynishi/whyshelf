//! The drawing of `map`: draws the [`ShelfMap`] as the text of `MapOut::diagram`,
//! whose doc gives its form. It draws what the map holds and nothing more, in its
//! order.

use whyshelf_core::domain::shelf::map::{LinkMap, MapTarget, ShelfMap};
use whyshelf_core::domain::shelf::schema::{
    ArtifactCover, BookCover, Cardinality, CoverSeverity, KeyPattern, KeyWord,
};

/// Between two columns.
const GAP: &str = "  ";

/// The drawing of a map, one line after another, each ending in a line break.
pub(super) fn draw(map: &ShelfMap) -> String {
    let headers: Vec<(String, String, Option<&str>)> = map
        .books
        .iter()
        .map(|book| {
            // A prefixed key is drawn as its prefix, the other grammar as its word.
            let key = match &book.key {
                KeyPattern::Prefixed(prefix) => format!("{prefix}-"),
                KeyPattern::Slug => KeyWord::Slug.word().to_owned(),
            };
            (
                book.name.to_string(),
                key,
                book.description.as_ref().map(|d| d.as_str()),
            )
        })
        .collect();
    let name_width = width(headers.iter().map(|(name, _, _)| name.as_str()));
    let key_width = width(headers.iter().map(|(_, key, _)| key.as_str()));

    // The cells of every link, so that each column has one width for the drawing.
    let rows: Vec<[String; 5]> = map
        .links
        .iter()
        .map(|link| {
            let cover = match &link.target {
                MapTarget::Book { cover, .. } => cover.as_ref().map(BookCover::severity),
                MapTarget::Artifact { cover, .. } => cover.as_ref().map(ArtifactCover::severity),
            };
            let cover = match cover {
                Some(CoverSeverity::Error) => "cover",
                Some(CoverSeverity::Warn) => "cover(warn)",
                None => "",
            };
            // A link into a book with a selection says it after the word of the cover.
            let cover = match &link.target {
                MapTarget::Book {
                    cover: Some(book_cover),
                    ..
                } => match book_cover.selection() {
                    Some(selection) => {
                        let conditions: Vec<String> = selection
                            .conditions()
                            .iter()
                            .map(|c| format!("{}={}", c.field(), c.written()))
                            .collect();
                        format!("{cover} where {}", conditions.join(","))
                    }
                    None => cover.to_owned(),
                },
                _ => cover.to_owned(),
            };
            let preset = match &link.target {
                MapTarget::Artifact {
                    preset: Some(origin),
                    ..
                } if origin.is_default() => format!("preset={}(default)", origin.name()),
                MapTarget::Artifact {
                    preset: Some(origin),
                    ..
                } => format!("preset={}", origin.name()),
                MapTarget::Artifact { preset: None, .. } | MapTarget::Book { .. } => String::new(),
            };
            [
                link.name.to_string(),
                link.propagation.word().to_owned(),
                cover,
                count(link.cardinality).to_owned(),
                preset,
            ]
        })
        .collect();
    let widths: Vec<usize> = (0..5)
        .map(|i| width(rows.iter().map(|row| row[i].as_str())))
        .collect();

    let mut out = String::new();
    for (book, (name, key, description)) in map.books.iter().zip(&headers) {
        let header = format!(
            "{name:<name_width$}{GAP}{key:<key_width$}{GAP}{}",
            description.unwrap_or("")
        );
        out.push_str(header.trim_end());
        out.push('\n');
        let block: Vec<(&LinkMap, &[String; 5])> = map
            .links
            .iter()
            .zip(&rows)
            .filter(|(link, _)| link.from == book.name)
            .collect();
        for (i, (link, row)) in block.iter().enumerate() {
            let branch = if i + 1 == block.len() {
                "└─"
            } else {
                "├─"
            };
            let cells: Vec<String> = row
                .iter()
                .zip(&widths)
                // A column no link fills (no link covers, or none has a preset) is
                // left out.
                .filter(|(_, w)| **w > 0)
                .map(|(cell, w)| format!("{cell:<w$}"))
                .collect();
            out.push_str(&format!(
                "{branch} {}{GAP}──► {}\n",
                cells.join(GAP),
                target(link)
            ));
        }
    }
    out
}

/// What a link points at, as drawn.
fn target(link: &LinkMap) -> String {
    match &link.target {
        MapTarget::Book { book, .. } if *book == link.from => format!("{book} (own book)"),
        MapTarget::Book { book, .. } => book.to_string(),
        MapTarget::Artifact {
            space,
            comparison,
            cover,
            ..
        } => {
            let ignored: Vec<String> = comparison.ignored().map(|p| quoted(p.as_str())).collect();
            let mut text = format!(
                "artifact space={space}{GAP}compare={}",
                comparison.kind_word()
            );
            if !ignored.is_empty() {
                text.push_str(" ignore=");
                text.push_str(&ignored.join(","));
            }
            if let Some(cover) = cover {
                let selection = cover.selection();
                text.push_str(&format!(" include={}", quoted_list(selection.include())));
                if !selection.exclude().is_empty() {
                    text.push_str(&format!(" exclude={}", quoted_list(selection.exclude())));
                }
            }
            text
        }
    }
}

/// A text, quoted as the drawing quotes it.
fn quoted(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

/// The texts of a selection, as the drawing writes them.
fn quoted_list(texts: &[String]) -> String {
    texts
        .iter()
        .map(|text| quoted(text))
        .collect::<Vec<_>>()
        .join(",")
}

/// A count, as drawn.
fn count(cardinality: Cardinality) -> &'static str {
    match cardinality {
        Cardinality::One => "1",
        Cardinality::Optional => "0..1",
        Cardinality::Many => "0..",
        Cardinality::AtLeastOne => "1..",
    }
}

/// The widest of the texts, in characters.
fn width<'a>(texts: impl Iterator<Item = &'a str>) -> usize {
    texts.map(|t| t.chars().count()).max().unwrap_or(0)
}
