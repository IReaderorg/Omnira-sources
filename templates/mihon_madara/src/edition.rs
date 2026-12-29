//! Edition and chapter metadata from Keiyoushi's Madara overrides.
//! Chapter metadata stays attached to the public row selected by its slug.
use super::*;
use omnira_source_sdk::{
    content::{MetadataValue, Part},
    templates::media::volume,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub struct EditionInfo {
    title: Option<String>,
    language: Option<&'static str>,
    direction: Option<&'static str>,
    titles: Vec<String>,
    fields: BTreeMap<String, String>,
    volumes: BTreeMap<String, (u32, String)>,
    notes: BTreeMap<String, BTreeMap<String, String>>,
}

fn translation(slug: &str) -> Option<&'static str> {
    const TRANSLATIONS: &[(&str, &str)] = &[
        ("english", "en"),
        ("espanol", "es"),
        ("francais", "fr"),
        ("italiano", "it"),
        ("portugues", "pt"),
        ("tieng-viet", "vi"),
        ("русский", "ru"),
        ("ไทย", "th"),
        ("中文", "zh"),
        ("日本", "ja"),
        ("한국인", "ko"),
    ];
    TRANSLATIONS.iter().find_map(|&(name, tag)| {
        (slug == name || encode(name).eq_ignore_ascii_case(slug)).then_some(tag)
    })
}

fn volume_number(name: &str) -> Option<u32> {
    let lower = name.to_lowercase();
    for prefix in ["tomo ", "volumen ", "volúmen "] {
        if let Some((_, part)) = lower.split_once(prefix)
            && let Ok(n) = part.split(|c: char| !c.is_ascii_digit()).next()?.parse()
        {
            return Some(n);
        }
    }
    None
}

fn insert(fields: &mut BTreeMap<String, String>, name: &str, field: Option<String>) {
    if let Some(value) = field.filter(|v| !v.is_empty() && v.len() <= 256) {
        fields.insert(name.to_owned(), value);
    }
}

fn count(raw: &str) -> Option<String> {
    let value = raw.split_whitespace().next()?.replace(',', "");
    let (value, factor) = if let Some(v) = value.strip_suffix(['K', 'k']) {
        (v, 1_000.)
    } else if let Some(v) = value.strip_suffix(['M', 'm']) {
        (v, 1_000_000.)
    } else {
        (value.as_str(), 1.)
    };
    let n = value.parse::<f64>().ok()? * factor;
    (n.is_finite() && (0.0..=1e12).contains(&n)).then(|| (n.round() as u64).to_string())
}

impl EditionInfo {
    pub fn set_titles(&mut self, title: String, alternatives: impl IntoIterator<Item = String>) {
        let mut seen = BTreeSet::from([title.to_lowercase()]);
        self.titles = alternatives
            .into_iter()
            .map(|value| value.trim().to_owned())
            .filter(|value| {
                !value.is_empty() && value.len() <= 256 && seen.insert(value.to_lowercase())
            })
            .take(16)
            .collect();
        self.title = Some(title);
    }

