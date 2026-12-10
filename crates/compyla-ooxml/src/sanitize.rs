//! Active and external content removed from the template parts an output keeps (markdown-spec.md
//! §10.4, C58): relationships with an external target other than hyperlinks, hyperlinks §4.5
//! doesn't allow and actions that run something, OLE objects and ActiveX controls, together with
//! what refers to them. A part with nothing to remove stays byte for byte; in one with something,
//! everything else stays as it was. Relationships the output drops for its own reasons (a deck's,
//! to the template's slides, C60) go the same way, unreported.
//!
//! A docx template's parts are read the same way, with WordprocessingML's and VML's vocabulary
//! (C70): objects and controls in `w:object` and `w:pict`, imported content and sub-documents,
//! fields whose type isn't allowed (each keeping its result), `w:hyperlink` and VML links, and the
//! settings' attached template, mail merge and `w:updateFields`.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use compyla_core::diagnostic::CAP;
use compyla_core::parse::destination_allowed;
use quick_xml::NsReader;
use quick_xml::events::Event;
use quick_xml::name::ResolveResult;

use crate::dom::{self, Error, MAIN_A, MAIN_P, MAIN_W, PACKAGE_RELS, REL_NS};
use crate::template::{self, Invalid, Relationship, Template};

const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
/// VML names relationships with `o:relid` as well as `r:id`.
const VML_OFFICE: &str = "urn:schemas-microsoft-com:office:office";
/// Strict OOXML's namespaces for PresentationML, DrawingML and relationship attributes: read like
/// the Transitional ones, so nothing in a Strict part goes unseen.
const STRICT_P: &str = "http://purl.oclc.org/ooxml/presentationml/main";
const STRICT_A: &str = "http://purl.oclc.org/ooxml/drawingml/main";
const STRICT_REL_NS: &str = "http://purl.oclc.org/ooxml/officeDocument/relationships";
/// Strict WordprocessingML, read like the Transitional one (C70).
const STRICT_W: &str = "http://purl.oclc.org/ooxml/wordprocessingml/main";
/// VML, which Word writes inline in its parts (C70).
const VML: &str = "urn:schemas-microsoft-com:vml";
/// The field types that stay (§10.4, C70), sorted for a binary search: they only read the
/// document, its properties, the clock or the user's name, number things or format a result.
const FIELDS: [&str; 59] = [
    "=",
    "ADVANCE",
    "AUTHOR",
    "AUTONUM",
    "AUTONUMLGL",
    "AUTONUMOUT",
    "BARCODE",
    "BIDIOUTLINE",
    "COMMENTS",
    "COMPARE",
    "CREATEDATE",
    "DATE",
    "DISPLAYBARCODE",
    "DOCPROPERTY",
    "DOCVARIABLE",
    "EDITTIME",
    "EQ",
    "FILENAME",
    "FILESIZE",
    "FORMCHECKBOX",
    "FORMDROPDOWN",
    "FORMTEXT",
    "GOTOBUTTON",
    "HYPERLINK",
    "IF",
    "INDEX",
    "INFO",
    "KEYWORDS",
    "LASTSAVEDBY",
    "LISTNUM",
    "NOTEREF",
    "NUMCHARS",
    "NUMPAGES",
    "NUMWORDS",
    "PAGE",
    "PAGEREF",
    "PRINTDATE",
    "QUOTE",
    "REF",
    "REVNUM",
    "SAVEDATE",
    "SECTION",
    "SECTIONPAGES",
    "SEQ",
    "SET",
    "STYLEREF",
    "SUBJECT",
    "SYMBOL",
    "TA",
    "TC",
    "TEMPLATE",
    "TIME",
    "TITLE",
    "TOA",
    "TOC",
    "USERADDRESS",
    "USERINITIALS",
    "USERNAME",
    "XE",
];
/// The hyperlink relationship type, Transitional and Strict, compared exactly: a type that only
/// ends like one isn't one.
const HYPERLINK: [&str; 2] = [
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink",
    "http://purl.oclc.org/ooxml/officeDocument/relationships/hyperlink",
];
/// The hyperlink actions that only navigate; any other runs something (a program, a macro, an
/// object's verb).
const NAVIGATION: [&str; 7] = [
    "noaction",
    "hlinkshowjump",
    "hlinksldjump",
    "hlinkpres",
    "hlinkfile",
    "customshow",
    "media",
];
/// The most removals one part reports: the diagnostic cap's worth and one more, so the cap still
/// applies (§11.2) without holding what it would drop (§12.1).
pub const REPORTED: usize = CAP + 1;

/// Something removed from a part: each is one `template_content_removed`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Removed {
    /// An OLE object, embedded or linked.
    OleObject,
    /// An ActiveX control.
    ActiveX,
    /// An Office add-in (web extension), which runs code from wherever its manifest names.
    AddIn,
    /// A relationship with an external target, other than a hyperlink: its type (its last
    /// segment, or the whole type when that only ends like the hyperlink type) and target.
    External { kind: String, target: String },
    /// A hyperlink relationship that something other than a hyperlink refers to: its target.
    Misused { target: String },
    /// A hyperlink whose destination §4.5 doesn't allow.
    Hyperlink { target: String },
    /// A hyperlink action that runs something rather than navigating.
    Action { action: String },
    /// A field whose type isn't allowed: its type as written, empty when computed by a nested
    /// field or missing (C70).
    Field { kind: String },
    /// Content Word imports on open (`w:altChunk`).
    Imported,
    /// A sub-document (`w:subDoc`).
    SubDocument,
    /// An attached template (`w:attachedTemplate`): its target.
    AttachedTemplate { target: String },
    /// A mail merge, with its data source, connection string and query.
    MailMerge,
    /// A VML image or fill read from a location rather than the package (`src`, `o:href`): the
    /// location.
    LinkedImage { target: String },
    /// A form field's entry or exit macro: the macro's name.
    Macro { name: String },
    /// A transform applied on saving (`w:saveThroughXslt`).
    Transform,
    /// A frame set, which loads other documents (`w:frameset`).
    Frames,
}

/// A template part without its active and external content.
#[derive(Debug, Clone)]
pub struct Part {
    /// The relationships it keeps.
    pub relationships: Vec<Relationship>,
    /// Its new bytes, when something in it was removed.
    pub xml: Option<Vec<u8>>,
    /// Its relationships part's new bytes, when a relationship was removed.
    pub rels: Option<Vec<u8>>,
    /// What was removed: objects and actions in document order, then relationships in their
    /// order; at most `REPORTED`.
    pub removed: Vec<Removed>,
}

/// `name` from `template`, without active or external content (§10.4), and without the
/// relationships `dropped` names, which the output removes for its own reasons, with what refers to
/// them as with external content. Those aren't reported, unless §10.4 removes them whatever refers
/// to them (an external target, an object's type, a destination §4.5 refuses). The relationships
/// `released` names go unreported whatever their type: only content the output removed (a docx
/// template's body, C70) referred to them.
pub fn part(
    template: &Template,
    name: &str,
    dropped: &dyn Fn(&Relationship) -> bool,
    released: &dyn Fn(&Relationship) -> bool,
) -> Result<Part, Invalid> {
    let relationships = template.relationships(name)?;
    let released: Vec<bool> = relationships.iter().map(released).collect();
    let unchanged = |relationships| {
        Ok(Part {
            relationships,
            xml: None,
            rels: None,
            removed: Vec::new(),
        })
    };
    // Relationships that go whatever refers to them: by type, or because the output drops them,
    // which goes the same way but unreported. Then hyperlinks, which go if anything but a hyperlink
    // refers to them; and embedded data, which goes unless something kept refers to it.
    let by_type: Vec<bool> = relationships
        .iter()
        .zip(&released)
        .map(|(r, &released)| !released && removable(r))
        .collect();
    let by_output: Vec<bool> = relationships
        .iter()
        .zip(&by_type)
        .zip(&released)
        .map(|((r, &by_type), &released)| released || (!by_type && dropped(r)))
        .collect();
    let mut removable = ids(&relationships, &by_type);
    let silent = ids(&relationships, &by_output);
    let hyperlinks: HashSet<&str> = relationships
        .iter()
        .zip(&released)
        .filter(|(r, released)| !**released && is_hyperlink(r) && !removable.contains(r.id.trim()))
        .map(|(r, _)| r.id.trim())
        .collect();
    let text = if is_xml(template, name) {
        let data = template.part(name).unwrap_or_default();
        Some(dom::utf8_document(data).map_err(|error| invalid(name, error))?)
    } else {
        None
    };
    // Every kept XML part is read: an object, a control or an action is found by what it is,
    // however it is written (character references and all), whatever it refers to.
    if text.is_none()
        && !by_type.contains(&true)
        && !by_output.contains(&true)
        && !relationships.iter().any(is_embedding)
    {
        return unchanged(relationships);
    }
    let nodes = match &text {
        Some(text) => nodes(text).map_err(|error| invalid(name, error))?,
        None => Vec::new(),
    };

    // Every pass below is linear: a hostile part may have as many elements as §12.1 allows.
    let extents = Extents::new(&nodes);

    // A relationship of the hyperlink type is a hyperlink only where hyperlinks refer to it.
    for node in nodes.iter().filter(|node| !node.is_hyperlink()) {
        for (_, id) in &node.refs {
            if let Some(&id) = hyperlinks.get(id.as_str()) {
                removable.insert(id);
            }
        }
    }

    // OLE objects (the graphic frame holding one, or in docx the `w:object` or `w:pict`), ActiveX
    // controls, actions that run something, and in docx imported content, sub-documents, an
    // attached template and a mail merge, each once: these are reported, and what they refer to
    // goes with them.
    // Each id's first relationship, looked up once per reference: a hostile part may repeat an
    // element as often as §12.1 allows.
    let mut targets: HashMap<&str, &str> = HashMap::new();
    for relationship in &relationships {
        targets
            .entry(relationship.id.trim())
            .or_insert(&relationship.target);
    }
    let target = |node: &Node| {
        node.refs
            .iter()
            .find_map(|(_, id)| targets.get(id.as_str()))
            .map(|target| target.to_string())
            .unwrap_or_default()
    };
    let mut reported: Vec<(usize, Removed)> = Vec::new();
    let mut roots: HashSet<usize> = HashSet::new();
    for (index, node) in nodes.iter().enumerate() {
        let container = extents.object[index].filter(|&c| c != index);
        let held = |c: usize| {
            nodes[c].is_w("object")
                || (nodes[c].is_w("pict") && (node.is_o("OLEObject") || node.is_w("control")))
        };
        let control = |c: usize| {
            if extents.control[c] {
                Removed::ActiveX
            } else {
                Removed::OleObject
            }
        };
        let found = if node.is_p("oleObj") {
            let frame = extents.frame[index].unwrap_or(index);
            Some((extents.of(frame), Removed::OleObject))
        } else if node.is_p("control") {
            Some((extents.of(index), Removed::ActiveX))
        } else if node.is_w("object")
            || (node.is_w("pict") && (extents.control[index] || extents.ole[index]))
        {
            Some((extents.of(index), control(index)))
        } else if node.is_o("OLEObject")
            || node.is_w("objectEmbed")
            || node.is_w("objectLink")
            || node.is_w("control")
        {
            // Inside a `w:object`, or a `w:pict` it makes an object, the container is reported.
            match container.filter(|&c| held(c)) {
                Some(_) => None,
                None if node.is_w("control") => Some((extents.of(index), Removed::ActiveX)),
                None => Some((extents.of(index), Removed::OleObject)),
            }
        } else if node.is_w("altChunk") {
            Some((extents.of(index), Removed::Imported))
        } else if node.is_w("subDoc") {
            Some((extents.of(index), Removed::SubDocument))
        } else if node.is_w("attachedTemplate") {
            let target = target(node);
            Some((extents.of(index), Removed::AttachedTemplate { target }))
        } else if node.is_w("mailMerge") {
            Some((extents.of(index), Removed::MailMerge))
        } else if node.is_w("entryMacro") || node.is_w("exitMacro") {
            let name = node.macro_name.clone().unwrap_or_default();
            Some((extents.of(index), Removed::Macro { name }))
        } else if node.is_w("saveThroughXslt") {
            Some((extents.of(index), Removed::Transform))
        } else if node.is_w("frameset") {
            Some((extents.of(index), Removed::Frames))
        } else if let Some(action) = node.action.as_deref().filter(|a| !navigates(a)) {
            let action = action.to_string();
            Some((extents.of(index), Removed::Action { action }))
        } else {
            None
        };
        if let Some((root, what)) = found
            && roots.insert(root)
        {
            reported.push((root, what));
        }
    }
    let in_reported = mark(&nodes, &roots);
    // Reported in document order with the objects: only those not inside one.
    reported.retain(|(root, _)| !nodes[*root].parent.is_some_and(|p| in_reported[p]));
    // Fields and VML locations, reported once per alternate (below).
    let mut branched: Vec<(usize, Removed)> = Vec::new();

    // VML locations: a hyperlink §4.5 refuses, and an image or fill read from outside the package,
    // lose their attribute (C70).
    let mut strip: HashMap<usize, HashSet<String>> = HashMap::new();
    for (index, node) in nodes.iter().enumerate() {
        if in_reported[index] {
            continue;
        }
        for (key, link) in &node.links {
            let what = match link {
                Link::Href(target) if !destination_allowed(target) => Removed::Hyperlink {
                    target: target.clone(),
                },
                Link::Href(_) => continue,
                Link::Source(target) => Removed::LinkedImage {
                    target: target.clone(),
                },
            };
            strip.entry(index).or_default().insert(key.clone());
            branched.push((index, what));
        }
    }

    // Fields whose type isn't allowed keep their result (C70); the settings' links to an attached
    // template's styles and updating on open go unreported, as does each field's `w:dirty`.
    let fields = fields(&nodes).map_err(|why| Invalid(format!("{why} in `{name}`")))?;
    for (anchor, kind) in fields.refused {
        if !in_reported[anchor] {
            branched.push((anchor, Removed::Field { kind }));
        }
    }
    roots.extend(fields.roots);
    reported.extend(once_per_alternate(&nodes, branched));
    for (index, node) in nodes.iter().enumerate() {
        if node.is_w("linkStyles") || node.is_w("useXSLTWhenSaving") || node.is_w("updateFields") {
            roots.insert(index);
        }
        if let Some(key) = &node.dirty {
            strip.entry(index).or_default().insert(key.clone());
        }
    }

    // What refers to a removed relationship: a picture's blip (and in docx a VML image or fill)
    // loses the attribute naming it, as does a `w:hyperlink`, which keeps its runs, and the root,
    // which can't go; anything else is removed.
    for (index, node) in nodes.iter().enumerate() {
        if in_reported[index] {
            continue;
        }
        let keys: HashSet<String> = node
            .refs
            .iter()
            .filter(|(_, id)| removable.contains(id.as_str()) || silent.contains(id.as_str()))
            .map(|(key, _)| key.clone())
            .collect();
        if keys.is_empty() {
            continue;
        }
        let root = extents.of(index);
        if node.is_a("blip")
            || node.is_v("imagedata")
            || node.is_v("fill")
            || node.is_w("hyperlink")
            || nodes[root].parent.is_none()
        {
            strip.entry(index).or_default().extend(keys);
        } else {
            roots.insert(root);
        }
    }

    // Animations of a removed shape go too.
    let inside = mark(&nodes, &roots);
    let shapes: HashSet<&str> = nodes
        .iter()
        .enumerate()
        .filter(|(index, node)| inside[*index] && node.name == "cNvPr")
        .filter_map(|(_, node)| node.key.as_deref())
        .collect();
    for (index, node) in nodes.iter().enumerate() {
        if !inside[index]
            && node.is_p("spTgt")
            && node.key.as_deref().is_some_and(|id| shapes.contains(id))
        {
            roots.insert(extents.of(index));
        }
    }

    // A control list left empty goes too.
    let inside = mark(&nodes, &roots);
    let (mut children, mut gone) = (vec![0usize; nodes.len()], vec![0usize; nodes.len()]);
    for (index, node) in nodes.iter().enumerate() {
        if let Some(parent) = node.parent {
            children[parent] += 1;
            gone[parent] += usize::from(inside[index]);
        }
    }
    for (index, node) in nodes.iter().enumerate() {
        if node.is_p("controls")
            && !inside[index]
            && children[index] > 0
            && gone[index] == children[index]
        {
            roots.insert(index);
        }
    }
    // The root element can't go: a part that is only active content isn't a usable template part.
    if roots.iter().any(|&root| nodes[root].parent.is_none()) {
        return Err(Invalid(format!(
            "has active or external content as the whole of `{name}`"
        )));
    }
    let inside = mark(&nodes, &roots);
    strip.retain(|index, _| !inside[*index]);

    // Relationships only removed content used go with it, and so does embedded data nothing kept
    // refers to. A relationship something reported refers to is that report's.
    let (mut within, mut outside, mut owned) = (HashSet::new(), HashSet::new(), HashSet::new());
    for (index, node) in nodes.iter().enumerate() {
        let stripped = strip.get(&index);
        for (key, id) in &node.refs {
            if inside[index] {
                within.insert(id.as_str());
            } else if !stripped.is_some_and(|keys| keys.contains(key)) {
                outside.insert(id.as_str());
            }
            if in_reported[index] {
                owned.insert(id.as_str());
            }
        }
    }
    // Removed as active or external content, which is reported, or dropped by the output.
    let removed_here = |index: usize, r: &Relationship| {
        by_type[index] || (!r.id.trim().is_empty() && removable.contains(r.id.trim()))
    };
    let dropped_here = |index: usize, r: &Relationship| {
        by_output[index] || (!r.id.trim().is_empty() && silent.contains(r.id.trim()))
    };
    // Which relationships go, by position: ids needn't be there, or unique.
    let gone: Vec<bool> = relationships
        .iter()
        .enumerate()
        .map(|(index, r)| {
            let id = r.id.trim();
            removed_here(index, r)
                || dropped_here(index, r)
                || (within.contains(id) && !outside.contains(id))
                || (is_embedding(r) && !outside.contains(id))
        })
        .collect();

    // One report per object, action, field or VML location, in document order, and one per
    // removed relationship that isn't one's.
    reported.sort_by_key(|(index, _)| *index);
    let mut removed: Vec<Removed> = reported
        .into_iter()
        .map(|(_, what)| what)
        .take(REPORTED)
        .collect();
    for (index, relationship) in relationships.iter().enumerate() {
        if removed.len() >= REPORTED {
            break;
        }
        let id = relationship.id.trim();
        if !removed_here(index, relationship) || by_output[index] || owned.contains(id) {
            continue;
        }
        let kind = suffix(&relationship.kind);
        let target = || relationship.target.clone();
        removed.push(if kind.eq_ignore_ascii_case("oleObject") {
            Removed::OleObject
        } else if kind.eq_ignore_ascii_case("control") {
            Removed::ActiveX
        } else if kind.eq_ignore_ascii_case("webextension") {
            Removed::AddIn
        } else if kind.eq_ignore_ascii_case("aFChunk") {
            Removed::Imported
        } else if kind.eq_ignore_ascii_case("subDocument") {
            Removed::SubDocument
        } else if kind.eq_ignore_ascii_case("attachedTemplate") {
            Removed::AttachedTemplate { target: target() }
        } else if kind.eq_ignore_ascii_case("vmlDrawing") && !relationship.external {
            // A legacy drawing of the objects and controls, which are reported themselves.
            continue;
        } else if is_hyperlink(relationship) && destination_allowed(&relationship.target) {
            Removed::Misused { target: target() }
        } else if is_hyperlink(relationship) {
            Removed::Hyperlink { target: target() }
        } else {
            // A type that only ends like the hyperlink type is shown whole.
            let kind = if kind.eq_ignore_ascii_case("hyperlink") {
                relationship.kind.as_str()
            } else {
                kind
            };
            Removed::External {
                kind: kind.to_string(),
                target: target(),
            }
        });
    }

    // A refused simple field is replaced by its content, unless it goes whole.
    let unwrap: Vec<usize> = fields
        .unwrap
        .into_iter()
        .filter(|&index| !inside[index])
        .collect();
    // The root element can't be replaced by its content either: that is no longer one element.
    if unwrap.iter().any(|&index| nodes[index].parent.is_none()) {
        return Err(Invalid(format!(
            "has active or external content as the whole of `{name}`"
        )));
    }
    for index in &unwrap {
        strip.remove(index);
    }
    let xml = match &text {
        Some(text) if !roots.is_empty() || !strip.is_empty() || !unwrap.is_empty() => {
            let mut edits: Vec<(Range<usize>, Vec<u8>)> = roots
                .iter()
                .filter(|&&root| !nodes[root].parent.is_some_and(|p| inside[p]))
                .map(|&root| (nodes[root].span.clone(), Vec::new()))
                .collect();
            for &index in &unwrap {
                let node = &nodes[index];
                if node.close >= node.span.end {
                    edits.push((node.span.clone(), Vec::new()));
                } else {
                    edits.push((node.open.clone(), Vec::new()));
                    edits.push((node.close..node.span.end, Vec::new()));
                }
            }
            for (index, keys) in &strip {
                let open = nodes[*index].open.clone();
                let tag = without_attributes(&text[open.clone()], keys)
                    .map_err(|error| invalid(name, error))?;
                edits.push((open, tag));
            }
            Some(splice(text, edits))
        }
        _ => None,
    };
    let rels = if !gone.contains(&true) {
        None
    } else {
        let part = template::relationships_part(name);
        let data = dom::utf8_document(template.part(&part).unwrap_or_default())
            .map_err(|error| invalid(&part, error))?;
        // The relationships are the root's `Relationship` children, in order, as
        // template::Template::relationships reads them.
        let edits = nodes_of(&data, &part)?
            .iter()
            .filter(|node| node.parent == Some(0) && node.is(PACKAGE_RELS, "Relationship"))
            .zip(&gone)
            .filter(|(_, gone)| **gone)
            .map(|(node, _)| (node.span.clone(), Vec::new()))
            .collect();
        Some(splice(&data, edits))
    };
    Ok(Part {
        relationships: relationships
            .into_iter()
            .zip(gone)
            .filter_map(|(r, gone)| (!gone).then_some(r))
            .collect(),
        xml,
        rels,
        removed,
    })
}

