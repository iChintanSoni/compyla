//! A pdf's validate-stage font checks (markdown-spec.md §3, §7.5; C68, C69). A pdf draws only its
//! theme's fonts and the code face, so only those are checked. A family whose regular face doesn't
//! resolve is drawn with Carlito; a style the pdf draws that doesn't resolve is drawn with the
//! regular face, which nothing synthesizes bold or italic from; and a character no face of its
//! chain maps is `glyph_missing`. All of it comes from the faces measurement resolves, so `lint`
//! and `convert` agree (C40).

use std::collections::{HashMap, HashSet};

use compyla_core::diagnostic::{Diagnostic, Sink};
use compyla_core::ir;
use compyla_core::validate::flow::{self, Drawn, Role};
use compyla_fonts::{Face, Font, Fonts, MAX_FONT_BYTES, Measurer, Style, carlito};
use compyla_ooxml::fonts::{Embedded, ThemeFonts};
use compyla_ooxml::template::{Invalid, Template};

use crate::{FontResolver, shown};

/// The code face's family (§7.5).
const CODE: &str = "Consolas";

const STYLES: [Style; 4] = [
    Style::Regular,
    Style::Bold,
    Style::Italic,
    Style::BoldItalic,
];

/// Where a family's face in one style comes from (§3's chain, for a pdf).
enum Source {
    /// From the font resolver or the template, and a pdf may embed it.
    Face(Box<Face>),
    /// Calibri or Calibri Light: Carlito.
    Carlito,
    /// Consolas: DejaVu Sans Mono.
    Mono,
    /// Nothing resolves it; why the last font found was refused, if one was.
    None(Option<String>),
}

