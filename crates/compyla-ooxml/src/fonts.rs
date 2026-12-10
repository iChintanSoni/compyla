//! The font families a template's output uses, and the fonts a template embeds (markdown-spec.md
//! §3, C62).

use std::collections::{HashMap, HashSet};

use crate::dom::{Element, MAIN_A, MAIN_P, MAIN_W, REL_NS};
use crate::inspect::{layouts_of, masters, theme};
use crate::template::{Invalid, Kind, Template};

/// The content type of a font Word obfuscates (ECMA-376 Part 1 §17.8.1).
const OBFUSCATED: &str = "application/vnd.openxmlformats-officedocument.obfuscatedFont";

/// The families §3 checks for output written with `template`, each once (compared by ASCII-lowercase
/// form) in the order first named. Theme references (`+mj-lt`, Word's `*Theme` attributes), empty
/// names and bullet fonts (`a:buFont`) aren't families.
///
/// For pptx, the typefaces named by the parts its output keeps: the presentation's theme, default
/// text style and table styles, then each slide master with its layouts, and the notes and handout
/// masters, each master with its own theme. A relationship's type is matched by its last segment
/// without ASCII case, as the renderer finds the notes master (§8.8, C61), and each master, layout
/// and theme is read once, however many parts list it.
///
/// For docx, the theme's fonts and those its document defaults name. Its styles join when the docx
/// renderer settles which it writes with (#16).
///
/// A theme's fonts are its major and minor `latin`, then `ea` and `cs` where not empty.
pub fn families(template: &Template) -> Result<Vec<String>, Invalid> {
    let mut families = Families::default();
    match template.kind {
        Kind::Pptx => {
            let mut read = HashSet::new();
            let mut once = |part: &str| match read.insert(part.to_ascii_lowercase()) {
                true => template.xml(part),
                false => Ok(None),
            };
            let main = &template.main;
            if let Some(part) = template.related_by_type(main, "theme")?
                && let Some(theme) = once(&part)?
                && theme.is(MAIN_A, "theme")
            {
                families.theme(&theme);
            }
            let presentation = template.xml(main)?.unwrap_or_default();
            if let Some(style) = presentation.child(MAIN_P, "defaultTextStyle") {
                families.typefaces(style);
            }
            if let Some(part) = template.related_by_type(main, "tableStyles")?
                && let Some(styles) = once(&part)?
            {
                families.typefaces(&styles);
            }
            let mut masters = masters(template)?;
            for kind in ["notesMaster", "handoutMaster"] {
                masters.extend(template.related_by_type(main, kind)?);
            }
            for master in masters {
                let Some(xml) = once(&master)? else {
                    continue;
                };
                if let Some(part) = template.related_by_type(&master, "theme")?
                    && let Some(theme) = once(&part)?
                    && theme.is(MAIN_A, "theme")
                {
                    families.theme(&theme);
                }
                families.typefaces(&xml);
                for layout in layouts_of(template, &master, &xml)? {
                    if let Some(layout) = once(&layout)? {
                        families.typefaces(&layout);
                    }
                }
            }
        }
        Kind::Docx => {
            if let Some(theme) = theme(template)? {
                families.theme(&theme);
            }
            if let Some(part) = template.related(&template.main, "styles")?
                && let Some(styles) = template.xml(&part)?
                && let Some(fonts) = styles.path(&[
                    (MAIN_W, "docDefaults"),
                    (MAIN_W, "rPrDefault"),
                    (MAIN_W, "rPr"),
                    (MAIN_W, "rFonts"),
                ])
            {
                for slot in ["ascii", "hAnsi", "eastAsia", "cs"] {
                    families.add(fonts.attr_ns(MAIN_W, slot).unwrap_or_default());
                }
            }
        }
        Kind::Xlsx => {}
    }
    Ok(families.list)
}

