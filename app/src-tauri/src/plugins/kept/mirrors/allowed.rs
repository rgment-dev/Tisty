//! What a mirror takes of its plugin, and whether it is its to ask.

use tisty_core::State;
use tisty_core::api::syncing::mirror::{Of, Union};
use tisty_core::model::{DocId, Kept};
use tisty_plugin::calls::mirror::MirrorAsked;
use tisty_plugin::calls::things::Thing;
use tisty_plugin::calls::{Fault, Refused};

use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::mirrors::asked::{self, needs, ways};
use crate::plugins::kept::mirrors::here;
use crate::plugins::kept::mirrors::list::Looked;
use crate::plugins::kept::mirrors::{DOCS, Mirrored};

/// The union one mirror asks for, once the plugin holds what each of its ways takes and reaches what it names.
pub(crate) fn union(
    looked: &Looked,
    plugin: &dyn Mirrored,
    one: MirrorAsked,
) -> Result<Union, Fault> {
    let state: &State = &looked.state;
    let needs: Vec<_> = needs(ways(one.way)).collect();
    if let Some(lacking) = needs.iter().find(|one| !plugin.holds(one)) {
        return Err(plugin.lacks(lacking).into());
    }
    let finds = |id: &str| -> Option<DocId> {
        let kept = doc_named(state, id)?;
        (needs.iter())
            .all(|permission| plugin.reaches(state, kept, permission))
            .then_some(kept.id)
    };
    let names = asked::Names {
        docs: &finds,
        keeps: &|key| plugin.store().keeps(state, &looked.paths.private(), key),
    };
    let union = asked::union_of(one, &names)?;
    allowed(state, plugin, &union)?;
    Ok(union)
}

/// What a mirror takes of its plugin besides its ways and each thing it names.
pub(super) fn allowed(state: &State, plugin: &dyn Mirrored, union: &Union) -> Result<(), Fault> {
    if let Some(folder) = union.of.folder {
        let known = |one: &str| plugin.knows_folder(state, folder, one);
        let sees = |one: &str| known(one) && (!plugin.holds(DOCS) || known(DOCS));
        if !needs(union.ways).all(sees) {
            return Err(Refused::Missing.into());
        }
    }
    if chosen_by_words(union) && !plugin.holds(DOCS) {
        return Err(plugin.lacks(DOCS).into());
    }
    // Whatever the file is, another program runs what goes there.
    let runs = union.to.iter().any(|one| !one.calls.is_empty());
    if runs && !plugin.holds(here::RUNNABLE) {
        return Err(plugin.lacks(here::RUNNABLE).into());
    }
    Ok(())
}

/// Whether its plugin could set a mirror again with what it says now, which another computer may have said.
pub(super) fn settable(looked: &Looked, plugin: &dyn Mirrored, union: &Union) -> bool {
    let state: &State = &looked.state;
    let may = |kept: &Kept| needs(union.ways).all(|one| plugin.reaches(state, kept, one));
    let there = |id: &DocId| state.papers().find(|one| one.id == *id).is_some_and(may);
    let keeps = |key: &String| plugin.store().keeps(state, &looked.paths.private(), key);
    needs(union.ways).all(|one| plugin.holds(one))
        && (union.of.docs.iter().chain(&union.of.parent)).all(there)
        && union.own.iter().all(|key| matches!(keeps(key), Ok(true)))
        && allowed(state, plugin, union).is_ok()
}

/// The one thing a call names. What the plugin does not see, or none of its mirrors keeps, is as if it were not there.
pub(crate) fn one_of(
    looked: &Looked,
    plugin: &dyn Mirrored,
    of: &Thing,
    seen: &dyn Fn(&Kept) -> bool,
) -> Result<Of, Fault> {
    let state: &State = &looked.state;
    match of {
        Thing::Doc {
            doc,
            entry: None,
            version: None,
        } => {
            let kept = doc_named(state, doc.as_str()).filter(|kept| seen(kept));
            Ok(kept.ok_or(Refused::Missing)?.id.into())
        }
        Thing::Own { own, version: None } => {
            let by = plugin.whose();
            let its = state.mirrors().filter(|set| *set.whose == by);
            let mut its = its.filter_map(|set| set.union);
            match its.any(|union| union.own.contains(own.as_str())) {
                true => Ok(Of::own(&by, own.as_str())),
                false => Err(Refused::Missing.into()),
            }
        }
        _ => Err(Fault::invalid("of")),
    }
}

/// Whether which documents it takes, or where each goes, says what is in them.
pub(crate) fn chosen_by_words(union: &Union) -> bool {
    let of = &union.of;
    let kind = !of.kinds.is_empty();
    let header = kind || !of.fields.is_empty() || !of.beside.is_empty() || of.marked.is_some();
    header || !of.tags.is_empty() || union.to.iter().any(|one| !one.when.is_empty())
}

/// Whether all it keeps is what its plugin keeps for itself.
pub(super) fn only_own(union: &Union) -> bool {
    !union.own.is_empty() && union.of == Default::default() && !chosen_by_words(union)
}
