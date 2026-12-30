use std::collections::BTreeSet;

use tisty_core::api::documents::selecting::Selection;
use tisty_core::api::programs::plugin_data;
use tisty_core::api::syncing::mirror::{Born, Part, Shape, Taken, Target, Union, Unset, Ways};
use tisty_plugin::calls::mirror::{
    MirrorAsked, MirrorBorn, MirrorFrom, MirrorTakes, MirrorTo, MirrorWay,
};
use tisty_plugin::calls::things::Thing;
use tisty_plugin::calls::{Fault, Refused, plain};

use super::super::selected::{Finds, said, selection};

/// What a plugin may name: a document it reaches, and a key of its own.
pub struct Names<'a> {
    pub docs: Finds<'a>,
    pub keeps: &'a dyn Fn(&str) -> Result<bool, Fault>,
}

const NAMED_AS_IT_IS: &str = "{title}.md";

/// The union a plugin asks for. What Tisty does not do yet is refused whole: done in part, it would write something
/// other than what the person says yes to.
pub fn union_of(asked: MirrorAsked, names: &Names<'_>) -> Result<Union, Fault> {
    if asked.shaped.0 == Some(true) {
        return Err(Refused::Unfit.into());
    }
    if asked.cut.0.is_some() {
        return Err(Fault::invalid("cut"));
    }
    let ways = ways(asked.way);
    let (of, own) = from(asked.from, names)?;
    let to = asked.to.0.ok_or_else(|| Fault::invalid("to"))?;
    let union = Union {
        of,
        own,
        to: to.into_iter().map(target).collect::<Result<_, _>>()?,
        ways,
        asks: asked.asks.0.map_or_else(Ways::default, |one| Ways {
            out: one.out,
            back: one.r#in,
        }),
        elsewhere: asked.elsewhere.0.unwrap_or_default(),
        first: asked.first.0.unwrap_or_default(),
        born: asked.born.0.map(born),
    };
    match union.fits() {
        Ok(()) => Ok(union),
        Err(Unset::Twice) => Err(Fault::invalid("to")),
        Err(why) => Err(unset(&why)),
    }
}

pub fn ways(way: MirrorWay) -> Ways {
    Ways {
        out: way != MirrorWay::In,
        back: way != MirrorWay::Out,
    }
}

/// What each way takes of the plugin, whatever the files are.
pub fn needs(ways: Ways) -> impl Iterator<Item = &'static str> {
    let out = ways.out.then_some("mirror.out");
    out.into_iter().chain(ways.back.then_some("mirror.in"))
}

fn from(asked: MirrorFrom, names: &Names<'_>) -> Result<(Selection, BTreeSet<String>), Fault> {
    let (MirrorFrom::Things { joined, .. } | MirrorFrom::Every { joined, .. }) = &asked;
    if joined.0 == Some(true) {
        return Err(Refused::Unfit.into());
    }
    let things = match asked {
        MirrorFrom::Every { every, .. } => {
            return Ok((selection(every, names.docs, "from")?, BTreeSet::new()));
        }
        MirrorFrom::Things { things, .. } => things.into_iter().collect::<Vec<_>>(),
    };
    if let [Thing::Folder { folder }] = things.as_slice() {
        let of = Selection {
            folder: Some(folder.0),
            ..Selection::default()
        };
        return Ok((of, BTreeSet::new()));
    }
    let (mut of, mut own) = (Selection::default(), BTreeSet::new());
    for one in &things {
        match one {
            Thing::Doc {
                doc,
                entry: None,
                version: None,
            } => {
                let found = (names.docs)(doc.as_str());
                of.docs.insert(found.ok_or(Refused::Missing)?);
            }
            Thing::Own {
                own: key,
                version: None,
            } => {
                if !(names.keeps)(key.as_str())? {
                    return Err(Refused::Missing.into());
                }
                own.insert(key.as_str().to_owned());
            }
            _ => return Err(Refused::Unfit.into()),
        }
    }
    Ok((of, own))
}

fn target(asked: MirrorTo) -> Result<Target, Fault> {
    if asked.part.0.is_some() {
        return Err(Refused::Unfit.into());
    }
    let head = asked.head.0.map(|one| one.into_string());
    if head
        .as_deref()
        .is_some_and(|one| one.trim().is_empty() || !plain(one))
    {
        return Err(Fault::invalid("head"));
    }
    let taken = match asked.takes.0.unwrap_or(MirrorTakes::Whole) {
        MirrorTakes::Whole => Taken::Always(Part::Whole),
        MirrorTakes::Body => Taken::Always(Part::Body),
        MirrorTakes::Code => Taken::Always(Part::Code),
        MirrorTakes::ByExtension => Taken::ByExtension,
    };
    let when = asked
        .when
        .0
        .map(|one| said(one).ok_or_else(|| Fault::invalid("when")));
    Ok(Target {
        place: asked.place.into_string(),
        at: (asked.path.0).map_or_else(|| NAMED_AS_IT_IS.to_owned(), |one| one.as_str().to_owned()),
        when: when.transpose()?.unwrap_or_default(),
        form: Shape { taken, head },
    })
}

fn born(asked: MirrorBorn) -> Born {
    Born {
        field: asked.field.into_string(),
        crlf: asked.crlf.0.map(|one| one.into_string()),
        as_is: asked.as_is.0.map(|one| one.into_string()),
        bom: asked.bom.0.map(|one| one.into_string()),
        open_end: asked.open_end.0.map(|one| one.into_string()),
    }
}

pub fn unset(why: &Unset) -> Fault {
    match why {
        Unset::Key | Unset::Twice => Fault::invalid("mirror"),
        Unset::TooMany => Fault::invalid("mirrors"),
        Unset::Everything | Unset::Head | Unset::Part(_) => Fault::invalid("from"),
        Unset::Targets => Fault::invalid("to"),
        Unset::Endings => Fault::invalid("head"),
        Unset::NoWay | Unset::OnlyOut => Fault::invalid("way"),
        Unset::Born => Fault::invalid("born"),
        Unset::At(_) => Fault::invalid("path"),
        Unset::Kept(plugin_data::Refused::TooBig) => Refused::TooBig.into(),
        Unset::Kept(plugin_data::Refused::Invalid) => Fault::invalid("mirrors"),
        Unset::Kept(plugin_data::Refused::Missing) => Refused::Missing.into(),
        Unset::Kept(plugin_data::Refused::Full | plugin_data::Refused::Spent) => {
            Refused::Full.into()
        }
    }
}

#[cfg(test)]
#[path = "asked_test.rs"]
mod tests;
