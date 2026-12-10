//! DejaVu Sans Mono without its files: the pdf stand-in for Consolas (markdown-spec.md §3, §7.5,
//! C68). A pdf draws code with the copy Typst bundles (`typst-assets`); measurement knows which
//! characters it maps from `coverage.rs`, generated from those files, and advances each by its
//! fixed width, so `lint` finds `glyph_missing` alike in every build.

use crate::chars::within;
use crate::coverage;
use crate::face::Style;

/// Its advance in its units, the same for every character it maps that advances at all.
pub const ADVANCE: i64 = 1233;

/// Its units per em.
pub const UNITS: i64 = coverage::UNITS;

/// Its `usWinAscent` and `usWinDescent`.
pub const ASCENT_DESCENT: (u32, u32) = coverage::ASCENT_DESCENT;

/// Whether its face for `style` maps `c` to a glyph other than `.notdef`.
pub fn maps(style: Style, c: char) -> bool {
    let table = match style {
        Style::Regular => coverage::REGULAR,
        Style::Bold => coverage::BOLD,
        Style::Italic => coverage::ITALIC,
        Style::BoldItalic => coverage::BOLD_ITALIC,
    };
    within(table, c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chars;

    /// Typst's bundled DejaVu Sans Mono faces, by style.
    fn faces() -> Vec<(Style, ttf_parser::Face<'static>)> {
        let faces: Vec<_> = typst_assets::fonts()
            .filter_map(|bytes| ttf_parser::Face::parse(bytes, 0).ok())
            .filter(|face| {
                face.names().into_iter().any(|name| {
                    name.name_id == ttf_parser::name_id::FAMILY
                        && name.to_string().as_deref() == Some("DejaVu Sans Mono")
                })
            })
            .map(|face| {
                let style = match (face.is_bold(), face.is_italic() || face.is_oblique()) {
                    (false, false) => Style::Regular,
                    (true, false) => Style::Bold,
                    (false, true) => Style::Italic,
                    (true, true) => Style::BoldItalic,
                };
                (style, face)
            })
            .collect();
        assert_eq!(
            faces.len(),
            4,
            "typst-assets has DejaVu Sans Mono's four styles"
        );
        faces
    }

    /// The table is what `unicode/make_coverage.py` reads from the files the pdf renderer draws
    /// with; regenerate it when `typst-assets` changes.
    #[test]
    fn coverage_matches_typst_assets() {
        for (style, face) in faces() {
            let mut mapped = std::collections::BTreeSet::new();
            for subtable in face.tables().cmap.unwrap().subtables {
                if subtable.is_unicode() {
                    subtable.codepoints(|point| {
                        if let Some(c) = char::from_u32(point)
                            && face.glyph_index(c).is_some_and(|g| g.0 != 0)
                        {
                            mapped.insert(c);
                        }
                    });
                }
            }
            for point in 0..=0x10FFFF {
                if let Some(c) = char::from_u32(point) {
                    assert_eq!(maps(style, c), mapped.contains(&c), "{style:?} {c:?}");
                }
            }
            let os2 = face.tables().os2.unwrap();
            let metrics = (
                u32::from(os2.windows_ascender() as u16),
                u32::from(os2.windows_descender().unsigned_abs()),
            );
            assert_eq!(metrics, ASCENT_DESCENT);
            assert_eq!(i64::from(face.units_per_em()), UNITS);
        }
    }

    /// Every character it maps advances its fixed width, except those that advance nothing (§3).
    #[test]
    fn every_character_advances_its_fixed_width() {
        for (style, face) in faces() {
            for point in 0..=0x10FFFF {
                let Some(c) = char::from_u32(point).filter(|&c| maps(style, c)) else {
                    continue;
                };
                let glyph = face.glyph_index(c).unwrap();
                let advance = i64::from(face.glyph_hor_advance(glyph).unwrap());
                assert!(
                    advance == ADVANCE || (advance == 0 && chars::advances_nothing(c)),
                    "{style:?} {c:?} advances {advance}"
                );
            }
        }
    }
}
