// SPDX-License-Identifier: GPL-3.0-or-later
//! Kitsu can return thousands of videos in one response. Decode coordinates
//! without a JSON map per row, then materialize only the selected page.
use super::{
    MAX_ROWS, PAGE_PARTS, Title, builtin, catalog, episode_coordinates, offset, project_index,
};
use omnira_source_sdk::{capabilities::Failure, content::Page};
use serde::{Deserialize, Deserializer, de};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

pub(super) fn fields() -> Vec<&'static str> {
    // Only the TV resolver looks up individual episodes by broadcast date.
    catalog::INDEX_FIELDS
        .iter()
        .copied()
        .filter(|key| !matches!(*key, "meta.videos.firstAired" | "meta.videos.released"))
        .collect()
}

#[derive(Deserialize)]
struct Meta {
    #[serde(deserialize_with = "videos")]
    videos: Vec<Video>,
    #[serde(flatten)]
    header: Map<String, Value>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Video {
    id: Value,
    season: Value,
    episode: Value,
    number: Value,
    title: Value,
    name: Value,
    #[serde(rename = "type")]
    kind: Value,
    imdb_id: Value,
    #[serde(rename = "imdbSeason")]
    imdb_season: Value,
    #[serde(rename = "imdbEpisode")]
    imdb_episode: Value,
    streams: Value,
}

// A derived struct alone also accepts positional arrays. An array must
// never be interpreted as an episode with a named identity.
struct Record(Video);

impl<'de> Deserialize<'de> for Record {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Object;

        impl<'de> de::Visitor<'de> for Object {
            type Value = Record;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("an episode object")
            }

            fn visit_map<A: de::MapAccess<'de>>(self, map: A) -> Result<Record, A::Error> {
                Video::deserialize(de::value::MapAccessDeserializer::new(map)).map(Record)
            }
        }
        d.deserialize_map(Object)
    }
}

fn videos<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Video>, D::Error> {
    struct Rows;

    impl<'de> de::Visitor<'de> for Rows {
        type Value = Vec<Video>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("an episode list")
        }

        fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<Vec<Video>, A::Error> {
            let mut rows = Vec::new();
            while let Some(row) = seq.next_element::<Option<Record>>()? {
                if rows.len() == MAX_ROWS {
                    return Err(de::Error::custom("too many videos"));
                }
                rows.push(row.map(|r| r.0).unwrap_or_default());
            }
            Ok(rows)
        }
    }
    d.deserialize_seq(Rows)
}

impl Video {
    fn selected(self, s: u32, n: u32) -> Value {
        let mut row = Map::new();
        row.insert("season".into(), s.into());
        row.insert("episode".into(), n.into());
        for (name, value) in [
            ("id", self.id),
            ("number", self.number),
            ("type", self.kind),
            ("title", self.title),
            ("name", self.name),
            ("imdb_id", self.imdb_id),
            ("imdbSeason", self.imdb_season),
            ("imdbEpisode", self.imdb_episode),
            ("streams", self.streams),
        ] {
            if !value.is_null() {
                row.insert(name.into(), value);
            }
        }
        Value::Object(row)
    }
}

