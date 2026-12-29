// SPDX-License-Identifier: GPL-3.0-or-later
//! Read the file controls actually rendered on a selected public page.
//! Script URLs, attributes encoding other destinations and unlabelled
//! navigation never become requests.
use crate::reference::Family;
use omnira_regional_video::web::{self, Result, field, rows};
use omnira_source_sdk::capabilities::Failure;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum View {
    Entry,
    Servers,
    Cloud,
    Index,
    Resume,
    Buzz,
}

#[derive(Debug, PartialEq, Eq)]
enum Action {
    File(&'static str),
    List(View),
    Service,
}

const SAFE: &str = concat!(
    ":not([hidden]):not([disabled]):not([aria-disabled=true]):not([onclick])",
    ":not([data-drm]):not([data-license]):not([data-encrypted]):not([data-key])",
    ":not([data-referer]):not([data-headers]):not([data-cookie]):not([data-token])",
    ":not(.ad):not(.trailer):not(.preview):not(.disabled):not(.premium)"
);

pub fn excluded(value: &str) -> bool {
    value.contains("18+")
        || value.to_ascii_lowercase().split(|c: char| !c.is_alphanumeric()).any(|p| {
            matches!(p, "trailer" | "teaser" | "preview" | "sample" | "adult" | "nsfw"
                | "xxx" | "explicit" | "uncensored" | "unrated" | "locked" | "paid"
                | "premium" | "subscribe" | "purchase" | "login" | "account" | "oauth"
                | "session" | "private" | "password" | "encrypted" | "drm" | "license"
                | "combined" | "pack" | "bundle" | "zip" | "rar" | "torrent" | "magnet")
        })
}

fn action(family: Family, stage: View, text: &str) -> Option<Action> {
    let label = text.to_ascii_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
    if label.len() > 256 || excluded(&label) || label.contains("instant")
        || label.contains("worker bot") || label.contains("10gbps") || label.contains("bypass")
    {
        return None;
    }
    match stage {
        View::Cloud => return Some(Action::File("Fast Cloud")),
        View::Index => return Some(Action::File("Direct")),
        View::Resume => return Some(Action::File("Resume Cloud")),
        View::Buzz => return Some(Action::File("Buzz")),
        _ => {}
    }
    match family {
        Family::Hub => {
            if label.contains("fslv2") || label.contains("fsl v2") {
                Some(Action::File("FSL V2"))
            } else if label.contains("fsl server") {
                Some(Action::File("FSL"))
            } else if label.contains("mega server") {
                Some(Action::File("Mega"))
            } else if label.contains("download file") {
                Some(Action::File("Direct"))
            } else if label.contains("buzz server") {
                Some(Action::List(View::Buzz))
            } else if label.contains("gofile") {
                Some(Action::Service)
            } else {
                None
            }
        }
        Family::File => {
            if label.contains("fsl v2") {
                Some(Action::File("FSL V2"))
            } else if label.contains("direct dl") || label.contains("direct server") {
                Some(Action::File("Direct"))
            } else if label.contains("cloud download [r2]") {
                Some(Action::File("R2"))
            } else if label.contains("fast cloud") {
                Some(Action::List(View::Cloud))
            } else if label.contains("gd index") {
                Some(Action::List(View::Index))
            } else if label.contains("gofile") {
                Some(Action::Service)
            } else {
                None
            }
        }
        Family::Drive => {
            if label.contains("cloud download") {
                Some(Action::File("Cloud"))
            } else if label.contains("direct links") {
                Some(Action::List(View::Index))
            } else if label.contains("resume cloud") {
                Some(Action::List(View::Resume))
            } else if label.contains("gofile") {
                Some(Action::Service)
            } else {
                None
            }
        }
        Family::Redirect => None,
    }
}

fn selector(family: Family, stage: View) -> Result<&'static str> {
    match (family, stage) {
        (Family::Hub, View::Entry | View::Servers) => Ok("h2 a.btn[href]"),
        (Family::Hub, View::Buzz) => Ok("a.download-btn[href]"),
        (Family::File, View::Entry) => Ok("div.text-center a[href]"),
        (Family::File, View::Cloud) => Ok("div.card-body a[href]"),
        (Family::Drive, View::Entry) => Ok("div.text-center > a[href]"),
        (Family::File | Family::Drive, View::Index) | (Family::Drive, View::Resume) => {
            Ok("a.btn-success[href]")
        }
        _ => Err(Failure::Permission),
    }
}