    pub(crate) fn series(&mut self, c: &Madara, s: &Site, doc: &Node) -> ResultOf<()> {
        let provider = s.provider();
        self.title = text(doc, c.title)?;
        if preferences::clean_titles(s, false) {
            self.title = self.title.take().map(|v| preferences::strip_version(&v));
        }
        match provider {
            "capibaracomic" => {
                let genres = values(doc, c.genres)?;
                self.direction = [
                    ("Lectura oriental", "rtl"),
                    ("Lectura occidental", "ltr"),
                    ("Webtoon", "vertical"),
                ]
                .into_iter()
                .find_map(|(label, mode)| genres.iter().any(|v| v == label).then_some(mode));
            }
            "nhentaiyaoi" => {
                let mut languages = BTreeSet::new();
                for row in doc.select(".post-content_item")? {
                    if !row.text().contains("Language") {
                        continue;
                    }
                    for link in row.select(".summary-content a[href*='/manga-author/']")? {
                        if let Some(href) = link.attr("href")
                            && let Ok(link) = absolute(s.base, &href)
                            && let Ok(path) = s.path(&link)
                            && let Some(slug) = path.strip_prefix("manga-author/")
                            && let Some(tag) = translation(slug)
                        {
                            languages.insert(tag);
                        }
                    }
                }
                if languages.len() == 1 {
                    self.language = languages.first().copied();
                }
                if languages.len() > 1 {
                    self.fields.insert(
                        "languages".into(),
                        languages.into_iter().collect::<Vec<_>>().join(","),
                    );
                }
            }
            "hentai20ink" => {
                if let Some(title) = &self.title {
                    let lang = if title.ends_with(" Raw") { "ko" } else { "en" };
                    if s.language != "multi" && s.language != lang {
                        return Err(DENIED.into());
                    }
                    self.language = Some(lang);
                }
            }
            "inkapk" => {
                let views = metadata::label_value(doc, ".lbl", "span", "Visualizações")?;
                insert(&mut self.fields, "views", views.as_deref().and_then(count));
            }
            "allporncomic" => {
                self.titles = values(doc, ".mdr-ci-alt")?;
                for (label, key) in [
                    ("Series", "series"),
                    ("Characters", "characters"),
                    ("Groups", "groups"),
                ] {
                    if let Some(row) = metadata::pair(doc, ".mdr-ci-details dt", "dd", label)? {
                        insert(&mut self.fields, key, Some(values(&row, "a")?.join(", ")));
                    }
                }
                insert(
                    &mut self.fields,
                    "followers",
                    text(doc, ".mdc-lib-stat b")?.as_deref().and_then(count),
                );
            }
            "noindexscan" => {
                for row in doc.select(".mch-work__metadata div")? {
                    if text(&row, "dt")?.as_deref() == Some("Nome alternativo") {
                        self.titles = values(&row, "dd")?;
                    }
                }
            }
            "cocomic" => self.titles = values(doc, "p.asura-series-alt-title")?,
            "sacguzellik" => {
                if let Some(value) = text(doc, ".mgcr-modern-manga__alternative")?
                    .filter(|v| Some(v) != self.title.as_ref())
                {
                    self.titles.extend(value.split(", ").map(str::to_owned));
                }
            }
            "dragontranslationorg" => {
                self.titles
                    .extend(metadata::label_value(doc, "span", "span", "Alternativo")?)
            }
            "battleinfivesecondsaftermeeting" => {
                self.titles
                    .extend(metadata::label_value(doc, "h5", "h4", "Alternative")?)
            }
            _ => {}
        }
        if self.titles.is_empty() && !matches!(provider, "webtoonscan" | "mangahot" | "zazamanga") {
            for row in doc.select(".post-content_item")? {
                if text(&row, ".summary-heading")?.is_some_and(|v| v.contains("Alt")) {
                    if let Some(value) =
                        text(&row, ".summary-content")?.filter(|v| Some(v) != self.title.as_ref())
                    {
                        self.titles.push(value);
                    }
                    break;
                }
            }
        }
        if matches!(
            provider,
            "webtoonscan" | "mangahot" | "capibaracomic" | "nanomanga" | "zazamanga"
        ) || s.id == "org.omnira.es.manhwaonline"
        {
            for row in doc.select(".post-content_item")? {
                let Some(label) = text(&row, ".summary-heading")? else {
                    continue;
                };
                let Some(value) = text(&row, ".summary-content")? else {
                    continue;
                };
                match label.trim_end_matches(':').trim() {
                    "Alternative" | "Alternativo" => self
                        .titles
                        .extend(value.split([',', '\n']).map(|v| v.trim().to_owned())),
                    "Release" => insert(&mut self.fields, "release", Some(value)),
                    "Rango" | "Rank" => {
                        let prefix = if provider == "capibaracomic" {
                            "tiene"
                        } else {
                            "it has"
                        };
                        insert(
                            &mut self.fields,
                            "views",
                            value.split_once(prefix).and_then(|(_, n)| count(n)),
                        );
                    }
                    _ => {}
                }
            }
        }
        self.titles.retain(|v| {
            !v.is_empty()
                && v.len() <= 256
                && !matches!(v.as_str(), "Updating" | "Atualizando" | "TBA")
        });
        self.titles.truncate(16);
        let release = match provider {
            "nanomanga" | "capibaracomic" => ".post-content_item a[href*='/manga-release/']",
            "hentaitecanet" => "div.post-status a[href*='/ano/']",
            "zazamanga" => "div.summary-content-release a",
            _ if s.id == "org.omnira.es.manhwaonline" => "a[href*='/manga-release/']",
            _ => "",
        };
        if !release.is_empty() {
            insert(&mut self.fields, "release", text(doc, release)?);
        }
        if s.id == "org.omnira.es.manhwaonline" {
            insert(
                &mut self.fields,
                "followers",
                text(doc, ".add-bookmark .action_detail")?
                    .as_deref()
                    .and_then(count),
            );
        }
        let (score, votes) = match provider {
            "allporncomic" => (".is-rating b", ".is-rating > span"),
            "lgbtics" => ("div.post-total-rating span.score", ""),
            _ => ("#averagerate", "#countrate"),
        };
        let n = text(doc, votes)?.as_deref().and_then(count);
        let require_votes = matches!(provider, "zazamanga" | "hentaitecanet");
        let suppress_zero =
            matches!(provider, "webtoonscan" | "mangahot") && n.as_deref() == Some("0");
        if (!require_votes || n.as_deref().is_some_and(|v| v != "0"))
            && !suppress_zero
            && let Some(rating) = text(doc, score)?
                .and_then(|v| v.parse::<f32>().ok())
                .filter(|r| (0.0..=5.0).contains(r))
        {
            self.fields.insert("rating".into(), rating.to_string());
            self.fields.insert("rating_max".into(), "5".into());
            insert(&mut self.fields, "votes", n);
        }
        Ok(())
    }

