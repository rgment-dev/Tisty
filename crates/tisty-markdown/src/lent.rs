use std::collections::HashMap;
use std::ops::Range;

use crate::inline::{Told, filed};
use crate::page::{Drawing, draw};
use crate::{Block, Doc, Kind, Mark, reading};

/// What each picture is drawn from, by the address the document writes it with.
pub type Pictures = HashMap<String, String>;

/// Some lines of a document read as the whole of it reads them, to be drawn on a page that is not Tisty's.
#[derive(Debug)]
pub struct Stretch<'a> {
    text: &'a str,
    blocks: Vec<Block>,
}

impl<'a> Stretch<'a> {
    /// None when the stretch does not fall on whole characters of the document.
    pub fn of(doc: &'a Doc, within: Range<usize>) -> Option<Self> {
        doc.text.get(within.clone())?;
        let blocks = reading::part(&doc.text, within, &doc.filing.filed, &doc.defined);
        Some(Self {
            text: &doc.text,
            blocks,
        })
    }

    /// What a note holds, without the box it is drawn in.
    pub fn unboxed(mut self) -> Self {
        if let [one] = self.blocks.as_mut_slice()
            && matches!(one.kind, Kind::Callout(_) | Kind::Quote)
        {
            self.blocks = std::mem::take(&mut one.inner);
        }
        self
    }

    /// The addresses of its pictures, in order, each as often as it is written; one shown as a file is none.
    pub fn pictures(&self) -> Vec<&str> {
        let mut found = Vec::new();
        gathered(&self.blocks, self.text, &mut found);
        found
    }

    /// Still and closed: a link says in `data-link` the byte of the document it is written at, and never where it goes.
    pub fn html(&self, pictures: &Pictures) -> String {
        let (anchors, signers) = (HashMap::new(), HashMap::new());
        let drawing = Drawing {
            anchors: &anchors,
            signers: &signers,
            aligned: true,
            placed: false,
            title: None,
            named: false,
            told: Told {
                lent: Some(pictures),
                ..Told::default()
            },
        };
        let mut out = String::new();
        for block in &self.blocks {
            draw(block, self.text, &drawing, &mut out);
        }
        out
    }
}

fn gathered<'a>(blocks: &'a [Block], text: &str, found: &mut Vec<&'a str>) {
    for block in blocks {
        found.extend(block.spans.iter().filter_map(|one| match &one.mark {
            Mark::Image { src } if !filed(&text[one.at.clone()]) => Some(src.as_str()),
            _ => None,
        }));
        gathered(&block.inner, text, found);
    }
}

#[cfg(test)]
#[path = "lent_test.rs"]
mod tests;