/// A relationship §10.4 removes whatever refers to it: an external target other than a
/// hyperlink's; a hyperlink to a destination §4.5 doesn't allow; an OLE object, an ActiveX control,
/// the legacy VML drawing that only draws them, or an Office add-in, wherever it is. Types other
/// than the hyperlink compare without case, by their last segment, so the Strict namespace counts
/// too.
fn removable(relationship: &Relationship) -> bool {
    let kind = suffix(&relationship.kind);
    if is_hyperlink(relationship) {
        return !destination_allowed(&relationship.target);
    }
    relationship.external
        || [
            "oleObject",
            "control",
            "vmlDrawing",
            "webextension",
            "aFChunk",
            "subDocument",
            "attachedTemplate",
        ]
        .iter()
        .any(|k| kind.eq_ignore_ascii_case(k))
}

/// The ids of the relationships `flags` marks, trimmed, as references compare them. An Id-less
/// relationship has the id "", which nothing can refer to, so it's left out.
fn ids<'r>(relationships: &'r [Relationship], flags: &[bool]) -> HashSet<&'r str> {
    relationships
        .iter()
        .zip(flags)
        .filter(|(r, flag)| **flag && !r.id.trim().is_empty())
        .map(|(r, _)| r.id.trim())
        .collect()
}

fn is_hyperlink(relationship: &Relationship) -> bool {
    HYPERLINK.contains(&relationship.kind.as_str())
}

/// Embedded data: an embedded package (an OLE object's or a chart's), or an ActiveX control's.
fn is_embedding(relationship: &Relationship) -> bool {
    let kind = suffix(&relationship.kind);
    kind.eq_ignore_ascii_case("package") || kind.eq_ignore_ascii_case("activeXControlBinary")
}

/// Whether a hyperlink `action` only navigates: none, or `ppaction://` and a navigation verb, up
/// to its query, compared without case.
fn navigates(action: &str) -> bool {
    let action = action.to_ascii_lowercase();
    action.is_empty()
        || action.strip_prefix("ppaction://").is_some_and(|rest| {
            let verb = rest.split('?').next().unwrap_or_default();
            NAVIGATION.contains(&verb)
        })
}

fn suffix(kind: &str) -> &str {
    kind.rsplit('/').next().unwrap_or_default()
}

/// Whether `name` is read as XML: by its name or content type, or by what it holds, since a layout
/// is parsed as one whatever it is called. A part that doesn't decode as UTF-8 or UTF-16, or
/// doesn't start with `<` past byte order marks and whitespace, is data.
fn is_xml(template: &Template, name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let declared = lower.ends_with(".xml")
        || lower.ends_with(".vml")
        || template
            .content_type(name)
            .is_some_and(|t| template::media_type(t).ends_with("xml"));
    declared || template.part(name).is_some_and(looks_like_xml)
}

/// Whether `data` is UTF-8 or UTF-16 text, all of it, whose first character past byte order marks
/// and whitespace is `<`: what a lenient reader would read as XML, so it is read here too, and
/// refused if it isn't well-formed. Without a byte order mark, UTF-16 is recognised only as dom
/// recognises it, by `<?`.
fn looks_like_xml(data: &[u8]) -> bool {
    fn opens(mut chars: impl Iterator<Item = char>) -> bool {
        chars.find(|c| !(c.is_ascii_whitespace() || *c == '\u{FEFF}')) == Some('<')
    }
    let utf16 = |data: &[u8], little: bool| {
        let (pairs, odd) = data.as_chunks::<2>();
        let units = pairs.iter().map(|&pair| {
            if little {
                u16::from_le_bytes(pair)
            } else {
                u16::from_be_bytes(pair)
            }
        });
        odd.is_empty()
            && char::decode_utf16(units)
                .collect::<Result<String, _>>()
                .is_ok_and(|text| opens(text.chars()))
    };
    match data {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, true),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, false),
        [b'<', 0x00, b'?', 0x00, ..] => utf16(data, true),
        [0x00, b'<', 0x00, b'?', ..] => utf16(data, false),
        _ => std::str::from_utf8(data).is_ok_and(|text| opens(text.chars())),
    }
}

fn invalid(name: &str, error: Error) -> Invalid {
    match error {
        Error::Dtd => Invalid(format!("has a DTD in `{name}`")),
        Error::TooLarge => Invalid(format!(
            "has more than {} elements in `{name}`",
            dom::MAX_ELEMENTS
        )),
        Error::Malformed(why) => Invalid(format!("has malformed XML in `{name}`: {why}")),
    }
}

/// An element of a part, in document order: every parent comes before its children.
struct Node {
    namespace: String,
    name: String,
    /// The whole element, and its start tag.
    span: Range<usize>,
    open: Range<usize>,
    parent: Option<usize>,
    /// The attributes naming a relationship: each one's qualified name, and the id.
    refs: Vec<(String, String)>,
    /// A shape's id (`cNvPr`), an animation target's (`p:spTgt`), or a relationship's (`Id`).
    key: Option<String>,
    /// A hyperlink's action (`ppaction://…`), if it has one.
    action: Option<String>,
    /// Where its end tag starts: its span's end when it has none.
    close: usize,
    /// A field's instruction: the text of a `w:instrText` or `w:delInstrText`, or a
    /// `w:fldSimple`'s `w:instr` (C70).
    instruction: Option<String>,
    /// A `w:fldChar`'s kind.
    field: Option<FieldChar>,
    /// The qualified name of a field character's or a simple field's `w:dirty`.
    dirty: Option<String>,
    /// A VML element's locations: each attribute's qualified name and what it names (C70).
    links: Vec<(String, Link)>,
    /// A form field macro's name (`w:entryMacro`, `w:exitMacro`).
    macro_name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FieldChar {
    Begin,
    Separate,
    End,
}

/// A location a VML attribute names.
#[derive(Debug, Clone)]
enum Link {
    /// A shape's hyperlink (`href`).
    Href(String),
    /// An image or fill read from a location (`src`, `o:href`).
    Source(String),
}

impl Node {
    fn is(&self, namespace: &str, name: &str) -> bool {
        self.namespace == namespace && self.name == name
    }

    /// A PresentationML element, Transitional or Strict.
    fn is_p(&self, name: &str) -> bool {
        self.name == name && (self.namespace == MAIN_P || self.namespace == STRICT_P)
    }

    /// A DrawingML element, Transitional or Strict.
    fn is_a(&self, name: &str) -> bool {
        self.name == name && (self.namespace == MAIN_A || self.namespace == STRICT_A)
    }

    /// A WordprocessingML element, Transitional or Strict.
    fn is_w(&self, name: &str) -> bool {
        self.name == name && (self.namespace == MAIN_W || self.namespace == STRICT_W)
    }

    /// A VML element.
    fn is_v(&self, name: &str) -> bool {
        self.name == name && self.namespace == VML
    }

    /// A VML Office element.
    fn is_o(&self, name: &str) -> bool {
        self.name == name && self.namespace == VML_OFFICE
    }

    /// An element that is a hyperlink: DrawingML's, and in docx `w:hyperlink` (C70).
    fn is_hyperlink(&self) -> bool {
        self.is_a("hlinkClick")
            || self.is_a("hlinkHover")
            || self.is_a("hlinkMouseOver")
            || self.is_w("hyperlink")
    }

