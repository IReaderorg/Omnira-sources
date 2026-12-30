//! Keiyoushi extensions-source@79b9d048914d lib-multisrc/yiimadara, Apache-2.0.
use mihon_madara::*;

const ORDER: Select<'static> = Select {
    id: "sort",
    label: "Sort by",
    options: &[
        ("Default", ""),
        ("Trending", "trending"),
        ("Newest", "latest"),
        ("Rating", "rating"),
        ("A-Z", "alphabet"),
    ],
};
const HOT: Select<'static> = Select {
    id: "sort",
    label: "Sort by",
    options: &[
        ("Default", ""),
        ("Newest", "latest"),
        ("Rating", "rating"),
        ("Most views", "views"),
    ],
};

#[derive(Default)]
pub struct YiiMadara {
    pub directory: &'static str,
    pub path: &'static str,
    pub raw: &'static str,
    pub completed: bool,
    pub search: &'static str,
    pub slash: bool,
    pub page_segment: bool,
    pub dna: bool,
    pub show_raw: bool,
    pub static_genres: bool,
}

impl YiiMadara {
    fn categories(&self) -> Select<'static> {
        let options: &'static [(&str, &str)] = match (self.completed, self.raw) {
            (false, "manhwa-raw") => &[("All", ""), ("Raw", "manhwa-raw")],
            (false, _) => &[("All", ""), ("Raw", "raw")],
            (true, "raw-manhwa") => &[
                ("All", ""),
                ("Completed", "completed"),
                ("Raw", "raw-manhwa"),
            ],
            (true, "manhwa-raw") => &[
                ("All", ""),
                ("Completed", "completed"),
                ("Raw", "manhwa-raw"),
            ],
            _ => &[("All", ""), ("Completed", "completed"), ("Raw", "raw")],
        };
        Select {
            id: "category",
            label: "Category",
            options,
        }
    }

    fn directory_url(
        &self,
        s: &Site,
        listing: &str,
        page: u32,
        f: &[FilterValue],
    ) -> ResultOf<(String, bool)> {
        let base = s.base;
        let genre = if self.static_genres {
            GENRES.selected(f)?.unwrap_or("").to_string()
        } else {
            GenreMenu::YiiMadara.selected(s, f)?
        };
        let category = self.categories().selected(f)?.unwrap_or("");
        let dir = if s.language == "ko" {
            self.raw
        } else {
            self.directory
        };
        let path = if !genre.is_empty() {
            format!("genre/{}", slug(&genre)?)
        } else if !category.is_empty() {
            category.into()
        } else {
            dir.into()
        };
        if path.is_empty() {
            let url = if listing == "popular" {
                format!("{base}/hot-manga?page={page}")
            } else {
                format!("{base}/page/{page}")
            };
            return Ok((url, false));
        }
        let order = match listing {
            "popular" => "trending",
            "latest" => "",
            _ if dir.is_empty() => HOT.selected(f)?.unwrap_or(""),
            _ => ORDER.selected(f)?.unwrap_or(""),
        };
        let segment = if self.page_segment || (self.dna && path == dir) {
            "page/"
        } else {
            ""
        };
        let mut url = format!("{base}/{path}/{segment}{page}");
        if self.slash {
            url.push('/');
        }
        if !order.is_empty() {
            url.push_str(&format!("?orderby={order}"));
        }
        Ok((url, path == self.raw))
    }
}

fn related(s: &Site, key: &str, show_raw: bool) -> ResultOf<Vec<BookItem>> {
    let doc = s.get(key)?;
    let mut books = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for anchor in doc.select(
        ".related-manga a:has(img), .relations-box a:has(img), .relation-content a:has(img)",
    )? {
        let Some(href) = anchor.attr("href") else {
            continue;
        };
        let Ok(url) = absolute(key, &href) else {
            continue;
        };
        let Ok(path) = s.path(&url) else {
            continue;
        };
        if !seen.insert(path.to_owned()) {
            continue;
        }
        let Some(title) = anchor
            .attr("title")
            .filter(|t| !t.trim().is_empty())
            .or(attr(&anchor, "img", "alt")?)
        else {
            continue;
        };
        let raw = path.ends_with("-raw") || title.to_lowercase().ends_with(" raw");
        if !show_raw && s.language != "multi" && (s.language == "ko") != raw {
            continue;
        }
        books.push(BookItem {
            key: url,
            title,
            author: None,
            cover_url: cover(s, &anchor, "img", key)?,
        });
        if books.len() == 128 {
            break;
        }
    }
    Ok(books)
}

