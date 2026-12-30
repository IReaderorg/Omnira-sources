//! Keiyoushi extensions-source@79b9d048914d lib-multisrc/zinmangaart, Apache-2.0.
use mihon_madara::*;
use serde_json::Value;

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort by",
    options: &[
        ("Most Views", "views"),
        ("Relevance", ""),
        ("Latest", "latest"),
        ("A-Z", "alphabet"),
        ("Rating", "rating"),
        ("Trending", "trending"),
        ("New", "new-manga"),
    ],
};
const ADULT: Select<'static> = Select {
    id: "adult",
    label: "Adult content",
    options: &[("All", ""), ("None", "0"), ("Only", "1")],
};
const STATES: &[(&str, &str)] = &[
    ("Ongoing", "ongoing"),
    ("Completed", "completed"),
    ("New", "new"),
    ("Drop", "drop"),
];

#[derive(Default)]
pub struct ZinMangaArt {
    pub home: bool,
    // Legacy path/path and canonical slug/slug resolve to the same absolute URLs.
    pub legacy_chapter_slug: bool,
}

fn work<'a>(s: &Site, key: &'a str) -> ResultOf<&'a str> {
    slug(s.path(key)?.strip_prefix("manga/").ok_or(DENIED)?)
}

fn related(s: &Site, key: &str) -> ResultOf<Vec<BookItem>> {
    work(s, key)?;
    let doc = s.get(key)?;
    let mut results = cards(
        s,
        &doc,
        key,
        ".related-manga .related-reading-wrap",
        ".post-title a, .widget-title a",
        "img",
    )?;
    for row in &mut results {
        let name = work(s, &row.key)?;
        row.key = format!("{}/manga/{name}", s.base);
    }
    Ok(results)
}

