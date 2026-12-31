mod body;
mod card;
mod exporting;
mod outline;
mod page_order;
mod page_place;
mod parts;

pub(in crate::mcp) use super::super::super::kept::laying_out::{
    destination, laid_out, synced_place,
};
pub(in crate::mcp) use super::super::super::kept::sights::in_sight;
pub(in crate::mcp) use body::{read_as_resource, read_doc};
pub(in crate::mcp) use card::{outlined, walked};
pub(in crate::mcp) use exporting::export_doc;
pub(super) use page_order::in_this_order;
pub(super) use page_place::{beside_ready, left_named, named_at_end, placed, where_said};
pub(super) use parts::{Reading, by_parts};