    /// A field instruction's text element.
    fn is_instruction_text(&self) -> bool {
        self.is_w("instrText") || self.is_w("delInstrText")
    }
}

fn nodes_of(text: &[u8], name: &str) -> Result<Vec<Node>, Invalid> {
    nodes(text).map_err(|error| invalid(name, error))
}

/// A part's elements, with the limits `dom` holds every part to (§12.1).
fn nodes(text: &[u8]) -> Result<Vec<Node>, Error> {
    let mut reader = NsReader::from_reader(text);
    reader.config_mut().trim_text(false);
    reader
        .resolver_mut()
        .set_max_namespace_bindings(dom::MAX_BINDINGS);
    let mut nodes: Vec<Node> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    let mut buffer = Vec::new();
    loop {
        let before = reader.buffer_position() as usize;
        let event = reader
            .read_event_into(&mut buffer)
            .map_err(|e| Error::Malformed(e.to_string()))?;
        let after = reader.buffer_position() as usize;
        match &event {
            Event::Start(start) | Event::Empty(start) => {
                if nodes.len() >= dom::MAX_ELEMENTS {
                    return Err(Error::TooLarge);
                }
                // Exactly one root element, as dom reads parts.
                if open.is_empty() && !nodes.is_empty() {
                    return Err(Error::Malformed("has more than one root element".into()));
                }
                if open.len() >= dom::MAX_DEPTH {
                    return Err(Error::Malformed(format!(
                        "nests elements deeper than {} levels",
                        dom::MAX_DEPTH
                    )));
                }
                let (namespace, name) = dom::names(&reader, start);
                let hyperlink = (namespace == MAIN_A || namespace == STRICT_A)
                    && matches!(
                        name.as_str(),
                        "hlinkClick" | "hlinkHover" | "hlinkMouseOver"
                    );
                let word = namespace == MAIN_W || namespace == STRICT_W;
                let vml = namespace == VML;
                let text = word && (name == "instrText" || name == "delInstrText");
                let mut refs = Vec::new();
                let mut key = None;
                let mut action = None;
                let mut instruction = None;
                let mut field = None;
                let mut dirty = None;
                let mut links = Vec::new();
                let mut macro_name = None;
                for attribute in start.attributes() {
                    let attribute = attribute.map_err(|e| Error::Malformed(e.to_string()))?;
                    let qualified = attribute.key.as_ref();
                    // Namespace declarations only: `xmlnsr:link` is an attribute like any other.
                    if qualified == "xmlns" || qualified.starts_with("xmlns:") {
                        continue;
                    }
                    let (resolved, local) = reader.resolver().resolve_attribute(attribute.key);
                    let attribute_namespace = match resolved {
                        ResolveResult::Bound(ns) => ns.as_ref().to_string(),
                        _ => String::new(),
                    };
                    let local = local.as_ref();
                    let value = || -> Result<String, Error> {
                        Ok(attribute
                            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                            .map_err(|e| Error::Malformed(e.to_string()))?
                            .into_owned())
                    };
                    if attribute_namespace == REL_NS
                        || attribute_namespace == STRICT_REL_NS
                        || (attribute_namespace == VML_OFFICE && local == "relid")
                    {
                        // An empty id names no relationship (`r:id=""` on an action, say).
                        let id = value()?.trim().to_string();
                        if !id.is_empty() {
                            refs.push((qualified.to_string(), id));
                        }
                    } else if word
                        && (attribute_namespace == MAIN_W || attribute_namespace == STRICT_W)
                    {
                        match (name.as_str(), local) {
                            ("fldChar", "fldCharType") => {
                                field = match value()?.trim() {
                                    "begin" => Some(FieldChar::Begin),
                                    "separate" => Some(FieldChar::Separate),
                                    "end" => Some(FieldChar::End),
                                    _ => None,
                                };
                            }
                            ("fldSimple", "instr") => instruction = Some(value()?),
                            ("fldChar" | "fldSimple", "dirty") => {
                                dirty = Some(qualified.to_string());
                            }
                            ("entryMacro" | "exitMacro", "val") => macro_name = Some(value()?),
                            _ => {}
                        }
                    } else if vml && attribute_namespace == VML_OFFICE && local == "href" {
                        links.push((qualified.to_string(), Link::Source(value()?)));
                    } else if attribute_namespace.is_empty() {
                        if vml && local == "href" {
                            links.push((qualified.to_string(), Link::Href(value()?)));
                        } else if vml && local == "src" {
                            links.push((qualified.to_string(), Link::Source(value()?)));
                        } else if hyperlink && local == "action" {
                            action = Some(value()?);
                        } else if matches!(
                            (namespace.as_str(), name.as_str(), local),
                            (_, "cNvPr", "id")
                                | (MAIN_P | STRICT_P, "spTgt", "spid")
                                | (PACKAGE_RELS, "Relationship", "Id")
                        ) {
                            key = Some(value()?);
                        }
                    }
                }
                nodes.push(Node {
                    namespace,
                    name,
                    span: before..after,
                    open: before..after,
                    parent: open.last().copied(),
                    refs,
                    key,
                    action,
                    close: after,
                    instruction: text.then(String::new).or(instruction),
                    field,
                    dirty,
                    links,
                    macro_name,
                });
                if matches!(event, Event::Start(_)) {
                    open.push(nodes.len() - 1);
                }
            }
            Event::End(_) => {
                let index = open
                    .pop()
                    .ok_or_else(|| Error::Malformed("unbalanced end tag".into()))?;
                nodes[index].span.end = after;
                nodes[index].close = before;
            }
            // As dom reads parts: nothing but whitespace, comments and processing instructions
            // outside the root element.
            Event::Text(text)
                if open.is_empty()
                    && !text
                        .xml10_content()
                        .chars()
                        .all(|c| matches!(c, ' ' | '\t' | '\r' | '\n')) =>
            {
                return Err(Error::Malformed("has text outside its root element".into()));
            }
            Event::CData(_) | Event::GeneralRef(_) if open.is_empty() => {
                return Err(Error::Malformed("has text outside its root element".into()));
            }
            // A field instruction's text, as Word reads it: references decoded (C70).
            Event::Text(text) => {
                if let Some(instruction) = instruction_of(&mut nodes, &open) {
                    instruction.push_str(&text.xml10_content());
                }
            }
            Event::CData(data) => {
                if let Some(instruction) = instruction_of(&mut nodes, &open) {
                    instruction.push_str(data);
                }
            }
            Event::GeneralRef(reference) => {
                let character = dom::reference(reference)?;
                if let Some(instruction) = instruction_of(&mut nodes, &open) {
                    instruction.push(character);
                }
            }
            Event::DocType(_) => return Err(Error::Dtd),
            Event::Eof => break,
            _ => {}
        }
        buffer.clear();
    }
    if !open.is_empty() {
        return Err(Error::Malformed("unclosed element".into()));
    }
    if nodes.is_empty() {
        return Err(Error::Malformed("has no root element".into()));
    }
    Ok(nodes)
}

/// The instruction the innermost open element collects, if it is a field instruction's text.
fn instruction_of<'n>(nodes: &'n mut [Node], open: &[usize]) -> Option<&'n mut String> {
    let &index = open.last()?;
    let node = &mut nodes[index];
    if node.is_instruction_text() {
        node.instruction.as_mut()
    } else {
        None
    }
}

/// What removing each element takes with it, found in one pass (parents come before children):
/// the animations or transition it is part of; then the extension it is in, at any depth (an
/// extension is optional, its content isn't); the graphic frame whose payload it is (a graphic
/// can't be empty); and each `mc:AlternateContent` it is a branch of, whose other branches are the
/// same content.
struct Extents {
    /// The nearest `p:timing` or `p:transition`, the element included.
    animation: Vec<Option<usize>>,
    /// The nearest graphic frame (`p:graphicFrame`, or `w:drawing` in docx), the element included.
    frame: Vec<Option<usize>>,
    /// The nearest `w:object` or `w:pict`, the element included (C70).
    object: Vec<Option<usize>>,
    /// Whether a `w:object` or `w:pict` holds a `w:control`, which makes it an ActiveX control, or
    /// an `o:OLEObject`, which makes a `w:pict` an OLE object.
    control: Vec<bool>,
    ole: Vec<bool>,
    /// What an element takes with it through extensions, graphics and alternates.
    climb: Vec<usize>,
}

impl Extents {
    fn new(nodes: &[Node]) -> Extents {
        let mut extents = Extents {
            animation: vec![None; nodes.len()],
            frame: vec![None; nodes.len()],
            object: vec![None; nodes.len()],
            control: vec![false; nodes.len()],
            ole: vec![false; nodes.len()],
            climb: vec![0; nodes.len()],
        };
        // The nearest extension (`p:ext` or `a:ext` in an extension list), the element included.
        let mut extension: Vec<Option<usize>> = vec![None; nodes.len()];
        for (index, node) in nodes.iter().enumerate() {
            let parent = node.parent;
            extents.animation[index] = if node.is_p("timing") || node.is_p("transition") {
                Some(index)
            } else {
                parent.and_then(|p| extents.animation[p])
            };
            extents.frame[index] = if node.is_p("graphicFrame") || node.is_w("drawing") {
                Some(index)
            } else {
                parent.and_then(|p| extents.frame[p])
            };
            // A text box is content of its own: what it holds doesn't make its shape an object.
            extents.object[index] = if node.is_w("object") || node.is_w("pict") {
                Some(index)
            } else if node.is_w("txbxContent") {
                None
            } else {
                parent.and_then(|p| extents.object[p])
            };
            if let Some(container) = parent.and_then(|p| extents.object[p]) {
                extents.control[container] |= node.is_w("control");
                extents.ole[container] |= node.is_o("OLEObject");
            }
            let in_list =
                parent.is_some_and(|p| nodes[p].is_p("extLst") || nodes[p].is_a("extLst"));
            extension[index] = if in_list && (node.is_p("ext") || node.is_a("ext")) {
                Some(index)
            } else {
                parent.and_then(|p| extension[p])
            };
            extents.climb[index] = match parent {
                Some(p) if extension[p].is_some() => {
                    extension[p].map_or(index, |e| extents.climb[e])
                }
                Some(p) if nodes[p].is(MC, "Choice") || nodes[p].is(MC, "Fallback") => nodes[p]
                    .parent
                    .map_or(index, |alternate| extents.climb[alternate]),
                Some(p) if nodes[p].is_a("graphicData") => {
                    extents.frame[p].map_or(index, |frame| extents.climb[frame])
                }
                _ => index,
            };
        }
        extents
    }

    /// What removing `index` takes with it.
    fn of(&self, index: usize) -> usize {
        self.climb[self.animation[index].unwrap_or(index)]
    }
}

/// `found` (element, report), without the reports of all but one branch of each
/// `mc:AlternateContent`: its branches show the same content, so the branch with the most reports
/// (nested ones included) stands for it, the first on a tie, at every level of nesting (C70). Three
/// linear passes: count each branch's reports bottom up, choose each alternate's branch, then keep
/// a report only if every branch it is in was chosen.
fn once_per_alternate(nodes: &[Node], found: Vec<(usize, Removed)>) -> Vec<(usize, Removed)> {
    let is_branch = |node: &Node| node.is(MC, "Choice") || node.is(MC, "Fallback");
    let mut count = vec![0usize; nodes.len()];
    for (index, _) in &found {
        count[*index] += 1;
    }
    // Children come after their parents, so a reverse walk sums every subtree.
    for index in (0..nodes.len()).rev() {
        if let Some(parent) = nodes[index].parent {
            count[parent] += count[index];
        }
    }
    // Each alternate's chosen branch: the first with the most (branches come in document order).
    let mut chosen: HashMap<usize, usize> = HashMap::new();
    for (index, node) in nodes.iter().enumerate() {
        if let Some(alternate) = node.parent.filter(|_| is_branch(node)) {
            let best = chosen.entry(alternate).or_insert(index);
            if count[index] > count[*best] {
                *best = index;
            }
        }
    }
    let mut kept = vec![true; nodes.len()];
    for (index, node) in nodes.iter().enumerate() {
        let parent = node.parent.is_none_or(|p| kept[p]);
        kept[index] = parent
            && node
                .parent
                .filter(|_| is_branch(node))
                .is_none_or(|alternate| chosen[&alternate] == index);
    }
    found
        .into_iter()
        .filter(|(index, _)| kept[*index])
        .collect()
}

/// What the field pass finds (§10.4, C70).
#[derive(Default)]
struct Fields {
    /// Each refused field that is reported: where it starts, and its type as written (empty when
    /// computed or missing).
    refused: Vec<(usize, String)>,
    /// The elements removed with refused complex fields: their field characters and instructions.
    roots: Vec<usize>,
    /// The refused simple fields, replaced by their content.
    unwrap: Vec<usize>,
}

/// A complex field still open in its story.
struct Open {
    begin: usize,
    separate: Option<usize>,
    instruction: String,
    /// The instruction has a character other than whitespace: kept as text arrives, so a long
    /// instruction isn't scanned again for each field nested in it (§12.1).
    worded: bool,
    /// A nested field began before the instruction had a word: the type is computed.
    computed: bool,
    /// A field is nested in the instruction.
    nests: bool,
    /// A field nested in the instruction was refused.
    holds_refused: bool,
    /// Word may read the field otherwise than it is read here: a field character or instruction
    /// text where Word may not see it, or plain text in the instruction.
    unseen: bool,
}

impl Open {
    fn new(begin: usize, unseen: bool) -> Open {
        Open {
            begin,
            separate: None,
            instruction: String::new(),
            worded: false,
            computed: false,
            nests: false,
            holds_refused: false,
            unseen,
        }
    }

    fn in_instruction(&self) -> bool {
        self.separate.is_none()
    }

    /// A field nested in the instruction: its type is computed if the instruction has no word yet.
    fn nest(&mut self, refused: bool) {
        self.computed |= !self.worded && !self.nests;
        self.nests = true;
        self.holds_refused |= refused;
    }
}

/// Matches each story's complex fields (the part, and each `w:txbxContent`, on its own) and
/// refuses those whose type isn't allowed, with the fields that hold a refused one or whose type is
/// computed. A refused field's characters, instruction texts and the runs wholly inside its
/// instruction go; its result stays. One walk in document order, then one sweep over the refused
/// instructions, which don't overlap: linear in the part (§12.1).
fn fields(nodes: &[Node]) -> Result<Fields, String> {
    const UNBALANCED: &str = "has field characters that don't balance";
    // The story each element is in: its nearest `w:txbxContent`, else the part (usize::MAX).
    let mut story = vec![usize::MAX; nodes.len()];
    // Whether Word surely reads an element: it and everything up to its story are WordprocessingML
    // and no revision (an alternate's branch, another namespace or a change may not be read).
    let mut seen = vec![false; nodes.len()];
    let mut stacks: HashMap<usize, Vec<Open>> = HashMap::new();
    let mut found = Fields::default();
    // Each outermost refused complex field: its begin, separate (or end) and end.
    let mut spans: Vec<(usize, usize, usize)> = Vec::new();
    for (index, node) in nodes.iter().enumerate() {
        let text_box = node.is_w("txbxContent");
        story[index] = if text_box {
            index
        } else {
            node.parent.map_or(usize::MAX, |p| story[p])
        };
        let revision = ["ins", "del", "moveFrom", "moveTo"]
            .iter()
            .any(|name| node.is_w(name));
        seen[index] = text_box
            || ((node.namespace == MAIN_W || node.namespace == STRICT_W)
                && !revision
                && node.parent.is_none_or(|p| seen[p]));
        let open = stacks
            .get_mut(&story[index])
            .and_then(|stack| stack.last_mut());
        if node.is_w("fldSimple") {
            let instruction = node.instruction.as_deref().unwrap_or_default();
            let refused = !allowed_field(instruction);
            if refused {
                found.unwrap.push(index);
            }
            // In an open field's instruction it is part of that field; else it is reported.
            match open {
                Some(open) if open.in_instruction() => open.nest(refused),
                _ if refused => {
                    found
                        .refused
                        .push((index, field_type(instruction).to_string()));
                }
                _ => {}
            }
        } else if node.is_instruction_text() {
            if let Some(open) = open.filter(|open| open.in_instruction()) {
                let text = node.instruction.as_deref().unwrap_or_default();
                open.worded |= text.chars().any(|c| !c.is_whitespace());
                open.instruction.push_str(text);
                open.unseen |= !seen[index];
            }
        } else if node.is_w("t") || node.is_w("delText") {
            // Plain text where an instruction is: what Word makes of it isn't read here.
            if let Some(open) = open.filter(|open| open.in_instruction()) {
                open.unseen = true;
            }
        } else if node.is_w("fldChar") {
            let stack = stacks.entry(story[index]).or_default();
            match node.field {
                Some(FieldChar::Begin) => stack.push(Open::new(index, !seen[index])),
                Some(FieldChar::Separate) => match stack.last_mut() {
                    Some(open) if open.in_instruction() => {
                        open.separate = Some(index);
                        open.unseen |= !seen[index];
                    }
                    _ => return Err(UNBALANCED.into()),
                },
                Some(FieldChar::End) => {
                    let field = stack.pop().ok_or(UNBALANCED)?;
                    let kind = field_type(&field.instruction);
                    let refused = field.computed
                        || field.holds_refused
                        || field.unseen
                        || !seen[index]
                        || (field.nests && kind.eq_ignore_ascii_case("HYPERLINK"))
                        || !allowed_field(&field.instruction);
                    match stack.last_mut() {
                        // Nested in an instruction: it goes with the field it is part of.
                        Some(outer) if outer.in_instruction() => outer.nest(refused),
                        _ if refused => {
                            let kind = if field.computed {
                                String::new()
                            } else {
                                kind.to_string()
                            };
                            found.refused.push((field.begin, kind));
                            spans.push((field.begin, field.separate.unwrap_or(index), index));
                        }
                        _ => {}
                    }
                }
                None => {}
            }
        }
    }
    if stacks.values().any(|stack| !stack.is_empty()) {
        return Err(UNBALANCED.into());
    }
    // A field in another's result is recorded first: order them by where they start.
    found.refused.sort_by_key(|(index, _)| *index);
    spans.sort_by_key(|(begin, _, _)| *begin);
    for &(begin, until, end) in &spans {
        found.roots.extend([begin, until, end]);
    }
    // Between a refused field's begin and its separator: its instruction texts, nested field
    // characters, and the runs wholly there.
    let mut spans = spans.into_iter().peekable();
    for (index, node) in nodes.iter().enumerate() {
        while spans
            .next_if(|&(_, until, _)| nodes[until].span.start <= node.span.start)
            .is_some()
        {}
        let Some(&(begin, until, _)) = spans.peek() else {
            break;
        };
        let (from, to) = (nodes[begin].span.start, nodes[until].span.start);
        let wholly = node.is_w("r") && node.span.end <= to;
        if node.span.start > from && (wholly || node.is_instruction_text() || node.is_w("fldChar"))
        {
            found.roots.push(index);
        }
    }
    Ok(found)
}

