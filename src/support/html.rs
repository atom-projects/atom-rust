use std::collections::{HashMap, HashSet};

pub fn purify(html: &str) -> String {
    ammonia::Builder::empty()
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
        .link_rel(None)
        .clean(html)
        .to_string()
}