/// A theme's heading (major) and body (minor) typefaces, each Latin, East Asian and complex script,
/// as the theme names them (§7.1, §7.5, C68). A blank Latin typeface is Office's (Calibri Light,
/// Calibri); a blank East Asian or complex one stays blank, meaning the Latin one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeFonts {
    pub major: [String; 3],
    pub minor: [String; 3],
}

impl ThemeFonts {
    /// The house theme's (§7.1): Calibri Light and Calibri.
    pub fn house() -> ThemeFonts {
        let only = |latin: &str| [latin.to_string(), String::new(), String::new()];
        ThemeFonts {
            major: only("Calibri Light"),
            minor: only("Calibri"),
        }
    }

    /// The template's theme fonts (its main part's theme, or a pptx's first master's), or `None`
    /// where it has no theme (`no_theme`). Unlike a workbook's tokens (§9.2), a long name is kept.
    pub fn of(template: &Template) -> Result<Option<ThemeFonts>, Invalid> {
        let Some(theme) = theme(template)? else {
            return Ok(None);
        };
        let scheme = theme.path(&[(MAIN_A, "themeElements"), (MAIN_A, "fontScheme")]);
        let group = |group: &str, default: &str| {
            let typeface = |slot: &str| {
                scheme
                    .and_then(|s| s.path(&[(MAIN_A, group), (MAIN_A, slot)]))
                    .and_then(|font| font.attr("typeface"))
                    .unwrap_or_default()
                    .to_string()
            };
            let latin = typeface("latin");
            [
                if latin.trim().is_empty() {
                    default.to_string()
                } else {
                    latin
                },
                typeface("ea"),
                typeface("cs"),
            ]
        };
        Ok(Some(ThemeFonts {
            major: group("majorFont", "Calibri Light"),
            minor: group("minorFont", "Calibri"),
        }))
    }
}

#[derive(Default)]
struct Families {
    list: Vec<String>,
    seen: HashSet<String>,
}

impl Families {
    /// A family as the template names it (§3).
    fn add(&mut self, family: &str) {
        if family.is_empty() || family.starts_with('+') {
            return;
        }
        if self.seen.insert(family.to_ascii_lowercase()) {
            self.list.push(family.to_string());
        }
    }

    /// A theme's major and minor fonts.
    fn theme(&mut self, theme: &Element) {
        let Some(scheme) = theme.path(&[(MAIN_A, "themeElements"), (MAIN_A, "fontScheme")]) else {
            return;
        };
        for group in ["majorFont", "minorFont"] {
            for slot in ["latin", "ea", "cs"] {
                if let Some(font) = scheme.path(&[(MAIN_A, group), (MAIN_A, slot)]) {
                    self.add(font.attr("typeface").unwrap_or_default());
                }
            }
        }
    }

    /// The `a:latin`, `a:ea` and `a:cs` typefaces of a part.
    fn typefaces(&mut self, part: &Element) {
        for element in part.descendants() {
            if element.namespace == MAIN_A && matches!(element.name.as_str(), "latin" | "ea" | "cs")
            {
                self.add(element.attr("typeface").unwrap_or_default());
            }
        }
    }
}

/// The families a pptx template embeds (`p:embeddedFont`), ASCII-lowercase: those whose regular
/// face (`p:regular`) is a part of the package, which its pptx output keeps (§3).
pub fn pptx_embedded(template: &Template) -> Result<HashSet<String>, Invalid> {
    if template.kind != Kind::Pptx {
        return Ok(HashSet::new());
    }
    let presentation = template.xml(&template.main)?.unwrap_or_default();
    let Some(list) = presentation.child(MAIN_P, "embeddedFontLst") else {
        return Ok(HashSet::new());
    };
    let parts: HashMap<String, String> = template
        .relationships(&template.main)?
        .into_iter()
        .filter(|r| !r.external && template.part(&r.target).is_some())
        .map(|r| (r.id, r.target))
        .collect();
    Ok(list
        .children_named(MAIN_P, "embeddedFont")
        .filter(|embedded| {
            embedded
                .child(MAIN_P, "regular")
                .and_then(|regular| regular.attr_ns(REL_NS, "id"))
                .is_some_and(|id| parts.contains_key(id))
        })
        .filter_map(|embedded| embedded.child(MAIN_P, "font")?.attr("typeface"))
        .map(str::to_ascii_lowercase)
        .collect())
}

