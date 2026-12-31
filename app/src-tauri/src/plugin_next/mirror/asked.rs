use tisty_core::api::documents::selecting::Selection;
use tisty_core::api::programs::plugin_data;
use tisty_core::api::syncing::mirror::{Born, Part, Shape, Taken, Target, Union, Unset, Ways};
use tisty_core::api::syncing::shaping::Cut;
use tisty_plugin::calls::mirror::{
    MirrorAsked, MirrorBorn, MirrorCut, MirrorFrom, MirrorTakes, MirrorTo, MirrorWay,
};
use tisty_plugin::calls::things::Thing;
use tisty_plugin::calls::{Fault, Refused, plain};

use super::super::selected::{Finds, said, selection};

const NAMED_AS_IT_IS: &str = "{title}.md";

/// The union a plugin asks for. What Tisty does not do yet is refused whole: done in part, it would write something
/// other than what the person says yes to.
pub fn union_of(asked: MirrorAsked, finds: Finds<'_>) -> Result<Union, Fault> {
    let shaped = shaped(asked.shaped.0 == Some(true), asked.cut.0)?;
    let ways = ways(asked.way);
    let of = from(asked.from, finds)?;
    let to = asked.to.0.ok_or_else(|| Fault::invalid("to"))?;
    let union = Union {
        of,
        to: to.into_iter().map(target).collect::<Result<_, _>>()?,
        ways,
        asks: asked.asks.0.map_or_else(Ways::default, |one| Ways {
            out: one.out,
            back: one.r#in,
        }),
        elsewhere: asked.elsewhere.0.unwrap_or_default(),
        first: asked.first.0.unwrap_or_default(),
        born: asked.born.0.map(born),
        shaped,
    };
    match union.fits() {
        Ok(()) => Ok(union),
        Err(Unset::Twice) => Err(Fault::invalid("to")),
        Err(why) => Err(unset(&why)),
    }
}

/// Where its plugin has a long file cut, when it is who turns them.
fn shaped(turns: bool, cut: Option<MirrorCut>) -> Result<Option<Cut>, Fault> {
    let wrong = || Fault::invalid("cut");
    let cut = match (turns, cut) {
        (false, None) => return Ok(None),
        (false, Some(_)) | (_, Some(MirrorCut::Lines { lines: false })) => return Err(wrong()),
        (true, None) => Cut::Nowhere,
        (true, Some(MirrorCut::Lines { lines: true })) => Cut::Lines,
        (true, Some(MirrorCut::At { separator })) => {
            let said = separator.into_string();
            // It is looked for alone on its line.
            if said.trim().is_empty() || said.contains(['\n', '\r']) || !plain(&said) {
                return Err(wrong());
            }
            Cut::At(said)
        }
    };
    Ok(Some(cut))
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

fn from(asked: MirrorFrom, finds: Finds<'_>) -> Result<Selection, Fault> {
    let (MirrorFrom::Things { joined, .. } | MirrorFrom::Every { joined, .. }) = &asked;
    if joined.0 == Some(true) {
        return Err(Refused::Unfit.into());
    }
    let things = match asked {
        MirrorFrom::Every { every, .. } => return selection(*every, finds, "from"),
        MirrorFrom::Things { things, .. } => things.into_iter().collect::<Vec<_>>(),
    };
    if let [Thing::Folder { folder }] = things.as_slice() {
        return Ok(Selection {
            folder: Some(folder.0),
            ..Selection::default()
        });
    }
    let docs = things.iter().map(|one| match one {
        Thing::Doc {
            doc,
            entry: None,
            version: None,
        } => finds(doc.as_str()).ok_or_else(|| Refused::Missing.into()),
        _ => Err(Refused::Unfit.into()),
    });
    Ok(Selection {
        docs: docs.collect::<Result<_, Fault>>()?,
        ..Selection::default()
    })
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
        part: None,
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
        Unset::Endings | Unset::Declares => Fault::invalid("head"),
        Unset::Piece(_) | Unset::Alone => Fault::invalid("part"),
        Unset::NoWay => Fault::invalid("way"),
        Unset::Shaped => Fault::invalid("shaped"),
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