impl Reader for ZinMangaArt {
    fn recommendations(&self) -> Option<RelatedHandler> {
        Some(related)
    }
    fn direct_directory(&self) -> Option<&'static str> {
        Some("manga")
    }

    fn illustrated_index(
        &self,
        s: &Site,
        key: &str,
        info: &mut EditionInfo,
    ) -> ResultOf<Vec<ChapterItem>> {
        work(s, key)?;
        let doc = s.get(key)?;
        if let Some(title) = text(&doc, "div.post-title h1")? {
            let mut alternate = String::new();
            for row in doc.select(".tab-summary .post-content_item")? {
                if text(&row, ".summary-heading h5")?.is_some_and(|h| h.contains("Alternative")) {
                    alternate = text(&row, ".summary-content")?.unwrap_or_default();
                    break;
                }
            }
            info.set_titles(title, alternate.split([',', ';', '/']).map(str::to_owned));
        }
        self.chapters(s, key)
    }

    fn trailing_slash(&self) -> bool {
        false
    }

    fn filters(&self, _: &Site) -> Vec<FilterDef> {
        let mut filters = vec![
            SORT.definition(),
            input("genre", "Genre slugs or @names, comma separated"),
            FilterDef::Toggle {
                id: "all_genres".into(),
                label: "Match every genre".into(),
                default: false,
            },
            input("author", "Author"),
            input("artist", "Artist"),
            input("release", "Year"),
            ADULT.definition(),
        ];
        for &(label, id) in STATES {
            filters.push(FilterDef::Toggle {
                id: id.into(),
                label: label.into(),
                default: false,
            });
        }
        GenreMenu::Zin { home: self.home }.fields(&mut filters);
        filters
    }

    fn browse(
        &self,
        s: &Site,
        listing: &str,
        page: u32,
        q: &str,
        f: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let mut url = format!("{}{}", s.base, if self.home { "/home" } else { "/" });
        if page > 1 {
            url = format!("{}/page/{page}", url.trim_end_matches('/'));
        }
        let mut form = Form::default();
        form.add("s", q);
        form.add("post_type", "wp-manga");
        let menu = GenreMenu::Zin { home: self.home };
        for genre in menu
            .selected(s, f)?
            .split(',')
            .map(str::trim)
            .filter(|g| !g.is_empty())
        {
            form.add("genre[]", slug(genre)?);
        }
        form.add(
            "op",
            if field(f, "all_genres") == "true" {
                "1"
            } else {
                ""
            },
        );
        for id in ["author", "artist", "release"] {
            form.add(id, field(f, id));
        }
        form.add("adult", ADULT.selected(f)?.unwrap_or(""));
        for &(_, id) in STATES {
            if field(f, id) == "true" {
                form.add("status[]", id);
            }
        }
        form.add(
            "orderby",
            match listing {
                "popular" => "views",
                "latest" => "latest",
                _ => SORT.selected(f)?.unwrap_or("views"),
            },
        );
        let url = form.url(&url);
        let doc = s.get(&url)?;
        if page == 1 {
            menu.observe(s, &doc);
        }
        let mut books = cards(
            s,
            &doc,
            &url,
            "div.page-item-detail, div.c-tabs-item__content",
            ".post-title a, .widget-title a",
            "img",
        )?;
        for book in &mut books {
            let name = work(s, &book.key)?;
            book.key = format!("{}/manga/{name}", s.base);
        }
        Ok(BookPage {
            books,
            has_next_page: doc.select_first("a[aria-label=Next]")?.is_some(),
        })
    }

    fn details(&self, s: &Site, key: &str) -> ResultOf<BookDetails> {
        work(s, key)?;
        let doc = s.get(key)?;
        let mut author = None;
        for script in doc.select("script[type='application/ld+json']")? {
            let Ok(json) = serde_json::from_str::<Value>(&script.text()) else {
                continue;
            };
            if json["@type"] != "Book" {
                continue;
            }
            if let Some(items) = json["author"].as_array() {
                let names: Vec<_> = items.iter().filter_map(|v| v["name"].as_str()).collect();
                if !names.is_empty() {
                    author = Some(utilities::entities(&names.join(", "))?);
                }
            }
            break;
        }
        let mut status = None;
        for row in doc.select(".post-status .post-content_item")? {
            if text(&row, ".summary-heading h5")?.as_deref() == Some("Status") {
                status = text(&row, ".summary-content")?;
            }
        }
        // Credits and notes share the summary block with the plot.
        let headings = doc.select(".description-summary .summary__content h3:has(+ *)")?;
        let description = headings
            .into_iter()
            .zip(doc.select(".description-summary .summary__content h3 + *")?)
            .find(|(heading, _)| heading.text().to_ascii_lowercase().contains("main plot"))
            .map(|(_, value)| value.text().trim().to_owned())
            .filter(|v| !matches!(v.as_str(), "" | "No synopsis available" | "N/A"));
        Ok(BookDetails {
            key: key.into(),
            title: text(&doc, "div.post-title h1")?.ok_or(INVALID)?,
            author,
            status,
            description,
            genres: values(&doc, ".tab-summary .genres-content a")?,
            cover_url: cover(s, &doc, ".summary_image img", key)?,
        })
    }

    fn chapters(&self, s: &Site, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let name = work(s, key)?;
        let mut chapters = vec![];
        let mut seen = std::collections::BTreeSet::new();
        let mut total = None;
        for page in 1..=32 {
            let url = format!(
                "{}/api/comics/{name}/chapters?per_page=100&order=desc&page={page}",
                s.base
            );
            let r = s.request(HostHttpRequest::get(url))?;
            let json: Value = serde_json::from_str(&r.body).map_err(|_| INVALID)?;
            let data = &json["data"];
            let last = data["last_page"].as_u64().ok_or(INVALID)?;
            if !(1..=32).contains(&last) {
                return Err(LIMIT.into());
            }
            if total.replace(last).is_some_and(|n| n != last) {
                return Err("source.stale".into());
            }
            let rows = data["chapters"].as_array().ok_or(INVALID)?;
            if rows.len() > 100 || rows.is_empty() {
                return Err(INVALID.into());
            }
            let dates: Vec<_> = rows
                .iter()
                .map(|x| x["updated_at"].as_str().unwrap_or(""))
                .collect();
            let timestamps = if dates.iter().all(|v| v.is_empty()) {
                vec![None; rows.len()]
            } else {
                utilities::dates(&dates, None)?
            };
            for (i, row) in rows.iter().enumerate() {
                let part = slug(row["chapter_slug"].as_str().ok_or(INVALID)?)?;
                if !seen.insert(part.to_owned()) {
                    return Err("source.stale".into());
                }
                let slash = if self.legacy_chapter_slug { "/" } else { "" };
                chapters.push(ChapterItem {
                    key: format!("{}/manga/{name}/{part}{slash}", s.base),
                    title: row["chapter_name"]
                        .as_str()
                        .filter(|v| !v.is_empty())
                        .ok_or(INVALID)?
                        .into(),
                    number: row["chapter_num"]
                        .as_f64()
                        .map(|n| n as f32)
                        .filter(|n| n.is_finite()),
                    date_upload: timestamps.get(i).copied().flatten(),
                });
            }
            if page == last {
                break;
            }
        }
        chapters.reverse();
        Ok(chapters)
    }

    fn images(&self, s: &Site, key: &str) -> ResultOf<Vec<String>> {
        let path = s.path(key)?.strip_prefix("manga/").ok_or(DENIED)?;
        let (series, chapter) = path.split_once('/').ok_or(DENIED)?;
        slug(series)?;
        slug(chapter)?;
        images(
            &s.get(key)?,
            key,
            ".reading-content .page-break img",
            &["src"],
        )
    }
}