/// `font_unresolved` and `glyph_missing` for a pdf of `document`, made with `template` or, without
/// one, the house theme.
pub(crate) fn check(
    template: Option<&Template>,
    resolver: Option<&FontResolver<'_>>,
    document: &ir::Document,
    out: &mut Sink,
) -> Result<(), Invalid> {
    let theme = match template {
        Some(template) => ThemeFonts::of(template)?,
        None => None,
    }
    .unwrap_or_else(ThemeFonts::house);
    let embedded = match template {
        Some(template) => Embedded::read(template)?,
        None => Embedded::default(),
    };
    let resolve = |family: &str, style: Style| -> Source {
        // A face a pdf may embed, or why the bytes found were refused.
        let usable = |bytes: Vec<u8>| match Face::load(bytes, family, style) {
            Ok(face) if face.embeddable() => Ok(face),
            Ok(_) => Err("doesn't allow embedding in a pdf".to_string()),
            Err(why) => Err(why.to_string()),
        };
        let mut refused = None;
        if let Some(bytes) = resolver.and_then(|resolve| resolve(family, style)) {
            match usable(bytes) {
                Ok(face) => return Source::Face(Box::new(face)),
                Err(why) => refused = Some(why),
            }
        }
        if let Some(font) = embedded.style(family, style.is_bold(), style.is_italic()) {
            // Refused by its size before its bytes are copied.
            match font.size() > MAX_FONT_BYTES {
                true => refused = Some(compyla_fonts::Unreadable::TooLarge.to_string()),
                false => match usable(font.bytes()) {
                    Ok(face) => return Source::Face(Box::new(face)),
                    Err(why) => refused = Some(why),
                },
            }
        }
        if ["Calibri", "Calibri Light"]
            .iter()
            .any(|s| s.eq_ignore_ascii_case(family))
        {
            Source::Carlito
        } else if family.eq_ignore_ascii_case(CODE) {
            Source::Mono
        } else {
            Source::None(refused)
        }
    };

    // The families checked (§7.5): the theme's, then the code face, each once.
    let mut families: Vec<&str> = Vec::new();
    for family in theme.major.iter().chain(&theme.minor).map(String::as_str) {
        if !family.is_empty() && !families.iter().any(|f| f.eq_ignore_ascii_case(family)) {
            families.push(family);
        }
    }
    if !families.iter().any(|f| f.eq_ignore_ascii_case(CODE)) {
        families.push(CODE);
    }
    let index = |family: &str| {
        families
            .iter()
            .position(|f| f.eq_ignore_ascii_case(family))
            .expect("every role's family is checked")
    };

    // A family whose regular face doesn't resolve is drawn with Carlito.
    let mut sources: HashMap<(usize, Style), Source> = HashMap::new();
    for (i, family) in families.iter().enumerate() {
        let source = resolve(family, Style::Regular);
        if let Source::None(refused) = &source {
            let why = refused
                .as_ref()
                .map_or_else(String::new, |why| format!(", as the font found {why}"));
            out.push(
                Diagnostic::new(
                    "font_unresolved",
                    format!(
                        "The template's font `{}` can't be resolved{why}: a pdf draws text in it with Carlito.",
                        shown(family)
                    ),
                )
                .hint("Pin a font for it in compyla.lock (`compyla fonts sync`), or embed it in the template."),
            );
        }
        sources.insert((i, Style::Regular), source);
    }

    // The text a pdf draws, and the family and style each of its fonts draws in.
    let mut drawn: Vec<Drawn<'_>> = Vec::new();
    flow::drawn(&document.body, &mut |d| drawn.push(d));
    let role_families = |role: Role| -> [usize; 3] {
        let [latin, east_asian, complex] = match role {
            Role::Heading => &theme.major,
            Role::Body | Role::Code => &theme.minor,
        };
        // An empty East Asian or complex font means the latin one (§3); a code run's are the
        // body's, and only its latin face is the code face (§7.5).
        let or_latin = |f: &str| index(if f.is_empty() { latin } else { f });
        let code = if role == Role::Code { CODE } else { latin };
        [index(code), or_latin(east_asian), or_latin(complex)]
    };
    let mut used: Vec<(usize, Style)> = Vec::new();
    let mut seen = HashSet::new();
    for d in &drawn {
        let style = style(d);
        if style == Style::Regular {
            continue;
        }
        let fonts = role_families(d.role);
        for (class, present) in compyla_fonts::classes_in(d.text).into_iter().enumerate() {
            if present && seen.insert((fonts[class], style)) {
                used.push((fonts[class], style));
            }
        }
    }

    // A style a pdf draws that doesn't resolve, while its family's regular does, is drawn with
    // the regular face and reported: nothing synthesizes bold or italic in a pdf (§7.5).
    used.sort();
    for (i, style) in used {
        if matches!(sources[&(i, Style::Regular)], Source::None(_)) {
            continue;
        }
        let source = resolve(families[i], style);
        if let Source::None(_) = source {
            let name = match style {
                Style::Bold => "bold",
                Style::Italic => "italic",
                _ => "bold italic",
            };
            out.push(
                Diagnostic::new(
                    "font_unresolved",
                    format!(
                        "The template's font `{}` has no {name} face a pdf can embed: {name} text in it is drawn with its regular face.",
                        shown(families[i])
                    ),
                )
                .hint(format!("Pin its {name} face in compyla.lock (`compyla fonts sync`).")),
            );
        }
        sources.insert((i, style), source);
    }

    // The font a family draws in a style with: its own face, else its regular face where only the
    // style is missing, else Carlito in the style (§7.5).
    let font = |i: usize, style: Style| -> Font<'_> {
        let regular = &sources[&(i, Style::Regular)];
        let source = match sources.get(&(i, style)) {
            Some(Source::None(_)) | None if !matches!(regular, Source::None(_)) => regular,
            Some(source) => source,
            None => regular,
        };
        match source {
            Source::Face(face) => Font::Face(face),
            Source::Mono => Font::Mono(style),
            Source::Carlito | Source::None(_) => Font::Face(carlito(style)),
        }
    };

    // Each character no face of its chain maps, once, at the first block drawing it (C69).
    // Each character is checked once per role and style, the chain being the same, and ASCII
    // never: Carlito, which ends every chain, maps it all. A character's class is its own unless
    // it is a mark, and marks advance nothing, so checking one apart from its text is the same.
    let mut measurer = Measurer::new();
    let mut checked = HashSet::new();
    let mut reported = HashSet::new();
    for d in &drawn {
        let style = style(d);
        let fresh: String = d
            .text
            .chars()
            .filter(|&c| !c.is_ascii() && checked.insert((d.role, style, c)))
            .collect();
        if fresh.is_empty() {
            continue;
        }
        let [latin, east_asian, complex] = role_families(d.role);
        let fonts = Fonts {
            latin: font(latin, style),
            east_asian: Some(font(east_asian, style)),
            complex: Some(font(complex, style)),
        };
        for c in measurer.unmapped(&fresh, fonts, style) {
            if reported.insert(c) {
                let mut diagnostic = Diagnostic::new(
                    "glyph_missing",
                    format!(
                        "`{}` (U+{:04X}) is in none of the fonts this pdf draws it with, so it shows as an empty box.",
                        shown(&c.to_string()),
                        u32::from(c)
                    ),
                )
                .hint("Pin a font that has it in compyla.lock for the theme font the text is in (the body, heading or East Asian font, or Consolas for code), or use a template whose theme fonts cover it.");
                if let Some(line) = d.line {
                    diagnostic = diagnostic.at_line(line);
                }
                out.push(diagnostic);
            }
        }
    }
    Ok(())
}

fn style(d: &Drawn<'_>) -> Style {
    STYLES[usize::from(d.bold) + 2 * usize::from(d.italic)]
}
