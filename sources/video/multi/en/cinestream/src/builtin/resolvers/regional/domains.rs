// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX v487 `ApiConstants.kt` and `CineStreamUtils.kt::getLatestBaseUrl`
//! read the current root of each regional site from a public list because
//! these sites change domains every few weeks. The guest keeps its
//! built-in roots and reads the list only after a lookup on the built-in
//! root has failed, so a working site costs no extra request.
use super::Site;
use crate::catalog;
use serde_json::Value;
use std::{cell::RefCell, collections::HashMap};

pub(super) const LIST: &str =
    "https://raw.githubusercontent.com/SaurabhKaperwan/Utils/refs/heads/main/urls.json";

thread_local! {
    // One guest invocation. Each value is a validated `https://host` root.
    static LIVE: RefCell<HashMap<&'static str, &'static str>> = RefCell::new(HashMap::new());
}

/// The root to contact: the list's address after a refresh, else built-in.
pub(super) fn base(site: Site) -> &'static str {
    LIVE.with(|live| live.borrow().get(site.key).copied())
        .unwrap_or(site.origin)
}

/// Reads the list once and records a different, valid root for `site`.
/// Returns false when the list is unreachable, lacks the site, marks it
/// disabled or names the root already in use.
pub(super) fn refresh(site: Site) -> bool {
    let current = base(site);
    let Some(root) = fetch_root(site.key) else {
        return false;
    };
    if root == current {
        return false;
    }
    // Bounded: at most one root per regional site per invocation.
    let root: &'static str = Box::leak(root.into_boxed_str());
    LIVE.with(|live| live.borrow_mut().insert(site.key, root));
    true
}

fn fetch_root(key: &str) -> Option<String> {
    let response = catalog::anonymous_get(LIST).ok()?;
    if response.body.len() > 64 * 1024 {
        return None;
    }
    let list: Value = serde_json::from_str(&catalog::body(response).ok()?).ok()?;
    root(list.get(key)?.as_str()?)
}

/// Accept only a bare public `https://host` root. Upstream points a
/// disabled site at a search engine, which is never a usable root.
pub(super) fn root(value: &str) -> Option<String> {
    let host = value.trim_end_matches('/').strip_prefix("https://")?;
    let labels = host.split('.').collect::<Vec<_>>();
    let valid = host.len() <= 253
        && labels.len() >= 2
        && labels.iter().all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
        && labels.last().is_some_and(|tld| {
            tld.len() >= 2
                && tld.bytes().all(|b| b.is_ascii_lowercase())
                && !matches!(
                    *tld,
                    "local" | "localhost" | "internal" | "test" | "invalid" | "onion" | "arpa"
                )
        })
        && ![
            "google",
            "bing",
            "duckduckgo",
            "github",
            "githubusercontent",
        ]
        .iter()
        .any(|engine| labels.iter().rev().nth(1) == Some(engine));
    valid.then(|| format!("https://{host}"))
}

#[cfg(test)]
mod tests {
    use super::root;

    #[test]
    fn only_bare_public_roots_replace_a_site() {
        assert_eq!(
            root("https://new19.hdhub4u.cl").as_deref(),
            Some("https://new19.hdhub4u.cl")
        );
        assert_eq!(
            root("https://4khdhub.lol/").as_deref(),
            Some("https://4khdhub.lol")
        );
        for bad in [
            "https://www.google.com",
            "http://4khdhub.lol",
            "https://tv.imgcdn.kim/newtv",
            "https://4khdhub.lol?x=1",
            "https://user@4khdhub.lol",
            "https://4khdhub.lol:8443",
            "https://localhost",
            "https://127.0.0.1",
            "https://site.local",
            "https://UPPER.example",
            "",
        ] {
            assert!(root(bad).is_none(), "{bad}");
        }
    }
}
