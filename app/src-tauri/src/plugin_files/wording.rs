//! The words of a file as Markdown.

use tisty_core::api::documents::arriving;
use tisty_core::api::sharing::shaped::Seals;
use tisty_core::api::sharing::veiled::{Hides, Veiled, veiled};
use tisty_plugin::calls::Refused;

/// Its tags are opened one inside another, which takes many times its size.
const PAGE_AT_MOST: usize = 8 * 1024 * 1024;

/// Its words as Markdown. What is hidden in the page goes hidden into it, and it is looked at again: a tag in the
/// middle of a word cuts it for whoever reads the page as it is written.
pub fn markdown(
    name: &str,
    bytes: &[u8],
    shown: Option<Veiled>,
    seals: Seals<'_>,
) -> Result<Veiled, Refused> {
    let ending = name.rsplit_once('.').map(|(_, one)| one);
    let page = match ending.unwrap_or_default().to_ascii_lowercase().as_str() {
        "docx" => {
            let word = arriving::from_word(bytes).ok_or(Refused::Unfit)?;
            veiled(&word.html, Hides::Known, &seals(0))
        }
        "html" | "htm" => shown.ok_or(Refused::Unfit)?,
        _ => return shown.ok_or(Refused::Unfit),
    };
    if page.text.len() > PAGE_AT_MOST {
        return Err(Refused::TooBig);
    }
    let mut again = veiled(&arriving::from_html(&page.text), Hides::Known, &seals(1));
    again.found.extend(page.found);
    Ok(again)
}
