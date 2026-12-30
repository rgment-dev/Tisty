//! How much a page is made into once it is read, told without keeping any of it.

use std::borrow::Cow;
use std::cell::Cell;
use std::rc::Rc;

use html5ever::tendril::{StrTendril, TendrilSink};
use html5ever::tree_builder::{ElementFlags, NodeOrText, QuirksMode, TreeSink};
use html5ever::{Attribute, LocalName, Namespace, ParseOpts, QualName, parse_document};

use super::html::OPENED_AT_MOST;

// What is open is made anew in each paragraph: a few hundred never closed make a page into many times what it says.
const MADE_AT_LEAST: usize = 500_000;
// The square of so little is less than that.
const SMALL: usize = 4 * 1024;

/// Whether it opens too deep, or into more than a page of its size says.
pub fn swells(html: &str) -> bool {
    if html.len() <= SMALL {
        return false;
    }
    // No tag that makes one, nor any of what it says of it, takes less than two letters.
    let most = MADE_AT_LEAST + html.len() / 2;
    let mut parser = parse_document(Scale::default(), ParseOpts::default());
    // Tag by tag, since one alone may make all that is open again.
    html.split_inclusive('>').any(|piece| {
        parser.process(StrTendril::from(piece));
        let scale = &parser.tokenizer.sink.sink;
        scale.made.get() > most || scale.deep.get() > OPENED_AT_MOST
    })
}

struct Scale {
    page: Rc<Made>,
    made: Cell<usize>,
    deep: Cell<usize>,
}

struct Made {
    name: QualName,
    deep: Cell<usize>,
    holds_html: bool,
}

impl Default for Scale {
    fn default() -> Self {
        let name = QualName::new(None, Namespace::default(), LocalName::default());
        Self {
            page: Rc::new(Made {
                name,
                deep: Cell::new(0),
                holds_html: false,
            }),
            made: Cell::new(0),
            deep: Cell::new(0),
        }
    }
}

impl Scale {
    fn weigh(&self, more: usize) {
        self.made.set(self.made.get().saturating_add(more));
    }

    fn put(&self, child: NodeOrText<Rc<Made>>, deep: usize) {
        if let NodeOrText::AppendNode(child) = child {
            child.deep.set(deep);
            self.deep.set(self.deep.get().max(deep));
        }
    }

    fn unnamed(&self) -> Rc<Made> {
        self.weigh(1);
        Rc::new(Made {
            name: self.page.name.clone(),
            deep: Cell::new(0),
            holds_html: false,
        })
    }
}

impl TreeSink for Scale {
    type Handle = Rc<Made>;
    type Output = ();
    type ElemName<'a> = &'a QualName;

    fn finish(self) {}

    fn parse_error(&self, _: Cow<'static, str>) {}

    fn get_document(&self) -> Rc<Made> {
        Rc::clone(&self.page)
    }

    fn elem_name<'a>(&'a self, target: &'a Rc<Made>) -> &'a QualName {
        &target.name
    }

    fn create_element(
        &self,
        name: QualName,
        attrs: Vec<Attribute>,
        flags: ElementFlags,
    ) -> Rc<Made> {
        self.weigh(1 + attrs.len());
        Rc::new(Made {
            name,
            deep: Cell::new(0),
            holds_html: flags.mathml_annotation_xml_integration_point,
        })
    }

    fn create_comment(&self, _: StrTendril) -> Rc<Made> {
        self.unnamed()
    }

    fn create_pi(&self, _: StrTendril, _: StrTendril) -> Rc<Made> {
        self.unnamed()
    }

    fn append(&self, parent: &Rc<Made>, child: NodeOrText<Rc<Made>>) {
        self.put(child, parent.deep.get() + 1);
    }

    fn append_based_on_parent_node(
        &self,
        _: &Rc<Made>,
        before: &Rc<Made>,
        child: NodeOrText<Rc<Made>>,
    ) {
        self.put(child, before.deep.get() + 1);
    }

    fn append_doctype_to_document(&self, _: StrTendril, _: StrTendril, _: StrTendril) {}

    fn get_template_contents(&self, target: &Rc<Made>) -> Rc<Made> {
        Rc::clone(target)
    }

    fn same_node(&self, one: &Rc<Made>, other: &Rc<Made>) -> bool {
        Rc::ptr_eq(one, other)
    }

    fn set_quirks_mode(&self, _: QuirksMode) {}

    fn append_before_sibling(&self, sibling: &Rc<Made>, child: NodeOrText<Rc<Made>>) {
        self.put(child, sibling.deep.get());
    }

    fn add_attrs_if_missing(&self, _: &Rc<Made>, attrs: Vec<Attribute>) {
        self.weigh(attrs.len());
    }

    fn remove_from_parent(&self, _: &Rc<Made>) {}

    fn reparent_children(&self, _: &Rc<Made>, _: &Rc<Made>) {}

    fn is_mathml_annotation_xml_integration_point(&self, target: &Rc<Made>) -> bool {
        target.holds_html
    }
}
