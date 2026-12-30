// SPDX-License-Identifier: GPL-3.0-or-later
//! Only literal, self-contained files on a reviewed service response.
//! No browser context, proxy, token, manifest fetch or third-party extractor.
use super::{
    Failure, Result, Value, catalogue::public, choices::{Provider,Selection},
    fetch, json, numeric, text,
};
use omnira_regional_video::{media, web};
use omnira_source_sdk::{content::Track,templates::playback::Links};
use std::collections::BTreeSet;

fn path(provider: Provider, choice: Selection<'_>) -> String {
    let id = choice.tmdb;
    match provider {
        Provider::Bingr | Provider::Vidrift => {
            let route = match provider { Provider::Bingr => "watch", _ => "embed" };
            match choice.slot {
                None => format!("/{route}/movie/{id}"),
                Some((s,e)) => format!("/{route}/tv/{id}/{s}/{e}"),
            }
        }
        Provider::Atlantic => match choice.slot {
            None => format!("/mbox?tmdbId={id}&type=movie"),
            Some((s,e)) => format!("/mbox?tmdbId={id}&type=tv&seasonId={s}&episodeId={e}"),
        },
    }
}

fn clear(row: &Value) -> bool {
    public(row) && ["drm","isDrm","encrypted","protected","isProtected","requiresHeaders",
        "requiresCookie","requiresCaptcha","proxy","requiresToken","requiresSubscription"]
        .iter().all(|&k| row[k].is_null() || row[k] == false)
        && ["license","licenseUrl","headers","keySystem","authorization","referer","referrer",
            "token","widevine","clearkey","cookies","keyId","proxyHeaders","drmInfo",
            "requestHeaders","signedUrl","expires","expiresAt","expires_at"]
        .iter().all(|&k| row[k].is_null())
}

fn same(row: &Value, selected: Selection<'_>) -> Result<()> {
    // A rendition's type may also describe a codec. Only work-type
    // declarations participate in this cross-check.
    if let Some(kind) = row.get("type").and_then(Value::as_str) {
        let mismatch = match kind.to_ascii_lowercase().as_str() {
            "movie" => selected.slot.is_some(),
            "tv" | "series" => selected.slot.is_none(),
            "trailer" | "preview" | "teaser" => true,
            _ => false,
        };
        if mismatch { return Err(Failure::Stale); }
    }
    for (key,wanted) in [
        ("tmdbId",Some(selected.tmdb)), ("tmdb_id",Some(selected.tmdb)),
        ("seasonId",selected.slot.map(|v| v.0)), ("season",selected.slot.map(|v| v.0)),
        ("episodeId",selected.slot.map(|v| v.1)), ("episode",selected.slot.map(|v| v.1)),
    ] {
        if let Some(field) = row.get(key).filter(|v| !v.is_null())
            && (wanted.is_none() || numeric(field) != wanted)
        { return Err(Failure::Stale); }
    }
    if ["imdb", "imdbId", "imdb_id"].iter().any(|&k|
        !row[k].is_null() && row[k] != selected.work.id)
    { return Err(Failure::Stale); }
    Ok(())
}

fn unsigned(url: &str) -> bool {
    if url.len() > 2048 || url.contains(['?', '#', '|', '@', '%', '\\'])
        || !url.starts_with("https://")
    { return false; }
    let lower = url.to_ascii_lowercase();
    !lower.contains("trailer") && !lower.contains("preview")
        && !lower.split('/').any(|s| matches!(s,"."|".."|"ad"|"ads"|"proxy"|"redirect"|
            "embed"|"drm"|"login"|"account"|"sample"|"encrypted"|"teaser"))
}

