//! `inspect_template` (markdown-spec.md §10.5): what a template offers, as the template report
//! (`spec/template-report.schema.json`), so agents can write markdown against its real layouts and
//! styles. Lengths are in points.

use compyla_core::diagnostic::Diagnostic;
use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value, json};

use crate::dom::{Element, MAIN_A, MAIN_P, MAIN_W, MAIN_X, REL_NS};
use crate::template::{Invalid, Kind, Template};

/// The report for `bytes`. An invalid template's report has `kind: null` and only its issue.
pub fn inspect(bytes: &[u8]) -> Value {
    match Template::read(bytes).and_then(|template| report(&template)) {
        Ok(report) => report,
        Err(Invalid(reason)) => json!({
            "kind": null,
            "theme": { "fonts": {}, "colors": {} },
            "fonts": [],
            "issues": [issue(Diagnostic::new(
                "template_invalid",
                format!("The template {}.", compyla_core::diagnostic::quoted(&reason, 300)),
            ))],
        }),
    }
}

fn issue(diagnostic: Diagnostic) -> Value {
    serde_json::to_value(diagnostic).expect("diagnostics serialize")
}

/// The fonts a template references, in the order first seen, with whether it embeds each.
#[derive(Default)]
struct Fonts {
    list: Vec<(String, bool)>,
    index: std::collections::HashMap<String, usize>,
}

impl Fonts {
    fn add(&mut self, family: &str, embedded: bool) {
        let family = family.trim();
        // `+mj-lt` and friends refer to the theme's fonts, which are listed themselves.
        if family.is_empty() || family.starts_with('+') {
            return;
        }
        match self.index.get(family) {
            Some(&at) => self.list[at].1 |= embedded,
            None => {
                self.index.insert(family.to_string(), self.list.len());
                self.list.push((family.to_string(), embedded));
            }
        }
    }

    fn to_json(&self) -> Value {
        Value::Array(
            self.list
                .iter()
                .map(|(family, embedded)| json!({ "family": family, "embedded": embedded }))
                .collect(),
        )
    }
}

/// The warnings a template earns wherever it is used (markdown-spec.md §10.4): `no_theme` without
/// a theme part (or with one that isn't an `a:theme`), and, for a docx template, `no_styles_xml`
/// without a styles part.
pub fn warnings(template: &Template) -> Result<Vec<Diagnostic>, Invalid> {
    let mut out = Vec::new();
    if theme(template)?.is_none() {
        out.push(no_theme());
    }
    if template.kind == Kind::Docx && template.related(&template.main, "styles")?.is_none() {
        out.push(no_styles_xml());
    }
    Ok(out)
}

/// The template's theme: the main part's, or a pptx's first slide master's.
pub(crate) fn theme(template: &Template) -> Result<Option<Element>, Invalid> {
    let part = match template.related(&template.main, "theme")? {
        Some(part) => Some(part),
        None => match masters(template)?.first() {
            Some(master) => template.related(master, "theme")?,
            None => None,
        },
    };
    // A part that isn't a theme counts as none (`no_theme`).
    Ok(part
        .map(|p| template.xml(&p))
        .transpose()?
        .flatten()
        .filter(|theme| theme.is(MAIN_A, "theme")))
}

fn no_theme() -> Diagnostic {
    Diagnostic::new(
        "no_theme",
        "The template has no theme part; default fonts and colors are used.",
    )
}

fn no_styles_xml() -> Diagnostic {
    Diagnostic::new(
        "no_styles_xml",
        "The template has no styles part; the house styles are used.",
    )
}

