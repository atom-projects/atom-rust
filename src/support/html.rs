use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use ammonia::Builder;

static PURIFIER: LazyLock<Builder<'static>> = LazyLock::new(|| {
    let mut builder = Builder::empty();

    builder
        .tags(HashSet::from([
            "h1",
            "h2",
            "h3",
            "h4",
            "h5",
            "h6",
            "b",
            "strong",
            "i",
            "em",
            "s",
            "del",
            "a",
            "ul",
            "ol",
            "li",
            "p",
            "br",
            "span",
            "img",
            "blockquote",
        ]))
        .generic_attributes(HashSet::new())
        .tag_attributes(HashMap::from([
            ("a", HashSet::from(["href", "title"])),
            ("p", HashSet::from(["style"])),
            ("img", HashSet::from(["width", "height", "alt", "src"])),
        ]))
        .filter_style_properties(HashSet::from([
            "font",
            "font-size",
            "font-weight",
            "font-style",
            "font-family",
            "text-decoration",
            "padding-left",
            "color",
            "background-color",
            "text-align",
        ]))
        .url_schemes(HashSet::from(["http", "https", "mailto", "ftp", "nntp", "news", "tel"]))
        .link_rel(None);

    builder
});

/// Keeps only the tags, attributes and styles that the PHP Purify config allows.
pub fn purify(html: &str) -> String {
    PURIFIER.clean(html).to_string()
}