fn lang(raw: &str) -> Option<&'static str> {
    let lower = raw.trim().to_ascii_lowercase();
    if lower.contains(['+', '/', ',', '&']) || lower.contains("dual") || lower.contains("multi") {
        return None;
    }
    let label = lower.rsplit(|c: char| !c.is_ascii_alphabetic()).find(|s| !s.is_empty())?;
    match label {
        "hindi"|"hin"|"hi" => Some("hi"), "english"|"eng"|"en" => Some("en"),
        "tamil"|"tam"|"ta" => Some("ta"), "telugu"|"tel"|"te" => Some("te"),
        "kannada"|"kan"|"kn" => Some("kn"), "malayalam"|"mal"|"ml" => Some("ml"),
        "bengali"|"ben"|"bn" => Some("bn"), "marathi"|"mar"|"mr" => Some("mr"),
        "punjabi"|"pan"|"pa" => Some("pa"), "urdu"|"urd"|"ur" => Some("ur"),
        "japanese"|"jpn"|"ja" => Some("ja"), "korean"|"kor"|"ko" => Some("ko"),
        "original" => Some("und"), _ => None,
    }
}

fn caption_lang(raw: &str) -> Option<&str> {
    lang(raw).or_else(|| media::language(raw).filter(|s| {
        s.split(['-','_']).next().is_some_and(|c| (2..=3).contains(&c.len()))
    }))
}

fn video(provider: Provider, url: &str, format: Option<&str>, height: Option<u32>, language: Option<&str>,
    codec: &str) -> Option<Track>
{
    if !unsigned(url) || height.is_some_and(|n| !(720..=65536).contains(&n)) { return None; }
    let audio = language.and_then(lang);
    let codec = match codec.to_ascii_lowercase().as_str() {
        "hevc"|"h265"|"h.265" => "HEVC",
        "h264"|"avc"|"h.264" => "H264",
        "av1" => "AV1",
        _ => "",
    };
    let mut track = media::video(url,format,provider.name(),height,None,audio,codec)?;
    if !codec.is_empty() {
        track.codec = Some(codec.into());
        track.label.push_str(&format!(" · {codec}"));
    }
    if let Some(code) = audio { track.label.push_str(&format!(" · {}", code.to_ascii_uppercase())); }
    Some(track)
}

fn array<'a>(value: &'a Value, key: &str) -> Result<&'a [Value]> {
    match value.get(key) {
        Some(Value::Array(rows)) if rows.len() <= 128 => Ok(rows),
        None | Some(Value::Null) => Ok(&[]),
        _ => Err(Failure::InvalidResponse),
    }
}

fn caption(row: &Value) -> Option<Track> {
    if row.is_object() && !clear(row) { return None; }
    let raw = text(row,2048).or_else(|| {
        ["url","file","src","link","path","source","subtitleUrl","subtitle_url","sub_url"]
            .into_iter().find_map(|key| text(&row[key],2048))
    })?;
    if !unsigned(raw) { return None; }
    let language = ["lang","language","srclang","locale","languageName","language_name","label","name","title"]
        .into_iter().find_map(|k| text(&row[k],48).and_then(caption_lang)).unwrap_or("und");
    media::caption(raw,language,None)
}

// SubtitleKit accepts a single file, a track object or a list. Optional
// caption metadata must not discard an already usable rendition. Walk
// only the selected response and its matching, playable video rows.
fn captions(row: &Value, selected: Selection<'_>, out: &mut Vec<Track>) {
    let Some(fields) = row.as_object() else { return };
    for (key, field) in fields.iter().take(128) {
        if key.len() > 64 || out.len() >= 128 { continue; }
        let key = key.to_ascii_lowercase().replace(['_', '-'], "");
        if !matches!(key.as_str(), "sub" | "track" | "tracks" | "texttracks")
            && !key.ends_with("subs") && !key.contains("subtitle") && !key.contains("caption")
        { continue; }
        let rows = field.as_array().map(Vec::as_slice).unwrap_or(std::slice::from_ref(field));
        for entry in rows.iter().take(128) {
            if out.len() == 128 { return; }
            if let Some(track) = caption(entry)
                && same(entry,selected).is_ok()
                && !out.iter().any(|item| item.url == track.url)
            {
                out.push(track);
            }
        }
    }
}