pub(super) fn page(
    item: Title<'_>,
    text: &str,
    services: &[(u8, String)],
    providers: bool,
    cursor: Option<&str>,
) -> Result<Page, Failure> {
    // Both decoders have already checked the returned work identity here.
    // Apply any explicitly reviewed mapping before counting server choices.
    let render = |meta: &Value, local_cursor: Option<&str>, window: Option<(usize, usize)>| {
        let mut options = builtin::Providers::new(providers, item, meta);
        if let Some(offers) = &mut options.offers {
            offers.mapping = crate::crosswalk::Mapping::for_page(
                item.id,
                cursor.is_some(),
                meta["type"] == "movie",
            );
            if !meta["imdb_id"].is_null()
                && meta["imdb_id"].as_str().is_none_or(|native| {
                    !catalog::imdb_title(native)
                        || offers
                            .mapping
                            .imdb
                            .as_deref()
                            .is_some_and(|other| native != other)
                })
            {
                offers.mapping = Default::default();
            }
        }
        let mut result = project_index(item, meta, services, true, &options, local_cursor)?;
        if let Some((start, total)) = window {
            // Season and choice limits can shorten a page. Advance by emitted rows.
            let end = start + result.work.parts.len();
            if end < total {
                let last = result.work.parts.last().ok_or(Failure::Unavailable)?;
                result.next_cursor = Some(format!("{end}.{}", last.key));
            }
        }
        if cursor.is_none()
            && result.next_cursor.is_some()
            && let Some(offers) = options.offers
        {
            let _ = offers.mapping.remember(item.id);
        }
        Ok(result)
    };
    // Keep the regular movie/trailer and malformed-row handling. No branch
    // retries HTTP or substitutes a different title.
    let ordinary = || {
        let body = serde_json::from_str(text).map_err(|_| Failure::InvalidResponse)?;
        let meta = item.validated(body)?;
        render(&meta, cursor, None)
    };
    if text.len() < 48 * 1024 {
        return ordinary();
    }
    let Ok(mut response) = serde_json::from_str::<BTreeMap<String, Meta>>(text) else {
        return ordinary();
    };
    let meta = response.remove("meta").ok_or(Failure::InvalidResponse)?;
    let mut header = Map::new();
    header.insert("meta".into(), Value::Object(meta.header));
    let mut head = item.validated(Value::Object(header))?;
    if head["type"] == "movie" {
        return ordinary();
    }
    let mut seen = BTreeMap::<u32, usize>::new();
    let mut order = Vec::with_capacity(meta.videos.len());
    let mut videos = meta.videos;
    for i in 0..videos.len() {
        let (earlier, rest) = videos.split_at_mut(i);
        let v = &mut rest[0];
        let Some((s, n)) =
            episode_coordinates(item, &v.id, &v.season, &v.episode, &v.number, &v.kind)
        else {
            continue;
        };
        if let Some(&first) = seen.get(&n) {
            // The compact long-list path projects only one row per absolute
            // episode. Preserve its mapping while recovering a missing file.
            let (first_season, _, index) = order[first];
            if first_season == s
                && let Some(streams) = v.streams.as_array()
            {
                let id = super::episode_id(item, s, n);
                let previous: &mut Video = &mut earlier[index];
                if super::direct_streams(streams, &id)
                    && !super::direct_streams(
                        previous.streams.as_array().map_or(&[], Vec::as_slice),
                        &id,
                    )
                {
                    previous.streams = std::mem::take(&mut v.streams);
                }
            }
        } else {
            seen.insert(n, order.len());
            order.push((s, n, i));
        }
    }
    order.sort_unstable();
    let start = offset(cursor, order.len(), |i, key| {
        let (s, n, _) = order[i];
        key == format!("s{s}-e{n}")
    })?;
    let selected = order[start..]
        .iter()
        .take(PAGE_PARTS)
        .map(|&(s, n, i)| std::mem::take(&mut videos[i]).selected(s, n))
        .collect();
    head["videos"] = Value::Array(selected);
    render(&head, None, Some((start, order.len())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::index_page;
    use serde_json::json;

    #[test]
    fn long_kitsu_lookup_matches_regular_pages_and_rejects_stale_coordinates() {
        let item = Title::parse("anime/990012/").unwrap();
        let mut videos = (1..=1421)
            .rev()
            .map(|n| {
                json!({
                    "id":format!("kitsu:990012:{n}"), "number":n,
                    "title":format!("Episode {n}"), "imdb_id":"tt999",
                    "imdbSeason":4, "imdbEpisode":n, "season":1
                })
            })
            .collect::<Vec<_>>();
        videos.extend([
            json!({"id":"kitsu:990013:1422","number":1422}),
            json!({"id":"kitsu:990012:1200","number":1200,"title":"Duplicate"}),
            Value::Null,
        ]);
        videos[221]["streams"] =
            json!([{"url":format!("{}/stale.mp4",catalog::META),"videoId":"kitsu:990012:1201"}]);
        videos[1422]["streams"] =
            json!([{"url":format!("{}/file.mp4",catalog::META),"videoId":"kitsu:990012:1200"}]);
        let meta = json!({"id":"kitsu:990012", "type":"series", "name":"Show", "videos":videos});
        let text = json!({"meta":meta}).to_string();
        let services = [(1, "first.test".into()), (2, "second.test".into())];
        let mut cursor = None;
        let mut count = 0;
        loop {
            let result = page(item, &text, &services, true, cursor.as_deref()).unwrap();
            let expected =
                index_page(item, &meta, &services, true, true, cursor.as_deref()).unwrap();
            assert_eq!(result.next_cursor, expected.next_cursor);
            assert_eq!(
                serde_json::to_value(&result.work).unwrap(),
                serde_json::to_value(&expected.work).unwrap()
            );
            if let Some(part) = result.work.parts.iter().find(|part| part.key == "s1-e1200") {
                assert_eq!(
                    part.segments[0].tracks[0].deferred_key.as_deref(),
                    Some("links.v1.direct.anime.kitsu.990012.1200")
                );
            }
            count += result.work.parts.len();
            assert!(count <= 1421);
            cursor = result.next_cursor;
            if cursor.is_none() {
                break;
            }
        }
        assert_eq!(count, 1421);
        assert!(matches!(
            page(item, &text, &services, true, Some("1199.s1-e1200")),
            Err(Failure::Stale)
        ));
        let other = Title::parse("anime/990013/").unwrap();
        assert!(matches!(
            page(other, &text, &services, true, None),
            Err(Failure::Stale)
        ));
    }
}