fn report(template: &Template) -> Result<Value, Invalid> {
    let mut issues = Vec::new();
    let mut fonts = Fonts::default();
    let main = template.main.clone();
    let theme = match theme(template)? {
        Some(theme) => theme_json(&theme, &mut fonts),
        None => {
            issues.push(issue(no_theme()));
            json!({ "fonts": {}, "colors": {} })
        }
    };

    let mut report = Map::new();
    report.insert("kind".into(), template.kind.name().into());
    report.insert("theme".into(), theme);
    match template.kind {
        Kind::Docx => docx(template, &mut report, &mut fonts, &mut issues)?,
        Kind::Pptx => pptx(template, &mut report, &mut fonts)?,
        Kind::Xlsx => {
            if let Some(styles) = template.related(&main, "styles")? {
                for font in template.xml(&styles)?.iter().flat_map(|s| s.descendants()) {
                    if font.is(MAIN_X, "name") {
                        fonts.add(font.attr("val").unwrap_or_default(), false);
                    }
                }
            }
        }
    }
    report.insert("fonts".into(), fonts.to_json());
    report.insert("issues".into(), Value::Array(issues));
    // Keys in the schema's order.
    let order = [
        "kind",
        "theme",
        "fonts",
        "styles",
        "page",
        "slideSize",
        "layouts",
        "issues",
    ];
    let mut ordered = Map::new();
    for key in order {
        if let Some(value) = report.remove(key) {
            ordered.insert(key.into(), value);
        }
    }
    Ok(Value::Object(ordered))
}

fn theme_json(theme: &Element, fonts: &mut Fonts) -> Value {
    let elements = theme.child(MAIN_A, "themeElements");
    let mut theme_fonts = Map::new();
    if let Some(scheme) = elements.and_then(|e| e.child(MAIN_A, "fontScheme")) {
        for (key, element) in [("major", "majorFont"), ("minor", "minorFont")] {
            let typeface = scheme
                .path(&[(MAIN_A, element), (MAIN_A, "latin")])
                .and_then(|latin| latin.attr("typeface"))
                .unwrap_or_default();
            if !typeface.is_empty() {
                theme_fonts.insert(key.into(), typeface.into());
                fonts.add(typeface, false);
            }
        }
    }
    let mut colors = Map::new();
    if let Some(scheme) = elements.and_then(|e| e.child(MAIN_A, "clrScheme")) {
        for slot in &scheme.children {
            if slot.namespace != MAIN_A || !crate::theme::SLOTS.contains(&slot.name.as_str()) {
                continue;
            }
            if let Some(color) = crate::theme::color(slot) {
                colors.insert(slot.name.clone(), color.into());
            }
        }
    }
    json!({ "fonts": theme_fonts, "colors": colors })
}

/// A length as JSON: an integer when it is whole.
fn points(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        json!(value as i64)
    } else {
        json!(value)
    }
}

/// An element's lengths in twips, or `None` unless every one is present, finite and accepted by
/// `valid`. An element counts only when complete (§6.8, §10.5, C67).
fn lengths<const N: usize>(
    element: Option<&Element>,
    attributes: [&str; N],
    valid: impl Fn(&str, f64) -> bool,
) -> Option<[f64; N]> {
    let element = element?;
    let mut values = [0.0; N];
    for (value, attribute) in values.iter_mut().zip(attributes) {
        *value = element
            .attr_ns(MAIN_W, attribute)?
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && valid(attribute, *v))?;
    }
    Some(values)
}

