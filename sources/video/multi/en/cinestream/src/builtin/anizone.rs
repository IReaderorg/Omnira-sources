// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX CineStream v487 (13903aa1), ProviderRegistry.p_anizone and
//! CineStreamExtractors.invokeAnizone. For the newer public item and player
//! fields see BingeCloud/AniZoneApi.kt at f5c0330c (NOTICE).
use super::eligibility::{self, coordinate, episode_media};
use omnira_source_sdk::{capabilities::Failure, host::utilities, templates::playback::Links};
use serde_json::{Value, json};
use std::hash::{DefaultHasher, Hasher};

pub(super) const ORIGIN: &str = "https://anizone.to";
type Row = Vec<Option<String>>;

pub(super) fn normalized(title: &str) -> Option<String> {
    if title.len() > 512 || !title.chars().any(char::is_alphanumeric) {
        return None;
    }
    // Fold typography only. Keep the words, numbers and edition qualifiers.
    let title: String = title
        .chars()
        .map(|ch| match ch {
            '‘' | '’' | 'ʼ' | '＇' => '\'',
            '“' | '”' | '＂' => '"',
            '‐' | '‑' | '‒' | '–' | '—' | '―' | '−' | '－' => '-',
            '：' => ':',
            '！' => '!',
            '？' => '?',
            '（' => '(',
            '）' => ')',
            _ => ch,
        })
        .collect();
    Some(
        title
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase(),
    )
}

pub(super) fn preview(value: &str) -> bool {
    value
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|part| {
            ["trailer", "teaser", "preview", "pv"]
                .iter()
                .any(|marker| part.eq_ignore_ascii_case(marker))
        })
}

fn work_slug(href: &str) -> Result<&str, Failure> {
    // The search URL is /anime?search=… . Resolve only its own work links;
    // never normalize a foreign authority, dot segment or query into a match.
    let href = href.trim_matches(' ');
    let path = href
        .strip_prefix(ORIGIN)
        .or_else(|| href.strip_prefix(ORIGIN.trim_start_matches("https:")))
        .unwrap_or(href);
    let slug = path
        .strip_prefix("/anime/")
        .or_else(|| href.strip_prefix("anime/"))
        .or_else(|| href.strip_prefix("./anime/"))
        .ok_or(Failure::Permission)?;
    let slug = slug.strip_suffix('/').unwrap_or(slug);
    if !(1..=256).contains(&slug.len())
        || !slug
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        || preview(slug)
    {
        return Err(Failure::InvalidResponse);
    }
    Ok(slug)
}

fn same_title(title: &str, name: &str) -> bool {
    // Some aliases use a colon where the catalog uses a dash. Require
    // complete, ordered words on both sides. No prefix or fuzzy match.
    fn words(value: &str) -> impl Iterator<Item = &str> {
        value.split([' ', ':', '-']).filter(|s| !s.is_empty())
    }
    title == name
        || title.len() >= 6 && words(title).nth(1).is_some() && words(title).eq(words(name))
}

fn conflicting_edition(title: &str, other: &str) -> bool {
    fn terms(value: &str) -> impl Iterator<Item = &str> {
        value.split(|c: char| !c.is_alphanumeric())
    }
    // An exact translated alias cannot override explicit qualifiers on
    // the work itself, e.g. "Moon" on "Moon Season 2" or "Moon (2024)".
    preview(other)
        || terms(other).any(|part| {
            (part.bytes().any(|b| b.is_ascii_digit())
                || matches!(
                    part,
                    "ii" | "iii"
                        | "iv"
                        | "vi"
                        | "vii"
                        | "viii"
                        | "ix"
                        | "season"
                        | "cour"
                        | "part"
                        | "ova"
                        | "ona"
                        | "special"
                        | "movie"
                        | "dub"
                        | "dubbed"
                        | "remake"
                        | "final"
                ))
                && !terms(title).any(|word| word == part)
        })
}

