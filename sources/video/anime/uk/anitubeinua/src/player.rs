// SPDX-License-Identifier: GPL-3.0-only
//! Only the literal JSON arrays in an inline RalodePlayer constructor.
//! Do not fetch the signed AJAX playlist or execute any script.
use super::{EXTRACTOR, NAME, restricted};
use europe_video::{Fail, Result, text};
use omnira_regional_video::web;
use omnira_source_sdk::{
    content::{Page, Request, Track},
    host::html::Node,
    templates::media::Edition,
};
use serde::{Deserialize, de::DeserializeOwned};
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Row {
    name: String,
    code: String,
}

fn array<T: DeserializeOwned>(input: &str) -> Result<(Vec<T>, &str)> {
    let mut json = serde_json::Deserializer::from_str(input).into_iter::<Vec<T>>();
    let rows = json
        .next()
        .ok_or(Fail::InvalidResponse)?
        .map_err(|_| Fail::InvalidResponse)?;
    Ok((rows, input[json.byte_offset()..].trim_start()))
}

fn arguments(script: &str) -> Result<Vec<(String, Vec<Row>)>> {
    const INIT: &str = "RalodePlayer.init(";
    let Some((_, args)) = script.split_once(INIT) else {
        return Ok(Vec::new());
    };
    if args.len() > 384 * 1024 || args.contains(INIT) {
        return Err(Fail::InvalidResponse);
    }
    let (names, rest) = array::<String>(args)?;
    let (players, rest) = array::<Vec<Row>>(rest.strip_prefix(',').ok_or(Fail::InvalidResponse)?)?;
    if !rest.starts_with([',', ')'])
        || names.len() != players.len()
        || names.len() > 16
        || players.iter().map(Vec::len).sum::<usize>() > 2048
    {
        return Err(Fail::InvalidResponse);
    }
    Ok(names.into_iter().zip(players).collect())
}

fn coordinate(label: &str) -> Option<u32> {
    let label = text(label, 160)?.to_lowercase();
    if [
        "трейлер",
        "плейлист",
        "анонс",
        "trailer",
        "preview",
        "тизер",
    ]
    .iter()
    .any(|marker| label.contains(marker))
    {
        return None;
    }
    let mut digits = label
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty());
    let number = digits.next()?.parse::<u32>().ok()?;
    (digits.next().is_none() && (1..=999_999).contains(&number)).then_some(number)
}

