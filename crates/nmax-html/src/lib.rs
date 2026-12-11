//! nmax-html: an HTML page's visible text, as browser find approximately
//! sees it (R4 plan). Parsed with html5ever's tree builder (implied end
//! tags, raw text, entities) into a small arena; then the text of every
//! element that isn't dropped, with block-level elements, `br`, table
//! cells and list items as word boundaries and inline tags joining words.
//!
//! Dropped with their content, in any namespace (so also inside SVG and
//! MathML): `script`, `style`, `template`, `noscript`, `head`, `iframe`,
//! `noembed`, `noframes`, `title` (not rendered outside `head`; in SVG, a
//! tooltip) and SVG's `desc`; and any element with a `hidden` attribute.
//! Text hidden by CSS counts (an accepted limit).

use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;

use html5ever::tendril::{StrTendril, TendrilSink};
use html5ever::tree_builder::{ElementFlags, NodeOrText, QuirksMode, TreeSink};
use html5ever::{Attribute, ExpandedName, LocalName, QualName, local_name, ns, parse_document};

const DROPPED: [LocalName; 10] = [
    local_name!("title"),
    local_name!("desc"),
    local_name!("script"),
    local_name!("style"),
    local_name!("template"),
    local_name!("noscript"),
    local_name!("head"),
    local_name!("iframe"),
    local_name!("noembed"),
    local_name!("noframes"),
];

/// Elements that start and end a block of text: one space before and after.
const BLOCK: [LocalName; 47] = [
    local_name!("ul"),
    local_name!("menu"),
    local_name!("center"),
    local_name!("legend"),
    local_name!("address"),
    local_name!("article"),
    local_name!("aside"),
    local_name!("blockquote"),
    local_name!("body"),
    local_name!("br"),
    local_name!("caption"),
    local_name!("dd"),
    local_name!("details"),
    local_name!("dialog"),
    local_name!("div"),
    local_name!("dl"),
    local_name!("dt"),
    local_name!("fieldset"),
    local_name!("figcaption"),
    local_name!("figure"),
    local_name!("footer"),
    local_name!("form"),
    local_name!("h1"),
    local_name!("h2"),
    local_name!("h3"),
    local_name!("h4"),
    local_name!("h5"),
    local_name!("h6"),
    local_name!("header"),
    local_name!("hgroup"),
    local_name!("hr"),
    local_name!("html"),
    local_name!("li"),
    local_name!("main"),
    local_name!("nav"),
    local_name!("ol"),
    local_name!("p"),
    local_name!("pre"),
    local_name!("section"),
    local_name!("summary"),
    local_name!("table"),
    local_name!("tbody"),
    local_name!("td"),
    local_name!("tfoot"),
    local_name!("th"),
    local_name!("thead"),
    local_name!("tr"),
];

/// A node's index in the arena; an element's handle also holds its name,
/// so `elem_name` can lend it without borrowing the arena.
#[derive(Clone)]
struct H {
    id: usize,
    name: Option<Rc<QualName>>,
}

enum Data {
    Document,
    Element {
        name: Rc<QualName>,
        hidden: bool,
        template: Option<usize>,
    },
    Text(String),
    Other,
}

struct Node {
    data: Data,
    parent: Option<usize>,
    children: Vec<usize>,
}

#[derive(Default)]
struct Arena {
    nodes: RefCell<Vec<Node>>,
}

fn has_hidden(attrs: &[Attribute]) -> bool {
    attrs
        .iter()
        .any(|a| a.name.ns == ns!() && a.name.local == local_name!("hidden"))
}

impl Arena {
    fn new_node(&self, data: Data) -> usize {
        let mut nodes = self.nodes.borrow_mut();
        nodes.push(Node {
            data,
            parent: None,
            children: Vec::new(),
        });
        nodes.len() - 1
    }

    fn detach(&self, child: usize) {
        let mut nodes = self.nodes.borrow_mut();
        if let Some(p) = nodes[child].parent.take() {
            nodes[p].children.retain(|c| *c != child);
        }
    }