impl Reader for YiiMadara {
    fn recommendations(&self) -> Option<RelatedHandler> {
        if self.show_raw {
            Some(|s, key| related(s, key, true))
        } else {
            Some(|s, key| related(s, key, false))
        }
    }
    fn direct_directory(&self) -> Option<&'static str> {
        Some(self.path)
    }

    fn illustrated_index(
        &self,
        s: &Site,
        key: &str,
        info: &mut EditionInfo,
    ) -> ResultOf<Vec<ChapterItem>> {
        indexed_rows(s, key, false, Some(info))
    }

    fn trailing_slash(&self) -> bool {
        self.slash
    }

    fn filters(&self, _: &Site) -> Vec<FilterDef> {
        let mut fields = vec![
            if self.static_genres {
                GENRES.definition()
            } else {
                input("genre", "Genre slug or @name")
            },
            self.categories().definition(),
            if self.directory.is_empty() {
                HOT.definition()
            } else {
                ORDER.definition()
            },
        ];
        if !self.static_genres {
            GenreMenu::YiiMadara.fields(&mut fields);
        }
        fields
    }

    fn browse(
        &self,
        s: &Site,
        listing: &str,
        page: u32,
        q: &str,
        f: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let (url, raw) = if q.is_empty() {
            self.directory_url(s, listing, page, f)?
        } else {
            let slash = if self.slash { "/" } else { "" };
            let value = encode(&q.replace('\'', "’"));
            (
                format!(
                    "{}/search{slash}?{}={value}&page={page}",
                    s.base, self.search
                ),
                false,
            )
        };
        let doc = s.get(&url)?;
        if page == 1 && !self.static_genres {
            GenreMenu::YiiMadara.observe(s, &doc);
        }
        let mut books = cards(
            s,
            &doc,
            &url,
            "div.page-item, div.page-item-detail, div.home-item, div.manga-item",
            "h3 a",
            "img",
        )?;
        books.retain(|b| {
            let untranslated = b.key.trim_end_matches('/').ends_with("-raw")
                || b.title.to_lowercase().ends_with(" raw");
            self.show_raw
                || raw
                || match s.language {
                    "en" => !untranslated,
                    "ko" => untranslated,
                    _ => true,
                }
        });
        Ok(BookPage {
            books,
            has_next_page: doc.select_first("#blog-pager li.next a")?.is_some(),
        })
    }

    fn details(&self, s: &Site, key: &str) -> ResultOf<BookDetails> {
        if s.path(key)?.split('/').next() != Some(self.path) {
            return Err(DENIED.into());
        }
        details(s, key, false)
    }

    fn chapters(&self, s: &Site, key: &str) -> ResultOf<Vec<ChapterItem>> {
        chapter_rows(s, key, false)
    }

    fn images(&self, s: &Site, key: &str) -> ResultOf<Vec<String>> {
        images(&s.get(key)?, key, ".read-content img", &["data-src", "src"])
    }
}

pub fn chapter_rows(s: &Site, key: &str, manga: bool) -> ResultOf<Vec<ChapterItem>> {
    indexed_rows(s, key, manga, None)
}

fn series_title(doc: &Node, manga: bool) -> ResultOf<Option<String>> {
    if manga {
        return text(
            doc,
            "h1.main-info-title, .post-title h1, .manga-detail .info h1",
        );
    }
    let Some(heading) = doc.select_first(".post-title h1")? else {
        return Ok(None);
    };
    let title = heading.text();
    let mut title = title.trim();
    // YiiMadara embeds an age badge in some headings. Keep literal title text.
    if let Some(name) = title
        .strip_prefix("18+")
        .or_else(|| title.strip_suffix("18+"))
        && !name.trim().is_empty()
        && heading
            .select("h1 > *")?
            .iter()
            .any(|n| n.text().trim() == "18+")
    {
        title = name.trim();
    }
    Ok((!title.is_empty()).then(|| title.to_owned()))
}

pub fn indexed_rows(
    s: &Site,
    key: &str,
    manga: bool,
    info: Option<&mut EditionInfo>,
) -> ResultOf<Vec<ChapterItem>> {
    let response = s.request(HostHttpRequest::get(key))?;
    let doc = document(&response.body)?;
    if let Some(info) = info {
        if let Some(title) = series_title(&doc, manga)? {
            let mut other = None;
            for row in doc.select(".main-info-list li, .post-content_item, .info-item")? {
                if text(&row, ".summary-heading, b, h5, span.sh")?
                    .is_some_and(|label| label.to_lowercase().starts_with("alternative"))
                {
                    other = text(&row, ".summary-content, h4, span:not(.sh), i")?;
                    break;
                }
            }
            if other.is_none() && manga {
                other = text(&doc, ".main-info-list li > h4, .manga-detail .info h6")?;
            }
            info.set_titles(
                title,
                other.filter(|v| !matches!(v.as_str(), "Updating" | "N/A")),
            );
        }
    }
    let schema = if manga {
        ChapterRows {
            row: "ul.chapter-list li, ul.row-content-chapter li, .list-items li.item",
            link: "a[href]",
            title: ".chapter-name, .item a > span:first-child",
            date: ".ct-update, .chapter-time, .item a > span:nth-child(2)",
        }
    } else {
        ChapterRows {
            row: "ul.row-content-chapter li",
            link: "a",
            title: "",
            date: ".chapter-time",
        }
    };
    let mut result = schema.parse_response(s, &doc, key, &response)?;
    if result.is_empty() {
        return Err(INVALID.into());
    }
    result.reverse();
    Ok(result)
}