/// The fonts a docx template embeds (`w:embedRegular`, `w:embedBold`, `w:embedItalic` and
/// `w:embedBoldItalic` in its font table), by family and style. They're read whatever the font
/// resolver finds, so an unreadable font table makes the template invalid either way (§3).
#[derive(Default)]
pub struct Embedded<'t> {
    /// Keyed by the family's ASCII-lowercase form and the style's index in [`EMBEDS`].
    fonts: HashMap<(String, usize), EmbeddedFont<'t>>,
}

/// A font table entry's embedding elements, by style: regular, bold, italic, bold italic.
const EMBEDS: [&str; 4] = [
    "embedRegular",
    "embedBold",
    "embedItalic",
    "embedBoldItalic",
];

/// A font a docx template embeds: its bytes as stored, and the key that de-obfuscates them where
/// its content type says they're obfuscated.
#[derive(Clone, Copy)]
pub struct EmbeddedFont<'t> {
    stored: &'t [u8],
    key: Option<[u8; 16]>,
}

impl<'t> Embedded<'t> {
    /// The fonts a docx template embeds, and none for other templates. A font whose relationship
    /// or part is missing, or whose key is unreadable, isn't embedded.
    pub fn read(template: &'t Template) -> Result<Embedded<'t>, Invalid> {
        let mut embedded = Embedded::default();
        if template.kind != Kind::Docx {
            return Ok(embedded);
        }
        let Some(part) = template.related(&template.main, "fontTable")? else {
            return Ok(embedded);
        };
        let Some(table) = template.xml(&part)? else {
            return Ok(embedded);
        };
        let targets: HashMap<String, String> = template
            .relationships(&part)?
            .into_iter()
            .filter(|r| !r.external)
            .map(|r| (r.id, r.target))
            .collect();
        for (font, (style, element)) in table
            .children_named(MAIN_W, "font")
            .flat_map(|font| EMBEDS.iter().enumerate().map(move |style| (font, style)))
        {
            let (Some(name), Some(embed)) =
                (font.attr_ns(MAIN_W, "name"), font.child(MAIN_W, element))
            else {
                continue;
            };
            let Some(target) = embed.attr_ns(REL_NS, "id").and_then(|id| targets.get(id)) else {
                continue;
            };
            let Some(stored) = template.part(target) else {
                continue;
            };
            let obfuscated = template
                .content_type(target)
                .is_some_and(|t| crate::template::media_type(t).eq_ignore_ascii_case(OBFUSCATED));
            let key = match obfuscated {
                true => match embed.attr_ns(MAIN_W, "fontKey").and_then(font_key) {
                    Some(key) => Some(key),
                    None => continue,
                },
                false => None,
            };
            // The first a family's name embeds in a style wins.
            embedded
                .fonts
                .entry((name.to_ascii_lowercase(), style))
                .or_insert(EmbeddedFont { stored, key });
        }
        Ok(embedded)
    }

    /// The regular font embedded for `family`, compared by its ASCII-lowercase form.
    pub fn regular(&self, family: &str) -> Option<EmbeddedFont<'t>> {
        self.style(family, false, false)
    }

    /// The font embedded for `family` in a style, compared by its ASCII-lowercase form.
    pub fn style(&self, family: &str, bold: bool, italic: bool) -> Option<EmbeddedFont<'t>> {
        let style = usize::from(bold) + 2 * usize::from(italic);
        self.fonts
            .get(&(family.to_ascii_lowercase(), style))
            .copied()
    }
}

