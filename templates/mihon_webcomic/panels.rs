// SPDX-License-Identifier: Apache-2.0
// Opt-in helpers for public webcomic archives. Keys remain stable when
// desktop and mobile navigation both list the same strip.
use crate::SITE;
use crate::reader::*;
use std::collections::BTreeSet;

pub fn archive(mut entries: Vec<Entry>, more: bool) -> Archive {
    // The shared index still rejects conflicting rows for the same key.
    let mut seen = BTreeSet::new();
    entries.retain(|e| seen.insert((e.item.key.clone(), e.item.title.clone(), e.item.date_upload)));
    Archive { entries, more }
}

pub struct Panels<'a> {
    path: &'a str,
    seen: BTreeSet<String>,
}

impl<'a> Panels<'a> {
    pub fn new(path: &'a str, doc: &Node) -> ResultOf<Self> {
        // A removed strip can return the current post with HTTP 200.
        for link in doc.select("link[rel~=canonical][href]")? {
            if href(path, &link)?.trim_end_matches('/') != path.trim_end_matches('/') {
                return Err(DENIED.into());
            }
        }
        Ok(Self {
            path,
            seen: BTreeSet::new(),
        })
    }

    fn source(&self, img: &Node) -> ResultOf<String> {
        for attr in ["data-srcset", "srcset"] {
            let Some(values) = img.attr(attr) else {
                continue;
            };
            let mut largest = None;
            for value in values.split(',') {
                let mut parts = value.split_whitespace();
                let (Some(src), Some(size), None) = (parts.next(), parts.next(), parts.next())
                else {
                    continue;
                };
                let Some(width) = size.strip_suffix('w').and_then(|v| v.parse::<u32>().ok()) else {
                    continue;
                };
                if width > 0
                    && largest.as_ref().is_none_or(|(w, _)| width > *w)
                    && let Ok(url) = links::absolute(&SITE, self.path, src)
                {
                    largest = Some((width, url));
                }
            }
            if let Some((_, url)) = largest {
                return Ok(url);
            }
        }
        for attr in ["data-original", "data-lazy-src", "data-src", "src"] {
            if let Some(src) = img.attr(attr)
                && !src.trim().is_empty()
                && !src.trim().starts_with("data:")
            {
                return links::absolute(&SITE, self.path, &src);
            }
        }
        Err(INVALID.into())
    }

    // Return true only when a real panel was added, so skipped navigation
    // icons and responsive duplicates cannot contribute hover captions.
    pub fn append(&mut self, img: &Node, out: &mut Vec<ChapterPageContent>) -> ResultOf<bool> {
        if img.attr("hidden").is_some()
            || img.attr("aria-hidden").as_deref() == Some("true")
            || ["width", "height"]
                .iter()
                .any(|key| matches!(img.attr(key).as_deref(), Some("0" | "1")))
            || img.attr("class").is_some_and(|c| {
                c.split_whitespace()
                    .any(|s| matches!(s, "emoji" | "wp-smiley" | "avatar" | "tracking-pixel"))
            })
        {
            return Ok(false);
        }
        let url = self.source(img)?;
        if !self.seen.insert(url.clone()) {
            return Ok(false);
        }
        let alt = img
            .attr("alt")
            .filter(|s| !s.trim().is_empty() && s.len() <= 1024);
        out.push(ChapterPageContent::ImageUrl { url, alt });
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(title: &str) -> Entry {
        Entry {
            path: "comic/one/".into(),
            item: ChapterItem {
                key: "archive/2010/chapter/comic/one".into(),
                title: title.into(),
                number: None,
                date_upload: None,
            },
        }
    }

    #[test]
    fn mirrored_links_collapse_but_conflicts_reach_index_validation() {
        let rows = archive(vec![row("One"), row("One"), row("Different")], true);
        assert!(rows.more);
        assert_eq!(rows.entries.len(), 2);
        assert_eq!(rows.entries[0].item.title, "One");
        assert_eq!(rows.entries[1].item.title, "Different");
    }
}