fn matches_title(title: &str, text: Option<&str>, label: Option<&str>) -> bool {
    let label = label.and_then(normalized);
    let Some(text) = text.map(str::trim).filter(|s| !s.is_empty()) else {
        return label.is_some_and(|name| same_title(title, &name));
    };
    let Some(name) = normalized(text) else {
        return false;
    };
    if same_title(title, &name) {
        return label.is_none_or(|s| !conflicting_edition(title, &s));
    }
    // html_rows joins adjacent child text nodes without a separator.
    // Accept joined or clipped text only with an exact full title attribute.
    if !label.is_some_and(|s| same_title(title, &s)) || preview(&name) {
        return false;
    }
    name.strip_suffix('…')
        .or_else(|| name.strip_suffix("..."))
        .is_some_and(|prefix| title.starts_with(prefix.trim_end()))
        || name
            .split_whitespace()
            .flat_map(str::chars)
            .eq(title.split_whitespace().flat_map(str::chars))
}

fn episode_page(title: &str, episode: u32, rows: &[Row]) -> Result<String, Failure> {
    let mut selected = None;
    for row in rows {
        let [text, label, href] = row.as_slice() else {
            return Err(Failure::InvalidResponse);
        };
        if !matches_title(title, text.as_deref(), label.as_deref()) {
            continue;
        }
        let slug = work_slug(href.as_deref().ok_or(Failure::InvalidResponse)?)?;
        if selected.is_some_and(|prior| prior != slug) {
            // A remake, dub or other release cannot be chosen by row order.
            return Err(Failure::Unavailable);
        }
        selected = Some(slug);
    }
    let slug = selected.ok_or(Failure::Unavailable)?;
    Ok(format!("{ORIGIN}/anime/{slug}/{episode}"))
}

fn media_url(page: &str, src: &str) -> Option<String> {
    if src.is_empty()
        || src.len() > 4096
        || src.contains(['#', '\\'])
        || src.chars().any(|c| c.is_control() || c.is_whitespace())
        || preview(src)
    {
        return None;
    }
    // Only construct the reference here. collect and the host review
    // direct media separately. Never GET an embedded URL as a lookup.
    if src.starts_with("https://") {
        return Some(src.to_owned());
    }
    let url = utilities::join(page, src).ok()?;
    url.starts_with("https://").then_some(url)
}

