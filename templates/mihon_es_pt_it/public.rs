//! Public navigation shared by the standalone ES and PT guests.
//! Only current same-site links may become new document requests.
use crate::{SITE, reader::*, shared::direct};
pub fn local(raw: &str) -> ResultOf<String> {
    if raw.contains(['?', '#']) {
        return Err(DENIED.into());
    }
    let path = local_path(raw)?;
    if path.contains("//")
        || path.starts_with("wp-")
        || path.starts_with("api/")
        || path.contains("/episode/")
    {
        return Err(DENIED.into());
    }
    Ok(path)
}
/// An in-document reader section does not change the public chapter.
/// Keep query rejection and same-site validation on the address itself.
pub fn chapter_address(raw: &str) -> &str {
    if matches!(
        crate::ID,
        "org.omnira.es.ritto"
            | "org.omnira.es.ravenmanga"
            | "org.omnira.pt.mangaonline"
            | "org.omnira.pt.mangalivreblog"
    ) {
        raw.split('#').next().unwrap_or_default()
    } else {
        raw
    }
}

pub fn chapter_link(work: &str, raw: &str) -> ResultOf<String> {
    let address = chapter_address(raw);
    if address.is_empty() {
        return Err(DENIED.into());
    }
    let path = local(address)?;
    if crate::ID == "org.omnira.pt.mangalivreblog"
        && path.starts_with("manga/")
        && !path
            .strip_prefix(work.trim_end_matches('/'))
            .is_some_and(|s| s.starts_with('/') && s.len() > 1)
    {
        return Err(DENIED.into());
    }
    if work.len() + path.len() + "/episode/".len() > 256 || path == work {
        return Err(DENIED.into());
    }
    Ok(path)
}

pub fn readable(row: &Value) -> bool {
    ![
        "locked",
        "is_locked",
        "isLocked",
        "premium",
        "isPremium",
        "is_premium",
        "paid",
        "is_paid",
        "requiresLogin",
    ]
    .iter()
    .any(|&k| {
        row.get(k)
            .is_some_and(|v| !v.is_null() && v != false && v != 0 && v != "0" && v != "false")
    }) && ![
        "free",
        "is_free",
        "isFree",
        "published",
        "is_published",
        "canRead",
    ]
    .iter()
    .any(|&k| {
        row.get(k)
            .is_some_and(|v| !v.is_null() && v != true && v != 1 && v != "1" && v != "true")
    }) && !["price", "coin_cost", "cost"].iter().any(|&k| {
        row.get(k).is_some_and(|v| {
            !v.is_null() && v.as_f64().or_else(|| v.as_str()?.parse().ok()) != Some(0.0)
        })
    })
}

pub fn visible_pages(doc: &Node, path: &str, selector: &str) -> ResultOf<Images> {
    if doc
        .select_first(
            "form#redirectForm, input[type=password], .chapter-locked, .login-required, .paywall",
        )?
        .is_some()
    {
        return Err(DENIED.into());
    }
    let url = format!("{SITE}/{path}");
    let mut urls = Vec::new();
    for node in doc.select(selector)? {
        let attrs: &[&str] = match crate::ID {
            "org.omnira.es.ravenmanga"
            | "org.omnira.pt.mangaonline"
            | "org.omnira.pt.mangalivreblog" => &["data-src", "data-lazy-src", "src"],
            _ => &["src"],
        };
        let raw = attrs
            .iter()
            .find_map(|name| node.attr(name).filter(|s| !s.trim().is_empty()))
            .ok_or(DENIED)?;
        let value = raw.trim();
        if value.is_empty() || value.contains('#') || value.starts_with("data:") {
            return Err(DENIED.into());
        }
        let image_url = if value.starts_with('/') || value.starts_with("https://") {
            image(SITE, value)?
        } else {
            omnira_source_sdk::host::utilities::join(&url, value)?
        };
        urls.push(image_url);
    }
    direct(urls)
}