fn docx(
    template: &Template,
    report: &mut Map<String, Value>,
    fonts: &mut Fonts,
    issues: &mut Vec<Value>,
) -> Result<(), Invalid> {
    let main = &template.main;
    let mut styles = Vec::new();
    match template.related(main, "styles")? {
        Some(part) => {
            if let Some(root) = template.xml(&part)? {
                for style in root.children_named(MAIN_W, "style") {
                    let kind = style.attr_ns(MAIN_W, "type").unwrap_or("paragraph");
                    if !matches!(kind, "paragraph" | "character" | "table" | "numbering") {
                        continue;
                    }
                    let id = style.attr_ns(MAIN_W, "styleId").unwrap_or_default();
                    let name = style
                        .child(MAIN_W, "name")
                        .and_then(|n| n.attr_ns(MAIN_W, "val"))
                        .unwrap_or(id);
                    styles.push(json!({ "name": name, "id": id, "type": kind }));
                }
                for fonts_element in root.descendants() {
                    if fonts_element.is(MAIN_W, "rFonts") {
                        for attribute in ["ascii", "hAnsi"] {
                            if let Some(family) = fonts_element.attr_ns(MAIN_W, attribute) {
                                fonts.add(family, false);
                            }
                        }
                    }
                }
            }
        }
        None => issues.push(issue(no_styles_xml())),
    }
    if let Some(part) = template.related(main, "fontTable")?
        && let Some(table) = template.xml(&part)?
    {
        for font in table.children_named(MAIN_W, "font") {
            let embedded = font
                .children
                .iter()
                .any(|c| c.namespace == MAIN_W && c.name.starts_with("embed"));
            fonts.add(font.attr_ns(MAIN_W, "name").unwrap_or_default(), embedded);
        }
    }

    // The final section's page setup. Where it gives no complete size or margins, those the output
    // uses: A4 and 1,440 twips (§6.8, §10.5, C67), not Word's Letter.
    // The body can be large, so only the section is read into a tree.
    let path = [(MAIN_W, "document"), (MAIN_W, "body"), (MAIN_W, "sectPr")];
    let section = template.find_last(main, &path)?;
    let size = section.as_ref().and_then(|s| s.child(MAIN_W, "pgSz"));
    let margins = section.as_ref().and_then(|s| s.child(MAIN_W, "pgMar"));
    let [width, height] = lengths(size, ["w", "h"], |_, v| v > 0.0).unwrap_or([11_906.0, 16_838.0]);
    // Top and bottom may be negative (`ST_SignedTwipsMeasure`); the margins must leave room for
    // text on the page in effect, so a hostile template can't report a page with no text area.
    let [top, right, bottom, left] =
        lengths(margins, ["top", "right", "bottom", "left"], |side, v| {
            v >= 0.0 || side == "top" || side == "bottom"
        })
        .filter(|[top, right, bottom, left]| {
            left + right < width && top.abs() + bottom.abs() < height
        })
        .unwrap_or([1_440.0; 4]);
    report.insert("styles".into(), Value::Array(styles));
    report.insert(
        "page".into(),
        json!({
            "width": points(width / 20.0),
            "height": points(height / 20.0),
            "margins": {
                "top": points(top / 20.0),
                "right": points(right / 20.0),
                "bottom": points(bottom / 20.0),
                "left": points(left / 20.0),
            },
        }),
    );
    Ok(())
}

/// The parts a list of ids (`sldMasterId`, `sldLayoutId`) names through `source`'s relationships,
/// in list order, each once: a package can repeat ids to make a reader do the same work many times.
fn listed_parts(
    template: &Template,
    source: &str,
    list: Option<&Element>,
    item: &str,
) -> Result<Vec<String>, Invalid> {
    let targets: HashMap<String, String> = template
        .relationships(source)?
        .into_iter()
        .filter(|r| !r.external)
        .map(|r| (r.id, r.target))
        .collect();
    let mut seen = HashSet::new();
    Ok(list
        .into_iter()
        .flat_map(|list| list.children_named(MAIN_P, item))
        .filter_map(|id| targets.get(id.attr_ns(REL_NS, "id")?))
        .filter(|target| seen.insert(target.to_ascii_lowercase()))
        .cloned()
        .collect())
}

/// The slide masters, in `sldMasterIdLst` order.
/// The slide layouts a master lists.
pub(crate) fn layouts_of(
    template: &Template,
    master: &str,
    master_xml: &Element,
) -> Result<Vec<String>, Invalid> {
    listed_parts(
        template,
        master,
        master_xml.child(MAIN_P, "sldLayoutIdLst"),
        "sldLayoutId",
    )
}

pub(crate) fn masters(template: &Template) -> Result<Vec<String>, Invalid> {
    if template.kind != Kind::Pptx {
        return Ok(Vec::new());
    }
    let presentation = template.xml(&template.main)?.unwrap_or_default();
    listed_parts(
        template,
        &template.main,
        presentation.child(MAIN_P, "sldMasterIdLst"),
        "sldMasterId",
    )
}