    pub(crate) fn index(&mut self, c: &Madara, s: &Site, doc: &Node, book: &str) -> ResultOf<()> {
        let slug = |node: &Node| -> Option<String> {
            let href = attr(node, c.chapter_link, "href").ok()??;
            let link = absolute(book, &href).ok()?;
            Some(s.path(&link).ok()?.rsplit('/').next()?.to_owned())
        };
        if s.provider() == "capibaracomic" {
            for parent in doc.select("li.parent")? {
                let Some(label) = text(&parent, "a.has-child")? else {
                    continue;
                };
                let Some(number) = volume_number(&label) else {
                    continue;
                };
                if label.len() > 128 {
                    continue;
                }
                for row in parent.select(c.chapters)? {
                    if let Some(id) = slug(&row) {
                        self.volumes.insert(id, (number, label.clone()));
                    }
                }
            }
        }
        if s.provider() == "allporncomic" {
            for row in doc.select(c.chapters)? {
                let Some(id) = slug(&row) else {
                    continue;
                };
                let fields = self.notes.entry(id).or_default();
                insert(
                    fields,
                    "views",
                    row.attr("data-views").as_deref().and_then(count),
                );
                insert(fields, "pages", text(&row, ".mdr-ct-pages")?);
            }
        }
        Ok(())
    }

    pub(crate) fn work(self, s: &Site, edition: &Edition<'_>, key: &str, parts: Vec<Part>) -> Work {
        let mut work = edition.work(key, self.title.as_deref().unwrap_or(s.name), parts);
        work.language = self.language.map(String::from).or(work.language);
        work.titles = self.titles;
        if !self.fields.is_empty() {
            work.metadata.insert(
                s.id.into(),
                MetadataValue {
                    version: 1,
                    values: self.fields,
                },
            );
        }
        let mut groups = BTreeSet::new();
        for part in &mut work.parts {
            let Some(id) = part.key.rsplit('/').next() else {
                continue;
            };
            if let Some((number, label)) = self.volumes.get(id) {
                let group = format!("volume-{number}");
                if groups.insert(*number) {
                    work.collections.push(volume(&group, label, Some(*number)));
                }
                part.collection_key = Some(group);
            }
            if let Some(notes) = self.notes.get(id).filter(|v| !v.is_empty()) {
                part.metadata.insert(
                    s.id.into(),
                    MetadataValue {
                        version: 1,
                        values: notes.clone(),
                    },
                );
            }
            if let Some(mode) = self.direction {
                part.direction = Some(mode.into());
            }
            if s.provider() == "mangadistrict" {
                let quality = if id.starts_with("v1-high-quality") {
                    Some("high")
                } else if id.starts_with("v2-full-quality") {
                    Some("full")
                } else {
                    None
                };
                if let Some(value) = quality {
                    let fields =
                        part.metadata
                            .entry(s.id.to_owned())
                            .or_insert_with(|| MetadataValue {
                                version: 1,
                                values: BTreeMap::new(),
                            });
                    fields.values.insert("quality".into(), value.into());
                }
            }
            part.language = match s.provider() {
                "mangaforfree" => Some(
                    (if part.title.contains("Raw") {
                        "ko"
                    } else {
                        "en"
                    })
                    .into(),
                ),
                "manhwaclubnet" => Some(
                    (if part.title.ends_with(" raw") {
                        "ko"
                    } else {
                        "en"
                    })
                    .into(),
                ),
                _ => work.language.clone(),
            };
        }
        work
    }
}

#[cfg(test)]
mod cases {
    use super::*;
    #[test]
    fn alternate_titles_keep_order_without_repeating_the_primary() {
        let mut edition = EditionInfo::default();
        edition.set_titles(
            "Paper Boat".into(),
            [" Paper Boat ", "Barco", "舟", "BARCO", ""].map(String::from),
        );
        assert_eq!(edition.titles, ["Barco", "舟"]);
    }

    #[test]
    fn provider_edition_labels() {
        assert_eq!(translation("tieng-viet"), Some("vi"));
        assert_eq!(translation("中文"), Some("zh"));
        assert_eq!(volume_number("Volúmen 14 – Extra"), Some(14));
        assert_eq!(volume_number("Capítulo 17"), None);
        assert_eq!(count(" 1.2K visitas"), Some("1200".into()));
    }
}
