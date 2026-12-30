// SPDX-License-Identifier: GPL-3.0-or-later
//! Read the file controls actually rendered on a selected public page.
//! Script URLs, attributes encoding other destinations and unlabelled
//! navigation never become requests.
#[path = "controls/hubcdn.rs"]
mod hubcdn;
#[path = "controls/multicloud.rs"]
mod multicloud;
#[path = "controls/selected.rs"]
mod selected;

use crate::reference::Family;
use omnira_regional_video::{
    episode,
    web::{self, Result, field, rows},
};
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
        || value
            .to_ascii_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .any(|p| {
                matches!(
                    p,
                    "trailer"
                        | "teaser"
                        | "preview"
                        | "sample"
                        | "adult"
                        | "nsfw"
                        | "xxx"
                        | "explicit"
                        | "uncensored"
                        | "unrated"
                        | "locked"
                        | "paid"
                        | "premium"
                        | "subscribe"
                        | "purchase"
                        | "login"
                        | "account"
                        | "oauth"
                        | "session"
                        | "private"
                        | "password"
                        | "encrypted"
                        | "drm"
                        | "license"
                        | "combined"
                        | "pack"
                        | "bundle"
                        | "zip"
                        | "rar"
                        | "torrent"
                        | "magnet"
                )
            })
}

fn action(family: Family, stage: View, text: &str) -> Option<Action> {
    let label = text
        .to_ascii_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if label.len() > 256
        || excluded(&label)
        || label.contains("instant")
        || label.contains("worker bot")
        || label.contains("10gbps")
        || label.contains("bypass")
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
        Family::HubDrive | Family::HbLinks | Family::HowBlogs | Family::GoFlix => {
            Some(Action::Service)
        }
        Family::Redirect | Family::MultiCloud => None,
    }
}

