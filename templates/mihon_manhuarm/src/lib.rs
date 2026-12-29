//! Public metadata only. Keiyoushi extensions-source@79b9d048914d
//! lib-multisrc/manhuarm and src/en/mangamtl, Apache-2.0.
//! The upstream session reader is protected. Do not open it or send translations.
use mihon_madara::*;

#[derive(Default)]
pub struct Manhuarm {
    pub mtl: bool,
}

const TYPES: &[(&str, &str)] = &[
    ("Manga", "manga"),
    ("Manhwa", "manhwa"),
    ("Manhua", "manhua"),
    ("Other", "other"),
];

impl Manhuarm {
    fn index(
        &self,
        s: &Site,
        key: &str,
        info: Option<&mut EditionInfo>,
    ) -> ResultOf<Vec<ChapterItem>> {
        slug(s.path(key)?.strip_prefix("manga/").ok_or(DENIED)?)?;
        let response = s.request(HostHttpRequest::get(key))?;
        let doc = document(&response.body)?;
        if let Some(data) = info {
            let primary = text(&doc, "h1.mrm-hero__title")?.ok_or(INVALID)?;
            let names = text(&doc, "#mrm-hero-alt-text")?.unwrap_or_default();
            data.set_titles(
                primary,
                names
                    .split(" / ")
                    .flat_map(|v| v.split(" | "))
                    .map(str::to_owned),
            );
        }
        let layout = ChapterRows {
            row: "li.wp-manga-chapter",
            link: "a",
            title: "",
            date: ".chapter-release-date",
        };
        let mut rows = layout.parse_response(s, &doc, key, &response)?;
        if s.language != "en" {
            rows.retain(|r| r.date_upload.is_some_and(|ms| ms > 1_757_376_000_000));
        }
        if rows.is_empty() {
            return Err("source.unavailable".into());
        }
        rows.reverse();
        Ok(rows)
    }

    fn sort(&self) -> Select<'static> {
        Select {
            id: "sort",
            label: "Sort by",
            options: if self.mtl { MTL_SORTS } else { SORTS },
        }
    }

    fn states(&self) -> &'static [(&'static str, &'static str)] {
        if self.mtl { MTL_STATUSES } else { STATUSES }
    }

    fn search(&self, base: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<String> {
        let mut form = Form::default();
        form.add("s", q);
        form.add("post_type", "wp-manga");
        let sort = self.sort();
        form.add("sort", sort.selected(f)?.unwrap_or(sort.options[0].1));
        let choices = if self.mtl { MTL_GENRES } else { GENRES };
        // Keep existing comma-separated searches alongside the fixed-choice fields.
        let mut picked = std::collections::BTreeMap::new();
        for (id, param) in [("genre", "genre[]"), ("exclude", "exclude_genre[]")] {
            for slot in 0..=3 {
                let key = if slot == 0 {
                    id.to_owned()
                } else {
                    format!("{id}_{slot}")
                };
                for name in field(f, &key)
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !matches!(*s, "" | "-"))
                {
                    let &(_, code) = choices
                        .iter()
                        .find(|(label, code)| label.eq_ignore_ascii_case(name) || *code == name)
                        .ok_or(INVALID)?;
                    if picked
                        .insert(code, param)
                        .is_some_and(|previous| previous != param)
                    {
                        return Err(INVALID.into());
                    }
                }
            }
        }
        for &(_, code) in choices {
            if let Some(param) = picked.get(code) {
                form.add(param, code);
            }
        }
        for (name, options) in [("status", self.states()), ("type", TYPES)] {
            for &(_, value) in options {
                if field(f, &format!("{name}_{value}")) == "true" {
                    form.add(&format!("{name}[]"), value);
                }
            }
        }
        if page > 1 {
            form.add("pg", &page.to_string());
        }
        Ok(form.url(&format!("{base}/")))
    }
}