fn title(family: Family, body: &str) -> Result<String> {
    if !rows(body, "form input[type=password],form[data-premium],video[data-drm],video[data-key]",
        &[("", "type")], 1)?.is_empty()
    {
        return Err(Failure::Permission);
    }
    let selector = if family == Family::Hub { "div.card-header" } else { "ul > li.list-group-item" };
    let mut found = None;
    for row in rows(body, selector, &[("", "")], 64)? {
        let Some(text) = field(&row, 0) else { continue };
        let name = if family == Family::Hub {
            text
        } else {
            let Some((key, name)) = text.split_once(':') else { continue };
            if !key.trim().eq_ignore_ascii_case("name") {
                continue;
            }
            name.trim()
        };
        if excluded(name) {
            return Err(Failure::Permission);
        }
        if name.is_empty() || name.len() > 512 || found.as_deref().is_some_and(|s| s != name) {
            return Err(Failure::InvalidResponse);
        }
        found = Some(name.to_string());
    }
    Ok(found.unwrap_or_default())
}

fn absolute(page: &str, raw: &str) -> Option<String> {
    if raw.is_empty() || raw.len() > 2048 || raw.contains(['#', '\\', '%', '@'])
        || raw.starts_with("//") || raw.split('/').any(|v| matches!(v, "." | ".."))
        || raw.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return None;
    }
    let url = web::direct_url(page, raw)?;
    if url == page || !url.starts_with("https://") || excluded(&url) {
        return None;
    }
    Some(url)
}

pub struct Collection {
    pub name: String,
    pub options: Vec<Entry>,
}

pub struct Entry {
    pub url: String,
    pub text: String,
    pub file: Option<&'static str>,
    pub next: Option<View>,
    pub mime: Option<String>,
    pub language: Option<String>,
}

pub fn controls(family: Family, stage: View, page: &str, body: &str) -> Result<Collection> {
    let mut result = Collection { name: title(family, body)?, options: Vec::new() };
    let selector = format!("{}{SAFE}", selector(family, stage)?);
    for row in rows(body, &selector, &[
        ("", "href"), ("", ""), ("", "type"), ("", "hreflang"), ("", "title"),
    ], 128)? {
        let text = field(&row, 1).or_else(|| field(&row, 4)).unwrap_or_default();
        if text.len() > 256 || excluded(text) || field(&row, 4).is_some_and(excluded) {
            continue;
        }
        let Some(url) = field(&row, 0).and_then(|raw| absolute(page, raw)) else { continue };
        let lang = field(&row, 3).map(str::to_owned);
        let item = if lang.is_some() && (url.ends_with(".srt") || url.ends_with(".vtt")) {
            Action::File("Caption")
        } else {
            let Some(item) = action(family, stage, text) else { continue };
            item
        };
        let (file, next) = match item {
            Action::File(server) => (Some(server), None),
            Action::List(view) => (None, Some(view)),
            Action::Service => (None, None),
        };
        result.options.push(Entry {
            url, text: text.into(), file, next,
            mime: field(&row, 2).map(str::to_owned),
            language: lang,
        });
    }
    if family == Family::Hub && stage == View::Entry && page.contains("/video/") {
        for row in rows(body, &format!("div.vd > center > a[href]{SAFE}"),
            &[("", "href"), ("", "")], 8)?
        {
            if field(&row, 1).is_some_and(excluded) {
                continue;
            }
            let Some(url) = field(&row, 0).and_then(|v| absolute(page, v)) else { continue };
            result.options.push(Entry {
                url, text: String::new(), file: None, next: Some(View::Servers),
                mime: None, language: None,
            });
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retain_direct_siblings_but_ignore_packs_instant_links_and_hidden_workflows() {
        assert_eq!(action(Family::File, View::Entry, "DIRECT DL"), Some(Action::File("Direct")));
        assert_eq!(action(Family::Drive, View::Entry, "Resume Cloud"),
            Some(Action::List(View::Resume)));
        assert_eq!(action(Family::Hub, View::Entry, "FSLv2"), Some(Action::File("FSL V2")));
        for label in ["Instant Download", "Resume Worker Bot", "Premium Direct Server",
            "Server : 10Gbps", "Download File trailer", "Cloud Download [R2] pack"]
        {
            for family in [Family::Hub, Family::Drive, Family::File] {
                assert_eq!(action(family, View::Entry, label), None);
            }
        }
    }
}