fn atlantic(body: &str, selected: Selection<'_>) -> Result<Vec<Track>> {
    let root = json(body)?;
    same(&root,selected)?;
    if !clear(&root) { return Err(Failure::Permission); }
    let mut tracks = vec![];
    let mut playable = vec![];
    for entry in array(&root,"tracks")? {
        if !clear(entry) { continue; }
        same(entry,selected)?;
        let Some(url) = text(&entry["url"],2048) else { continue };
        let height = numeric(&entry["quality"]).or_else(|| text(&entry["quality"],48).and_then(media::quality));
        let format = text(&entry["kind"],16).filter(|v| v.eq_ignore_ascii_case("hls"));
        if let Some(mut track) = video(Provider::Atlantic,url,format,height,text(&entry["lang"],48),
            text(&entry["codec"],32).unwrap_or_default())
            && !tracks.iter().any(|item: &Track| item.url == track.url)
        {
            track.size = entry["size"].as_u64().filter(|n| (1..=9_007_199_254_740_991).contains(n));
            tracks.push(track);
            playable.push(entry);
        }
    }
    if tracks.is_empty() { return Err(Failure::Unavailable); }
    let mut subs = vec![];
    captions(&root,selected,&mut subs);
    for entry in playable {
        captions(entry,selected,&mut subs);
    }
    tracks.extend(subs);
    Ok(tracks)
}

fn vidrift_url(raw: &str) -> String {
    if raw.starts_with('/') && !raw.starts_with("//") {
        format!("{}{raw}",Provider::Vidrift.origin())
    } else { raw.to_owned() }
}

fn vidrift(body: &str, selected: Selection<'_>) -> Result<Vec<Track>> {
    // Static public metadata only. The separate credentialed provider API
    // is outside the guest's origin review and is never contacted.
    let mut blocks = body.split("var embedMeta");
    blocks.next();
    let raw = blocks.next().ok_or(Failure::Unavailable)?.trim_start()
        .strip_prefix('=').ok_or(Failure::InvalidResponse)?.trim_start();
    if blocks.next().is_some() { return Err(Failure::InvalidResponse); }
    let data = serde_json::Deserializer::from_str(raw).into_iter::<Value>()
        .next().ok_or(Failure::InvalidResponse)?.map_err(|_| Failure::InvalidResponse)?;
    if !clear(&data) { return Err(Failure::Permission); }
    same(&data,selected)?;
    let rows = array(&data,"orionStreams")?;
    let mut tracks = vec![];
    let mut allow_fallback = true;
    for item in rows {
        if !clear(item) { allow_fallback = false; continue; }
        same(item,selected)?;
        let Some(raw) = text(&item["url"],2048) else { continue };
        let url = vidrift_url(raw);
        if !unsigned(&url) { allow_fallback = false; continue; }
        let height = array(item,"rungs")?.iter().filter_map(|r| numeric(&r["height"])).max();
        if let Some(track) = video(Provider::Vidrift,&url,None,height,text(&item["name"],80),"") {
            tracks.push(track);
        }
    }
    if tracks.is_empty() && allow_fallback && let Some(url) = text(&data["evionUrl"],2048)
        && url.ends_with(".m3u8")
        && let Some(track) = video(Provider::Vidrift,&vidrift_url(url),None,None,None,"")
    { tracks.push(track); }
    Ok(tracks)
}