impl Reader for Manhuarm {
    fn direct_directory(&self) -> Option<&'static str> {
        Some("manga")
    }

    fn filters(&self, _: &Site) -> Vec<FilterDef> {
        let mut f = vec![self.sort().definition()];
        let genres = if self.mtl { MTL_GENRES } else { GENRES };
        let options: Vec<_> = std::iter::once("-".to_owned())
            .chain(genres.iter().map(|v| v.0.to_owned()))
            .collect();
        for (id, label) in [("genre", "Include"), ("exclude", "Exclude")] {
            for slot in 1..=3 {
                f.push(FilterDef::Select {
                    id: format!("{id}_{slot}"),
                    label: format!("{label} genre {slot}"),
                    options: options.clone(),
                });
            }
            f.push(input(
                id,
                &format!("{label} additional genres, comma separated"),
            ));
        }
        for (name, options) in [("status", self.states()), ("type", TYPES)] {
            for &(label, value) in options {
                f.push(FilterDef::Toggle {
                    id: format!("{name}_{value}"),
                    label: label.into(),
                    default: false,
                });
            }
        }
        f
    }

    fn browse(
        &self,
        s: &Site,
        listing: &str,
        page: u32,
        q: &str,
        f: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let search = listing.is_empty();
        let url = if search {
            self.search(s.base, q, page, f)?
        } else {
            let suffix = if page > 1 {
                format!("page/{page}/")
            } else {
                String::new()
            };
            let param = if self.mtl { "m_orderby" } else { "sort" };
            let order = if listing == "popular" {
                "trending"
            } else {
                "latest"
            };
            format!("{}/manga/{suffix}?{param}={order}", s.base)
        };
        let doc = s.get(&url)?;
        if self.mtl && !search {
            let books = cards(
                s,
                &doc,
                &url,
                "div.manga-card",
                ".manga-title a",
                ".manga-thumb img",
            )?;
            return Ok(BookPage {
                books,
                has_next_page: doc.select_first("link[rel=next]")?.is_some(),
            });
        }
        let mut books = vec![];
        for item in doc.select(".mrm-results__grid .mrm-r-item")? {
            let link = item.select_first("a.mrm-r-item__link")?.ok_or(INVALID)?;
            let key = absolute(&url, &link.attr("href").ok_or(INVALID)?)?;
            s.path(&key)?;
            let title = text(&item, ".mrm-r-item__title")?
                .or_else(|| link.attr("title"))
                .ok_or(INVALID)?;
            books.push(BookItem {
                key,
                title,
                author: None,
                cover_url: cover(s, &item, ".mrm-r-item__art img", &url)?,
            });
        }
        let next = if search {
            "a.mrm-pager__btn[rel=next]"
        } else {
            "a.next"
        };
        Ok(BookPage {
            books,
            has_next_page: doc.select_first(next)?.is_some(),
        })
    }

    fn details(&self, s: &Site, key: &str) -> ResultOf<BookDetails> {
        slug(s.path(key)?.strip_prefix("manga/").ok_or(DENIED)?)?;
        let doc = s.get(key)?;
        let mut genres = values(&doc, ".mrm-genres__list a, .tags-content a")?;
        let mut status = None;
        for row in doc.select(".post-content_item")? {
            match text(&row, ".summary-heading")?.as_deref() {
                Some("Type") => genres.extend(values(&row, ".summary-content")?),
                Some("Status") => status = text(&row, ".summary-content")?,
                _ => {}
            }
        }
        let mut unique = std::collections::BTreeSet::new();
        genres.retain(|label| unique.insert(label.to_lowercase()));
        let people = values(&doc, ".author-content a, .artist-content a")?;
        Ok(BookDetails {
            key: key.into(),
            title: text(&doc, "h1.mrm-hero__title")?.ok_or(INVALID)?,
            author: (!people.is_empty()).then(|| people.join(", ")),
            status,
            genres,
            description: paragraph(&doc, ".summary__content")?,
            cover_url: cover(s, &doc, ".mrm-hero__cover img", key)?,
        })
    }

    fn chapters(&self, s: &Site, key: &str) -> ResultOf<Vec<ChapterItem>> {
        self.index(s, key, None)
    }

    fn illustrated_index(
        &self,
        s: &Site,
        key: &str,
        info: &mut EditionInfo,
    ) -> ResultOf<Vec<ChapterItem>> {
        self.index(s, key, Some(info))
    }

    fn images(&self, _: &Site, _: &str) -> ResultOf<Vec<String>> {
        // No public image URL exists in this contract.
        Err(DENIED.into())
    }
}

const SORTS: &[(&str, &str)] = &[
    ("Best match", "best_match"),
    ("Latest update", "latest"),
    ("Recently added", "recent"),
    ("Title A-Z", "title_az"),
    ("Title Z-A", "title_za"),
    ("Year: newest", "year_new"),
    ("Year: oldest", "year_old"),
    ("Highest rated", "rated"),
    ("Most viewed - 1 week", "views_week"),
    ("Most viewed - 1 month", "views_month"),
    ("Most viewed - 3 months", "views_quarter"),
    ("Most viewed - all time", "views_all"),
    ("Most bookmarked", "bookmarks"),
];

const STATUSES: &[(&str, &str)] = &[
    ("OnGoing", "on-going"),
    ("Completed", "end"),
    ("Canceled", "canceled"),
    ("On Hold", "on-hold"),
];