fn pptx(
    template: &Template,
    report: &mut Map<String, Value>,
    fonts: &mut Fonts,
) -> Result<(), Invalid> {
    let presentation = template.xml(&template.main)?.unwrap_or_default();
    let size = presentation.child(MAIN_P, "sldSz");
    let emu = |attribute: &str, default: f64| {
        let value = size
            .and_then(|s| s.attr(attribute))
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(default);
        points(value / 12_700.0)
    };
    // PowerPoint's default when the size is missing: 16:9 at 13.333 × 7.5 inches.
    report.insert(
        "slideSize".into(),
        json!({ "width": emu("cx", 12_192_000.0), "height": emu("cy", 6_858_000.0) }),
    );
    if let Some(list) = presentation.child(MAIN_P, "embeddedFontLst") {
        for embedded in list.children_named(MAIN_P, "embeddedFont") {
            if let Some(font) = embedded.child(MAIN_P, "font") {
                fonts.add(font.attr("typeface").unwrap_or_default(), true);
            }
        }
    }

    let mut layouts = Vec::new();
    let masters = listed_parts(
        template,
        &template.main,
        presentation.child(MAIN_P, "sldMasterIdLst"),
        "sldMasterId",
    )?;
    // A layout shared by two masters is reported once.
    let mut seen = HashSet::new();
    for master in masters {
        let Some(master_xml) = template.xml(&master)? else {
            continue;
        };
        add_typefaces(&master_xml, fonts);
        let parts = listed_parts(
            template,
            &master,
            master_xml.child(MAIN_P, "sldLayoutIdLst"),
            "sldLayoutId",
        )?;
        for part in parts {
            if !seen.insert(part.to_ascii_lowercase()) {
                continue;
            }
            let Some(layout) = template.xml(&part)? else {
                continue;
            };
            add_typefaces(&layout, fonts);
            layouts.push(layout_json(&layout));
        }
    }
    report.insert("layouts".into(), Value::Array(layouts));
    Ok(())
}

fn add_typefaces(part: &Element, fonts: &mut Fonts) {
    for element in part.descendants() {
        if element.namespace == MAIN_A && matches!(element.name.as_str(), "latin" | "ea" | "cs") {
            fonts.add(element.attr("typeface").unwrap_or_default(), false);
        }
    }
}

fn layout_json(layout: &Element) -> Value {
    let name = layout
        .child(MAIN_P, "cSld")
        .and_then(|c| c.attr("name"))
        .unwrap_or_default();
    let mut placeholders = Vec::new();
    if let Some(tree) = layout.path(&[(MAIN_P, "cSld"), (MAIN_P, "spTree")]) {
        for shape in tree.descendants() {
            if shape.namespace != MAIN_P
                || !matches!(shape.name.as_str(), "sp" | "pic" | "graphicFrame" | "cxnSp")
            {
                continue;
            }
            let Some(properties) = shape
                .children
                .iter()
                .find(|c| c.namespace == MAIN_P && c.name.starts_with("nv"))
            else {
                continue;
            };
            let Some(placeholder) = properties.path(&[(MAIN_P, "nvPr"), (MAIN_P, "ph")]) else {
                continue;
            };
            let shape_name = properties
                .children
                .iter()
                .find(|c| {
                    c.namespace == MAIN_P
                        && c.name.starts_with("cNv")
                        && c.name.ends_with("Pr")
                        && c.attr("name").is_some()
                })
                .and_then(|c| c.attr("name"))
                .unwrap_or_default();
            // ST_PlaceholderType; `obj` when the template omits it or gives another value.
            const TYPES: [&str; 16] = [
                "title", "body", "ctrTitle", "subTitle", "dt", "sldNum", "ftr", "hdr", "obj",
                "chart", "tbl", "clipArt", "dgm", "media", "sldImg", "pic",
            ];
            let kind = placeholder
                .attr("type")
                .filter(|kind| TYPES.contains(kind))
                .unwrap_or("obj");
            let mut entry = Map::new();
            entry.insert("type".into(), kind.into());
            if let Some(index) = placeholder.attr("idx").and_then(|i| i.parse::<u64>().ok()) {
                entry.insert("index".into(), index.into());
            }
            entry.insert("name".into(), shape_name.into());
            placeholders.push(Value::Object(entry));
        }
    }
    let mut entry = Map::new();
    entry.insert("name".into(), name.into());
    if let Some(kind) = layout.attr("type") {
        entry.insert("type".into(), kind.into());
    }
    entry.insert("placeholders".into(), Value::Array(placeholders));
    Value::Object(entry)
}