pub fn details(s: &Site, key: &str, manga: bool) -> ResultOf<BookDetails> {
    let doc = s.get(key)?;
    let (poster, synopsis, rows) = if manga {
        (
            "img.img-cover, .summary_image img, .manga-detail .poster img",
            ".short-desc-content, .dsct, .description-summary",
            ".main-info-list li, .post-content_item, .info-item",
        )
    } else {
        (
            ".summary_image img",
            ".dsct, .ss-manga, .post-content_item .entry-content",
            ".post-content_item, .minfo",
        )
    };
    let mut people = vec![];
    let mut genres = vec![];
    let mut status = None;
    for row in doc.select(rows)? {
        let label = text(&row, ".summary-heading, b, h5, span.sh")?.unwrap_or_else(|| row.text());
        let label = label.trim().to_lowercase();
        let mut items = values(&row, "a")?;
        if items.is_empty() {
            let selector = if manga {
                ".summary-content, h5 + *, span.sh + *, i, h4, span:not(.sh)"
            } else {
                ".summary-content, i, h4, span:not(.sh)"
            };
            let raw = text(&row, selector)?.unwrap_or_else(|| row.text());
            items.extend(raw.split(',').map(|v| v.trim().to_owned()));
        } else if manga {
            // YiiManga puts the comma separator inside a span in each link.
            for name in &mut items {
                name.truncate(name.trim_end_matches(',').trim_end().len());
            }
        }
        items.retain(|v| !matches!(v.as_str(), "" | "N/A" | "Updating"));
        if label.starts_with("auth") || label.starts_with("autor") || label.starts_with("artist") {
            people.extend(items);
        } else if label.starts_with("genre")
            || label.starts_with("género")
            || label.starts_with("type")
        {
            genres.extend(items);
        } else if label.starts_with("status") || label.starts_with("estado") {
            status = items.pop();
        }
    }
    if status.is_none() && manga {
        status = text(&doc, ".manga-detail .info p.type")?;
    }
    Ok(BookDetails {
        key: key.into(),
        title: series_title(&doc, manga)?.ok_or(INVALID)?,
        author: (!people.is_empty()).then(|| people.join(", ")),
        genres,
        status,
        description: paragraph(&doc, synopsis)?,
        cover_url: cover(s, &doc, poster, key)?,
    })
}

const GENRES: Select<'static> = Select {
    id: "genre",
    label: "Genre",
    options: &[
        ("All", ""),
        ("Action", "action"),
        ("Adult", "adult"),
        ("Adventure", "adventure"),
        ("BL", "bl"),
        ("Comedy", "comedy"),
        ("Drama", "drama"),
        ("Ecchi", "ecchi"),
        ("Family", "family"),
        ("Fantasy", "fantasy"),
        ("Gender Bender", "gender-bender"),
        ("GL", "gl"),
        ("Harem", "harem"),
        ("Hentai", "hentai"),
        ("Historical", "historical"),
        ("Horror", "horror"),
        ("Isekai", "isekai"),
        ("Josei", "josei"),
        ("Magic", "magic"),
        ("Manhua", "manhua"),
        ("Manhwa", "manhwa"),
        ("Martial Arts", "martial-arts"),
        ("Mature", "mature"),
        ("Mystery", "mystery"),
        ("Psychological", "psychological"),
        ("Romance", "romance"),
        ("School Life", "school-life"),
        ("Sci-Fi", "sci-fi"),
        ("Seinen", "seinen"),
        ("Shoujo", "shoujo"),
        ("Shounen", "shounen"),
        ("Slice of Life", "slice-of-life"),
        ("Smut", "smut"),
        ("Sports", "sports"),
        ("Supernatural", "supernatural"),
        ("Thriller", "thriller"),
        ("Tragedy", "tragedy"),
        ("Uncensored", "uncensored"),
        ("Yaoi", "yaoi"),
        ("Yuri", "yuri"),
    ],
};
