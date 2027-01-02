use std::collections::BTreeSet;

use tisty_core::api::documents::selecting::{Selection, Wanted};
use tisty_core::api::programs::plugin_data;
use tisty_core::api::syncing::mirror::{
    Born, Called, Half, Kind, Part, Piece, Shape, Shell, Taken, Target, Union, Unset, Ways,
};
use tisty_core::api::syncing::pieces::Unfit;
use tisty_core::api::syncing::shaping::Cut;
use tisty_plugin::calls::mirror::{
    FilePart, LineFor, LineHalf, MirrorAsked, MirrorBorn, MirrorCall, MirrorCut, MirrorFrom,
    MirrorTakes, MirrorTo, MirrorWay, PartKind,
};
use tisty_plugin::calls::things::Thing;
use tisty_plugin::calls::{Fault, Refused, plain};

use serde_json::json;

use crate::plugins::kept::selected::{Finds, said, selection};

/// What a plugin may name: a document it reaches, and a key of its own.
pub struct Names<'a> {
    pub docs: Finds<'a>,
    pub keeps: &'a dyn Fn(&str) -> Result<bool, Fault>,
}

const NAMED_AS_IT_IS: &str = "{title}.md";

/// The union a plugin asks for. What Tisty does not do yet is refused whole: done in part, it would write something
/// other than what the person says yes to.
pub fn union_of(asked: MirrorAsked, names: &Names<'_>) -> Result<Union, Fault> {
    let shaped = shaped(asked.shaped.0 == Some(true), asked.cut.0)?;
    let asks = asked.asks.0.as_ref();
    // The person would be shown the words of one side, and not what the plugin makes of them.
    if shaped.is_some() && asks.is_some_and(|one| one.out || one.r#in) {
        return Err(Refused::Unfit.into());
    }
    let ways = ways(asked.way);
    let new = asked.new.0 == Some(true);
    if new && asked.way != MirrorWay::Both {
        return Err(Fault::invalid("way"));
    }
    if let Some(to) = outside(&asked.from)? {
        if asked.to.0.is_some() {
            return Err(Fault::invalid("to"));
        }
        if new {
            return Err(Fault::invalid("from"));
        }
        let back = asked.asks.0.is_some_and(|one| one.r#in);
        return brought(Union {
            of: Selection::default(),
            own: BTreeSet::new(),
            to,
            ways,
            asks: Ways { out: false, back },
            elsewhere: false,
            first: false,
            born: None,
            comes: true,
            shaped,
        });
    }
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
        comes: new,
        shaped,
    };
    match union.fits() {
        Ok(()) => Ok(union),
        Err(Unset::Twice) => Err(Fault::invalid("to")),
        Err(why) => Err(unset(&why)),
    }
}

/// One that says where the files are, and nothing of what there is in Tisty.
fn brought(union: Union) -> Result<Union, Fault> {
    match union.fits() {
        Ok(()) => Ok(union),
        Err(Unset::Twice | Unset::At(_)) => Err(Fault::invalid("from")),
        Err(Unset::Everything) => Err(Fault::invalid("way")),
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

/// The folders outside it brings from, or nothing when it is of what Tisty already has.
fn outside(asked: &MirrorFrom) -> Result<Option<Vec<Target>>, Fault> {
    let MirrorFrom::Things { things } = asked else {
        return Ok(None);
    };
    let a_place = |one: &Thing| matches!(one, Thing::Place { .. });
    if !things.iter().any(a_place) {
        return Ok(None);
    }
    let from = |one: &Thing| match one {
        Thing::Place {
            place,
            file,
            version: None,
        } => Ok(Target {
            place: place.as_str().to_owned(),
            at: file
                .as_ref()
                .map_or_else(String::new, |one| one.as_str().to_owned()),
            when: Wanted::default(),
            form: Shape::default(),
            part: None,
            calls: Vec::new(),
        }),
        _ => Err(Refused::Unfit.into()),
    };
    things.iter().map(from).collect::<Result<_, _>>().map(Some)
}

fn from(asked: MirrorFrom, names: &Names<'_>) -> Result<(Selection, BTreeSet<String>), Fault> {
    let things = match asked {
        MirrorFrom::Every { every } => {
            return Ok((selection(*every, names.docs, "from")?, BTreeSet::new()));
        }
        MirrorFrom::Things { things } => things.into_iter().collect::<Vec<_>>(),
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

fn piece(asked: FilePart) -> Piece {
    Piece {
        kind: match asked.kind {
            PartKind::Key => Kind::Key,
            PartKind::Line => Kind::Line,
            PartKind::Section => Kind::Section,
            PartKind::Item => Kind::Item,
        },
        at: asked.at.into_string(),
    }
}

/// The same piece, as a plugin names it.
pub fn part_of(piece: &Piece) -> Option<FilePart> {
    let kind = match piece.kind {
        Kind::Key => PartKind::Key,
        Kind::Line => PartKind::Line,
        Kind::Section => PartKind::Section,
        Kind::Item => PartKind::Item,
    };
    serde_json::from_value(json!({ "kind": kind, "at": piece.at })).ok()
}

fn called(asked: MirrorCall) -> Result<Called, Fault> {
    let within = asked.within.0.unwrap_or_default();
    if asked.gives.0.is_some() && (within || asked.windows.0.is_some()) {
        return Err(Fault::invalid("calls"));
    }
    Ok(Called {
        instead: asked.instead.into_string(),
        script: asked.script.as_str().to_owned(),
        line: asked.line.0.map(|one| one.into_string()),
        windows: match asked.windows.0.unwrap_or_default() {
            LineFor::Cmd => Shell::Cmd,
            LineFor::Powershell => Shell::Powershell,
            LineFor::Sh => Shell::Sh,
        },
        gives: asked.gives.0.map(|one| match one {
            LineHalf::Program => Half::Program,
            LineHalf::Args => Half::Args,
        }),
        within,
    })
}

fn target(asked: MirrorTo) -> Result<Target, Fault> {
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
    let calls = asked.calls.0.into_iter().flatten().map(called);
    let when = asked
        .when
        .0
        .map(|one| said(one).ok_or_else(|| Fault::invalid("when")));
    Ok(Target {
        place: asked.place.into_string(),
        at: (asked.path.0).map_or_else(|| NAMED_AS_IT_IS.to_owned(), |one| one.as_str().to_owned()),
        when: when.transpose()?.unwrap_or_default(),
        form: Shape { taken, head },
        part: asked.part.0.map(piece),
        calls: calls.collect::<Result<_, _>>()?,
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
        // That file takes no such piece, or it would connect a program to an agent.
        Unset::Piece(Unfit::Format | Unfit::Connects) => Refused::Unfit.into(),
        Unset::Piece(_) | Unset::Alone => Fault::invalid("part"),
        Unset::Calls => Fault::invalid("calls"),
        Unset::NoWay | Unset::OnlyOut => Fault::invalid("way"),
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
