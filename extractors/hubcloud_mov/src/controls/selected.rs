// SPDX-License-Identifier: GPL-3.0-or-later
//! Evidence attached to a selected HubCloud, VCloud or GDFlix link.
use super::{Collection, Result, absolute, evidence, field, hubcdn, reviewable, rows};
use omnira_regional_video::media;
use omnira_source_sdk::capabilities::Failure;
use std::collections::BTreeSet;

pub(super) fn label(scoped: bool, text: &str, title: Option<&str>) -> Option<String> {
    let bound = evidence(text, title)?;
    if !scoped {
        return Some(bound);
    }
    let title = title.unwrap_or_default();
    if !reviewable(&title.to_ascii_lowercase()) || !reviewable(&text.to_ascii_lowercase()) {
        return None;
    }
    // The visible label still decides the action. An attribute may supply
    // evidence for that same action, never an alternative server name.
    let bound = if bound == text
        && title != text
        && (media::quality(title).is_some() || media::audio_hint(title) != (None, false))
    {
        format!("{text} {title}")
    } else {
        bound
    };
    let mut heights = bound
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter_map(media::quality);
    if let Some(first) = heights.next()
        && heights.any(|h| h != first)
    {
        return None;
    }
    Some(bound)
}

impl Collection {
    // Only a unique local directory can supply defaults. Two links to
    // one page may describe different encodes, so never pick the first.
    pub(crate) fn directory_hint(&self, origin: &str) -> String {
        let mut local = self
            .options
            .iter()
            .filter(|e| e.next.is_some() && crate::result::is_local(origin, &e.url));
        if let Some(entry) = local.next()
            && local.next().is_none()
            && (media::quality(&entry.text).is_some()
                || media::audio_hint(&entry.text) != (None, false))
        {
            return format!("{} {}", entry.text, self.name);
        }
        self.name.clone()
    }
}

pub(super) fn retain_public(items: &mut Collection, page: &str, body: &str) -> Result<()> {
    // Apply the same exclusion to captions, alternate server layouts and
    // HubCDN proposals. A duplicate outside a restricted subtree cannot
    // re-enable the same destination.
    let mut hidden = hubcdn::hidden(body, "a", "href")?;
    let blocked = rows(
        body,
        "a[data-private],a[data-protected],a[data-locked],a[data-premium],a[aria-hidden=true]",
        &[("", "href")],
        129,
    )?;
    if blocked.len() > 128 {
        return Err(Failure::InvalidResponse);
    }
    hidden.extend(
        blocked
            .iter()
            .filter_map(|row| field(row, 0).map(str::to_owned)),
    );
    let excluded: BTreeSet<_> = hidden
        .iter()
        .filter_map(|raw| absolute(page, raw))
        .collect();
    items.options.retain(|entry| !excluded.contains(&entry.url));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_completes_only_compatible_control_metadata() {
        assert_eq!(
            label(true, "FSL Server 4k", Some("Hindi 2160p")).as_deref(),
            Some("FSL Server 4k Hindi 2160p")
        );
        assert_eq!(
            label(false, "FSL Server", Some("1080p")).as_deref(),
            Some("FSL Server")
        );
        assert!(label(true, "FSL Server 720p", Some("Hindi 1080p")).is_none());
        assert!(label(true, "S01E03", Some("S01E04 Hindi")).is_none());
        assert!(label(true, "FSL Server", Some("Unlock 1080p")).is_none());
    }
}