const GENRES: &[(&str, &str)] = &[
    ("Action", "action"),
    ("Adult", "adult"),
    ("Adventure", "adventure"),
    ("Boys Love", "boys-love"),
    ("Comedy", "comedy"),
    ("Drama", "drama"),
    ("Ecchi", "ecchi"),
    ("Fantasy", "fantasy"),
    ("Gender Bender", "gender-bender"),
    ("Girls Love", "girls-love"),
    ("Gourmet", "gourmet"),
    ("Harem", "harem"),
    ("Hentai", "hentai"),
    ("Historical", "historical"),
    ("Horror", "horror"),
    ("Josei", "josei"),
    ("Magical Girls", "magical-girls"),
    ("Martial Arts", "martial-arts"),
    ("Mature", "mature"),
    ("Mecha", "mecha"),
    ("Music", "music"),
    ("Mystery", "mystery"),
    ("Psychological", "psychological"),
    ("Romance", "romance"),
    ("School Life", "school-life"),
    ("Sci-fi", "sci-fi"),
    ("Seinen", "seinen"),
    ("Shoujo", "shoujo"),
    ("Shounen", "shounen"),
    ("Shounen Ai", "shounen-ai"),
    ("Slice of Life", "slice-of-life"),
    ("Smut", "smut"),
    ("Sports", "sports"),
    ("Supernatural", "supernatural"),
    ("Thriller", "thriller"),
    ("Tragedy", "tragedy"),
    ("Yaoi", "yaoi"),
];

const MTL_SORTS: &[(&str, &str)] = &[
    ("Most relevant", "relevance"),
    ("Recently updated", "latest"),
    ("Least recently updated", "latest_asc"),
    ("Trending this week", "trending"),
    ("Most viewed this month", "views_month"),
    ("Most viewed of all time", "views"),
    ("Highest rated", "rating"),
    ("Most bookmarked", "bookmarks"),
    ("Newest added", "new"),
    ("Oldest added", "new_asc"),
    ("Release year: newest", "year_new"),
    ("Release year: oldest", "year_old"),
    ("Title A-Z", "az"),
    ("Title Z-A", "za"),
    ("Most chapters", "chapters"),
    ("Fewest chapters", "chapters_asc"),
];

const MTL_STATUSES: &[(&str, &str)] = &[
    ("OnGoing", "on-going"),
    ("Completed", "end"),
    ("Canceled", "canceled"),
    ("On Hold", "on-hold"),
    ("Upcoming", "upcoming"),
];

const MTL_GENRES: &[(&str, &str)] = &[
    ("Action", "action"),
    ("Adult", "adult"),
    ("Adventure", "adventure"),
    ("Comedy", "comedy"),
    ("Doujinshi", "doujinshi"),
    ("Drama", "drama"),
    ("Ecchi", "ecchi"),
    ("Fantasy", "fantasy"),
    ("Gender Bender", "gender-bender"),
    ("Harem", "harem"),
    ("Hentai", "hentai"),
    ("Historical", "historical"),
    ("Horror", "horror"),
    ("Josei", "josei"),
    ("Lolicon", "lolicon"),
    ("Martial Arts", "martial-arts"),
    ("Mature", "mature"),
    ("Mecha", "mecha"),
    ("Mystery", "mystery"),
    ("Psychological", "psychological"),
    ("Romance", "romance"),
    ("School Life", "school-life"),
    ("Sci-Fi", "sci-fi"),
    ("Seinen", "seinen"),
    ("Shotacon", "shotacon"),
    ("Shoujo", "shoujo"),
    ("Shoujo Ai", "shoujo-ai"),
    ("Shounen", "shounen"),
    ("Shounen Ai", "shounen-ai"),
    ("Slice of Life", "slice-of-life"),
    ("Smut", "smut"),
    ("Sports", "sports"),
    ("Supernatural", "supernatural"),
    ("Tragedy", "tragedy"),
    ("Yaoi", "yaoi"),
    ("Yuri", "yuri"),
];

#[cfg(test)]
mod search_cases {
    use super::*;
    #[test]
    fn genre_controls_and_legacy_values_form_one_tristate() {
        let reader = Manhuarm::default();
        let mut fields = [
            FilterValue {
                id: "genre".into(),
                value: "action".into(),
            },
            FilterValue {
                id: "genre_1".into(),
                value: "Action".into(),
            },
            FilterValue {
                id: "exclude_1".into(),
                value: "Comedy".into(),
            },
        ];
        let url = reader
            .search("https://fixture.example", "", 2, &fields)
            .expect("page two with distinct included and excluded genres");
        assert_eq!(url.matches("=action").count(), 1);
        assert!(url.contains("exclude_genre%5B%5D=comedy"));
        assert!(url.contains("pg=2"));
        fields[2].value = "Action".into();
        assert!(
            reader
                .search("https://fixture.example", "", 2, &fields)
                .is_err()
        );
    }
}
