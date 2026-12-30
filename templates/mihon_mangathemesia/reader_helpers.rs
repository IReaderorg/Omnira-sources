// SPDX-License-Identifier: Apache-2.0
// Shared guest-side reader operations. A family can use individual
// operations without needing a catalog or a chapter-specific parser.
use super::{INVALID, Reply, SLUG, get};
pub use omnira_source_sdk::host::html::Node;

/// Parse one document under the current source's existing GET policy.
pub fn document(url: &str) -> Reply<Node> {
    Node::parse(&get(url)?)
}

/// Only the host can fetch a suggested image. It checks each origin against
/// the installation's grants, including redirects. Page links stay local.
pub fn cover(base: &str, value: Option<String>) -> Option<String> {
    // Capability support is constant for a guest instance. Permissions are
    // never cached here. The host rechecks each individual suggestion.
    static SUPPORTED: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| super::COVER_HOSTS.supported());
    catalog_cover(base, value, *SUPPORTED)
}

pub fn catalog_cover(base: &str, value: Option<String>, cover_hosts: bool) -> Option<String> {
    let raw = value?;
    let url = if cover_hosts {
        super::absolute(base, &raw).ok()?
    } else {
        super::link(base, &raw).ok()?
    };
    // Public cover versions are cache hints. Never persist a signed query.
    match url.split_once('?') {
        None => Some(url),
        Some((path, query)) => {
            let version = query.strip_prefix("v=").unwrap_or(query);
            (!version.is_empty()
                && version.len() <= 20
                && version.bytes().all(|c| c.is_ascii_digit()))
            .then(|| path.to_owned())
        }
    }
}

/// Require one result, preserving selector and host failures.
pub fn first(node: &Node, selector: &str) -> Reply<Node> {
    node.select_first(selector)?.ok_or_else(|| INVALID.into())
}

/// Attribute lookup is separate from selection because the SDK exposes
/// normalized markup and decoded values through different operations.
pub trait ImageAttributes {
    fn value(&self, name: &str) -> Option<String>;
    fn original_source(&self) -> Option<String>;
}

/// Prefer the first published original on Manhwadesu, then apply the
/// family's ordered fallback list without returning inline data.
pub fn attr(node: &impl ImageAttributes, names: &[&str]) -> Option<String> {
    if SLUG == "manhwadesu"
        && names.contains(&"src")
        && let Some(url) = node.original_source()
    {
        return Some(url);
    }
    names
        .iter()
        .filter_map(|name| node.value(name))
        .find(|value| !value.trim().is_empty() && !value.starts_with("data:"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optional_cover_keeps_only_local_links() {
        let site = super::super::SITE;
        let local = format!("{site}/cover.png");
        assert_eq!(cover(site, Some(local.clone())), Some(local));
        assert_eq!(cover(site, None), None);
        for denied in [
            format!("{site}.example.invalid/cover.png"),
            format!("{site}/%2e%2e/cover.png"),
            format!("{site}/cover.png#fragment"),
        ] {
            assert_eq!(cover(site, Some(denied)), None);
        }
    }

    struct Image;

    impl ImageAttributes for Image {
        fn value(&self, name: &str) -> Option<String> {
            match name {
                "src" => Some("data:image/png,inline".into()),
                "empty" => Some("  ".into()),
                "deferred" => Some("page.png".into()),
                "fallback" => Some("secondary.png".into()),
                _ => None,
            }
        }

        fn original_source(&self) -> Option<String> {
            Some("original.png".into())
        }
    }

    #[test]
    fn source_order_skips_placeholders_and_preserves_explicit_originals() {
        let image = Image;
        let candidates = ["unknown", "empty", "src", "deferred", "fallback"];
        let expected = if SLUG == "manhwadesu" {
            "original.png"
        } else {
            "page.png"
        };
        assert_eq!(attr(&image, &candidates).as_deref(), Some(expected));
        assert_eq!(
            attr(&image, &["empty", "fallback"]).as_deref(),
            Some("secondary.png")
        );
        assert_eq!(attr(&image, &["empty", "unknown"]), None);
    }
}
