use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use ammonia::Builder;

static RICH_TEXT: LazyLock<Builder<'static>> = LazyLock::new(|| {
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
        .tag_attributes(HashMap::from([
            ("a", HashSet::from(["href", "title"])),
            ("p", HashSet::from(["style"])),
            ("img", HashSet::from(["width", "height", "alt", "src"])),
        ]))
        .generic_attributes(HashSet::new())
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

/// Cleans user rich text with the same allow list as the PHP `purify` default config.
pub fn purify(html: &str) -> String {
    RICH_TEXT.clean(html).to_string()
}