    /// Inserts `child` into `parent` at `at` (the end when `None`),
    /// merging text into an adjacent text node.
    fn insert(&self, parent: usize, at: Option<usize>, child: NodeOrText<H>) {
        let index = at.unwrap_or_else(|| self.nodes.borrow()[parent].children.len());
        let id = match child {
            NodeOrText::AppendText(t) => {
                let mut nodes = self.nodes.borrow_mut();
                let before = index.checked_sub(1).map(|i| nodes[parent].children[i]);
                if let Some(b) = before
                    && let Data::Text(s) = &mut nodes[b].data
                {
                    s.push_str(&t);
                    return;
                }
                drop(nodes);
                self.new_node(Data::Text(t.to_string()))
            }
            NodeOrText::AppendNode(n) => {
                self.detach(n.id);
                n.id
            }
        };
        let mut nodes = self.nodes.borrow_mut();
        let index = index.min(nodes[parent].children.len());
        nodes[parent].children.insert(index, id);
        nodes[id].parent = Some(parent);
    }
}

fn node(id: usize) -> H {
    H { id, name: None }
}

impl TreeSink for Arena {
    type Handle = H;
    type Output = Self;
    type ElemName<'a> = ExpandedName<'a>;

    fn finish(self) -> Self {
        self
    }

