//! Archive Screen Media. See the shared Archive Screen NOTICE.
//! Only a reviewed resolve reads metadata. All delivery stays with the host.
mod records;

use nextreader_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Failure, RESOLVE},
    content::{Page, Request, Track},
    protocol::SourceManifest,
    simple::encode_query_component,
    templates::{
        extractor,
        media::{self, Edition},
    },
};
use records::{ORIGIN, file_id, number, permitted_file, text};
use std::collections::BTreeSet;

#[derive(Default)]
struct ArchiveMedia;

nextreader_source_sdk::export_extended_source!(ArchiveMedia);

impl Source for ArchiveMedia {
    nextreader_source_sdk::extractor_catalog!();

    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: records::SERVICE.into(),
            name: "Archive Screen Media".into(),
            lang: "en".into(),
            version: 1,
            nsfw: false,
            base_urls: vec![ORIGIN.into()],
            supports_latest: false,
            description: "Resolve one selected Archive Screen original and its public derivatives and captions.".into(),
        }
    }
}

fn locator(item: &str, name: &str) -> String {
    let path = name
        .split('/')
        .map(encode_query_component)
        .collect::<Vec<_>>()
        .join("/");
    format!("{ORIGIN}/download/{item}/{path}")
}

fn selected(key: &str) -> Result<Page, Failure> {
    let (item, id) = records::selection(key)?;
    let data = records::metadata(item)?;
    let original = records::originals(&data)?
        .into_iter()
        .find(|group| group.id == id)
        .ok_or(Failure::Stale)?;
    let mut tracks = Vec::new();
    let mut seen = BTreeSet::new();
    for file in &original.videos {
        let name = permitted_file(&data, file).ok_or(Failure::Permission)?;
        let digest = file_id(file).ok_or(Failure::InvalidResponse)?;
        if !seen.insert(digest) {
            return Err(Failure::InvalidResponse);
        }
        let format = records::video(name).ok_or(Failure::Unsupported)?;
        let dimensions = number(&file["width"]).zip(number(&file["height"]));
        let label = match dimensions {
            Some((_, height)) => format!("{height}p · {format}"),
            None => format.to_uppercase(),
        };
        let mut track = Track::file(digest, "video", &label, locator(item, name));
        track.format = Some(format.into());
        if let Some((width, height)) = dimensions {
            track.width = Some(width);
            track.height = Some(height);
        }
        track.seekable = true;
        tracks.push(track);
    }

    // Require explicit parentage. Titles, basename resemblance and file order
    // cannot bind a caption to an episode in a multi-original record.
    let files = data["files"].as_array().ok_or(Failure::InvalidResponse)?;
    let mut captions = 0;
    for file in files {
        if file["source"] != "derivative" || file["original"].as_str() != Some(original.name) {
            continue;
        }
        let Some(name) = permitted_file(&data, file) else {
            continue;
        };
        let Some((_, ext)) = name.rsplit_once('.') else {
            continue;
        };
        let format = match ext.to_ascii_lowercase().as_str() {
            "vtt" => "vtt",
            "srt" => "srt",
            _ => continue,
        };
        let Some(digest) = file_id(file) else {
            continue;
        };
        if !seen.insert(digest) {
            return Err(Failure::InvalidResponse);
        }
        let lang = text(&file["language"])
            .filter(|s| {
                s.len() <= 64
                    && s.split(['-', '_'])
                        .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric()))
            })
            .unwrap_or("und");
        tracks.push(media::subtitle(digest, lang, format, locator(item, name)));
        captions += 1;
        if captions == 8 {
            break;
        }
    }
    let edition = if number(&original.source["episode"]).is_some() {
        Edition::series()
    } else {
        Edition::movie()
    };
    let title = text(&data["metadata"]["title"]).ok_or(Failure::InvalidResponse)?;
    let label = text(&original.source["title"]).unwrap_or(title);
    let part = edition.part(id, label, vec![edition.segment("video", tracks)]);
    Ok(edition.work(key, title, vec![part]).into())
}

impl ExtendedSource for ArchiveMedia {
    fn capabilities(&self) -> Vec<Capability> {
        let mut features = extractor::required();
        features.push(RESOLVE.required());
        features
    }

    fn resolve(&self, request: &Request) -> Result<Page, Failure> {
        extractor::respond(request, |key, cursor| {
            if cursor.is_some() {
                return Err(Failure::Unsupported);
            }
            selected(key)
        })
    }
}