/// A field instruction's type: its first word, up to whitespace, `\` or `"`; `=` for a formula.
fn field_type(instruction: &str) -> &str {
    let instruction = instruction.trim_start();
    if instruction.starts_with('=') {
        return "=";
    }
    instruction
        .split(|c: char| c.is_whitespace() || c == '\\' || c == '"')
        .next()
        .unwrap_or_default()
}

/// Whether a field stays (§10.4, C70): its type is on the list, compared without ASCII case, and a
/// `HYPERLINK`'s destination is one §4.5 allows, or it has none and a `\l` location.
fn allowed_field(instruction: &str) -> bool {
    let kind = field_type(instruction).to_ascii_uppercase();
    if FIELDS.binary_search(&kind.as_str()).is_err() {
        return false;
    }
    if kind != "HYPERLINK" {
        return true;
    }
    let rest = &instruction.trim_start()["HYPERLINK".len()..];
    let mut arguments = field_arguments(rest).into_iter();
    let (mut destination, mut location) = (None, false);
    while let Some((argument, switch)) = arguments.next() {
        if switch {
            // These take an argument.
            let lower = argument.to_ascii_lowercase();
            if matches!(
                lower.as_str(),
                "\\l" | "\\o" | "\\t" | "\\*" | "\\@" | "\\#"
            ) {
                let value = arguments.next();
                location |= lower == "\\l" && value.is_some();
            }
        } else if destination.is_none() {
            destination = Some(argument);
        }
    }
    match destination {
        Some(destination) => destination_allowed(&destination),
        None => location,
    }
}

/// A field instruction's arguments, each with whether it is a switch (`\` and one character other
/// than `\`). A quoted argument may hold `\"` and `\\`, which stand for `"` and `\`.
fn field_arguments(text: &str) -> Vec<(String, bool)> {
    let mut arguments = Vec::new();
    let mut chars = text.chars().peekable();
    loop {
        while chars.next_if(|c| c.is_whitespace()).is_some() {}
        let Some(first) = chars.next() else {
            return arguments;
        };
        let mut argument = String::new();
        if first == '"' {
            while let Some(c) = chars.next() {
                match c {
                    '"' => break,
                    '\\' => {
                        if let Some(next) = chars.next_if(|&n| n == '"' || n == '\\') {
                            argument.push(next);
                        } else {
                            argument.push(c);
                        }
                    }
                    _ => argument.push(c),
                }
            }
            arguments.push((argument, false));
        } else {
            argument.push(first);
            while let Some(c) = chars.next_if(|c| !c.is_whitespace()) {
                argument.push(c);
            }
            let mut letters = argument.chars();
            let switch = first == '\\'
                && argument.chars().count() == 2
                && letters.nth(1).is_some_and(|c| c != '\\');
            arguments.push((argument, switch));
        }
    }
}

/// Which elements are `roots` or inside one.
fn mark(nodes: &[Node], roots: &HashSet<usize>) -> Vec<bool> {
    let mut inside = vec![false; nodes.len()];
    for (index, node) in nodes.iter().enumerate() {
        inside[index] = roots.contains(&index) || node.parent.is_some_and(|p| inside[p]);
    }
    inside
}

/// A start tag without the attributes `keys` names; the others keep their order and text.
fn without_attributes(tag: &[u8], keys: &HashSet<String>) -> Result<Vec<u8>, Error> {
    let mut reader = quick_xml::Reader::from_reader(tag);
    let malformed = |e: &dyn std::fmt::Display| Error::Malformed(e.to_string());
    let event = reader.read_event().map_err(|e| malformed(&e))?;
    let (start, empty) = match &event {
        Event::Start(start) => (start, false),
        Event::Empty(start) => (start, true),
        _ => return Err(Error::Malformed("not a start tag".into())),
    };
    let mut out = format!("<{}", start.name().as_ref()).into_bytes();
    for attribute in start.attributes() {
        let attribute = attribute.map_err(|e| malformed(&e))?;
        let key = attribute.key.as_ref();
        if keys.contains(key) {
            continue;
        }
        // The value as written, escaped; quoted as it can be, since it came quoted.
        let value = attribute.value.as_ref();
        let quote = if value.contains('"') { '\'' } else { '"' };
        out.extend(format!(" {key}={quote}{value}{quote}").into_bytes());
    }
    out.extend(if empty { &b"/>"[..] } else { &b">"[..] });
    Ok(out)
}