impl EmbeddedFont<'_> {
    /// Its size in bytes, known before they're copied.
    pub fn size(&self) -> usize {
        self.stored.len()
    }

    /// Its bytes, de-obfuscated as ECMA-376 Part 1 §17.8.1 describes where they're stored
    /// obfuscated.
    pub fn bytes(&self) -> Vec<u8> {
        let mut bytes = self.stored.to_vec();
        if let Some(key) = &self.key {
            deobfuscate(&mut bytes, key);
        }
        bytes
    }
}

/// The key a `w:fontKey` GUID gives (§17.8.1): its sixteen bytes as written, reversed.
fn font_key(guid: &str) -> Option<[u8; 16]> {
    let hex: Vec<u8> = guid
        .bytes()
        .filter(|b| !matches!(b, b'{' | b'}' | b'-'))
        .collect();
    if hex.len() != 32 {
        return None;
    }
    let mut key = [0u8; 16];
    for (i, pair) in hex.chunks(2).enumerate() {
        let text = std::str::from_utf8(pair).ok()?;
        key[15 - i] = u8::from_str_radix(text, 16).ok()?;
    }
    Some(key)
}

/// Undoes Word's obfuscation: the font's first 32 bytes XORed with the key, twice over.
fn deobfuscate(bytes: &mut [u8], key: &[u8; 16]) {
    for (i, byte) in bytes.iter_mut().take(32).enumerate() {
        *byte ^= key[i % 16];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_font_key_is_the_guid_reversed() {
        let key = font_key("{00112233-4455-6677-8899-AABBCCDDEEFF}").unwrap();
        assert_eq!(
            key,
            [
                0xFF, 0xEE, 0xDD, 0xCC, 0xBB, 0xAA, 0x99, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22,
                0x11, 0x00
            ]
        );
        assert!(font_key("{not a guid}").is_none());
        let mut bytes = vec![0u8; 40];
        deobfuscate(&mut bytes, &key);
        assert_eq!(&bytes[..16], &key);
        assert_eq!(&bytes[16..32], &key);
        assert!(bytes[32..].iter().all(|&b| b == 0));
    }

    #[test]
    fn the_families_are_named_as_the_template_names_them() {
        // lint/144: the theme's fonts with its East Asian and complex ones, the default text style,
        // the table styles, the master's body style, its layouts' typefaces (a duplicate in another
        // case, a stand-in in lower case), the notes master's theme and text, and the handout
        // master's text; each once.
        let pptx = Template::read(include_bytes!(
            "../../../spec/conformance/lint/144-pptx-fonts-unresolved/brand.potx"
        ))
        .unwrap();
        assert_eq!(
            families(&pptx).unwrap(),
            [
                "Brand Display",
                "Brand Mincho",
                "Brand Sans",
                "Brand Naskh",
                "Brand Default",
                "Brand Table",
                "Source Serif 4",
                "calibri",
                "Broken Font",
                "Brand Gothic",
                "Brand Ghost",
                "Brand Remote",
                "Brand Lost",
                "Brand Notes",
                "Brand Notes Body",
                "Brand Handout",
            ]
        );
        // Of its embedded fonts, only the one whose regular face is in the package counts.
        assert_eq!(
            pptx_embedded(&pptx).unwrap(),
            HashSet::from(["brand sans".to_string()])
        );

        // lint/145: the theme's fonts, then the document defaults' four slots.
        let docx = Template::read(include_bytes!(
            "../../../spec/conformance/lint/145-docx-embedded-fonts/brand.dotx"
        ))
        .unwrap();
        assert_eq!(
            families(&docx).unwrap(),
            [
                "Brand Serif",
                "Brand Sans",
                "Brand Body",
                "Brand Ming",
                "Brand Arabic"
            ]
        );
        let embedded = Embedded::read(&docx).unwrap();
        assert!(embedded.regular("BRAND SERIF").is_some());
        assert!(embedded.regular("Brand Body").is_none());
        // Each style on its own: Brand Sans embeds regular and bold, not italic.
        assert!(embedded.style("brand sans", true, false).is_some());
        assert!(embedded.style("Brand Sans", false, true).is_none());
        assert!(embedded.style("Brand Serif", true, false).is_none());
    }
}
