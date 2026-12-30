//! Spanish Blogger editions. Summary feeds supply metadata only. Never use
//! feed post bodies as a substitute for an inaccessible chapter document.
use super::{encode, quoted, text};
use crate::{BLOCK, CHAPTER, FILTERS, SITE, SITE_ID, reader::*};

pub fn enabled() -> bool {
    matches!(SITE_ID, "hibonblscanlation" | "jentranslation")
}

/// A label deep link selects a declared filter. No user URL becomes the
/// target of a network request.
pub fn linked_label(query: &str) -> ResultOf<Option<&'static str>> {
    if !query.contains("://") {
        return Ok(None);
    }
    let local = query
        .strip_prefix(SITE)
        .and_then(|s| s.strip_prefix('/'))
        .ok_or(DENIED)?;
    let Some(label) = local.strip_prefix("search/label/") else {
        return Ok(None);
    };
    let choice = FILTERS
        .iter()
        .flat_map(|(_, values)| values.iter().copied())
        .find(|&value| value == label || encode(value) == label)
        .ok_or(DENIED)?;
    Ok(Some(choice))
}

fn visible(doc: &Node) -> ResultOf<()> {
    if doc
        .select_first("#content-warning, #interstitial, .content-warning, form[action*='blogin']")?
        .is_some()
    {
        return Err(DENIED.into());
    }
    Ok(())
}

pub fn heading(doc: &Node) -> ResultOf<String> {
    visible(doc)?;
    let selector = if SITE_ID == "hibonblscanlation" {
        "h1[itemprop=name]"
    } else {
        "#post-title"
    };
    text(doc, selector)?.ok_or_else(|| BAD.into())
}

fn segment(label: &str) -> ResultOf<String> {
    if label.is_empty()
        || label.len() > 256
        || matches!(label, "." | "..")
        || label.contains(['/', '\\', '%'])
        || label.chars().any(char::is_control)
    {
        return Err(DENIED.into());
    }
    Ok(encode(label))
}

/// None represents a single visible reader on the work page itself.
pub fn index(doc: &Node) -> ResultOf<Option<(String, String)>> {
    heading(doc)?;
    let base = format!("{SITE}/feeds/posts/summary/-");
    if SITE_ID == "hibonblscanlation" {
        if doc.select_first("#capitulo-one-shot img[src]")?.is_some() {
            return Ok(None);
        }
        // A stale script can name another series. Only accept an exact
        // label advertised by this public work, never a fuzzy title match.
        let script = doc
            .select_first("#clwd script")?
            .ok_or(UNSUPPORTED)?
            .outer_html();
        let name = quoted(&script, "clwd.run(").ok_or(BAD)?.trim();
        if !doc
            .select("a[rel=tag]")?
            .iter()
            .any(|a| a.text().trim() == name)
        {
            return Err(DENIED.into());
        }
        return Ok(Some((format!("{base}/{}", segment(name)?), name.into())));
    }
    let label = doc
        .select_first(".chapter_get")?
        .and_then(|node| node.attr("data-labelchapter"))
        .ok_or(UNSUPPORTED)?;
    let name = label.trim();
    Ok(Some((
        format!("{base}/{CHAPTER}/{}", segment(name)?),
        name.into(),
    )))
}

pub fn images(doc: &Node, one_shot: bool) -> ResultOf<Images> {
    visible(doc)?;
    let scope = if one_shot {
        "#capitulo-one-shot"
    } else {
        BLOCK
    };
    let selector = format!("{scope} img[src]:not([hidden]):not(.hidden)");
    let mut urls = vec![];
    for img in doc.select(&selector)? {
        if img.attr("style").is_some_and(|style| {
            style
                .split_whitespace()
                .collect::<String>()
                .to_ascii_lowercase()
                .contains("display:none")
        }) {
            continue;
        }
        if urls.len() >= 1024 {
            return Err(LIMIT.into());
        }
        let src = img.attr("src").ok_or(BAD)?;
        urls.push(image(SITE, &src)?);
    }
    if urls.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    Ok(Images::Direct(urls))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_is_exactly_one_path_component() {
        assert_eq!(segment("Nubes Azul").as_deref(), Ok("Nubes%20Azul"));
        for label in ["", "..", "A/B", "%2f", "bad\nlabel"] {
            assert_eq!(segment(label), Err(DENIED.into()));
        }
    }
}
