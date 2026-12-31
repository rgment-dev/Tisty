use tisty_plugin::Refusal as Refused;
use tisty_plugin::trust::SealFault;

use crate::Refusal;

/// Every refusal of the core lands on a word the window has a text for: a new one does not build until it does.
pub fn code(refused: &Refused) -> (&'static str, Option<String>) {
    match refused {
        Refused::OtherTisty(first) => ("tistyOther", Some(first.clone())),
        Refused::TistyEnds(said) => ("tistyEnds", Some(said.clone())),
        Refused::OtherSystem(systems) => ("systemOther", Some(systems.clone())),
        Refused::MissingField(field) => ("missing", Some(field.clone())),
        Refused::BadLicense(license) => ("license", Some(license.clone())),
        Refused::UnknownLibrary(library) => ("library", Some(library.clone())),
        Refused::NotLent { library, .. } => ("libraryLent", Some((*library).to_owned())),
        Refused::CarriesProgram(file) => ("program", Some(file.clone())),
        Refused::OwnFolder(files) => ("ownFolder", Some(files.clone())),
        Refused::NoManifest
        | Refused::BadPath(_)
        | Refused::SamePath(_)
        | Refused::BadHash(_)
        | Refused::Unreadable(_)
        | Refused::BadId(_)
        | Refused::BadName(_)
        | Refused::BadDescription
        | Refused::BadVersion(_)
        | Refused::BadField(_)
        | Refused::BundlesShared(_)
        | Refused::BundlesUnasked
        | Refused::ApiUnreadable(_)
        | Refused::ApiBehind { .. }
        | Refused::MustBeOptional(_)
        | Refused::Unfitting { .. }
        | Refused::BadHost(_)
        | Refused::HomeHost(_)
        | Refused::BadTarget(_)
        | Refused::TooManyTargets(_)
        | Refused::Repeated(_)
        | Refused::EmptyTheme
        | Refused::UnknownToken(_)
        | Refused::BadColor { .. }
        | Refused::PartPalette(_)
        | Refused::LowContrast { .. }
        | Refused::GuideMissing
        | Refused::GuideUnasked
        | Refused::BadGuide { .. }
        | Refused::BadStart { .. }
        | Refused::ContributionUnasked { .. }
        | Refused::TooManyContributions { .. }
        | Refused::BadContribution { .. }
        | Refused::BadLocale { .. }
        | Refused::EntryMissing(_) => ("malformed", None),
        Refused::ArchiveUnreadable(_) => ("unreadable", None),
        Refused::ArchiveLink(_) | Refused::ArchiveTooBig(_) => ("tooMuch", None),
        Refused::ApiMajor(version) => ("apiOther", Some(version.to_string())),
        Refused::ApiAhead(version) => ("apiAhead", Some(version.to_string())),
        Refused::UnknownPermission(id) => ("unknownPermission", Some(id.clone())),
        Refused::ReservedId(name) | Refused::TistysName(name) => ("reserved", Some(name.clone())),
        Refused::ReviewedFence(language) => ("reviewedFence", Some((*language).to_owned())),
        Refused::WarningUnread(id) => ("warningUnread", Some(id.clone())),
        Refused::AlreadyInstalled(id) => ("alreadyInstalled", Some(id.clone())),
        Refused::NotOffered(id) => ("notOffered", Some(id.clone())),
        Refused::OtherPlugin(_) | Refused::NotNewer(_) => ("notAnUpdate", None),
        Refused::LowerProvenance { .. } => ("lowerProvenance", None),
        Refused::OtherAuthor(name) => ("otherAuthor", Some(name.clone())),
        Refused::Seal(SealFault::Expired) => ("sealExpired", None),
        Refused::Seal(SealFault::Revoked) => ("sealRevoked", None),
        Refused::Seal(SealFault::TakenBack) => ("sealTakenBack", None),
        Refused::Seal(_) => ("seal", None),
        Refused::OverCeiling { id, .. } => ("overCeiling", Some(id.clone())),
        Refused::NotYet(id) => ("notYet", Some(id.clone())),
    }
}

pub(crate) fn told(refused: &Refused) -> Refusal {
    let (code, about) = code(refused);
    Refusal::told(code, about)
}

pub(crate) const UNBACKED: &str = "unbacked";