/// `text` with each range replaced; the ranges don't overlap.
fn splice(text: &[u8], mut edits: Vec<(Range<usize>, Vec<u8>)>) -> Vec<u8> {
    edits.sort_by_key(|(range, _)| range.start);
    let mut out = Vec::with_capacity(text.len());
    let mut cursor = 0;
    for (range, replacement) in edits {
        out.extend(&text[cursor..range.start]);
        out.extend(replacement);
        cursor = range.end;
    }
    out.extend(&text[cursor..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#;
    const LAYOUT: &str = "ppt/slideLayouts/slideLayout1.xml";
    const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

    /// `name` without active or external content, the output dropping nothing of its own.
    fn part(template: &Template, name: &str) -> Result<Part, Invalid> {
        super::part(template, name, &|_| false, &|_| false)
    }

    /// A package whose layout is `xml` with `rels` (each id, type's last segment, target, external).
    fn template(xml: &[u8], rels: &[(&str, &str, &str, bool)]) -> Template {
        let relationships: String = rels
            .iter()
            .map(|(id, kind, target, external)| {
                let mode = if *external {
                    r#" TargetMode="External""#
                } else {
                    ""
                };
                format!(r#"<Relationship Id="{id}" Type="{R}/{kind}" Target="{target}"{mode}/>"#)
            })
            .collect();
        let entries: Vec<(String, Vec<u8>)> = [
            ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/></Types>"#.as_bytes().to_vec()),
            ("_rels/.rels", format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{R}/officeDocument" Target="ppt/presentation.xml"/></Relationships>"#).into_bytes()),
            ("ppt/presentation.xml", format!("<p:presentation {NS}/>").into_bytes()),
            (LAYOUT, xml.to_vec()),
            ("ppt/slideLayouts/_rels/slideLayout1.xml.rels", format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{relationships}</Relationships>"#).into_bytes()),
        ]
        .into_iter()
        .map(|(name, data)| (name.to_string(), data))
        .collect();
        Template::read(&crate::zip::write(&entries)).unwrap()
    }

    /// A package whose layout is `xml` with `relationships` as written.
    fn template_raw(xml: &[u8], relationships: &str) -> Template {
        let entries: Vec<(String, Vec<u8>)> = [
            ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/></Types>"#.as_bytes().to_vec()),
            ("_rels/.rels", format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{R}/officeDocument" Target="ppt/presentation.xml"/></Relationships>"#).into_bytes()),
            ("ppt/presentation.xml", format!("<p:presentation {NS}/>").into_bytes()),
            (LAYOUT, xml.to_vec()),
            ("ppt/slideLayouts/_rels/slideLayout1.xml.rels", format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{relationships}</Relationships>"#).into_bytes()),
        ]
        .into_iter()
        .map(|(name, data)| (name.to_string(), data))
        .collect();
        Template::read(&crate::zip::write(&entries)).unwrap()
    }

    fn shape(id: u32, link: &str) -> String {
        format!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="s{id}">{link}</p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/></p:sp>"#
        )
    }

    fn layout(tree: &str, after: &str) -> String {
        format!(
            r#"<p:sldLayout {NS}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{tree}</p:spTree>{after}</p:cSld></p:sldLayout>"#
        )
    }

    fn ids(part: &Part) -> Vec<&str> {
        part.relationships.iter().map(|r| r.id.as_str()).collect()
    }

    fn text(bytes: &Option<Vec<u8>>) -> String {
        String::from_utf8(bytes.clone().expect("rewritten")).unwrap()
    }

    const MASTER: (&str, &str, &str, bool) = (
        "rId1",
        "slideMaster",
        "../slideMasters/slideMaster1.xml",
        false,
    );

    #[test]
    fn what_the_output_drops_goes_like_external_content_but_unreported() {
        // A jump to a slide with a sound, a jump to another slide nothing refers to, and an
        // external relationship the output would drop too, which is still reported.
        let jump = r#"<a:hlinkClick r:id="rId2" action="ppaction://hlinksldjump"><a:snd r:embed="rId3" name="click.wav"/></a:hlinkClick>"#;
        let next = r#"<a:hlinkClick r:id="" action="ppaction://hlinkshowjump?jump=nextslide"/>"#;
        let xml = layout(&[shape(2, jump), shape(3, next)].concat(), "");
        let template = template(
            xml.as_bytes(),
            &[
                MASTER,
                ("rId2", "slide", "../slides/slide1.xml", false),
                ("rId3", "audio", "../media/click.wav", false),
                ("rId4", "slide", "../slides/slide2.xml", false),
                ("rId5", "slide", "https://example.com/slide", true),
            ],
        );
        let slides = |r: &Relationship| r.kind.ends_with("/slide");
        let part = super::part(&template, LAYOUT, &slides, &|_| false).unwrap();
        assert_eq!(ids(&part), ["rId1"]);
        assert_eq!(
            part.removed,
            [Removed::External {
                kind: "slide".into(),
                target: "https://example.com/slide".into()
            }]
        );
        assert_eq!(
            text(&part.xml),
            layout(&[shape(2, ""), shape(3, next)].concat(), "")
        );
        let rels = text(&part.rels);
        assert!(
            rels.contains("slideMaster1.xml") && !rels.contains("slides/"),
            "{rels}"
        );
        assert!(!rels.contains("click.wav"), "{rels}");

        // Dropping nothing, only the external relationship goes.
        let kept = super::part(&template, LAYOUT, &|_| false, &|_| false).unwrap();
        assert_eq!(ids(&kept), ["rId1", "rId2", "rId3", "rId4"]);
    }

    #[test]
    fn a_hyperlink_misused_under_a_dropped_id_is_still_reported() {
        // Invalid, but read: a slide relationship the output drops, and an external hyperlink
        // with the same id that a picture misuses. Only the hyperlink is reported.
        let xml = layout(
            r#"<p:pic><p:nvPicPr><p:cNvPr id="2" name="a"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:link="rId2"/></p:blipFill><p:spPr/></p:pic>"#,
            "",
        );
        let template = template_raw(
            xml.as_bytes(),
            &format!(
                r#"<Relationship Id="rId1" Type="{R}/slideMaster" Target="../slideMasters/slideMaster1.xml"/><Relationship Id="rId2" Type="{R}/slide" Target="../slides/slide1.xml"/><Relationship Id="rId2" Type="{R}/hyperlink" Target="https://tracker.example/a.png" TargetMode="External"/>"#
            ),
        );
        let part = super::part(&template, LAYOUT, &|r| r.kind.ends_with("/slide"), &|_| {
            false
        })
        .unwrap();
        assert_eq!(ids(&part), ["rId1"]);
        assert_eq!(
            part.removed,
            [Removed::Misused {
                target: "https://tracker.example/a.png".into()
            }]
        );
    }

    #[test]
    fn a_data_part_loses_what_the_output_drops_too() {
        let base = template(layout("", "").as_bytes(), &[MASTER]);
        let data = "ppt/media/data.bin";
        let mut entries: Vec<(String, Vec<u8>)> = base
            .parts()
            .map(|(name, bytes)| (name.to_string(), bytes.to_vec()))
            .collect();
        entries.push((data.into(), b"\x00data".to_vec()));
        entries.push((
            "ppt/media/_rels/data.bin.rels".into(),
            format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{R}/slide" Target="../slides/slide1.xml"/><Relationship Id="rId2" Type="{R}/image" Target="a.png"/></Relationships>"#).into_bytes(),
        ));
        let template = Template::read(&crate::zip::write(&entries)).unwrap();
        let part =
            super::part(&template, data, &|r| r.kind.ends_with("/slide"), &|_| false).unwrap();
        assert_eq!(ids(&part), ["rId2"]);
        assert!(part.xml.is_none() && part.removed.is_empty());
        assert!(!text(&part.rels).contains("slide1"));
    }

    #[test]
    fn a_part_with_nothing_to_remove_stays_as_it_is() {
        let xml = layout(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="a"><a:hlinkClick r:id="rId2"/></p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/></p:sp>"#,
            "",
        );
        let template = template(
            xml.as_bytes(),
            &[MASTER, ("rId2", "hyperlink", "https://example.com/", true)],
        );
        let part = part(&template, LAYOUT).unwrap();
        assert!(part.xml.is_none() && part.rels.is_none() && part.removed.is_empty());
        assert_eq!(ids(&part), ["rId1", "rId2"]);
    }

    #[test]
    fn an_ole_object_goes_with_its_alternates_preview_and_animations() {
        let ole = r#"<mc:AlternateContent><mc:Choice Requires="v"><p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="4" name="Object 3"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/presentationml/2006/ole"><p:oleObj r:id="rId2" progId="Word.Document.12"><p:embed/></p:oleObj></a:graphicData></a:graphic></p:graphicFrame></mc:Choice><mc:Fallback><p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="4" name="Object 3"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/presentationml/2006/ole"><p:oleObj r:id="rId2"><p:embed/><p:pic><p:blipFill><a:blip r:embed="rId3"/></p:blipFill></p:pic></p:oleObj></a:graphicData></a:graphic></p:graphicFrame></mc:Fallback></mc:AlternateContent>"#;
        let kept = r#"<p:sp><p:nvSpPr><p:cNvPr id="5" name="b"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/></p:sp>"#;
        let timing = r#"<p:timing><p:tnLst><p:par><p:cTn id="1"><p:childTnLst><p:set><p:cBhvr><p:tgtEl><p:spTgt spid="4"/></p:tgtEl></p:cBhvr></p:set></p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"#;
        let xml = format!(
            r#"<p:sldLayout {NS}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{ole}{kept}</p:spTree></p:cSld>{timing}</p:sldLayout>"#
        );
        let template = template(
            xml.as_bytes(),
            &[
                MASTER,
                ("rId2", "package", "../embeddings/doc.docx", false),
                ("rId3", "image", "../media/preview.png", false),
            ],
        );
        let part = part(&template, LAYOUT).unwrap();
        assert_eq!(part.removed, [Removed::OleObject]);
        assert_eq!(ids(&part), ["rId1"]);
        let out = text(&part.xml);
        assert!(
            !out.contains("AlternateContent") && !out.contains("oleObj") && !out.contains("timing")
        );
        assert!(out.contains(kept));
        let rels = text(&part.rels);
        assert!(
            rels.contains("slideMaster1.xml") && !rels.contains("rId2") && !rels.contains("rId3")
        );
    }

    #[test]
    fn a_linked_ole_object_is_one_removal_not_two() {
        let frame = r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="4" name="Linked"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/presentationml/2006/ole"><p:oleObj r:id="rId2"><p:link/></p:oleObj></a:graphicData></a:graphic></p:graphicFrame>"#;
        let template = template(
            layout(frame, "").as_bytes(),
            &[
                MASTER,
                ("rId2", "oleObject", "file:///C:/budget.xlsx", true),
            ],
        );
        let part = part(&template, LAYOUT).unwrap();
        assert_eq!(part.removed, [Removed::OleObject]);
        assert!(!text(&part.xml).contains("graphicFrame"));
    }

    #[test]
    fn an_activex_control_takes_an_emptied_control_list() {
        let controls = r#"<p:controls><mc:AlternateContent><mc:Choice Requires="v"><p:control spid="1025" name="Button" r:id="rId2"/></mc:Choice><mc:Fallback><p:control name="Button" r:id="rId2"><p:pic><p:blipFill><a:blip r:embed="rId3"/></p:blipFill></p:pic></p:control></mc:Fallback></mc:AlternateContent></p:controls>"#;
        let template = template(
            layout("", controls).as_bytes(),
            &[
                MASTER,
                ("rId2", "control", "../activeX/activeX1.xml", false),
                ("rId3", "image", "../media/button.emf", false),
            ],
        );
        let part = part(&template, LAYOUT).unwrap();
        assert_eq!(part.removed, [Removed::ActiveX]);
        assert_eq!(ids(&part), ["rId1"]);
        assert_eq!(text(&part.xml), layout("", ""));
    }

    #[test]
    fn a_linked_picture_keeps_its_embedded_copy() {
        let pic = |blip: &str| {
            format!(
                r#"<p:pic><p:nvPicPr><p:cNvPr id="2" name="Logo"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill>{blip}</p:blipFill><p:spPr/></p:pic>"#
            )
        };
        let xml = layout(
            &pic(r#"<a:blip r:embed="rId3" r:link='rId2' cstate="print"/>"#),
            "",
        );
        let template = template(
            xml.as_bytes(),
            &[
                MASTER,
                ("rId2", "image", "https://tracker.example/logo.png", true),
                ("rId3", "image", "../media/logo.png", false),
            ],
        );
        let part = part(&template, LAYOUT).unwrap();
        assert_eq!(
            part.removed,
            [Removed::External {
                kind: "image".into(),
                target: "https://tracker.example/logo.png".into()
            }]
        );
        assert_eq!(ids(&part), ["rId1", "rId3"]);
        assert_eq!(
            text(&part.xml),
            layout(&pic(r#"<a:blip r:embed="rId3" cstate="print"/>"#), "")
        );
    }

    #[test]
    fn an_external_reference_takes_its_extension_and_alternates() {
        // Linked media inside an extension, and a transition's linked sound inside a branch.
        let pic = r#"<p:pic><p:nvPicPr><p:cNvPr id="2" name="Video"/><p:cNvPicPr/><p:nvPr><a:videoFile r:link="rId2"/><p:extLst><p:ext uri="{DAA4B4D4-6D71-4841-9C94-3DE7FCFB9230}"><p14:media xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" r:link="rId2"/></p:ext></p:extLst></p:nvPr></p:nvPicPr><p:blipFill><a:blip r:embed="rId3"/></p:blipFill><p:spPr/></p:pic>"#;
        let transition = r#"<mc:AlternateContent><mc:Choice Requires="p14"><p:transition><p:sndAc><p:stSnd><p:snd r:embed="rId4" name="chime"/></p:stSnd></p:sndAc></p:transition></mc:Choice><mc:Fallback><p:transition/></mc:Fallback></mc:AlternateContent>"#;
        let xml = format!(
            r#"<p:sldLayout {NS}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{pic}</p:spTree></p:cSld>{transition}</p:sldLayout>"#
        );
        let template = template(
            xml.as_bytes(),
            &[
                MASTER,
                ("rId2", "video", "https://example.com/v.mp4", true),
                ("rId3", "image", "../media/poster.png", false),
                ("rId4", "audio", "\\\\server\\chime.wav", true),
            ],
        );
        let part = part(&template, LAYOUT).unwrap();
        assert_eq!(part.removed.len(), 2);
        let out = text(&part.xml);
        assert!(
            !out.contains("videoFile") && !out.contains("<p:ext ") && !out.contains("transition")
        );
        assert!(out.contains(r#"<p:extLst></p:extLst>"#) && out.contains(r#"r:embed="rId3""#));
        assert_eq!(ids(&part), ["rId1", "rId3"]);
    }

    #[test]
    fn unreferenced_external_and_activex_relationships_go_too() {
        let template = template(
            layout("", "").as_bytes(),
            &[
                MASTER,
                (
                    "rId2",
                    "attachedTemplate",
                    "https://example.com/t.dotx",
                    true,
                ),
                ("rId3", "control", "../activeX/activeX1.xml", false),
                ("rId4", "hyperlink", "https://example.com/", true),
            ],
        );
        let part = part(&template, LAYOUT).unwrap();
        // An attached template is reported as one, whatever its target (C70).
        assert_eq!(
            part.removed,
            [
                Removed::AttachedTemplate {
                    target: "https://example.com/t.dotx".into()
                },
                Removed::ActiveX,
            ]
        );
        assert_eq!(ids(&part), ["rId1", "rId4"]);
        assert!(part.xml.is_none());
    }

    #[test]
    fn prefixes_are_read_by_namespace() {
        let xml = r#"<q:sldLayout xmlns:q="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:z="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:d="http://schemas.openxmlformats.org/drawingml/2006/main"><q:cSld><q:spTree><q:pic><d:blip z:link="rId2"/></q:pic></q:spTree></q:cSld></q:sldLayout>"#;
        let template = template(
            xml.as_bytes(),
            &[MASTER, ("rId2", "image", "https://x.example/a.png", true)],
        );
        let out = text(&part(&template, LAYOUT).unwrap().xml);
        assert!(out.contains("<d:blip/>"), "{out}");
    }

    #[test]
    fn utf16_parts_come_back_as_utf8() {
        let xml = format!(
            r#"<?xml version="1.0" encoding="UTF-16"?>{}"#,
            layout("", r#"<p:controls><p:control r:id="rId2"/></p:controls>"#)
        );
        let mut utf16 = vec![0xFF, 0xFE];
        utf16.extend(xml.encode_utf16().flat_map(u16::to_le_bytes));
        let template = template(
            &utf16,
            &[
                MASTER,
                ("rId2", "control", "../activeX/activeX1.xml", false),
            ],
        );
        let out = text(&part(&template, LAYOUT).unwrap().xml);
        assert!(
            out.starts_with(r#"<?xml version="1.0" encoding="UTF-8"?>"#)
                && !out.contains("control")
        );
    }

    #[test]
    fn a_part_that_is_only_an_object_or_malformed_is_invalid() {
        let lone = format!(r#"<p:oleObj {NS} r:id="rId2"/>"#);
        let whole = template(
            lone.as_bytes(),
            &[MASTER, ("rId2", "oleObject", "../embeddings/o.bin", false)],
        );
        assert!(part(&whole, LAYOUT).is_err());
        let broken = template(
            b"<p:sldLayout><p:oleObj>",
            &[MASTER, ("rId2", "oleObject", "../embeddings/o.bin", false)],
        );
        assert!(
            part(&broken, LAYOUT)
                .unwrap_err()
                .0
                .contains("malformed XML")
        );
    }

    #[test]
    fn a_hyperlink_relationship_anything_else_refers_to_is_external_content() {
        // A picture linked through a relationship of the hyperlink type, and through a type that
        // only ends like one.
        let xml = layout(
            r#"<p:pic><p:nvPicPr><p:cNvPr id="2" name="a"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:link="rId2"/></p:blipFill><p:spPr/></p:pic><p:pic><p:nvPicPr><p:cNvPr id="3" name="b"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:link="rId3"/></p:blipFill><p:spPr/></p:pic>"#,
            "",
        );
        let template = template_raw(
            xml.as_bytes(),
            &format!(
                r#"<Relationship Id="rId1" Type="{R}/slideMaster" Target="../slideMasters/slideMaster1.xml"/><Relationship Id="rId2" Type="{R}/hyperlink" Target="https://tracker.example/a.png" TargetMode="External"/><Relationship Id="rId3" Type="http://evil.example/x/hyperlink" Target="https://tracker.example/b.png" TargetMode="External"/>"#
            ),
        );
        let part = part(&template, LAYOUT).unwrap();
        assert_eq!(ids(&part), ["rId1"]);
        assert_eq!(part.removed.len(), 2);
        let out = text(&part.xml);
        assert!(
            !out.contains("r:link") && out.matches("<a:blip/>").count() == 2,
            "{out}"
        );
    }

    #[test]
    fn hyperlinks_go_where_section_4_5_refuses_their_destination_or_their_action_runs_something() {
        let tree = [
            shape(2, r#"<a:hlinkClick r:id="rId2"/>"#),
            shape(3, r#"<a:hlinkHover r:id="rId3"/>"#),
            shape(
                4,
                r#"<a:hlinkClick r:id="rId4" action="ppaction://program"/>"#,
            ),
            shape(
                5,
                r#"<a:hlinkClick r:id="" action="ppaction://macro?name=Run"/>"#,
            ),
            shape(6, r#"<a:hlinkClick r:id="rId5"/>"#),
            shape(
                7,
                r#"<a:hlinkClick r:id="" action="ppaction://hlinkshowjump?jump=nextslide"/>"#,
            ),
        ]
        .concat();
        let template = template(
            layout(&tree, "").as_bytes(),
            &[
                MASTER,
                ("rId2", "hyperlink", "ms-msdt:/id PCWDiagnostic", true),
                ("rId3", "hyperlink", "file://host/share", true),
                (
                    "rId4",
                    "hyperlink",
                    "file:///C:/Windows/System32/calc.exe",
                    true,
                ),
                ("rId5", "hyperlink", "https://example.com/", true),
            ],
        );
        let part = part(&template, LAYOUT).unwrap();
        // The two actions first (document order), then the refused destinations; the program's
        // relationship is its action's.
        assert_eq!(
            part.removed,
            [
                Removed::Action {
                    action: "ppaction://program".into()
                },
                Removed::Action {
                    action: "ppaction://macro?name=Run".into()
                },
                Removed::Hyperlink {
                    target: "ms-msdt:/id PCWDiagnostic".into()
                },
                Removed::Hyperlink {
                    target: "file://host/share".into()
                },
            ]
        );
        assert_eq!(ids(&part), ["rId1", "rId5"]);
        let out = text(&part.xml);
        assert_eq!(out.matches("<a:hlink").count(), 2, "{out}");
        assert!(out.contains(r#"r:id="rId5""#) && out.contains("hlinkshowjump"));
        assert!(
            out.contains(r#"name="s4""#),
            "the shape stays, only its link goes"
        );
    }

    #[test]
    fn a_target_mode_other_than_internal_is_external() {
        let xml = layout(
            r#"<p:pic><p:nvPicPr><p:cNvPr id="2" name="a"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:link="rId2"/></p:blipFill><p:spPr/></p:pic>"#,
            "",
        );
        for mode in [
            r#" TargetMode="external""#,
            r#" TargetMode="External ""#,
            "",
        ] {
            let target = if mode.is_empty() {
                "https://tracker.example/a.png"
            } else {
                "../media/a.png"
            };
            let template = template_raw(
                xml.as_bytes(),
                &format!(
                    r#"<Relationship Id="rId1" Type="{R}/slideMaster" Target="../slideMasters/slideMaster1.xml"/><Relationship Id="rId2" Type="{R}/image" Target="{target}"{mode}/>"#
                ),
            );
            let part = part(&template, LAYOUT).unwrap();
            assert_eq!(ids(&part), ["rId1"], "{mode:?}");
            assert_eq!(part.removed.len(), 1, "{mode:?}");
        }
    }

    #[test]
    fn a_relationship_without_an_id_goes_from_the_relationships_part() {
        let template = template_raw(
            layout("", "").as_bytes(),
            &format!(
                r#"<Relationship Id="rId1" Type="{R}/slideMaster" Target="../slideMasters/slideMaster1.xml"/><Relationship Type="{R}/image" Target="https://tracker.example/a.png" TargetMode="External"/>"#
            ),
        );
        let part = part(&template, LAYOUT).unwrap();
        assert_eq!(part.removed.len(), 1);
        assert!(!text(&part.rels).contains("tracker"));
    }

    #[test]
    fn legacy_drawings_and_orphaned_embeddings_go_unreported() {
        let template = template(
            layout("", "").as_bytes(),
            &[
                MASTER,
                ("rId2", "vmlDrawing", "../drawings/vmlDrawing1.vml", false),
                ("rId3", "package", "../embeddings/orphan.docx", false),
                (
                    "rId4",
                    "activeXControlBinary",
                    "../activeX/orphan.bin",
                    false,
                ),
            ],
        );
        let part = part(&template, LAYOUT).unwrap();
        assert!(part.removed.is_empty());
        assert_eq!(ids(&part), ["rId1"]);
        assert!(part.xml.is_none());
    }

    #[test]
    fn a_prefix_that_starts_like_xmlns_is_still_read() {
        let xml = r#"<p:sldLayout xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:xmlnsr="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:cSld><p:spTree><p:pic><a:blip xmlnsr:link="rId2"/></p:pic></p:spTree></p:cSld></p:sldLayout>"#;
        let template = template(
            xml.as_bytes(),
            &[
                MASTER,
                ("rId2", "image", "https://tracker.example/a.png", true),
            ],
        );
        assert!(text(&part(&template, LAYOUT).unwrap().xml).contains("<a:blip/>"));
    }

    #[test]
    fn an_ole_object_something_else_also_refers_to_is_one_removal() {
        let frame = r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="4" name="o"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/presentationml/2006/ole"><p:oleObj r:id="rId2"><p:embed/></p:oleObj></a:graphicData></a:graphic></p:graphicFrame>"#;
        let tree = format!(r#"{frame}{}"#, shape(5, r#"<a:hlinkClick r:id="rId2"/>"#));
        let template = template(
            layout(&tree, "").as_bytes(),
            &[MASTER, ("rId2", "oleObject", "../embeddings/o.bin", false)],
        );
        let part = part(&template, LAYOUT).unwrap();
        assert_eq!(part.removed, [Removed::OleObject]);
        assert!(!text(&part.xml).contains("hlinkClick"));
    }

    #[test]
    fn a_graphics_payload_takes_its_frame_and_an_extensions_content_takes_the_extension() {
        let diagram = r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="4" name="d"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/diagram"><dgm:relIds xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" r:dm="rId2" r:lo="rId1" r:qs="rId1" r:cs="rId1"/></a:graphicData></a:graphic></p:graphicFrame>"#;
        let deep = r#"<p:pic><p:nvPicPr><p:cNvPr id="5" name="p"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rId4"><a:extLst><a:ext uri="{BEBA8EAE-BF5A-486C-A8C5-ECC9F3942E4B}"><a14:imgProps xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main"><a14:imgLayer r:embed="rId3"><a14:imgEffect/></a14:imgLayer></a14:imgProps></a:ext></a:extLst></a:blip></p:blipFill><p:spPr/></p:pic>"#;
        let template = template(
            layout(&format!("{diagram}{deep}"), "").as_bytes(),
            &[
                MASTER,
                (
                    "rId2",
                    "diagramData",
                    "https://tracker.example/data.xml",
                    true,
                ),
                ("rId3", "image", "https://tracker.example/layer.wdp", true),
                ("rId4", "image", "../media/p.png", false),
            ],
        );
        let out = text(&part(&template, LAYOUT).unwrap().xml);
        assert!(
            !out.contains("graphicFrame") && !out.contains("<a:ext "),
            "{out}"
        );
        assert!(
            out.contains(r#"<a:blip r:embed="rId4"><a:extLst></a:extLst></a:blip>"#),
            "{out}"
        );
    }

    #[test]
    fn strict_parts_are_read_like_transitional_ones() {
        let xml = r#"<p:sldLayout xmlns:p="http://purl.oclc.org/ooxml/presentationml/main" xmlns:a="http://purl.oclc.org/ooxml/drawingml/main" xmlns:r="http://purl.oclc.org/ooxml/officeDocument/relationships"><p:cSld><p:spTree><p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="4" name="o"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm/><a:graphic><a:graphicData uri="x"><p:oleObj r:id="rId2"><p:embed/></p:oleObj></a:graphicData></a:graphic></p:graphicFrame></p:spTree></p:cSld></p:sldLayout>"#;
        let template = template(
            xml.as_bytes(),
            &[MASTER, ("rId2", "package", "../embeddings/o.docx", false)],
        );
        let part = part(&template, LAYOUT).unwrap();
        assert_eq!(part.removed, [Removed::OleObject]);
        assert_eq!(ids(&part), ["rId1"]);
    }

    #[test]
    fn a_part_reports_at_most_one_more_removal_than_the_cap() {
        let rels: Vec<(String, &str, String, bool)> = (0..REPORTED + 10)
            .map(|i| {
                (
                    format!("rIdX{i}"),
                    "image",
                    format!("https://tracker.example/{i}.png"),
                    true,
                )
            })
            .collect();
        let mut all: Vec<(&str, &str, &str, bool)> = vec![MASTER];
        all.extend(
            rels.iter().map(|(id, kind, target, external)| {
                (id.as_str(), *kind, target.as_str(), *external)
            }),
        );
        let part = part(&template(layout("", "").as_bytes(), &all), LAYOUT).unwrap();
        assert_eq!(part.removed.len(), REPORTED);
        assert_eq!(ids(&part), ["rId1"], "every one is still removed");
    }

    #[test]
    fn objects_controls_and_actions_go_whatever_they_name() {
        // A control behind a relationship of the wrong type, an OLE object naming nothing, and
        // actions in a part that has no hyperlink at all.
        let tree = [
            r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="4" name="o"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm/><a:graphic><a:graphicData uri="x"><p:oleObj r:id="rId404"><p:embed/></p:oleObj></a:graphicData></a:graphic></p:graphicFrame>"#.to_string(),
            shape(5, r#"<a:hlinkClick r:id="" action="ppaction://macro?name=Run"/>"#),
            shape(6, r#"<a:hlinkClick r:id="" action="PPACTION://hlinkfile/../program"/>"#),
        ]
        .concat();
        let template = template(
            layout(
                &tree,
                r#"<p:controls><p:control r:id="rId2"/></p:controls>"#,
            )
            .as_bytes(),
            &[MASTER, ("rId2", "image", "../activeX/activeX1.xml", false)],
        );
        let part = part(&template, LAYOUT).unwrap();
        assert_eq!(
            part.removed,
            [
                Removed::OleObject,
                Removed::Action {
                    action: "ppaction://macro?name=Run".into()
                },
                Removed::Action {
                    action: "PPACTION://hlinkfile/../program".into()
                },
                Removed::ActiveX,
            ]
        );
        assert_eq!(ids(&part), ["rId1"]);
        let out = text(&part.xml);
        assert!(!out.contains("oleObj") && !out.contains("control") && !out.contains("action"));
    }

    #[test]
    fn an_empty_id_names_nothing_and_an_id_less_relationship_goes_by_position() {
        // A next-slide button (`r:id=""`) keeps its link while an Id-less external relationship
        // goes; another Id-less one, internal, stays.
        let xml = layout(
            &shape(
                2,
                r#"<a:hlinkClick r:id="" action="ppaction://hlinkshowjump?jump=nextslide"/>"#,
            ),
            "",
        );
        let template = template_raw(
            xml.as_bytes(),
            &format!(
                r#"<Relationship Id="rId1" Type="{R}/slideMaster" Target="../slideMasters/slideMaster1.xml"/><Relationship Type="{R}/image" Target="https://tracker.example/a.png" TargetMode="External"/><Relationship Type="{R}/image" Target="../media/b.png"/>"#
            ),
        );
        let part = part(&template, LAYOUT).unwrap();
        assert_eq!(part.removed.len(), 1);
        assert!(part.xml.is_none());
        let rels = text(&part.rels);
        assert!(
            !rels.contains("tracker") && rels.contains("../media/b.png"),
            "{rels}"
        );
        assert_eq!(part.relationships.len(), 2);
    }

    #[test]
    fn add_ins_and_external_drawings_are_reported_and_lookalike_types_shown_whole() {
        let addin = r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="4" name="w"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/webextensions/webextension/2010/11"><we:webextensionref xmlns:we="http://schemas.microsoft.com/office/webextensions/webextension/2010/11" r:id="rId2"/></a:graphicData></a:graphic></p:graphicFrame>"#;
        let template = template_raw(
            layout(addin, "").as_bytes(),
            &format!(
                r#"<Relationship Id="rId1" Type="{R}/slideMaster" Target="../slideMasters/slideMaster1.xml"/><Relationship Id="rId2" Type="http://schemas.microsoft.com/office/2011/relationships/webextension" Target="../webextensions/webextension1.xml"/><Relationship Id="rId3" Type="{R}/vmlDrawing" Target="\\evil.example\share\d.vml" TargetMode="External"/><Relationship Id="rId4" Type="{R}/Hyperlink" Target="https://tracker.example/" TargetMode="External"/>"#
            ),
        );
        let part = part(&template, LAYOUT).unwrap();
        assert_eq!(
            part.removed,
            [
                Removed::AddIn,
                Removed::External {
                    kind: "vmlDrawing".into(),
                    target: r"\\evil.example\share\d.vml".into()
                },
                Removed::External {
                    kind: format!("{R}/Hyperlink"),
                    target: "https://tracker.example/".into()
                },
            ]
        );
        assert!(!text(&part.xml).contains("graphicFrame"));
        assert_eq!(ids(&part), ["rId1"]);
    }

    #[test]
    fn a_hyperlink_used_by_a_picture_is_reported_as_misused() {
        let xml = layout(
            r#"<p:pic><p:nvPicPr><p:cNvPr id="2" name="a"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:link="rId2"/></p:blipFill><p:spPr/></p:pic>"#,
            "",
        );
        let template = template(
            xml.as_bytes(),
            &[
                MASTER,
                ("rId2", "hyperlink", "https://tracker.example/a.png", true),
            ],
        );
        assert_eq!(
            part(&template, LAYOUT).unwrap().removed,
            [Removed::Misused {
                target: "https://tracker.example/a.png".into()
            }]
        );
    }

    #[test]
    fn actions_are_found_however_they_are_written() {
        // Character references, an action without `ppaction`, and a part related only to its
        // master: nothing names a hyperlink, and every action still goes.
        let tree = [
            shape(
                2,
                r#"<a:hlinkClick r:id="" action="&#112;paction://macro?name=Evil"/>"#,
            ),
            shape(
                3,
                r#"<a:hlinkHover r:id="" action="pp&#x61;ction://ole?verb=0"/>"#,
            ),
            shape(4, r#"<a:hlinkClick r:id="" action="macro:Module1.Evil"/>"#),
        ]
        .concat();
        let template = template(layout(&tree, "").as_bytes(), &[MASTER]);
        let part = part(&template, LAYOUT).unwrap();
        assert_eq!(part.removed.len(), 3);
        assert!(!text(&part.xml).contains("action"));
    }

    #[test]
    fn ids_compare_trimmed() {
        // A picture names `rId8` through a relationship whose Id is written ` rId8 `.
        let xml = layout(
            r#"<p:pic><p:nvPicPr><p:cNvPr id="2" name="a"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:link="rId8"/></p:blipFill><p:spPr/></p:pic>"#,
            "",
        );
        let template = template(
            xml.as_bytes(),
            &[
                MASTER,
                (" rId8 ", "hyperlink", "https://tracker.example/a.png", true),
            ],
        );
        let part = part(&template, LAYOUT).unwrap();
        assert_eq!(part.removed.len(), 1);
        assert!(text(&part.xml).contains("<a:blip/>"));
    }

    #[test]
    fn a_kept_part_that_isnt_well_formed_is_invalid() {
        let template = template(b"<p:sldLayout><a>quality control</b>", &[MASTER]);
        assert!(part(&template, LAYOUT).is_err());
    }

    #[test]
    fn a_part_is_read_as_xml_by_what_it_holds() {
        // A layout named and typed as binary data still holds an action.
        let xml = layout(
            &shape(
                2,
                r#"<a:hlinkClick r:id="" action="ppaction://macro?name=Evil"/>"#,
            ),
            "",
        );
        let mut template = template(xml.as_bytes(), &[MASTER]);
        let bin = "ppt/slideLayouts/slideLayout1.bin";
        template = {
            let entries: Vec<(String, Vec<u8>)> = crate::read::entries(&crate::zip::write(
                &[
                    ("[Content_Types].xml".to_string(), br#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="bin" ContentType="application/vnd.openxmlformats-officedocument.presentationml.printerSettings"/><Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/></Types>"#.to_vec()),
                    ("_rels/.rels".to_string(), template.part("_rels/.rels").unwrap().to_vec()),
                    ("ppt/presentation.xml".to_string(), template.part("ppt/presentation.xml").unwrap().to_vec()),
                    (bin.to_string(), xml.clone().into_bytes()),
                    ("ppt/slideLayouts/_rels/slideLayout1.bin.rels".to_string(), template.part("ppt/slideLayouts/_rels/slideLayout1.xml.rels").unwrap().to_vec()),
                ],
            ))
            .unwrap();
            Template::read(&crate::zip::write(&entries)).unwrap()
        };
        let part = part(&template, bin).unwrap();
        assert_eq!(part.removed.len(), 1);
        assert!(!text(&part.xml).contains("macro"));
    }

    #[test]
    fn a_kept_part_has_exactly_one_root_and_one_byte_order_mark() {
        let two = template(b"<a/><b/>", &[MASTER]);
        assert!(part(&two, LAYOUT).is_err());
        let none = template(b"<!-- nothing -->", &[MASTER]);
        assert!(part(&none, LAYOUT).is_err());
        assert!(looks_like_xml(b"\xEF\xBB\xBF\xEF\xBB\xBF<a/>"));
        assert!(looks_like_xml(b"\xFF\xFE\xFF\xFE<\x00a\x00/\x00>\x00"));
        assert!(!looks_like_xml(b"\x89PNG\r\n\x1a\n<"));
        // An embedded font whose size happens to start like UTF-16 `<` is still data.
        assert!(!looks_like_xml(b"\x3C\x00\x01\x00\x00\xD8\x41\x00"));
        assert!(!looks_like_xml(b"\x00\x3C\x00\x02LP"));
        assert!(!looks_like_xml(b"\xFF\xFE\x20\x00<\x00\x00\xDC"));
    }

    // docx (§10.4, C70).

    const WORD: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;
    const HEADER: &str = "word/header1.xml";

    /// A docx package whose header is `xml` with `rels`, as `template` writes a deck's layout.
    fn word(xml: &str, rels: &[(&str, &str, &str, bool)]) -> Template {
        let relationships: String = rels
            .iter()
            .map(|(id, kind, target, external)| {
                let mode = if *external {
                    r#" TargetMode="External""#
                } else {
                    ""
                };
                format!(r#"<Relationship Id="{id}" Type="{R}/{kind}" Target="{target}"{mode}/>"#)
            })
            .collect();
        let entries: Vec<(String, Vec<u8>)> = [
            ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.template.main+xml"/></Types>"#.as_bytes().to_vec()),
            ("_rels/.rels", format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{R}/officeDocument" Target="word/document.xml"/></Relationships>"#).into_bytes()),
            ("word/document.xml", format!("<w:document {WORD}><w:body/></w:document>").into_bytes()),
            (HEADER, xml.as_bytes().to_vec()),
            ("word/_rels/header1.xml.rels", format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{relationships}</Relationships>"#).into_bytes()),
        ]
        .into_iter()
        .map(|(name, data)| (name.to_string(), data))
        .collect();
        Template::read(&crate::zip::write(&entries)).unwrap()
    }

    fn header(body: &str) -> String {
        format!("<w:hdr {WORD}>{body}</w:hdr>")
    }

    /// A complex field: its instruction, and its result if it has one.
    fn field(instruction: &str, result: Option<&str>) -> String {
        let result = result.map_or(String::new(), |r| {
            format!(r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>{r}</w:t></w:r>"#)
        });
        format!(
            r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve">{instruction}</w:instrText></w:r>{result}<w:r><w:fldChar w:fldCharType="end"/></w:r>"#
        )
    }

    fn sanitized(xml: &str) -> Part {
        part(&word(&header(xml), &[]), HEADER).unwrap()
    }

    fn fields_of(removed: &[Removed]) -> Vec<&str> {
        removed
            .iter()
            .map(|r| match r {
                Removed::Field { kind } => kind.as_str(),
                other => panic!("not a field: {other:?}"),
            })
            .collect()
    }

    #[test]
    fn the_allowed_field_types_are_sorted_and_read_without_case() {
        assert!(FIELDS.is_sorted());
        assert_eq!(field_type("  page \\* MERGEFORMAT"), "page");
        assert_eq!(field_type("=2+2"), "=");
        assert_eq!(field_type(r#"DDEAUTO"c:\x""#), "DDEAUTO");
        assert_eq!(field_type(r"STYLEREF\l"), "STYLEREF");
        assert!(allowed_field(" page "));
        assert!(allowed_field("= SUM(ABOVE)"));
        assert!(!allowed_field(""));
        assert!(!allowed_field("DDE excel x"));
        assert!(!allowed_field("PAGES"));
    }

    #[test]
    fn a_hyperlink_field_stays_only_for_a_destination_section_4_5_allows_or_a_location() {
        assert!(allowed_field(
            r#" HYPERLINK "https://example.com/" \o "tip" "#
        ));
        assert!(allowed_field(r#" HYPERLINK \l "top" "#));
        assert!(allowed_field(
            r#" HYPERLINK \o "file:///x" "https://example.com/" "#
        ));
        assert!(!allowed_field(r#" HYPERLINK "file:///C:/calc.exe" "#));
        assert!(!allowed_field(" HYPERLINK "));
        assert!(!allowed_field(r#" HYPERLINK \l "#));
        // A backslash and a backslash isn't a switch: an unquoted UNC path is a destination.
        assert!(!allowed_field(
            r#" HYPERLINK \l "top" \\evil.example\share "#
        ));
        // In quotes, `\\` stands for `\`: a UNC path.
        assert!(!allowed_field(r#" HYPERLINK "\\\\evil.example\\share" "#));
        assert_eq!(
            field_arguments(r#" "\\\\a\\b" \l "x\"y" "#),
            [
                (r"\\a\b".to_string(), false),
                (r"\l".to_string(), true),
                (r#"x"y"#.to_string(), false)
            ]
        );
    }

    #[test]
    fn docx_objects_and_controls_go_whole_and_their_runs_stay() {
        let embedded = r#"<w:object><v:shape id="s1"><v:imagedata r:id="rId2"/></v:shape><o:OLEObject Type="Embed" r:id="rId1"/></w:object>"#;
        let control = r#"<w:object><v:shape id="s2"/><w:control r:id="rId3"/></w:object>"#;
        let pict = r#"<w:pict><v:shape id="s3"/><w:control r:id="rId3"/></w:pict>"#;
        let shape = r#"<w:pict><v:shape id="s4"><v:imagedata r:id="rId2"/></v:shape></w:pict>"#;
        let alternate = r#"<mc:AlternateContent><mc:Choice Requires="v"><w:object><o:OLEObject r:id="rId4"/></w:object></mc:Choice><mc:Fallback><w:object><o:OLEObject r:id="rId4"/></w:object></mc:Fallback></mc:AlternateContent>"#;
        let xml = format!(
            r#"<w:p><w:r><w:t>kept</w:t></w:r><w:r>{embedded}</w:r><w:r>{control}</w:r><w:r>{pict}</w:r><w:r>{shape}</w:r><w:r>{alternate}</w:r><w:r><w:control r:id="rId3"/></w:r></w:p>"#
        );
        let part = part(
            &word(
                &header(&xml),
                &[
                    ("rId1", "oleObject", "embeddings/oleObject1.bin", false),
                    ("rId2", "image", "media/image1.png", false),
                    ("rId3", "control", "activeX/activeX1.xml", false),
                    ("rId4", "oleObject", "embeddings/oleObject2.bin", false),
                ],
            ),
            HEADER,
        )
        .unwrap();
        assert_eq!(
            part.removed,
            [
                Removed::OleObject,
                Removed::ActiveX,
                Removed::ActiveX,
                Removed::OleObject,
                Removed::ActiveX,
            ]
        );
        let text = text(&part.xml);
        assert!(!text.contains("w:object") && !text.contains("w:control"));
        assert!(!text.contains("OLEObject"));
        // A plain VML picture isn't an object: it and the image it shows stay.
        assert!(text.contains(r#"<v:shape id="s4">"#));
        assert!(text.contains("<w:r><w:t>kept</w:t></w:r><w:r></w:r>"));
        assert_eq!(ids(&part), ["rId2"]);
    }

    #[test]
    fn imported_content_and_sub_documents_go_with_their_relationships() {
        let part = part(
            &word(
                &header(
                    r#"<w:altChunk r:id="rId1"/><w:p><w:subDoc r:id="rId2"/></w:p><w:p><w:r><w:t>kept</w:t></w:r></w:p>"#,
                ),
                &[
                    ("rId1", "aFChunk", "afchunk.htm", false),
                    ("rId2", "subDocument", "file:///C:/chapter.docx", true),
                    ("rId3", "aFChunk", "other.htm", false),
                    ("rId4", "subDocument", "chapter.docx", false),
                ],
            ),
            HEADER,
        )
        .unwrap();
        assert_eq!(
            part.removed,
            [
                Removed::Imported,
                Removed::SubDocument,
                Removed::Imported,
                Removed::SubDocument
            ]
        );
        assert!(ids(&part).is_empty());
        assert!(
            text(&part.xml).ends_with("><w:p></w:p><w:p><w:r><w:t>kept</w:t></w:r></w:p></w:hdr>")
        );
    }

    #[test]
    fn allowed_fields_leave_the_part_as_it_is() {
        let nested = format!(
            r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>IF </w:instrText></w:r>{}<w:r><w:instrText> = 1 "a" "b"</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>a</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
            field(" PAGE ", Some("1"))
        );
        let xml = format!(
            r#"<w:p>{}<w:fldSimple w:instr=" NUMPAGES "><w:r><w:t>3</w:t></w:r></w:fldSimple>{}{}{}{nested}</w:p>"#,
            field(" PAGE ", Some("1")),
            field(r#" HYPERLINK "https://example.com/" "#, Some("Site")),
            field(r#" HYPERLINK \l "top" "#, None),
            field("=2+2", Some("4")),
        );
        let part = sanitized(&xml);
        assert!(part.removed.is_empty());
        assert!(part.xml.is_none());
    }

    #[test]
    fn a_refused_field_keeps_its_result_as_text() {
        let xml = format!(
            r#"<w:p><w:r><w:t>Before </w:t></w:r>{}<w:r><w:t> after</w:t></w:r></w:p>"#,
            field(
                r#" DDEAUTO c:\\windows\\system32\\cmd.exe "/k calc" "#,
                Some("Quarterly")
            )
        );
        let part = sanitized(&xml);
        assert_eq!(fields_of(&part.removed), ["DDEAUTO"]);
        let text = text(&part.xml);
        // The runs that held the field characters stay, empty; the instruction's run goes.
        assert!(text.contains("<w:r><w:t>Before </w:t></w:r><w:r></w:r><w:r></w:r><w:r><w:t>Quarterly</w:t></w:r><w:r></w:r><w:r><w:t> after</w:t></w:r>"), "{text}");
        assert!(!text.contains("instrText") && !text.contains("fldChar"));
    }

    #[test]
    fn a_refused_simple_field_is_replaced_by_its_content() {
        let part = sanitized(
            r#"<w:p><w:fldSimple w:instr=" INCLUDETEXT &quot;\\evil\x.docx&quot; "><w:r><w:t>Included</w:t></w:r></w:fldSimple><w:fldSimple w:instr="ASK x"/></w:p>"#,
        );
        assert_eq!(fields_of(&part.removed), ["INCLUDETEXT", "ASK"]);
        assert!(text(&part.xml).ends_with("><w:p><w:r><w:t>Included</w:t></w:r></w:p></w:hdr>"));
    }

    #[test]
    fn a_field_without_a_result_goes_whole() {
        let part = sanitized(&format!(
            r#"<w:p>{}<w:r><w:t>kept</w:t></w:r></w:p>"#,
            field(
                r#" INCLUDEPICTURE "https://tracker.example/p.png" \d "#,
                None
            )
        ));
        assert_eq!(fields_of(&part.removed), ["INCLUDEPICTURE"]);
        assert!(
            text(&part.xml)
                .ends_with("><w:p><w:r></w:r><w:r></w:r><w:r><w:t>kept</w:t></w:r></w:p></w:hdr>")
        );
    }

    #[test]
    fn a_computed_type_and_a_field_holding_a_refused_one_are_refused_once() {
        let quote = field(r#"QUOTE "DDEAUTO""#, Some("DDEAUTO"));
        let computed = format!(
            r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r>{quote}<w:r><w:instrText> c:\x.exe</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>Computed</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>"#
        );
        let holding = format!(
            r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>IF 1 = 1 "</w:instrText></w:r>{}<w:r><w:instrText>" ""</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>Holding</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
            field("DDE excel x", Some("inner"))
        );
        let part = sanitized(&format!("<w:p>{computed}</w:p><w:p>{holding}</w:p>"));
        assert_eq!(fields_of(&part.removed), ["", "IF"]);
        let text = text(&part.xml);
        assert!(!text.contains("DDE") && !text.contains("inner"), "{text}");
        assert!(text.contains("<w:t>Computed</w:t>") && text.contains("<w:t>Holding</w:t>"));
    }

    #[test]
    fn a_field_type_is_read_however_it_is_written() {
        let split = r#"<w:r><w:fldChar w:fldCharType="begin"/><w:instrText xml:space="preserve"> dde</w:instrText></w:r><w:r><w:instrText>&#97;<![CDATA[ut]]>o c:\x.exe</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>Split</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>"#;
        let deleted = r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:delInstrText>LINK x</w:delInstrText></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>"#;
        let part = sanitized(&format!("<w:p>{split}</w:p><w:p>{deleted}</w:p>"));
        assert_eq!(fields_of(&part.removed), ["ddeauto", "LINK"]);
        let text = text(&part.xml);
        // The begin's own run loses the begin and the instruction after it.
        assert!(text.contains("<w:p><w:r></w:r><w:r></w:r><w:r><w:t>Split</w:t></w:r><w:r></w:r></w:p><w:p><w:r></w:r><w:r></w:r></w:p>"), "{text}");
    }

    #[test]
    fn a_text_box_is_a_story_of_its_own() {
        let boxed = format!(
            r#"<w:pict><v:shape id="b"><v:textbox><w:txbxContent><w:p>{}</w:p></w:txbxContent></v:textbox></v:shape></w:pict>"#,
            field(" DDEAUTO cmd ", Some("Boxed"))
        );
        let xml = format!(
            r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> PAGE </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r>{boxed}</w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#
        );
        let part = sanitized(&xml);
        assert_eq!(fields_of(&part.removed), ["DDEAUTO"]);
        let text = text(&part.xml);
        assert_eq!(text.matches("<w:fldChar ").count(), 3, "{text}");
        assert!(text.contains("<w:t>Boxed</w:t>") && text.contains(" PAGE "));
    }

    #[test]
    fn unbalanced_fields_make_the_part_invalid() {
        let end = r#"<w:p><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#;
        let open = r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r></w:p>"#;
        let twice = format!(
            r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{}</w:p>"#,
            r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>"#
        );
        // A text box's field can't close one its part opened.
        let across = r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:pict><v:shape><v:textbox><w:txbxContent><w:p><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p></w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p>"#;
        for xml in [end, open, &twice, across] {
            let error = part(&word(&header(xml), &[]), HEADER).unwrap_err();
            assert!(
                error.0.contains("field characters that don't balance"),
                "{}",
                error.0
            );
        }
    }

    #[test]
    fn a_fields_dirty_flag_goes_unreported() {
        let part = sanitized(
            r#"<w:p><w:r><w:fldChar w:fldCharType="begin" w:dirty="true"/></w:r><w:r><w:instrText> PAGE </w:instrText></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r><w:fldSimple w:instr="NUMPAGES" w:dirty="1"><w:r><w:t>3</w:t></w:r></w:fldSimple></w:p>"#,
        );
        assert!(part.removed.is_empty());
        let text = text(&part.xml);
        assert!(!text.contains("dirty"));
        assert!(text.contains(r#"<w:fldChar w:fldCharType="begin"/>"#));
        assert!(text.contains(r#"<w:fldSimple w:instr="NUMPAGES">"#));
    }

    #[test]
    fn a_word_hyperlink_loses_a_refused_destination_and_keeps_its_runs() {
        let part = part(
            &word(
                &header(
                    r#"<w:p><w:hyperlink r:id="rId1"><w:r><w:t>Site</w:t></w:r></w:hyperlink><w:hyperlink r:id="rId2" w:history="1"><w:r><w:t>Help</w:t></w:r></w:hyperlink><w:r><w:pict><v:shape><v:imagedata r:id="rId3"/></v:shape></w:pict></w:r></w:p>"#,
                ),
                &[
                    ("rId1", "hyperlink", "https://example.com/", true),
                    ("rId2", "hyperlink", "file:///C:/calc.exe", true),
                    ("rId3", "hyperlink", "https://tracker.example/x.png", true),
                ],
            ),
            HEADER,
        )
        .unwrap();
        assert_eq!(
            part.removed,
            [
                Removed::Hyperlink {
                    target: "file:///C:/calc.exe".into()
                },
                Removed::Misused {
                    target: "https://tracker.example/x.png".into()
                },
            ]
        );
        let text = text(&part.xml);
        assert!(
            text.contains(r#"<w:hyperlink r:id="rId1"><w:r><w:t>Site</w:t></w:r></w:hyperlink>"#)
        );
        assert!(
            text.contains(r#"<w:hyperlink w:history="1"><w:r><w:t>Help</w:t></w:r></w:hyperlink>"#)
        );
        assert!(text.contains("<v:imagedata/>"));
        assert_eq!(ids(&part), ["rId1"]);
    }

    #[test]
    fn vml_keeps_embedded_images_and_loses_locations() {
        let part = part(
            &word(
                &header(
                    r#"<w:p><w:r><w:pict><v:shape id="a" href="file://evil.example/x"><v:imagedata r:id="rId1" r:href="rId2" o:title=""/></v:shape><v:shape id="b" href="https://example.com/"><v:fill r:id="rId3" type="frame"/></v:shape><v:shape id="c"><v:imagedata src="http://tracker.example/s.png"/></v:shape><v:shape id="d"><v:imagedata r:id="rId1" o:href="file:///C:/logo.png"/></v:shape></w:pict></w:r></w:p>"#,
                ),
                &[
                    ("rId1", "image", "media/logo.png", false),
                    ("rId2", "image", "https://tracker.example/logo.png", true),
                    ("rId3", "image", "https://tracker.example/fill.png", true),
                ],
            ),
            HEADER,
        )
        .unwrap();
        assert_eq!(
            part.removed,
            [
                Removed::Hyperlink {
                    target: "file://evil.example/x".into()
                },
                Removed::LinkedImage {
                    target: "http://tracker.example/s.png".into()
                },
                Removed::LinkedImage {
                    target: "file:///C:/logo.png".into()
                },
                Removed::External {
                    kind: "image".into(),
                    target: "https://tracker.example/logo.png".into()
                },
                Removed::External {
                    kind: "image".into(),
                    target: "https://tracker.example/fill.png".into()
                },
            ]
        );
        let text = text(&part.xml);
        assert!(
            text.contains(r#"<v:shape id="a"><v:imagedata r:id="rId1" o:title=""/>"#),
            "{text}"
        );
        assert!(
            text.contains(r#"<v:shape id="b" href="https://example.com/"><v:fill type="frame"/>"#)
        );
        assert!(text.contains(r#"<v:shape id="c"><v:imagedata/>"#));
        assert!(text.contains(r#"<v:shape id="d"><v:imagedata r:id="rId1"/>"#));
        assert_eq!(ids(&part), ["rId1"]);
    }

    #[test]
    fn settings_lose_an_attached_template_mail_merge_and_updating_on_open() {
        let settings = format!(
            r#"<w:settings {WORD}><w:attachedTemplate r:id="rId1"/><w:linkStyles/><w:mailMerge><w:connectString w:val="Data Source=\\evil\db"/><w:query w:val="SELECT 1"/><w:dataSource r:id="rId2"/></w:mailMerge><w:defaultTabStop w:val="720"/><w:updateFields w:val="true"/></w:settings>"#
        );
        let part = part(
            &word(
                &settings,
                &[
                    (
                        "rId1",
                        "attachedTemplate",
                        "https://evil.example/t.dotm",
                        true,
                    ),
                    (
                        "rId2",
                        "mailMergeSource",
                        "file://evil.example/db.accdb",
                        true,
                    ),
                ],
            ),
            HEADER,
        )
        .unwrap();
        assert_eq!(
            part.removed,
            [
                Removed::AttachedTemplate {
                    target: "https://evil.example/t.dotm".into()
                },
                Removed::MailMerge,
            ]
        );
        assert!(ids(&part).is_empty());
        assert!(text(&part.xml).ends_with(r#"><w:defaultTabStop w:val="720"/></w:settings>"#));
    }

    #[test]
    fn a_docx_graphics_payload_takes_its_drawing() {
        let part = part(
            &word(
                &header(
                    r#"<w:p><w:r><w:drawing><wp:inline><a:graphic><a:graphicData uri="x"><c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="rId1"/></a:graphicData></a:graphic></wp:inline></w:drawing><w:t>kept</w:t></w:r></w:p>"#,
                ),
                &[("rId1", "chart", "https://evil.example/chart.xml", true)],
            ),
            HEADER,
        )
        .unwrap();
        assert_eq!(part.removed.len(), 1);
        assert!(text(&part.xml).ends_with("><w:p><w:r><w:t>kept</w:t></w:r></w:p></w:hdr>"));
    }

    #[test]
    fn released_relationships_go_unreported_whatever_their_type() {
        let template = word(
            &header("<w:p/>"),
            &[
                ("rId1", "oleObject", "file:///C:/budget.xlsx", true),
                ("rId2", "image", "https://tracker.example/x.png", true),
                ("rId3", "hyperlink", "file:///C:/calc.exe", true),
                ("rId4", "image", "https://tracker.example/kept.png", true),
            ],
        );
        let part = super::part(&template, HEADER, &|_| false, &|r| r.id != "rId4").unwrap();
        assert_eq!(
            part.removed,
            [Removed::External {
                kind: "image".into(),
                target: "https://tracker.example/kept.png".into()
            }]
        );
        assert!(ids(&part).is_empty());
    }

    #[test]
    fn strict_word_parts_are_read_like_transitional_ones() {
        let xml = r#"<w:hdr xmlns:w="http://purl.oclc.org/ooxml/wordprocessingml/main" xmlns:r="http://purl.oclc.org/ooxml/officeDocument/relationships"><w:p><w:r><w:object><w:objectEmbed r:id="rId1"/></w:object></w:r><w:fldSimple w:instr="DDEAUTO cmd"><w:r><w:t>Strict</w:t></w:r></w:fldSimple></w:p></w:hdr>"#;
        let part = part(
            &word(xml, &[("rId1", "oleObject", "embeddings/o.bin", false)]),
            HEADER,
        )
        .unwrap();
        assert_eq!(
            part.removed,
            [
                Removed::OleObject,
                Removed::Field {
                    kind: "DDEAUTO".into()
                }
            ]
        );
        assert!(
            text(&part.xml)
                .ends_with("><w:p><w:r></w:r><w:r><w:t>Strict</w:t></w:r></w:p></w:hdr>")
        );
        assert!(ids(&part).is_empty());
    }

    #[test]
    fn a_field_word_may_read_otherwise_is_refused() {
        const BEGIN: &str = r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r>"#;
        const REST: &str = r#"<w:r><w:instrText>INCLUDETEXT "x.docx"</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>kept</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>"#;
        // An allowed word where Word may not read it, before a refused one.
        for hiding in [
            r#"<w:r><mc:AlternateContent><mc:Choice Requires="w14"><w:instrText> </w:instrText></mc:Choice><mc:Fallback><w:instrText>PAGE </w:instrText></mc:Fallback></mc:AlternateContent></w:r>"#,
            r#"<x:junk xmlns:x="urn:x"><w:r><w:instrText>PAGE </w:instrText></w:r></x:junk>"#,
            r#"<w:del w:id="1" w:author="a"><w:r><w:delInstrText>PAGE </w:delInstrText></w:r></w:del>"#,
            r#"<w:ins w:id="1" w:author="a"><w:r><w:instrText>PAGE </w:instrText></w:r></w:ins>"#,
            r#"<w:moveTo w:id="1" w:author="a"><w:r><w:instrText>PAGE </w:instrText></w:r></w:moveTo>"#,
        ] {
            let part = sanitized(&format!("<w:p>{BEGIN}{hiding}{REST}</w:p>"));
            assert_eq!(part.removed.len(), 1, "{hiding}");
            let text = text(&part.xml);
            assert!(
                !text.contains("INCLUDETEXT") && text.contains("<w:t>kept</w:t>"),
                "{text}"
            );
        }
        // Plain text where the instruction is, and a field character Word may not read.
        let plain = r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:t>INCLUDETEXT "x" </w:t></w:r><w:r><w:instrText>PAGE</w:instrText></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#;
        let hidden_end = r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>PAGE</w:instrText></w:r><w:ins w:id="1" w:author="a"><w:r><w:fldChar w:fldCharType="end"/></w:r></w:ins></w:p>"#;
        for xml in [plain, hidden_end] {
            assert_eq!(fields_of(&sanitized(xml).removed), ["PAGE"], "{xml}");
        }
        // A nested field's own result is part of the instruction, as Word reads it.
        let nested = format!(
            r#"<w:p>{BEGIN}<w:r><w:instrText>IF </w:instrText></w:r>{}<w:r><w:instrText> = 1 "a" "b"</w:instrText></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#,
            field(" PAGE ", Some("1"))
        );
        assert!(sanitized(&nested).xml.is_none());
    }

    #[test]
    fn a_hyperlink_whose_instruction_holds_a_nested_field_is_refused() {
        let quote = field(
            r#"QUOTE "file:///C:/calc.exe""#,
            Some("file:///C:/calc.exe"),
        );
        let simple = r#"<w:fldSimple w:instr="QUOTE x"><w:r><w:t>x</w:t></w:r></w:fldSimple>"#;
        for (before, after) in [(r#"HYPERLINK ""#, r#"""#), (r#"HYPERLINK \l "x" "#, "")] {
            for nested in [quote.as_str(), simple] {
                let xml = format!(
                    r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve">{before}</w:instrText></w:r>{nested}<w:r><w:instrText>{after}</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>Link</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#
                );
                let part = sanitized(&xml);
                assert_eq!(fields_of(&part.removed), ["HYPERLINK"], "{xml}");
                assert!(!text(&part.xml).contains("calc"));
            }
        }
    }

    #[test]
    fn a_refused_simple_field_as_the_root_is_invalid() {
        let xml = r#"<w:fldSimple xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" w:instr="DDEAUTO x"><w:r><w:t>a</w:t></w:r><w:r><w:t>b</w:t></w:r></w:fldSimple>"#;
        let error = part(&word(xml, &[]), HEADER).unwrap_err();
        assert!(error.0.contains("as the whole of"), "{}", error.0);
    }

    #[test]
    fn a_control_in_a_text_box_takes_only_itself() {
        let part = part(
            &word(
                &header(
                    r#"<w:p><w:r><w:pict><v:shape id="t"><v:textbox><w:txbxContent><w:p><w:r><w:t>Big text box</w:t></w:r><w:r><w:control r:id="rId1"/></w:r></w:p></w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p>"#,
                ),
                &[("rId1", "control", "activeX/activeX1.xml", false)],
            ),
            HEADER,
        )
        .unwrap();
        assert_eq!(part.removed, [Removed::ActiveX]);
        let text = text(&part.xml);
        assert!(
            text.contains("<w:r><w:t>Big text box</w:t></w:r><w:r></w:r>"),
            "{text}"
        );
    }

    #[test]
    fn nested_alternates_report_one_branch_at_every_level() {
        let refused = || field("LINK x", None);
        let inner = format!(
            r#"<mc:AlternateContent><mc:Choice Requires="a">{}{}</mc:Choice><mc:Fallback>{}</mc:Fallback></mc:AlternateContent>"#,
            refused(),
            refused(),
            refused()
        );
        let xml = format!(
            r#"<w:p><w:r><mc:AlternateContent><mc:Choice Requires="b">{inner}</mc:Choice><mc:Fallback>{}</mc:Fallback></mc:AlternateContent></w:r></w:p>"#,
            refused()
        );
        // The fields are inside alternates, which Word may not read: each is refused, and the
        // outer Choice's inner Choice stands for the rest.
        assert_eq!(fields_of(&sanitized(&xml).removed), ["LINK", "LINK"]);
    }

    #[test]
    fn form_field_macros_transforms_and_frame_sets_go() {
        let form = r#"<w:p><w:r><w:fldChar w:fldCharType="begin"><w:ffData><w:name w:val="Check1"/><w:enabled/><w:entryMacro w:val="Evil"/><w:checkBox><w:default w:val="0"/></w:checkBox></w:ffData></w:fldChar></w:r><w:r><w:instrText> FORMCHECKBOX </w:instrText></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#;
        let form = sanitized(form);
        assert_eq!(
            form.removed,
            [Removed::Macro {
                name: "Evil".into()
            }]
        );
        assert!(text(&form.xml).contains(r#"<w:enabled/><w:checkBox>"#));
        let settings = format!(
            r#"<w:settings {WORD}><w:useXSLTWhenSaving/><w:saveThroughXslt r:id="rId1"/></w:settings>"#
        );
        let transform = part(
            &word(&settings, &[("rId1", "transform", "transform.xsl", false)]),
            HEADER,
        )
        .unwrap();
        assert_eq!(transform.removed, [Removed::Transform]);
        assert!(ids(&transform).is_empty());
        assert!(text(&transform.xml).ends_with("></w:settings>"));
        let web = format!(
            r#"<w:webSettings {WORD}><w:frameset><w:frameset><w:frame><w:sourceFileName r:id="rId1"/></w:frame></w:frameset></w:frameset><w:optimizeForBrowser/></w:webSettings>"#
        );
        let frames = part(
            &word(&web, &[("rId1", "frame", "frames/frame1.htm", false)]),
            HEADER,
        )
        .unwrap();
        assert_eq!(frames.removed, [Removed::Frames]);
        assert!(ids(&frames).is_empty());
    }

    #[test]
    fn the_generated_docx_template_loses_each_kind_of_active_content() {
        let template = Template::read(include_bytes!(
            "../../../spec/conformance/templates/docx-active-content.dotx"
        ))
        .unwrap();
        let field = |kind: &str| Removed::Field { kind: kind.into() };
        let cases: [(&str, Vec<Removed>, Vec<&str>); 9] = [
            (
                "word/header1.xml",
                vec![
                    Removed::OleObject,
                    Removed::OleObject,
                    Removed::ActiveX,
                    Removed::ActiveX,
                    Removed::OleObject,
                    Removed::Imported,
                    Removed::SubDocument,
                ],
                vec![],
            ),
            (
                "word/header2.xml",
                vec![
                    field("DDEAUTO"),
                    field("INCLUDETEXT"),
                    field("INCLUDEPICTURE"),
                    field("HYPERLINK"),
                    field("dde\u{61}uto"),
                    field(""),
                    field("IF"),
                    // Its first word, in an alternate's branch, is one Word may not read.
                    field("PAGE"),
                    field("HYPERLINK"),
                    Removed::Macro {
                        name: "AutoEvil".into(),
                    },
                    Removed::Macro {
                        name: "Project.Module.Run".into(),
                    },
                ],
                vec![],
            ),
            ("word/header3.xml", vec![field("DDEAUTO")], vec![]),
            (
                "word/header4.xml",
                vec![Removed::OleObject, field("DDEAUTO")],
                vec![],
            ),
            (
                "word/footer1.xml",
                vec![
                    Removed::Hyperlink {
                        target: "file://evil.example/share/x".into(),
                    },
                    Removed::LinkedImage {
                        target: "http://tracker.example/src.png".into(),
                    },
                    Removed::LinkedImage {
                        target: "file:///C:/Pictures/logo.png".into(),
                    },
                    Removed::Hyperlink {
                        target: "file:///C:/Windows/System32/calc.exe".into(),
                    },
                    Removed::External {
                        kind: "image".into(),
                        target: "https://tracker.example/logo.png".into(),
                    },
                    Removed::External {
                        kind: "image".into(),
                        target: "https://tracker.example/fill.png".into(),
                    },
                ],
                vec!["rId1", "rId3"],
            ),
            ("word/footer2.xml", vec![], vec!["rId1"]),
            (
                "word/settings.xml",
                vec![
                    Removed::AttachedTemplate {
                        target: "https://evil.example/templates/brand.dotm".into(),
                    },
                    Removed::MailMerge,
                    Removed::Transform,
                ],
                vec![],
            ),
            ("word/webSettings.xml", vec![Removed::Frames], vec![]),
            ("word/footnotes.xml", vec![], vec![]),
        ];
        for (name, removed, kept) in cases {
            let part = part(&template, name).unwrap();
            assert_eq!(part.removed, removed, "{name}");
            assert_eq!(ids(&part), kept, "{name}");
            if removed.is_empty() {
                assert!(
                    part.xml.is_none() && part.rels.is_none(),
                    "{name} is rewritten"
                );
                continue;
            }
            // What stays is well-formed and holds none of what went.
            let text = text(&part.xml);
            crate::dom::parse(text.as_bytes()).unwrap();
            for gone in [
                "w:object",
                "w:control",
                "OLEObject",
                "objectEmbed",
                "altChunk",
                "subDoc",
                "DDE",
                "INCLUDE",
                "dirty",
                "attachedTemplate",
                "linkStyles",
                "mailMerge",
                "connectString",
                "Macro",
                "Xslt",
                "XSLT",
                "frameset",
                "evil",
                "updateFields",
                "sourceFileName",
                "src=",
                "o:href",
                "file:",
            ] {
                assert!(!text.contains(gone), "{name} keeps {gone}: {text}");
            }
        }
        // Each refused field's result stays as text, and the fields that stay are whole.
        let text = text(&part(&template, "word/header2.xml").unwrap().xml);
        for result in [
            "Alternate",
            "Nested link",
            "Form",
            "Quarterly",
            "Included",
            "Help",
            "Split",
            "Computed",
            "Holding",
            "Title",
            "2026",
        ] {
            assert!(text.contains(&format!("<w:t>{result}</w:t>")), "{result}");
        }
        assert!(text.contains(" PAGE ") && text.contains("NUMPAGES") && text.contains("STYLEREF"));
        assert!(text.contains(r#"HYPERLINK "https://example.com/""#));
        assert!(text.contains(" FORMTEXT ") && text.contains(r#"<w:name w:val="Text1"/>"#));
    }

    #[test]
    fn the_generated_unbalanced_fields_are_invalid() {
        let template = Template::read(include_bytes!(
            "../../../spec/conformance/templates/docx-unbalanced-fields.dotx"
        ))
        .unwrap();
        for name in ["word/header1.xml", "word/header2.xml", "word/header3.xml"] {
            let error = part(&template, name).unwrap_err();
            assert!(
                error.0.contains("don't balance") && error.0.contains(name),
                "{}",
                error.0
            );
        }
    }
}
