//! What a file of settings holds and where each thing is in it, to change it by parts.

use std::ops::Range;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub span: Range<usize>,
    pub kids: Kids,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kids {
    Object(Vec<Member>),
    List(Vec<Node>),
    None,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub name: String,
    pub key: Range<usize>,
    pub node: Node,
}

impl Member {
    pub fn whole(&self) -> Range<usize> {
        self.key.start..self.node.span.end
    }
}

pub enum Reach<'a> {
    There(&'a Node),
    /// Everything up to this many steps is there, and the next one is not.
    Missing(&'a Node, usize),
    /// Something on the way holds no names.
    Blocked,
    /// Said twice on the way, so nobody can tell which one counts.
    Twice,
}

impl Node {
    pub fn members(&self) -> Option<&[Member]> {
        match &self.kids {
            Kids::Object(all) => Some(all),
            _ => None,
        }
    }

    pub fn list(&self) -> Option<&[Node]> {
        match &self.kids {
            Kids::List(all) => Some(all),
            _ => None,
        }
    }

    pub fn many(&self) -> usize {
        match &self.kids {
            Kids::Object(all) => all.len(),
            Kids::List(all) => all.len(),
            Kids::None => 0,
        }
    }

    pub fn reach(&self, steps: &[String]) -> Reach<'_> {
        let mut at = self;
        for (deep, step) in steps.iter().enumerate() {
            let Some(all) = at.members() else {
                return Reach::Blocked;
            };
            let mut named = all.iter().filter(|one| one.name == *step);
            at = match (named.next(), named.next()) {
                (None, _) => return Reach::Missing(at, deep),
                (Some(one), None) => &one.node,
                _ => return Reach::Twice,
            };
        }
        Reach::There(at)
    }

    /// What it says, whatever its blanks and comments. Names are read, so one written with escapes is the same name.
    pub fn told(&self, text: &str) -> String {
        let mut out = String::new();
        self.tell(text, &mut out);
        out
    }

    fn tell(&self, text: &str, out: &mut String) {
        match &self.kids {
            Kids::Object(all) => {
                out.push('{');
                let mut all: Vec<&Member> = all.iter().collect();
                // The order says nothing but which of two with one name comes last, and that one is kept.
                all.sort_by(|one, other| one.name.cmp(&other.name));
                for one in all {
                    out.push_str(&serde_json::Value::from(one.name.as_str()).to_string());
                    out.push(':');
                    one.node.tell(text, out);
                    out.push(',');
                }
                out.push('}');
            }
            Kids::List(all) => {
                out.push('[');
                for one in all {
                    one.tell(text, out);
                    out.push(',');
                }
                out.push(']');
            }
            Kids::None => out.push_str(&text[self.span.clone()]),
        }
    }

    /// Without one thing, by its place in what the steps lead to, nor as many of the steps as it leaves empty.
    pub fn without(mut self, steps: &[String], nth: usize, levels: usize) -> Self {
        self.drop_at(steps, nth, levels);
        self
    }

    fn drop_at(&mut self, steps: &[String], nth: usize, levels: usize) {
        let Some((step, rest)) = steps.split_first() else {
            match &mut self.kids {
                Kids::Object(all) if nth < all.len() => drop(all.remove(nth)),
                Kids::List(all) if nth < all.len() => drop(all.remove(nth)),
                _ => {}
            }
            return;
        };
        let Kids::Object(all) = &mut self.kids else {
            return;
        };
        let Some(at) = all.iter().position(|one| one.name == *step) else {
            return;
        };
        all[at].node.drop_at(rest, nth, levels);
        if steps.len() <= levels && all[at].node.many() == 0 {
            all.remove(at);
        }
    }
}