fn selector(family: Family, stage: View) -> Result<&'static str> {
    match (family, stage) {
        (Family::HubDrive, View::Entry) => Ok("a.btn.btn-primary.btn-user.btn-success1.m-1[href]"),
        (Family::HbLinks, View::Entry) => Ok("div#primary p > a[href]"),
        (Family::HowBlogs, View::Entry) => Ok("div.center_it a[href]"),
        (Family::GoFlix, View::Entry) => Ok("a[href]"),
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

// A button title can be the only explicit episode identifier. Preserve
// that evidence for the selected local continuation as well as the
// immediate file. Never treat contradictory labels as interchangeable.
fn evidence(text: &str, title: Option<&str>) -> Option<String> {
    let title = title.unwrap_or_default();
    if text.len() > 256 || title.len() > 256 || excluded(text) || excluded(title) {
        return None;
    }
    let primary = episode::explicit(text)?;
    let bound = episode::include(primary, title)?;
    if title.is_empty() || primary == bound && !text.is_empty() {
        return Some(text.to_owned());
    }
    if text.is_empty() {
        return Some(title.to_owned());
    }
    let joined = format!("{text} {title}");
    (joined.len() <= 512).then_some(joined)
}

fn heading_evidence(body: &str) -> Result<String> {
    let mut title = String::new();
    for row in rows(body, "title,h1", &[("", "")], 8)? {
        let Some(text) = field(&row, 0) else { continue };
        if excluded(text) {
            return Err(Failure::Permission);
        }
        if text.len() > 512 {
            return Err(Failure::InvalidResponse);
        }
        let scope = episode::explicit(&title).ok_or(Failure::Stale)?;
        let extended = episode::include(scope, text).ok_or(Failure::Stale)?;
        if extended != scope {
            title.push(' ');
            title.push_str(text);
        }
    }
    Ok(title)
}

fn title(family: Family, body: &str) -> Result<String> {
    if !rows(
        body,
        "form input[type=password],form[data-premium],video[data-drm],video[data-key]",
        &[("", "type")],
        1,
    )?
    .is_empty()
    {
        return Err(Failure::Permission);
    }
    if family.relay() {
        return heading_evidence(body);
    }
    let selector = if family == Family::Hub {
        "div.card-header"
    } else {
        "ul > li.list-group-item"
    };
    let mut found = None;
    for row in rows(body, selector, &[("", "")], 64)? {
        let Some(text) = field(&row, 0) else { continue };
        let name = if family == Family::Hub {
            text
        } else {
            let Some((key, name)) = text.split_once(':') else {
                continue;
            };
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
    if raw.is_empty()
        || raw.len() > 2048
        || raw.contains(['#', '\\', '%', '@'])
        || raw.starts_with("//")
        || raw.split('/').any(|v| matches!(v, "." | ".."))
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

// The S3 server name denotes storage, not series season 3. Preserve
// explicit episode and quality evidence that follows the button name.
fn hub_button(label: &str) -> (String, bool) {
    let lower = label.to_ascii_lowercase();
    let s3 = lower.contains("s3 server");
    (lower.replace("s3 server", "server"), s3)
}

fn reviewable(label: &str) -> bool {
    ![
        "instant",
        "worker bot",
        "10gbps",
        "bypass",
        "unlock",
        "captcha",
        "verification",
    ]
    .iter()
    .any(|word| label.contains(*word))
}

// Additional Cloudstream e873fe0c HubCloud.getUrl controls. The caller has
// already checked the full exact selected origin. Never apply the upstream
// wildcard match, fetch remote embeds here, or invent an interstitial.
fn hub_controls(
    stage: View,
    page: &str,
    body: &str,
    items: &mut Collection,
    scoped: bool,
) -> Result<()> {
    let Some((host, _)) = page
        .strip_prefix("https://")
        .and_then(|v| v.split_once('/'))
    else {
        return Err(Failure::Permission);
    };
    if !host.starts_with("hubcloud.") || !matches!(stage, View::Entry | View::Servers) {
        return Ok(());
    }
    if matches!(
        host,
        "hubcloud.mov" | "hubcloud.cx" | "hubcloud.in" | "hubcloud.foo"
    ) {
        hubcdn::offers(page, body, items)?;
    }
    let origin = format!("https://{host}/");
    if stage == View::Entry {
        // The public #download anchor is root-relative in this layout.
        // Treat more than one as ambiguous, not a list to try in order.
        let anchors = rows(
            body,
            &format!("a#download[href]{SAFE}"),
            &[("", "href"), ("", ""), ("", "title")],
            2,
        )?;
        if let [row] = anchors.as_slice()
            && let Some(text) =
                selected::label(scoped, field(row, 1).unwrap_or_default(), field(row, 2))
            && let Some(url) = field(row, 0).and_then(|href| absolute(&origin, href))
            && url != page
            && url.starts_with(&origin)
            && !url.contains('?')
            && reviewable(&text.to_ascii_lowercase())
            && field(row, 2).is_none_or(|s| reviewable(&s.to_ascii_lowercase()))
        {
            items.options.push(Entry {
                url,
                text,
                file: None,
                next: Some(View::Servers),
                mime: None,
                language: None,
            });
        }
    }
    let selector = format!("div.card-body h2 a.btn[href]{SAFE}");
    for row in rows(
        body,
        &selector,
        &[
            ("", "href"),
            ("", ""),
            ("", "title"),
            ("", "type"),
            ("", "hreflang"),
        ],
        128,
    )? {
        let (label, s3) = hub_button(
            field(&row, 1)
                .or_else(|| field(&row, 2))
                .unwrap_or_default(),
        );
        let (title, _) = hub_button(field(&row, 2).unwrap_or_default());
        let Some(text) = selected::label(scoped, &label, Some(&title)) else {
            continue;
        };
        if label.is_empty()
            || field(&row, 4).is_some()
            || !reviewable(&label)
            || !reviewable(&title)
            || label.contains("buzz")
            || label.contains("pixel")
            || label.contains("gofile")
            || action(Family::Hub, stage, &text).is_some()
        {
            continue;
        }
        let Some(url) = field(&row, 0).and_then(|v| absolute(page, v)) else {
            continue;
        };
        let file = if s3 {
            Some("S3")
        } else if crate::services::public_player_origin(&url) {
            // Unknown buttons are eligible only for a typed, already
            // registered player. A URL alone is never a media result.
            None
        } else {
            continue;
        };
        items.options.push(Entry {
            url,
            text,
            file,
            next: None,
            mime: field(&row, 3).map(str::to_owned),
            language: None,
        });
    }
    Ok(())
}

pub fn controls(
    family: Family,
    stage: View,
    page: &str,
    body: &str,
    scoped: bool,
) -> Result<Collection> {
    if family == Family::MultiCloud {
        return multicloud::controls(stage, page, body);
    }
    if family == Family::Hub && page.starts_with("https://hubcdn.club/") {
        if stage != View::Entry {
            return Err(Failure::Permission);
        }
        return hubcdn::listed(page, body);
    }
    let mut result = Collection {
        name: title(family, body)?,
        options: Vec::new(),
    };
    let selector = format!("{}{SAFE}", selector(family, stage)?);
    for row in rows(
        body,
        &selector,
        &[
            ("", "href"),
            ("", ""),
            ("", "type"),
            ("", "hreflang"),
            ("", "title"),
        ],
        128,
    )? {
        let text = field(&row, 1)
            .or_else(|| field(&row, 4))
            .unwrap_or_default();
        let Some(bound) = selected::label(scoped, text, field(&row, 4)) else {
            continue;
        };
        let Some(url) = field(&row, 0).and_then(|raw| absolute(page, raw)) else {
            continue;
        };
        let lang = field(&row, 3).map(str::to_owned);
        // The link-page APIs advertise extractors only. Ordinary navigation,
        // captions and bare media URLs there are not standalone players.
        let item = if !family.relay()
            && lang.is_some()
            && (url.ends_with(".srt") || url.ends_with(".vtt"))
        {
            Action::File("Caption")
        } else {
            let Some(item) = action(family, stage, text) else {
                continue;
            };
            item
        };
        let (file, next) = match item {
            Action::File(server) => (Some(server), None),
            Action::List(view) => (None, Some(view)),
            Action::Service => (None, None),
        };
        result.options.push(Entry {
            url,
            text: bound,
            file,
            next,
            mime: field(&row, 2).map(str::to_owned),
            language: lang,
        });
    }
    if family == Family::Hub {
        hub_controls(stage, page, body, &mut result, scoped)?;
    }
    if family == Family::HubDrive && stage == View::Entry {
        // Only publicly rendered HubCloud anchors in the second layout.
        // Match the complete destination through the fixed service registry.
        for row in rows(
            body,
            &format!("a[href*='hubcloud']{SAFE}"),
            &[("", "href"), ("", ""), ("", "title")],
            64,
        )? {
            let text = field(&row, 1)
                .or_else(|| field(&row, 2))
                .unwrap_or_default();
            let Some(bound) = evidence(text, field(&row, 2)) else {
                continue;
            };
            if action(family, stage, text).is_none() {
                continue;
            }
            let Some(url) = field(&row, 0).and_then(|v| absolute(page, v)) else {
                continue;
            };
            if !url.starts_with("https://hubcloud.") || url.contains("/tg/") {
                continue;
            }
            result.options.push(Entry {
                url,
                text: bound,
                file: None,
                next: None,
                mime: None,
                language: None,
            });
        }
    }
    if family == Family::Hub && stage == View::Entry && page.contains("/video/") {
        for row in rows(
            body,
            &format!("div.vd > center > a[href]{SAFE}"),
            &[("", "href"), ("", ""), ("", "title")],
            8,
        )? {
            let Some(bound) =
                selected::label(scoped, field(&row, 1).unwrap_or_default(), field(&row, 2))
            else {
                continue;
            };
            let Some(url) = field(&row, 0).and_then(|v| absolute(page, v)) else {
                continue;
            };
            result.options.push(Entry {
                url,
                text: bound,
                file: None,
                next: Some(View::Servers),
                mime: None,
                language: None,
            });
        }
    }
    if scoped && !result.options.is_empty() {
        selected::retain_public(&mut result, page, body)?;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_s3_service_label_is_not_an_episode_number() {
        let (text, s3) = hub_button("S3 Server S02E05 720p");
        assert!(s3);
        assert_eq!(episode::explicit(&text), Some((Some(2), Some(5))));
        assert!(!reviewable("instant server"));
        assert!(!reviewable("unlock"));
    }

    #[test]
    fn title_can_complete_but_never_override_a_displayed_episode() {
        assert_eq!(
            evidence("FSL Server", Some("Staffel 1 Folge 2")).as_deref(),
            Some("FSL Server Staffel 1 Folge 2")
        );
        assert!(evidence("S1E2", Some("Episode 3")).is_none());
        assert!(evidence("S1E2", Some("Premium")).is_none());
        assert!(evidence("S1E2-3", None).is_none());
    }

    #[test]
    fn public_link_pages_only_propose_services() {
        for family in [
            Family::HubDrive,
            Family::HbLinks,
            Family::HowBlogs,
            Family::GoFlix,
        ] {
            assert!(selector(family, View::Cloud).is_err());
            assert_eq!(
                action(family, View::Entry, "Direct Server"),
                Some(Action::Service)
            );
            assert_eq!(
                action(family, View::Entry, "Premium instant download"),
                None
            );
        }
    }

    #[test]
    fn retain_direct_siblings_but_ignore_packs_instant_links_and_hidden_workflows() {
        assert_eq!(
            action(Family::File, View::Entry, "DIRECT DL"),
            Some(Action::File("Direct"))
        );
        assert_eq!(
            action(Family::Drive, View::Entry, "Resume Cloud"),
            Some(Action::List(View::Resume))
        );
        assert_eq!(
            action(Family::Hub, View::Entry, "FSLv2"),
            Some(Action::File("FSL V2"))
        );
        for label in [
            "Instant Download",
            "Resume Worker Bot",
            "Premium Direct Server",
            "Server : 10Gbps",
            "Download File trailer",
            "Cloud Download [R2] pack",
        ] {
            for family in [Family::Hub, Family::Drive, Family::File] {
                assert_eq!(action(family, View::Entry, label), None);
            }
        }
    }
}
