use super::super::super::super::Refused;
use tisty_core::api::documents::docs;

/// A fragment that speaks can still open or close a fence and leave the rest of the page unsaid.
pub(in super::super) fn still_speaks(before: &str, after: &str) -> Result<(), Refused> {
    if docs::speaks(before).is_ok() {
        docs::speaks(after).map_err(|unsaid| Refused::Tool(not_spoken(unsaid, after)))?;
    }
    if docs::widgets_hold(before).is_ok() {
        docs::widgets_hold(after).map_err(|wrong| Refused::Tool(not_a_widget(&wrong)))?;
    }
    Ok(())
}

pub(in crate::mcp) fn keeps(body: &str) -> Result<(), Refused> {
    docs::speaks(body).map_err(|unsaid| Refused::Tool(not_spoken(unsaid, body)))?;
    docs::widgets_hold(body).map_err(|wrong| Refused::Tool(not_a_widget(&wrong)))
}

fn not_a_widget(wrong: &str) -> String {
    format!(
        "A widget holds only HTML and CSS, with nothing that runs and nothing from elsewhere, and this one holds {wrong}, so nothing was written. Take that out: nothing a document holds ever runs."
    )
}

// An icon Tisty does not draw is named, with the names nearest to it, before the language is told.
fn unknown_icons_said(body: &str) -> String {
    use tisty_core::model::icon;
    docs::unknown_icons(body)
        .iter()
        .map(
            |name| match icon::near(name, icon::NEAR_AT_MOST).as_slice() {
                [] => format!("No icon is called `{name}`. "),
                near => format!("No icon is called `{name}`; near it: {}. ", near.join(", ")),
            },
        )
        .collect()
}

pub(super) fn not_spoken(unsaid: &str, body: &str) -> String {
    format!(
        "{}Tisty does not keep {unsaid} in its own words, so nothing was written. Send Tisty markdown: headings, lists, emphasis, links inline or by reference, footnotes, tables (aligned columns and all), fenced code with its language, and GitHub alerts written as a quote that opens with [!NOTE], [!TIP], [!IMPORTANT], [!WARNING] or [!CAUTION]. Underline is ++words++; a pen is ==words==, or ==words=={{green}} for another colour of the palette (red, orange, amber, green, teal, blue, indigo, purple, pink, brown, gray); an icon is ::name:: or ::name hue::, named as `workspace_help` (`kind: \"markdown\"`, `topic: \"icons/<family or word>\"`) lists them; an attachment is named by its stamped name. An older Tisty's <u>, <mark> and icon span are turned into these on their way in; any other tag is refused. Maths goes between $ or $$, or in a fence saying `math`. A fence carries its language and, if you want, a name: ```rust title=\"src/walk.rs\", and the same for `mermaid`, `math` and `widget`, which the window draws with that name above them. A `widget` holds only HTML and CSS, fixed: no script, no handler, no link, button or form, and nothing from an address; it is drawn in the window's colours, and its classes `grid`, `stat`, `card`, `head`, `badge`, `list` and `box` already look like Tisty. An `.html` file attached to a document is a file like any other, shown as a card: nothing a document holds ever runs.",
        unknown_icons_said(body)
    )
}

#[cfg(test)]
#[path = "own_words_test.rs"]
mod tests;