fn locator(url: &str) -> Option<String> {
    let (host, path) = url.strip_prefix("https://")?.split_once('/')?;
    let code = match host {
        "csst.online" => "csst",
        "monstro.site" => "site",
        "monstro.online" => "online",
        _ => return None,
    };
    let id = path.strip_prefix("embed/")?;
    ((1..=96).contains(&id.len())
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-')))
    .then(|| format!("{code}.{id}"))
}

// Keep the row-to-frame association while parsing a batch in one host call.
// Each accepted fragment has exactly one empty iframe and no other markup.
fn frame(code: &str) -> Option<&str> {
    const ROOTS: [&str; 3] = [
        "https://csst.online/embed/",
        "https://monstro.site/embed/",
        "https://monstro.online/embed/",
    ];
    let code = code.trim();
    if code.len() > 4096 || !ROOTS.iter().any(|root| code.contains(root)) {
        return None;
    }
    let attrs = code
        .strip_prefix("<iframe")?
        .strip_suffix("</iframe>")?
        .trim_end()
        .strip_suffix('>')?;
    if !attrs.starts_with(char::is_whitespace)
        || attrs.contains(['<', '>'])
        || attrs.to_ascii_lowercase().contains("srcdoc")
    {
        return None;
    }
    Some(code)
}

fn frames(items: &[Row]) -> Result<Vec<(u32, &str, String)>> {
    let mut result = Vec::new();
    for batch in items.chunks(64) {
        let mut labels = Vec::new();
        let mut fragments = String::new();
        for item in batch {
            let Some(n) = coordinate(&item.name) else {
                continue;
            };
            if restricted(&item.name) {
                continue;
            }
            let Some(code) = frame(&item.code) else {
                continue;
            };
            fragments.push_str(code);
            labels.push((n, item.name.as_str()));
        }
        if labels.is_empty() {
            continue;
        }
        // Keep one result per fragment, including denied players, so the
        // following server can never inherit a neighbor's episode label.
        let nodes = web::rows(
            &fragments,
            "iframe",
            &[
                ("", "src"),
                ("", "data-drm"),
                ("", "data-headers"),
                ("", "data-referer"),
                ("", "data-cookie"),
                ("", "data-license"),
                ("", "data-key"),
                ("", "data-premium"),
                ("", "data-password"),
                ("", "data-encrypted"),
                ("", "data-protected"),
                ("", "hidden"),
            ],
            64,
        )?;
        if labels.len() != nodes.len() {
            return Err(Fail::InvalidResponse);
        }
        for ((number, title), node) in labels.into_iter().zip(nodes) {
            if node[1..].iter().any(Option::is_some) {
                continue;
            }
            if let Some(key) = web::field(&node, 0).and_then(locator) {
                result.push((number, title, key));
            }
        }
    }
    Ok(result)
}

#[derive(Default)]
struct Episode {
    title: String,
    choices: BTreeMap<String, Track>,
}

fn voice(raw: &str) -> Option<String> {
    let name = web::form_value(raw).unwrap_or_default();
    if restricted(raw) || restricted(&name) {
        return None;
    }
    Some(
        match text(&name, 72).filter(|s| {
            s.chars()
                .all(|c| c.is_alphanumeric() || " +[]()_-’'".contains(c))
        }) {
            Some(label) => label.into(),
            None => "CSST".into(),
        },
    )
}

fn tracks(html: &str) -> Result<BTreeMap<u32, Episode>> {
    let document = Node::parse(html).map_err(|_| Fail::InvalidResponse)?;
    let scripts = document
        .select("script:not([src])")
        .map_err(|_| Fail::InvalidResponse)?;
    if scripts.len() > 64 {
        return Err(Fail::InvalidResponse);
    }
    let mut result = BTreeMap::new();
    let mut owners = BTreeMap::new();
    for script in scripts {
        let script = script.text();
        for (display, items) in arguments(&script)? {
            let Some(label) = voice(&display) else {
                continue;
            };
            for (n, title, key) in frames(&items)? {
                if owners
                    .insert(key.clone(), n)
                    .is_some_and(|number| number != n)
                {
                    return Err(Fail::Stale);
                }
                let episode = result.entry(n).or_insert_with(Episode::default);
                if !episode.title.is_empty() && episode.title != title {
                    return Err(Fail::InvalidResponse);
                }
                episode.title = title.into();
                let mut track = Track::extracted(&key, "video", &label, EXTRACTOR, &key)
                    .map_err(|_| Fail::InvalidResponse)?;
                track.edition = Some(label.clone());
                track.seekable = true;
                episode.choices.entry(key).or_insert(track);
                if episode.choices.len() > 8 {
                    return Err(Fail::InvalidResponse);
                }
            }
        }
    }
    if result.len() > 512 {
        return Err(Fail::InvalidResponse);
    }
    if result.is_empty() {
        return Err(Fail::Unavailable);
    }
    Ok(result)
}

pub(super) fn index(request: &Request, article: &str, body: &str) -> Result<Page> {
    let rows = tracks(body)?;
    let edition = Edition::anime();
    let mut page: Page = edition.work(&request.work_key, NAME, vec![]).into();
    let mut after = request.cursor.as_deref();
    for (number, episode) in rows {
        let key = format!("a{article}.e{number}");
        if let Some(cursor) = after {
            if cursor == key {
                after = None;
            }
            continue;
        }
        if page.work.parts.len() == 128 {
            page.next_cursor = page.work.parts.last().map(|p| p.key.clone());
            break;
        }
        let segment = edition.segment("main", episode.choices.into_values().collect());
        let mut part = edition.part(&key, &episode.title, vec![segment]);
        part.number = Some(number.to_string());
        page.work.parts.push(part);
    }
    if after.is_some() || page.work.parts.is_empty() {
        return Err(Fail::Stale);
    }
    Ok(page)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_must_be_paired_json_arrays() {
        let input = r#"RalodePlayer.init(["UA"],[[{"name":"Серія 1","code":"frame"}]],0);"#;
        assert_eq!(
            arguments(input).expect("pair the voice list with the episode array")[0].1[0].name,
            "Серія 1"
        );
        assert!(arguments("RalodePlayer.init(getNames(),[],0);").is_err());
        assert!(arguments("RalodePlayer.init([],[[{}]],0);").is_err());
        assert_eq!(coordinate("Серія 07"), Some(7));
        for bad in ["Сезон 2 Серія 1", "Трейлер 1", "Серії 1-2"] {
            assert!(coordinate(bad).is_none());
        }
    }

    #[test]
    fn reject_nested_markup_and_inline_documents_before_batching() {
        let root = "<iframe src='https://csst.online/embed/aa'></iframe>";
        assert_eq!(frame(root), Some(root));
        assert!(frame(&format!("{root}{root}")).is_none());
        assert!(frame(&root.replace(" src=", " SRCDOC='content' src=")).is_none());
        assert!(frame(&root.replace("iframe ", "iframe-unknown ")).is_none());
    }

    #[test]
    fn opaque_ids_cannot_name_a_different_player() {
        assert_eq!(
            locator("https://monstro.site/embed/ABC9").as_deref(),
            Some("site.ABC9")
        );
        for bad in [
            "https://csst.online.example.org/embed/a",
            "https://csst.online/embed/id?other=1",
            "http://monstro.site/embed/a",
            "https://monstro.online/embed/../x",
            "//csst.online/embed/a",
        ] {
            assert!(locator(bad).is_none());
        }
    }
}