fn literal_master(body: &str) -> Result<Track> {
    // Older Bingr pages publish one quoted /media/ or /tvshows/ master.
    // Do not synthesize a URL, evaluate code or guess between two masters.
    let lower = body.to_ascii_lowercase();
    if ["widevine","clearkey","playready","encryptedmedia","keysystem",
        "data-drm","data-license","access_token","requiresauth","licenseurl",
        "authorization","requiresheaders","trailer","preview"]
        .iter().any(|key| lower.contains(key))
    { return Err(Failure::Permission); }
    let mut found = None;
    for (n, (at,_)) in body.match_indices("https:").enumerate() {
        if n >= 512 { return Err(Failure::InvalidResponse); }
        if !matches!(body.as_bytes().get(at.wrapping_sub(1)).copied(), Some(b'"' | b'\'')) {
            continue;
        }
        let quote = body.as_bytes()[at - 1] as char;
        let tail = &body[at..];
        let end = tail.len().min(4096);
        let Some(len) = tail.as_bytes()[..end].iter().position(|&b| b == quote as u8) else { continue };
        let literal = &tail[..len];
        if !literal.ends_with(".m3u8") { continue; }
        let url = literal.replace("\\/","/");
        if !url.contains("/media/") && !url.contains("/tvshows/") { continue; }
        if found.as_ref().is_some_and(|prev| prev != &url) {
            return Err(Failure::InvalidResponse);
        }
        found = Some(url);
    }
    let url = found.as_deref().ok_or(Failure::Unavailable)?;
    video(Provider::Bingr,url,None,None,None,"").ok_or(Failure::Unavailable)
}

fn watch_page(raw: &str, selected: Selection<'_>) -> bool {
    let provider = Provider::Bingr;
    let actual = raw.strip_prefix(provider.origin()).unwrap_or(raw);
    // Both a site-relative canonical and an absolute canonical on the
    // reviewed host must still identify this exact watch page.
    actual.strip_suffix('/').unwrap_or(actual) == path(provider, selected)
}

fn bingr(body: &str, selected: Selection<'_>) -> Result<Vec<Track>> {
    for row in web::rows(body, "link[rel='canonical'], meta[property='og:url']",
        &[("", "href"), ("", "content")], 4)?
    {
        let declared = web::field(&row,0).or_else(|| web::field(&row,1));
        if !declared.is_some_and(|value| watch_page(value, selected)) {
            return Err(Failure::Stale);
        }
    }
    // Keep a watch page's explicit video source. Other manifests in ads,
    // recommendations or script blobs cannot select the active episode.
    let players = web::rows(body, "video",
        &[("", "src"), ("", "data-drm"), ("", "data-license"), ("","data-headers")], 16)?;
    if players.is_empty() { return literal_master(body).map(|t| vec![t]); }
    if players.len() != 1 { return Err(Failure::Unavailable); }
    if players[0].iter().skip(1).any(Option::is_some) { return Err(Failure::Permission); }
    let mut urls = BTreeSet::new();
    if let Some(url) = web::field(&players[0],0) { urls.insert(url.to_owned()); }
    for row in web::rows(body, "video source[src]",
        &[("","src"), ("","data-drm"), ("","data-license"), ("","data-headers")],32)?
    {
        if row.iter().skip(1).any(Option::is_some) { continue; }
        if let Some(url) = web::field(&row,0) { urls.insert(url.to_owned()); }
    }
    let mut candidates = urls.iter().filter(|url| url.ends_with(".m3u8"))
        .filter_map(|url| video(Provider::Bingr,url,None,None,None,""));
    let main = candidates.next().ok_or(Failure::Unavailable)?;
    if candidates.next().is_some() { return Err(Failure::InvalidResponse); }
    // Variant, audio and subtitle declarations in the HLS master belong
    // to the reviewed player. No second origin is contacted here.
    Ok(vec![main])
}

pub(super) fn resolve(provider: Provider, choice: Selection<'_>, links: &mut Links) -> Result<()> {
    let body = fetch(provider.origin(),&path(provider,choice))?;
    let tracks = match provider {
        Provider::Bingr => bingr(&body,choice)?,
        Provider::Vidrift => vidrift(&body,choice)?,
        Provider::Atlantic => atlantic(&body,choice)?,
    };
    publish(tracks,links)
}