    fn parse_error(&self, _msg: Cow<'static, str>) {}

    fn get_document(&self) -> H {
        node(0)
    }

    fn elem_name<'a>(&'a self, target: &'a H) -> ExpandedName<'a> {
        target.name.as_ref().expect("not an element").expanded()
    }

    fn create_element(&self, name: QualName, attrs: Vec<Attribute>, _: ElementFlags) -> H {
        let template = (name.expanded() == html5ever::expanded_name!(html "template"))
            .then(|| self.new_node(Data::Document));
        let name = Rc::new(name);
        let id = self.new_node(Data::Element {
            name: Rc::clone(&name),
            hidden: has_hidden(&attrs),
            template,
        });
        H {
            id,
            name: Some(name),
        }
    }

    fn create_comment(&self, _text: StrTendril) -> H {
        node(self.new_node(Data::Other))
    }

    fn create_pi(&self, _target: StrTendril, _data: StrTendril) -> H {
        node(self.new_node(Data::Other))
    }

    fn append(&self, parent: &H, child: NodeOrText<H>) {
        self.insert(parent.id, None, child);
    }

    fn append_based_on_parent_node(&self, element: &H, prev_element: &H, child: NodeOrText<H>) {
        if self.nodes.borrow()[element.id].parent.is_some() {
            self.append_before_sibling(element, child);
        } else {
            self.append(prev_element, child);
        }
    }

    fn append_doctype_to_document(&self, _: StrTendril, _: StrTendril, _: StrTendril) {}

    fn get_template_contents(&self, target: &H) -> H {
        match &self.nodes.borrow()[target.id].data {
            Data::Element {
                template: Some(t), ..
            } => node(*t),
            _ => panic!("not a template element"),
        }
    }

    fn same_node(&self, x: &H, y: &H) -> bool {
        x.id == y.id
    }

    fn set_quirks_mode(&self, _mode: QuirksMode) {}

    fn append_before_sibling(&self, sibling: &H, child: NodeOrText<H>) {
        if let NodeOrText::AppendNode(n) = &child {
            self.detach(n.id);
        }
        let (parent, at) = {
            let nodes = self.nodes.borrow();
            let parent = nodes[sibling.id].parent.expect("a sibling has a parent");
            let at = nodes[parent]
                .children
                .iter()
                .position(|c| *c == sibling.id)
                .expect("a child of its parent");
            (parent, at)
        };
        self.insert(parent, Some(at), child);
    }

    fn add_attrs_if_missing(&self, target: &H, attrs: Vec<Attribute>) {
        if let Data::Element { hidden, .. } = &mut self.nodes.borrow_mut()[target.id].data {
            *hidden |= has_hidden(&attrs);
        }
    }

    fn remove_from_parent(&self, target: &H) {
        self.detach(target.id);
    }

    fn reparent_children(&self, node: &H, new_parent: &H) {
        let children = std::mem::take(&mut self.nodes.borrow_mut()[node.id].children);
        let mut nodes = self.nodes.borrow_mut();
        for c in &children {
            nodes[*c].parent = Some(new_parent.id);
        }
        nodes[new_parent.id].children.extend(children);
    }
}

/// The page's visible text, before normalization.
pub fn page_text(html: &str) -> String {
    let arena = Arena::default();
    arena.new_node(Data::Document);
    let arena = parse_document(arena, Default::default()).one(html);
    let nodes = arena.nodes.into_inner();
    let mut out = String::new();
    // Depth-first, without recursion: a deeply nested page can't overflow
    // the stack. `None` closes a block element.
    let mut stack: Vec<Option<usize>> = vec![Some(0)];
    while let Some(item) = stack.pop() {
        let Some(id) = item else {
            out.push(' ');
            continue;
        };
        match &nodes[id].data {
            Data::Text(t) => out.push_str(t),
            Data::Other => {}
            Data::Document => stack.extend(nodes[id].children.iter().rev().map(|c| Some(*c))),
            Data::Element { name, hidden, .. } => {
                if *hidden || DROPPED.contains(&name.local) {
                    continue;
                }
                let block = name.ns == ns!(html) && BLOCK.contains(&name.local);
                if block {
                    out.push(' ');
                    stack.push(None);
                }
                stack.extend(nodes[id].children.iter().rev().map(|c| Some(*c)));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The page text with whitespace runs collapsed, for comparison.
    fn text(html: &str) -> String {
        page_text(html)
            .split_ascii_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn dropped_elements_lose_their_text() {
        let html = "<html><head><title>T</title><style>s{}</style></head><body>\
            a<script>var x = 1;</script>b<noscript>n</noscript>c\
            <template>t</template>d<iframe>i</iframe>e<noembed>m</noembed>f\
            <noframes>r</noframes>g</body></html>";
        assert_eq!(text(html), "abcdefg");
    }

    #[test]
    fn svg_and_mathml_drop_script_style_title_and_desc() {
        let html = "<p>a</p><svg><title>Icon</title><desc>d</desc>\
            <style>.x{fill:red}</style><script>var s=1</script><text>t</text></svg>\
            <math><mi>x</mi></math><p>b</p>";
        assert_eq!(text(html), "a tx b");
        assert_eq!(text("<p>a<title>t</title>b</p>"), "ab");
    }

    #[test]
    fn lists_and_legacy_blocks_separate() {
        assert_eq!(text("x<ul><li>y</li></ul>z"), "x y z");
        assert_eq!(text("x<ul>y</ul>z"), "x y z");
        assert_eq!(text("a<center>b</center>c"), "a b c");
        assert_eq!(text("<fieldset><legend>l</legend>f</fieldset>"), "l f");
    }

    #[test]
    fn hidden_elements_lose_their_text() {
        assert_eq!(
            text("<p>shown <span hidden>gone</span>too</p>"),
            "shown too"
        );
        assert_eq!(
            text("<div hidden=\"\"><p>gone</p></div><p>kept</p>"),
            "kept"
        );
    }

    #[test]
    fn inline_tags_join_and_blocks_separate() {
        assert_eq!(text("<p>foo<span>(</span>bar)</p>"), "foo(bar)");
        assert_eq!(text("<p>a<b>b</b><i>c</i><code>d</code></p>"), "abcd");
        assert_eq!(text("<div>a</div><div>b</div>"), "a b");
        assert_eq!(text("a<br>b"), "a b");
        assert_eq!(text("<ul><li>a</li><li>b</li></ul>"), "a b");
        assert_eq!(text("<table><tr><td>a</td><td>b</td></tr></table>"), "a b");
        assert_eq!(text("<p><code>ZERO_RESULTS</code>.</p>"), "ZERO_RESULTS.");
    }

    #[test]
    fn entities_decode_with_or_without_a_semicolon() {
        assert_eq!(
            text("<p>a &lt;3.0 &amp b&nbsp;c &#233; &#x41;</p>"),
            "a <3.0 & b\u{A0}c \u{E9} A"
        );
    }

    #[test]
    fn comments_are_not_text() {
        assert_eq!(text("<p>a<!-- hidden -->b</p>"), "ab");
    }

    #[test]
    fn script_raw_text_does_not_end_at_a_closing_tag_inside_it() {
        assert_eq!(
            text("<div>a<script>document.write('</div>x')</script>b</div>"),
            "ab"
        );
    }

    #[test]
    fn implied_end_tags_close_paragraphs() {
        assert_eq!(text("<p>one<p>two<div>three</div>"), "one two three");
    }

    #[test]
    fn misnested_tags_keep_their_text() {
        assert_eq!(text("<p><b>a<i>b</b>c</i>d</p>"), "abcd");
        assert_eq!(text("<table><tr><td>x</td></tr>stray</table>"), "stray x");
    }

    #[test]
    fn plain_text_in_a_document_is_kept() {
        assert_eq!(text("just text"), "just text");
    }
}
