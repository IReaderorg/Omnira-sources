// SPDX-License-Identifier: Apache-2.0
// Additional public fields for source.content. The legacy index uses the
// original URL, title, upload timestamp and numeric chapter alone.
struct DeferredGallery {
    count: usize,
    image: fn(&str, usize) -> Reply<String>,
}

// The published reader ID can change without changing a library chapter key.
// Use it only in the invocation that re-read that chapter from its parent.
struct IndexedReader {
    id: String,
    pages: fn(&str, &str) -> Reply<Vec<String>>,
}

/// Normalized metadata shared across a series' chapter windows.
pub struct SeriesNames {
    pub title: String,
    pub alternatives: Vec<String>,
}

/// Prepare the parent names once for all chapter rows in a response.
pub fn series_names(
    title: Option<String>,
    names: impl IntoIterator<Item = String>,
) -> Option<std::rc::Rc<SeriesNames>> {
    let title = title?.trim().to_owned();
    if title.is_empty() || title.len() > 512 {
        return None;
    }
    let mut seen = std::collections::BTreeSet::from([title.to_lowercase()]);
    let alternatives = names.into_iter()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty() && s != "-" && s.len() <= 256 && seen.insert(s.to_lowercase()))
        .take(16)
        .collect();
    Some(std::rc::Rc::new(SeriesNames { title, alternatives }))
}

#[derive(Default)]
struct ChapterRow {
    key: String,
    title: String,
    number: Option<f32>,
    date_upload: Option<i64>,
    volume: Option<u32>,
    scanlator: Option<String>,
    deferred: Option<DeferredGallery>,
    reader: Option<IndexedReader>,
    series: Option<std::rc::Rc<SeriesNames>>,
    language: Option<String>,
}

impl From<ChapterRow> for ChapterItem {
    fn from(row: ChapterRow) -> Self {
        Self { key: row.key, title: row.title, number: row.number, date_upload: row.date_upload }
    }
}

fn leading_number(text: &str) -> Option<f32> {
    let text = text.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '.' | ':' | '#'));
    let mut decimal = false;
    let mut digits = String::new();
    for c in text.chars().take(12) {
        if c.is_ascii_digit() { digits.push(c); }
        else if !digits.is_empty() && !decimal && matches!(c, '.' | ',') {
            decimal = true;
            digits.push('.');
        } else { break; }
    }
    digits.parse::<f32>().ok().filter(|n| n.is_finite())
}

fn marked_number(text: &str, markers: &[&str]) -> Option<f32> {
    markers.iter().find_map(|marker| {
        text.match_indices(marker).find_map(|(at, _)|
            if text[..at].ends_with(char::is_alphabetic) { None }
            else { leading_number(&text[at+marker.len()..]) })
    })
}

impl ChapterRow {
    fn fill_numbers(&mut self) {
        let name = self.title.to_lowercase();
        let jp_number = |suffix: char| name.split_once('第').and_then(|(_, rest)| {
            let digits = rest.split_once(suffix)?.0.trim().replace('．', ".");
            digits.parse::<f32>().ok().filter(|n| n.is_finite())
        });
        if self.volume.is_none() {
            self.volume = marked_number(&name, &["volume", "vol", "tomo"])
                .or_else(|| jp_number('巻')).filter(|n| *n > 0.0 && n.fract() == 0.0).map(|n| n as u32);
        }
        self.number = self.number.filter(|n| n.is_finite()).or_else(|| {
            marked_number(&name, &["chapter", "chapitre", "chap", "ch", "capitolo", "capítulo", "capitulo", "cap", "episode", "episodio", "ep", "الفصل", "ตอนที่", "глава"])
                .or_else(|| jp_number('話'))
                .or_else(|| name.strip_prefix('#').and_then(leading_number))
                .or_else(|| name.parse::<f32>().ok().filter(|n| n.is_finite()))
        });
    }

    fn describe(&self, work: &mut Work, part: &mut Part) {
        if work.parts.is_empty() && let Some(series) = &self.series {
            work.title.clone_from(&series.title);
            work.titles.clone_from(&series.alternatives);
        }
        part.number = self.number.map(|v| v.to_string());
        part.scanlator.clone_from(&self.scanlator);
        if let Some(language)=&self.language {
            part.language=Some(language.clone());
            work.language=Some(language.clone());
        }
        if let Some(n) = self.volume {
            let key = format!("volume-{n}");
            if !work.collections.iter().any(|c| c.key == key) {
                work.collections.push(volume(&key, &format!("Volume {n}"), Some(n)));
            }
            part.collection_key = Some(key);
        }
    }
}
