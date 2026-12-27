// Adapted from IReader-extensions. This Source Code Form is subject to
// the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was
// not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;
use nextreader_source_sdk::host::{html::Node, utilities};
use nextreader_template_simple_html::factory::novel::{reader_selector, text};

const SKIP: &str = ".code-block, .adsbygoogle, .wp-biographia-container-around, .chapter-nav, .c-selectpicker, #chapter-heading, .text-center, .sharedaddy, .social-share, .ad-slot, .advertisement, [aria-busy=true]";

pub fn content<P: Profile>(key: &str, body: &str) -> Result<Vec<ChapterPageContent>, String> {
    if !chapter::<P>(key) {
        return Err(invalid());
    }
    let doc = Node::parse(body)?;
    if doc
        .select_first(".chapter-protected, .chapter-locked, .post-password-form")?
        .is_some()
    {
        return Err(Failure::Subscription.into());
    }
    let mut result = Vec::new();
    // MadaraNovelArchive uses direct paragraphs. Selecting a whole wrapper
    // includes nested promos, and falling back from one root loses siblings.
    let paragraphs = match P::INDEX {
        Index::Archive => Some(".reading-content > .text-left > p, .reading-content > p"),
        Index::ListCategoryPosts => {
            Some(".entry-content_wrap > p, .reading-content > .text-left > p")
        }
        _ => None,
    };
    let mut bodies = doc.select(&reader_selector(
        paragraphs.unwrap_or(".reading-content > .text-left, .reading-content > .text-right"),
    ))?;
    if paragraphs.is_none() && bodies.is_empty() {
        for selector in [
            ".reading-content",
            ".entry-content_wrap",
            ".text-left, .text-right",
        ] {
            bodies = doc.select(&reader_selector(selector))?;
            if !bodies.is_empty() {
                break;
            }
        }
    }
    if CHAPTER_HTML.supported() {
        // Project all selected siblings together to keep breaks and inline art
        // in document order without one chapter conversion per paragraph.
        let mut fragment = String::new();
        for root in bodies {
            fragment.push_str(&root.outer_html());
        }
        if !fragment.is_empty() {
            result.extend(utilities::chapter(&fragment, key, SKIP, &[P::ORIGIN])?);
        }
    } else {
        for root in bodies {
            // The older host can preserve conventional prose paragraphs but
            // cannot place mixed inline art or split embedded breaks reliably.
            if root.select_first("img, br, [aria-busy=true]")?.is_some() {
                return Err(Failure::Unsupported.into());
            }
            let rows = if paragraphs.is_some() {
                vec![root]
            } else {
                root.select("p")?
            };
            for paragraph in rows {
                let text = paragraph.text().trim().to_owned();
                if !text.is_empty() {
                    result.push(ChapterPageContent::Text { text });
                }
            }
        }
    }
    // Preserve prose containing these words. Only an entire promotional
    // paragraph from Madara.kt or en/readmtl/ReadMtl.kt is omitted.
    result.retain(|part| {
        !matches!(
            part,
            ChapterPageContent::Text { text }
                if matches!(text.trim(),
                    "Read latest Chapters at"
                    | "Read latest Chapters at Wuxia World . Site Only"
                    | "Come and read on our website wuxia worldsite. Thanks")
        )
    });
    if result.is_empty() {
        return Err(Failure::Unavailable.into());
    }
    if let Some(title) = text(&doc, &reader_selector(P::HEADING))?
        && !matches!(result.first(), Some(ChapterPageContent::Text { text }) if text.trim() == title)
    {
        result.insert(0, ChapterPageContent::Text { text: title });
    }
    Ok(result)
}
