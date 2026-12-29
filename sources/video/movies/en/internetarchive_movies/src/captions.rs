//! Bind sidecars to their media file, never to the item's array position.
use super::{ArchiveFile, SITE, encode_path_segments, make_unique_key, media, sanitize_key};
use omnira_source_sdk::content::Track;
use std::collections::{BTreeMap, HashSet};

type Group<'a> = Vec<(&'a ArchiveFile, &'static str)>;

fn stem(path: &str) -> &str {
    match path.rsplit_once('.') {
        Some((stem, ext)) if !ext.contains('/') => stem,
        _ => path,
    }
}

fn language(value: &str) -> Option<&str> {
    let (language, region) = match value.split_once('-') {
        Some((code, tag)) => (code, Some(tag)),
        None => (value, None),
    };
    ((2..=3).contains(&language.len())
        && language.bytes().all(|c| c.is_ascii_alphabetic())
        && region.is_none_or(|tag| tag.len() == 2 && tag.bytes().all(|c| c.is_ascii_alphabetic())))
    .then_some(value)
}

fn tagged(path: &str) -> Option<(&str, &str)> {
    let (base, tag) = path.rsplit_once(['.', '_', '-'])?;
    if let Some((prefix, country)) = path.rsplit_once('-')
        && country.len() == 2
        && let Some((before, _)) = prefix.rsplit_once(['.', '_', '-'])
        && let Some(locale) = language(&path[before.len() + 1..])
    {
        return Some((before, locale));
    }
    Some((base, language(tag)?))
}

pub(super) fn by_part(
    id: &str,
    groups: &BTreeMap<String, Group<'_>>,
    subtitles: Group<'_>,
) -> BTreeMap<String, Vec<Track>> {
    let mut result = BTreeMap::<String, Vec<Track>>::new();
    if subtitles.is_empty() {
        return result;
    }
    let mut aliases = BTreeMap::<&str, Option<&str>>::new();
    for (group, files) in groups {
        for (file, _) in files {
            for name in [Some(file.name.as_str()), file.original.as_deref()]
                .into_iter()
                .flatten()
            {
                let reference = aliases.entry(stem(name)).or_insert(Some(group.as_str()));
                if *reference != Some(group.as_str()) {
                    *reference = None;
                }
            }
        }
    }

    let mut keys = HashSet::new();
    for (i, (file, format)) in subtitles.into_iter().enumerate() {
        let base = stem(&file.name);
        let labelled = tagged(base);
        let owners = [
            Some(base),
            labelled.map(|(prefix, _)| prefix),
            file.original.as_deref().map(stem),
        ];
        let mut matches = owners
            .into_iter()
            .flatten()
            .filter_map(|name| aliases.get(name).copied());
        let group = match matches.next() {
            Some(Some(group)) if matches.all(|other| other == Some(group)) => group,
            None if groups.len() == 1 => {
                let Some(group) = groups.keys().next() else {
                    continue;
                };
                group.as_str()
            }
            _ => continue,
        };
        let captions = result.entry(group.to_owned()).or_default();
        if captions.len() == 8 {
            continue;
        }
        let tag = file
            .language
            .as_ref()
            .and_then(|v| v.as_str())
            .and_then(language)
            .or_else(|| {
                labelled
                    .filter(|(name, _)| aliases.get(name) == Some(&Some(group)))
                    .map(|(_, tag)| tag)
            })
            .unwrap_or("und");
        let key = make_unique_key(
            format!("sub-{}", sanitize_key(&file.name, &(i + 1).to_string())),
            &mut keys,
        );
        let url = format!("{SITE}/download/{id}/{}", encode_path_segments(&file.name));
        captions.push(media::subtitle(&key, tag, format, url));
    }
    result
}