fn player(page: &str, episode: u32, players: &[Row]) -> Result<(Value, String), Failure> {
    // A lone unnumbered player can inherit the requested page's episode.
    // With siblings require exactly one explicit match, before checking
    // media eligibility. A protected match cannot fall back to another row.
    let mut matches = players
        .iter()
        .filter(|row| match row.get(1).and_then(Option::as_deref) {
            None => players.len() == 1,
            Some(n) => {
                (1..=6).contains(&n.len())
                    && n.bytes().all(|b| b.is_ascii_digit())
                    && n.parse::<u32>() == Ok(episode)
            }
        });
    let row = matches.next().ok_or(Failure::Unavailable)?;
    if matches.next().is_some() {
        return Err(Failure::Unavailable);
    }
    let [
        Some(src),
        number,
        mime,
        title,
        kind,
        class,
        trailer,
        teaser,
        drm,
        restrictions @ ..,
    ] = row.as_slice()
    else {
        return Err(Failure::InvalidResponse);
    };
    if restrictions.iter().any(Option::is_some)
        || [title, kind, class, mime]
            .iter()
            .any(|v| v.as_deref().is_some_and(preview))
        || [trailer, teaser, drm].iter().any(|v| {
            v.as_deref()
                .is_some_and(|flag| !matches!(flag, "0" | "false"))
        })
    {
        return Err(Failure::Unavailable);
    }
    let url = media_url(page, src)
        .filter(|url| episode_media(url, episode))
        .ok_or(Failure::Unavailable)?;
    // CSX describes the untyped player as HLS. Do not infer a resolution.
    let mut stream = json!({"url":url, "server":"AniZone"});
    if let Some(mime) = mime.as_deref().filter(|s| !s.is_empty()) {
        stream["format"] = json!(mime);
    } else {
        let path = src.split('?').next().unwrap_or_default();
        let leaf = path.rsplit('/').next().unwrap_or_default();
        if !leaf.contains('.') || leaf.to_ascii_lowercase().ends_with(".m3u8") {
            stream["format"] = json!("hls");
        }
    }
    let scope = match number {
        // Only the bounded digits matched above enter the selector. Keep the
        // provider's padding so episode 01 also selects its own captions.
        Some(n) if players.len() > 1 => format!(r#"media-player[data-episode="{n}"] track[src]"#),
        _ => "track[src]".to_owned(),
    };
    Ok((stream, scope))
}

fn caption_fields(
    url: String,
    language: Option<&str>,
    label: Option<&str>,
    mime: Option<&str>,
    provider_id: Option<&Value>,
) -> Value {
    let label = label.and_then(crate::renditions::caption_label);
    // Prefer an explicit language tag, including regional variants. Retain
    // simple legacy names such as English when the operator omits the tag.
    let lang = language
        .into_iter()
        .chain(label)
        .map(str::trim)
        .find(|s| {
            let mut parts = s.split(['-', '_']);
            let first = parts.next().unwrap_or_default();
            s.len() <= 48
                && (2..=8).contains(&first.len())
                && first.bytes().all(|b| b.is_ascii_alphabetic())
                && !["cc", "sdh", "forced"]
                    .iter()
                    .any(|v| s.eq_ignore_ascii_case(v))
                && parts.all(|p| {
                    (1..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric())
                })
        })
        .unwrap_or("und");
    // The shared key already includes language and format. Preserve simple
    // existing IDs. For CC labels with punctuation, use a bounded numeric
    // discriminator. Never use a callback ordinal or temporary URL.
    let id = match provider_id {
        Some(Value::Number(n)) if n.is_u64() => Value::Number(n.clone()),
        Some(Value::String(id))
            if !id.is_empty()
                && id.len() <= 48
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')) =>
        {
            Value::String(id.clone())
        }
        _ => match label {
            Some(s)
                if s.len() <= 48 && s.chars().all(|c| c.is_alphanumeric() || " -_".contains(c)) =>
            {
                Value::from(s)
            }
            Some(s) => {
                let mut key = DefaultHasher::new();
                key.write(s.as_bytes());
                Value::from(key.finish())
            }
            None => Value::Null,
        },
    };
    json!({"url":url, "id":id, "lang":lang, "label":label, "format":mime})
}

fn caption(page: &str, episode: u32, row: &Row) -> Option<Value> {
    let [Some(src), kind, lang, label, mime, number] = row.as_slice() else {
        return None;
    };
    if kind.as_deref().is_some_and(|k| {
        !k.eq_ignore_ascii_case("captions") && !k.eq_ignore_ascii_case("subtitles")
    }) {
        return None;
    }
    if number
        .as_deref()
        .is_some_and(|v| coordinate(v) != Some(episode))
    {
        return None;
    }
    let url = media_url(page, src).filter(|url| episode_media(url, episode))?;
    Some(caption_fields(
        url,
        lang.as_deref(),
        label.as_deref(),
        mime.as_deref(),
        None,
    ))
}

// Public fields rendered by the site's Alpine templates. Decode a literal
// string containing JSON only. Never run JavaScript or inspect component state.
fn literal(value: &str) -> Option<Value> {
    let call = value.trim_start().strip_prefix("JSON.parse(")?.trim_start();
    let quote = call.chars().next().filter(|q| matches!(q, '\'' | '"'))?;
    let rest = call.strip_prefix(quote)?;
    let end = rest.find(quote)?;
    let tail = rest[end + 1..].trim_start().strip_prefix(')')?.trim_start();
    if end > 64 * 1024 || !tail.starts_with([',', '}', ')']) && !tail.is_empty() {
        return None;
    }
    let json: String = serde_json::from_str(&format!("\"{}\"", &rest[..end])).ok()?;
    serde_json::from_str(&json).ok()
}

fn item_matches(name: &str, item: &Value) -> Result<bool, Failure> {
    let aliases = &item["title_list"];
    let count = aliases.as_object().map_or_else(
        || aliases.as_array().map_or(0, Vec::len),
        |titles| titles.len(),
    );
    if count > 32 {
        // Truncation could make an ambiguous title appear unique.
        return Err(Failure::InvalidResponse);
    }
    let primary = item["main_title"].as_str().and_then(normalized);
    if primary
        .as_deref()
        .is_some_and(|s| conflicting_edition(name, s))
    {
        return Ok(false);
    }
    let titles = aliases
        .as_object()
        .into_iter()
        .flat_map(|titles| titles.values())
        .chain(aliases.as_array().into_iter().flatten());
    let matched = primary.as_deref().is_some_and(|s| same_title(name, s))
        || titles
            .filter_map(Value::as_str)
            .filter_map(normalized)
            .any(|s| same_title(name, &s));
    if !matched {
        return Ok(false);
    }
    let year = item["start_year"]
        .as_u64()
        .or_else(|| item["start_year"].as_str()?.parse().ok())
        .filter(|y| (1900..=2199).contains(y));
    if let Some(year) = year {
        for token in name.split(|c: char| !c.is_ascii_digit()) {
            if token.len() == 4
                && let Ok(n @ 1900..=2199) = token.parse::<u64>()
                && n != year
            {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

fn search_rows(name: &str, hits: Vec<Row>) -> Result<Vec<Row>, Failure> {
    let mut rows = Vec::new();
    let mut remaining = 128;
    for mut hit in hits {
        let Some(data) = hit
            .pop()
            .ok_or(Failure::InvalidResponse)?
            .filter(|value| value.contains("items:"))
        else {
            rows.push(hit);
            continue;
        };
        let (_, value) = data.split_once("items:").ok_or(Failure::InvalidResponse)?;
        let items = literal(value).ok_or(Failure::InvalidResponse)?;
        let items = items
            .as_array()
            .filter(|a| a.len() <= remaining)
            .ok_or(Failure::InvalidResponse)?;
        remaining -= items.len();
        for item in items {
            if !item_matches(name, item)? {
                continue;
            }
            // The site's slug identifies the work independently of any
            // absolute display link. Only construct the approved site route.
            let slug = item["slug"].as_str().ok_or(Failure::InvalidResponse)?;
            let path = format!("/anime/{slug}");
            if work_slug(&path)? != slug {
                return Err(Failure::InvalidResponse);
            }
            rows.push(vec![Some(name.to_owned()), None, Some(path)]);
        }
    }
    Ok(rows)
}

fn embedded(page: &str, episode: u32, config: &str) -> Result<(Value, Vec<Value>), Failure> {
    let raw = config
        .trim()
        .strip_prefix("vidstackPlayer(")
        .and_then(|s| s.strip_suffix(')'))
        .ok_or(Failure::InvalidResponse)?;
    let data = literal(raw).ok_or(Failure::InvalidResponse)?;
    if !eligibility::public(&data) {
        return Err(Failure::Unavailable);
    }
    let mut row = vec![None; 9];
    row[0] = data["src"].as_str().map(str::to_owned);
    if !data["episode"].is_null() {
        row[1] = Some(
            data["episode"]
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| data["episode"].to_string()),
        );
    }
    row[2] = data["type"].as_str().map(str::to_owned);
    row[3] = data["title"].as_str().map(str::to_owned);
    let (mut stream, _) = player(page, episode, &[row])?;
    stream["expiresAt"] = json!(eligibility::deadline(&[&data])?);
    let captions = data["subtitles"]
        .as_array()
        .into_iter()
        .flatten()
        .take(64)
        .filter(|s| eligibility::public(s))
        .filter_map(|s| {
            if !s["episode"].is_null()
                && s["episode"].as_u64() != Some(u64::from(episode))
                && s["episode"].as_str().and_then(coordinate) != Some(episode)
            {
                return None;
            }
            let file =
                media_url(page, s["file"].as_str()?).filter(|url| episode_media(url, episode))?;
            let mut caption = caption_fields(
                file,
                crate::catalog::field(&s["language"]).or_else(|| crate::catalog::field(&s["lang"])),
                crate::catalog::field(&s["title"]).or_else(|| crate::catalog::field(&s["label"])),
                s["format"].as_str(),
                s.get("id"),
            );
            caption["expiresAt"] = json!(eligibility::deadline(&[&data, s]).ok()?);
            Some(caption)
        })
        .collect();
    Ok((stream, captions))
}

pub(super) fn resolve(title: &str, episode: u32, links: &mut Links) -> Result<(), Failure> {
    let title = title.trim();
    let name = normalized(title).ok_or(Failure::InvalidResponse)?;
    if !(1..=999_999).contains(&episode) || preview(title) {
        return Err(Failure::Unavailable);
    }
    let search = utilities::query(&format!("{ORIGIN}/anime"), "search", title)
        .map_err(|_| Failure::InvalidResponse)?;
    let results = utilities::html_rows(
        &super::get(&search)?,
        r#"div.truncate > a, [x-data*="items:"][x-data*="JSON.parse("]"#,
        &[("", ""), ("", "title"), ("", "href"), ("", "x-data")],
        129,
    )
    .map_err(|_| Failure::InvalidResponse)?;
    let page = episode_page(&name, episode, &search_rows(&name, results)?)?;
    let html = super::get(&page)?;
    let mut players = utilities::html_rows(
        &html,
        r#"media-player, [x-data*="vidstackPlayer("]"#,
        &[
            ("", "src"),
            ("", "data-episode"),
            ("", "type"),
            ("", "title"),
            ("", "data-type"),
            ("", "class"),
            ("", "data-trailer"),
            ("", "data-preview"),
            ("", "data-drm"),
            ("", "data-locked"),
            ("", "data-protected"),
            ("", "x-data"),
        ],
        8,
    )
    .map_err(|_| Failure::InvalidResponse)?;
    let mut config = None;
    for row in &mut players {
        let value = row.pop().ok_or(Failure::InvalidResponse)?;
        // Keep all players for the uniqueness check, including restricted
        // ones. Never promote an unnumbered sibling after filtering a row.
        if row.len() != 11 {
            return Err(Failure::InvalidResponse);
        }
        if let Some(value) = value
            && value.contains("vidstackPlayer(")
            && config.replace(value).is_some()
        {
            return Err(Failure::Unavailable);
        }
    }
    if let Some(value) = config {
        if players.len() != 1
            || players.iter().any(|r| {
                r.len() != 11
                    || r[0].is_some()
                    || r[6..].iter().any(Option::is_some)
                    || r[1]
                        .as_deref()
                        .is_some_and(|n| n.parse::<u32>() != Ok(episode))
                    || r[2..6].iter().flatten().any(|s| preview(s))
            })
        {
            return Err(Failure::Unavailable);
        }
        let (stream, captions) = embedded(&page, episode, &value)?;
        return super::collect(&[stream], &captions, links);
    }
    let (stream, scope) = player(&page, episode, &players)?;
    let captions = utilities::html_rows(
        &html,
        &format!("{scope}:not(:is([data-locked],[data-protected],[data-drm],[data-headers],[data-token],[data-login],[data-cookie],[data-referer],[data-license]))"),
        &[
            ("", "src"),
            ("", "kind"),
            ("", "srclang"),
            ("", "label"),
            ("", "type"),
            ("", "data-episode"),
        ],
        64,
    )
    .map_err(|_| Failure::InvalidResponse)?
    .iter()
    .filter_map(|row| caption(&page, episode, row))
    .collect::<Vec<_>>();
    super::collect(&[stream], &captions, links)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(title: &str, href: &str) -> Row {
        vec![Some(title.into()), None, Some(href.into())]
    }

    fn catalog_data(rows: Value) -> Row {
        let literal = rows.to_string().replace('"', r"\u0022");
        vec![
            None,
            None,
            None,
            Some(format!("{{ items: JSON.parse('{literal}') }}")),
        ]
    }

    #[test]
    fn formatted_titles_preserve_edition_and_exclude_ambiguous_aliases() {
        let page = |title: &str, items: Value| {
            let name = normalized(title).unwrap();
            let rows = search_rows(&name, vec![catalog_data(items)])?;
            episode_page(&name, 4, &rows)
        };
        let hit = json!({
            "main_title":"The Moon", "title_list":{"en":"Moon’s End — Part 2"},
            "slug":"moon-2", "start_year":2022
        });
        let name = "Moon's End: Part 2";
        assert_eq!(
            page(name, json!([hit])).unwrap(),
            format!("{ORIGIN}/anime/moon-2/4")
        );
        for wrong in [
            "Moon's End",
            "Moon's End: Part 3",
            "Moon's End: Part 2 (2023)",
        ] {
            assert!(page(wrong, json!([hit])).is_err());
        }
        assert!(page(name, json!([hit, {"main_title": name, "slug":"repeat"}])).is_err());
        for other in ["Moon Season 2", "Moon II", "Moon (2024)", "Moon Preview"] {
            assert!(
                page(
                    "Moon",
                    json!([{
                        "main_title":other, "slug":"other", "title_list":{"en":"Moon"}
                    }])
                )
                .is_err()
            );
        }
        assert!(
            page(
                "Moon (2024)",
                json!([{
                    "main_title":"Moon (2024)", "start_year":2020, "slug":"other"
                }])
            )
            .is_err()
        );
    }

    #[test]
    fn caption_keys_follow_languages_and_labels_not_order_or_signed_queries() {
        let tracks = |subtitles: Value| {
            let data = json!({"src":"https://media.test/main.m3u8","subtitles":subtitles});
            let raw = data.to_string().replace('"', r"\u0022");
            let config = format!("vidstackPlayer(JSON.parse('{raw}'))");
            let (stream, captions) =
                embedded("https://site.test/anime/moon/2", 2, &config).unwrap();
            let mut links = Links::default();
            super::super::collect(&[stream], &captions, &mut links).unwrap();
            let edition = omnira_source_sdk::templates::media::Edition::anime();
            links.segment(edition, "selection").unwrap().tracks
        };
        let mut rows = json!([
            {"file":"https://cc.test/full.vtt?temp=first","language":"en","title":"English (CC)"},
            {"file":"https://cc.test/forced.vtt","language":"en","title":"English [Forced]"},
            {"file":"https://cc.test/latam.vtt","language":"es-419","title":"Español (CC)"},
            {"file":"https://cc.test/other.vtt","language":"ja"},
            {"file":"https://cc.test/locked.vtt","language":"de","headers":{"X":"Y"}}
        ]);
        let first = tracks(rows.clone());
        assert_eq!(first.len(), 5);
        assert_eq!(first[1].language.as_deref(), Some("en"));
        assert_eq!(first[3].language.as_deref(), Some("es-419"));
        assert_eq!(first[4].language.as_deref(), Some("ja"));
        assert_ne!(first[1].key, first[2].key);
        assert!(!first[1].key.contains("temp"));
        rows[0]["file"] = json!("https://cc.test/full.vtt?temp=renewed");
        rows.as_array_mut().unwrap().reverse();
        let second = tracks(rows);
        assert_eq!(first[1].key, second[4].key);
        assert_eq!(first[3].key, second[2].key);
    }

    #[test]
    fn public_template_uses_one_exact_name_and_an_isolated_slug() {
        let hit = json!({
            "main_title":"Moon", "title_list":{"en":"Lost Moon"},
            "slug":"moon-123", "url":"https://external.test/never"
        });
        let page = |items| {
            let rows = search_rows("lost moon", vec![catalog_data(items)])?;
            episode_page("lost moon", 4, &rows)
        };
        assert_eq!(
            page(json!([hit, {"main_title":"Lost Moon II","slug":"other"}]))
                .expect("matching alias"),
            format!("{ORIGIN}/anime/moon-123/4")
        );
        assert!(page(json!([hit, {"main_title":"Lost Moon","slug":"other"}])).is_err());
        for bad in [
            "../other",
            "trailer",
            "//other.test",
            "other?id=1",
            "a%2Fb",
            "x/",
        ] {
            assert!(page(json!([{"main_title":"Lost Moon", "slug":bad}])).is_err());
        }
        assert!(literal("JSON.parse(fetch('anything'))").is_none());
        assert!(literal("JSON.parse('[]') + other()").is_none());
        assert!(literal("JSON.parse('[]' + item)").is_none());
    }

    #[test]
    fn embedded_player_uses_scoped_sources_and_captions_without_evaluating_script() {
        let player = |value: Value| {
            let json = value.to_string().replace('"', r"\u0022");
            let config = format!("vidstackPlayer(JSON.parse('{json}'))");
            embedded("https://site.test/anime/moon/2", 2, &config)
        };
        let mut data = json!({
            "src":"https://media.test/episode.m3u8", "episode":2,
            "subtitles":[
                {"file":"https://subs.test/en.vtt", "title":"English"},
                {"file":"https://subs.test/rejected.vtt", "title":"Rej", "headers":{"X":"Y"}}
            ]
        });
        let (stream, captions) = player(data.clone()).expect("unprotected stream");
        assert_eq!(stream["format"], "hls");
        assert_eq!(captions.len(), 1);
        assert_eq!(captions[0]["lang"], "English");
        for field in ["drm", "headers", "trailer", "preview", "encrypted"] {
            let mut protected = data.clone();
            protected[field] = json!(true);
            assert!(player(protected).is_err());
        }
        data["episode"] = json!(1);
        assert!(player(data).is_err());
    }

    #[test]
    fn exact_unique_work_and_selected_episode_are_required() {
        let mut rows = vec![
            result("Lost Moon II", "/anime/sequel"),
            result("  LOST   Moon ", "/anime/moon"),
            result("Lost Moon", &format!("{ORIGIN}/anime/moon/")),
        ];
        assert_eq!(
            episode_page("lost moon", 17, &rows).unwrap(),
            format!("{ORIGIN}/anime/moon/17")
        );
        assert!(episode_page("lost", 17, &rows).is_err());
        rows.push(result("Lost Moon", "/anime/remake"));
        assert!(episode_page("lost moon", 17, &rows).is_err());
        for href in [
            "//other.test/anime/x",
            "/anime/../x",
            "/anime/x%2Fy",
            "/anime/x?episode=2",
            "/anime/x-trailer",
        ] {
            assert!(episode_page("lost moon", 17, &[result("Lost Moon", href)]).is_err());
        }
    }

    #[test]
    fn clipped_result_needs_the_exact_title_and_one_same_site_work() {
        let mut row = result("Lost Mo…", "//anizone.to/anime/moon");
        row[1] = Some("Lost Moon".into());
        assert_eq!(
            episode_page("lost moon", 1, std::slice::from_ref(&row)).unwrap(),
            format!("{ORIGIN}/anime/moon/1")
        );
        let ambiguous = [row.clone(), result("Lost Moon", "/anime/b")];
        assert!(episode_page("lost moon", 1, &ambiguous).is_err());
        row[0] = Some("LostMoon".into());
        row[2] = Some("anime/moon".into());
        assert_eq!(
            episode_page("lost moon", 1, std::slice::from_ref(&row)).unwrap(),
            format!("{ORIGIN}/anime/moon/1")
        );
        row[0] = Some("Lost Moon II".into());
        assert!(episode_page("lost moon", 1, std::slice::from_ref(&row)).is_err());
        row[0] = Some("Lost Mo...".into());
        row[2] = Some("//anizone.to.other.test/anime/moon".into());
        assert!(episode_page("lost moon", 1, &[row]).is_err());
    }

    #[test]
    fn only_an_explicit_episode_can_disambiguate_players_and_their_captions() {
        let page = "https://operator.test/anime/moon/1";
        let mut next = vec![None; 9];
        next[0] = Some("https://media.test/two.m3u8".into());
        next[1] = Some("2".into());
        let mut first = next.clone();
        first[0] = Some("https://media.test/one.m3u8".into());
        first[1] = Some("01".into());
        let (stream, scope) = player(page, 1, &[next.clone(), first.clone()]).unwrap();
        assert_eq!(stream["url"], "https://media.test/one.m3u8");
        assert_eq!(scope, r#"media-player[data-episode="01"] track[src]"#);
        next[1] = Some("1".into());
        assert!(player(page, 1, &[first.clone(), next.clone()]).is_err());
        next[1] = None;
        first[8] = Some("true".into());
        assert!(player(page, 1, &[next.clone(), first]).is_err());
        assert!(player(page, 1, &[next.clone(), next]).is_err());
    }

    #[test]
    fn player_must_be_unique_and_captions_are_separate() {
        let page = "https://operator.test/anime/moon/17";
        let mut row = vec![None; 9];
        row[0] = Some("https://media.test/main.m3u8".into());
        row[1] = Some("17".into());
        let one = std::slice::from_ref(&row);
        let (stream, _) = player(page, 17, one).unwrap();
        assert_eq!(stream["format"], "hls");
        assert_eq!(stream["server"], "AniZone");
        assert!(stream.get("quality").is_none());
        assert!(player(page, 16, one).is_err());
        assert!(player(page, 17, &[row.clone(), row.clone()]).is_err());
        row[3] = Some("Episode preview".into());
        assert!(player(page, 17, &[row]).is_err());
        let mut text = vec![
            Some("https://media.test/captions.vtt".into()),
            Some("subtitles".into()),
            Some("en".into()),
            Some("English".into()),
            None,
            Some("017".into()),
        ];
        assert_eq!(caption(page, 17, &text).unwrap()["lang"], "en");
        assert!(caption(page, 18, &text).is_none());
        text[5] = None;
        text[0] = Some("https://media.test/ep170.vtt".into());
        assert!(caption(page, 17, &text).is_none());
        text[0] = Some("https://media.test/ep17.vtt".into());
        text[1] = Some("metadata".into());
        assert!(caption(page, 17, &text).is_none());
    }
}
