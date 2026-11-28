//! Arbre XML minimal, commun au XML texte et au XML binaire CryEngine.

use std::io;

#[derive(Debug, Default, Clone)]
pub struct Element {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Element>,
}

impl Element {
    /// Attribut par nom (insensible à la casse), valeur rognée.
    pub fn attr(&self, key: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.trim())
    }

    /// Attribut non vide.
    pub fn attr_ne(&self, key: &str) -> Option<&str> {
        self.attr(key).filter(|v| !v.is_empty())
    }

    pub fn is(&self, name: &str) -> bool {
        self.name.eq_ignore_ascii_case(name)
    }

    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Element> + 'a {
        self.children.iter().filter(move |c| c.is(name))
    }

    /// Parcours en profondeur de tous les descendants (lui compris).
    pub fn walk<'a>(&'a self, f: &mut impl FnMut(&'a Element)) {
        f(self);
        for c in &self.children {
            c.walk(f);
        }
    }
}

/// Analyse un document : XML binaire CryXmlB ou XML texte.
pub fn parse_any(bytes: &[u8]) -> io::Result<Element> {
    if crate::cryxml::is_cryxml(bytes) {
        return crate::cryxml::parse(bytes);
    }
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_start_matches('\u{feff}');
    parse_text(text)
}

pub fn parse_text(text: &str) -> io::Result<Element> {
    let opts = roxmltree::ParsingOptions { allow_dtd: false, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(text, opts)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("XML invalide : {e}")))?;
    Ok(convert(doc.root_element()))
}

fn convert(node: roxmltree::Node) -> Element {
    Element {
        name: node.tag_name().name().to_string(),
        attrs: node.attributes().map(|a| (a.name().to_string(), a.value().to_string())).collect(),
        children: node.children().filter(|c| c.is_element()).map(convert).collect(),
    }
}