fn publish(tracks: Vec<Track>, links: &mut Links) -> Result<()> {
    if tracks.is_empty() { return Err(Failure::Unavailable); }
    // Provider selections share a single 64-track budget. All three
    // resolvers put playable media first. Repeats never consume a slot.
    let mut count = 0;
    for track in tracks {
        if links.add(track)? {
            count += 1;
            if count == 64 { break; }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::Work;
    use omnira_source_sdk::templates::media::Edition;

    fn selected() -> Selection<'static> {
        Selection {work:Work::new("series","tt0000001").unwrap(),tmdb:17,slot:Some((2,3))}
    }

    #[test]
    fn a_large_caption_set_keeps_the_video_within_the_provider_budget() {
        let mut tracks = vec![video(Provider::Atlantic,"https://media.test/main.mp4",
            None,Some(1080),Some("Hindi"),"").expect("video")];
        for n in 0..70 {
            let lang = format!("en-{n:03}");
            tracks.push(media::caption(&format!("https://media.test/{n}.vtt"),&lang,None)
                .expect("caption"));
        }
        let mut links = Links::default();
        publish(tracks,&mut links).expect("bounded selection");
        let result = links.segment(Edition::movie(),"renditions").expect("primary");
        assert_eq!(result.tracks.len(),64);
        assert_eq!(result.tracks[0].kind,"video");
        assert_eq!(result.tracks[63].language.as_deref(),Some("en-062"));
    }

    #[test]
    fn different_episodes_and_protected_responses_stay_closed() {
        assert_eq!(path(Provider::Vidrift,selected()),"/embed/tv/17/2/3");
        let mixed = r#"var embedMeta = {"episode":1,"orionStreams":[{"url":"https://media.example.org/video.mp4"}]};"#;
        assert!(matches!(vidrift(mixed,selected()),Err(Failure::Stale)));
        assert!(matches!(atlantic(r#"{"drm":true,"tracks":[]}"#,selected()),Err(Failure::Permission)));
        assert!(matches!(atlantic(r#"{"tracks":[{"url":"https://media.example.org/a.mp4","quality":"480p"}]}"#,selected()),Err(Failure::Unavailable)));
        assert!(!unsigned("https://media.example.org/movie.m3u8?session=synthetic"));
        assert!(!unsigned("https://media.example.org/preview/clip.mp4"));
    }

    #[test]
    fn public_link_metadata_still_belongs_to_the_selected_work() {
        let tv = selected();
        assert!(watch_page("/watch/tv/17/2/3",tv));
        assert!(watch_page("https://bingr.st/watch/tv/17/2/3/",tv));
        for other in ["/watch/movie/17", "/watch/tv/17/2/4", "/watch/tv/17/2/3?slot=1",
            "https://others.example.org/watch/tv/17/2/3", "https://bingr.st.invalid/watch/tv/17/2/3"]
        {
            assert!(!watch_page(other,tv));
        }
        assert!(matches!(same(&serde_json::json!({"type":"movie","tmdbId":17}),tv),
            Err(Failure::Stale)));
        assert!(same(&serde_json::json!({"type":"hls"}),tv).is_ok());
    }

    #[test]
    fn literal_master_is_unique_and_unsigned() {
        let one = r#""https:\/\/media.example.org\/media\/river.m3u8""#;
        assert!(literal_master(one).is_ok());
        let other = r#""https://media.example.org/media/other.m3u8""#;
        assert!(literal_master(&format!("{one} {other}")).is_err());
        assert!(literal_master(&format!("{one} data-drm")).is_err());
    }

    #[test]
    fn static_renditions_keep_their_voice_and_minimum_quality() {
        let body = r#"var embedMeta={"tmdbId":17,"orionStreams":[
            {"url":"/media/low.mp4","rungs":[{"height":480}]},
            {"url":"/media/main.m3u8","name":"Main Hindi","rungs":[{"height":360},{"height":1080}]}
        ]};"#;
        let rows = vidrift(body,selected()).unwrap();
        assert_eq!(rows.len(),1);
        assert_eq!(rows[0].language.as_deref(),Some("hi"));
        assert_eq!(rows[0].label,"1080p · HI");
    }
}
