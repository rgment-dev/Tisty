use std::sync::Mutex;
use std::time::Instant;

use serde_json::Value;
use tauri::{AppHandle, Manager};
use tisty_core::text::{one_line, title_said};
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::asks::{LONGEST_NOTICE, NoticeKind, NoticeOpens, NoticesShow};
use tisty_plugin::calls::{Fault, Refused, read};

use crate::platform::{Current, Notice, Notices};
use crate::plugins::Pass;
use crate::plugins::kept::notices::{Leads, Opens, heading, lacking_now, noted, unasked, unnoted};
use crate::{Session, held, native};

pub fn answers(method: Method) -> bool {
    method == Method::NoticesShow
}

#[derive(Debug, PartialEq, Eq)]
struct Asked {
    text: String,
    open: Option<Opens>,
}

fn asked(pass: &Pass, args: &Value) -> Result<Asked, Fault> {
    let said: NoticesShow = read(args)?;
    let line = one_line(&said.text);
    let text = title_said(&line);
    if text.is_empty() || line.chars().count() > LONGEST_NOTICE {
        return Err(Fault::invalid("text"));
    }
    let open = said.open.0.map(|open| opens(pass, open)).transpose()?;
    Ok(Asked { text, open })
}

fn opens(pass: &Pass, said: NoticeOpens) -> Result<Opens, Refused> {
    let id = said.id.into_string();
    let (open, permission) = match said.kind {
        NoticeKind::Task => (Opens::Task(id), "ui.open"),
        NoticeKind::Doc => (Opens::Doc(id), "ui.open"),
        NoticeKind::View => (Opens::View(id), "ui.views"),
    };
    pass.needs(permission)?;
    Ok(open)
}

pub fn call(
    app: &AppHandle,
    pass: &Pass,
    args: &Value,
    stopped: &impl Fn() -> bool,
) -> Result<Value, Fault> {
    let asked = asked(pass, args)?;
    if let Some(lacks) = lacking_now(app) {
        if unasked(lacks) {
            Current.ask();
        }
        return Err(Refused::Lacks(lacks).into());
    }
    let lang = native::lang(
        held(&app.state::<Mutex<Session>>())
            .config
            .locale
            .as_deref(),
    );
    given(pass, lang, asked, stopped, |notice| Current.show(notice))?;
    Ok(Value::Null)
}

fn given(
    pass: &Pass,
    lang: &str,
    asked: Asked,
    stopped: &impl Fn() -> bool,
    show: impl FnOnce(&Notice) -> bool,
) -> Result<(), Refused> {
    if stopped() {
        return Err(Refused::Cancelled);
    }
    let (id, before) = noted(
        pass.id(),
        Leads::Plugin(asked.open),
        Instant::now(),
        crate::today(),
    )?;
    let notice = Notice {
        id: id.to_string(),
        plugin: pass.id().to_owned(),
        heading: heading(lang, &pass.who().name),
        text: asked.text,
    };
    if !show(&notice) {
        unnoted(pass.id(), before);
        return Err(Refused::Failed);
    }
    Ok(())
}

#[cfg(test)]
#[path = "notices_test.rs"]
mod tests;
