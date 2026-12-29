//! Keiyoushi extensions-source@79b9d048914d lib-multisrc/zmanga, Apache-2.0.
use mihon_madara::*;

#[derive(Default)]
pub struct ZManga {
    pub project: bool,
    pub shiro: bool,
    pub ranker: bool,
    pub poi: bool,
    pub maid: bool,
}

const ORDER: Select<'static> = Select {
    id: "order",
    label: "Order by",
    options: &[
        ("Default", ""),
        ("A-Z", "title"),
        ("Z-A", "titlereverse"),
        ("Latest update", "update"),
        ("Latest added", "latest"),
        ("Popular", "popular"),
        ("Rating", "rating"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("All", ""),
        ("Completed", "completed"),
        ("Ongoing", "ongoing"),
    ],
};

impl ZManga {
    fn index(
        &self,
        s: &Site,
        key: &str,
        info: Option<&mut EditionInfo>,
    ) -> ResultOf<Vec<ChapterItem>> {
        let layout = if self.shiro {
            ChapterRows {
                row: "ul[data-chapter-list] li a:not(.series-download)",
                link: "",
                title: "strong",
                date: "span",
            }
        } else {
            ChapterRows {
                row: "ul.series-chapterlist div.flexch-infoz a",
                link: "",
                title: "span",
                date: "span.date",
            }
        };
        let reply = s.request(HostHttpRequest::get(key))?;
        let doc = document(&reply.body)?;
        if let Some(info) = info {
            let title = if self.shiro {
                ".series-main-title"
            } else if self.ranker {
                "div.series-titlex h2"
            } else {
                ".series-title h2"
            };
            let alternate = if self.shiro {
                ".series-native-title"
            } else {
                ".series-title span"
            };
            if let Some(name) = text(&doc, title)? {
                info.set_titles(name, text(&doc, alternate)?);
            }
        }
        let mut rows = layout.parse_response(s, &doc, key, &reply)?;
        if rows.is_empty() {
            return Err(INVALID.into());
        }
        rows.reverse();
        Ok(rows)
    }

    fn types(&self) -> Select<'static> {
        let options: &'static [(&str, &str)] = if self.shiro {
            &[
                ("All", ""),
                ("Manhwa", "Manhwa"),
                ("Doujinshi", "Doujinshi"),
            ]
        } else if self.poi {
            &[
                ("All", ""),
                ("Manga", "Manga"),
                ("Manhua", "Manhua"),
                ("Manhwa", "Manhwa"),
                ("One-shot", "One-shot"),
                ("Doujinshi", "Doujinshi"),
            ]
        } else {
            &[
                ("All", ""),
                ("Manga", "Manga"),
                ("Manhua", "Manhua"),
                ("Manhwa", "Manhwa"),
                ("One-Shot", "One-Shot"),
                ("Doujin", "Doujin"),
            ]
        };
        Select {
            id: "type",
            label: "Type",
            options,
        }
    }

    fn url(
        &self,
        site: &Site,
        listing: &str,
        page: u32,
        q: &str,
        f: &[FilterValue],
    ) -> ResultOf<String> {
        let base = site.base;
        let suffix = if page > 1 {
            format!("page/{page}/")
        } else {
            String::new()
        };
        let mut form = Form::default();
        if self.ranker {
            if listing == "popular" {
                return Ok(format!("{base}/"));
            }
            if listing.is_empty() {
                form.add("s", q);
                if let Some(g) = GENRES.selected(f)?.filter(|v| !v.is_empty()) {
                    form.add("genre", g);
                }
            }
            return Ok(form.url(&format!("{base}/{suffix}")));
        }
        if !listing.is_empty() {
            form.add(
                "order",
                if listing == "popular" {
                    "popular"
                } else {
                    "update"
                },
            );
        } else if self.project && q.is_empty() && field(f, "project") == "true" {
            return Ok(format!("{base}/project-list/page/{page}"));
        } else {
            form.add("title", q);
            for (id, param) in [("author", "author"), ("year", "yearx")] {
                if f.iter().any(|v| v.id == id) {
                    form.add(param, field(f, id));
                }
            }
            if let Some(value) = STATUS.selected(f)? {
                form.add("status", value);
            }
            if let Some(value) = self.types().selected(f)? {
                form.add("type", value);
            }
            if let Some(value) = ORDER.selected(f)? {
                form.add("order", value);
            } else if self.maid {
                form.add("order", "");
            }
            for g in GenreMenu::ZManga
                .selected(site, f)?
                .split(',')
                .map(str::trim)
                .filter(|v| !v.is_empty())
            {
                form.add("genre[]", slug(g)?);
            }
        }
        Ok(form.url(&format!("{base}/advanced-search/{suffix}")))
    }
}

impl Reader for ZManga {
    fn filters(&self, _: &Site) -> Vec<FilterDef> {
        if self.ranker {
            return vec![GENRES.definition()];
        }
        let mut f = vec![
            input("author", "Author"),
            input("year", "Year"),
            STATUS.definition(),
            self.types().definition(),
            ORDER.definition(),
            input("genre", "Genre IDs or @names, comma separated"),
        ];
        GenreMenu::ZManga.fields(&mut f);
        if self.project {
            f.push(FilterDef::Toggle {
                id: "project".into(),
                label: "Project list".into(),
                default: false,
            });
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
        let url = self.url(s, listing, page, q, f)?;
        let doc = s.get(&url)?;
        if page == 1 && !self.ranker {
            GenreMenu::ZManga.observe(s, &doc);
        }
        let popular = self.ranker && listing == "popular";
        let mut books = vec![];
        if self.shiro || (self.ranker && listing == "latest") {
            books = cards(
                s,
                &doc,
                &url,
                "div.flexbox4-item",
                ".flexbox4-side .title a",
                ".flexbox4-thumb img",
            )?;
        } else {
            let (rows, title) = if popular {
                ("div.popular div.flexbox-item > a", ".flexbox-title")
            } else {
                ("div.flexbox2-item", "div.flexbox2-title > span")
            };
            for row in doc.select(rows)? {
                let href = if popular {
                    row.attr("href")
                } else {
                    attr(&row, "div.flexbox2-content a", "href")?
                };
                let key = absolute(&url, &href.ok_or(INVALID)?)?;
                s.path(&key)?;
                books.push(BookItem {
                    key,
                    title: text(&row, title)?.ok_or(INVALID)?,
                    author: None,
                    cover_url: cover(s, &row, "img", &url)?
                        .filter(|v| !v.ends_with("/no-image.jpg")),
                });
            }
        }
        Ok(BookPage {
            books,
            has_next_page: !popular && doc.select_first("div.pagination .next")?.is_some(),
        })
    }

    fn details(&self, s: &Site, key: &str) -> ResultOf<BookDetails> {
        let doc = s.get(key)?;
        let (heading, thumb, state, synopsis, info, kind) = if self.shiro {
            (
                ".series-main-title",
                ".series-cover-card img",
                ".series-badges .status",
                ".series-synopsis p",
                ".series-meta-item",
                ".series-badges .type",
            )
        } else {
            (
                if self.ranker {
                    "div.series-titlex h2"
                } else {
                    ".series-title h2"
                },
                "div.series-thumb img",
                ".series-infoz .status",
                "div.series-synops",
                ".series-infolist li",
                "div.block span.type",
            )
        };
        let mut genres = values(&doc, ".series-genres a")?;
        if let Some(v) = text(&doc, kind)?.filter(|v| v != "-" && !genres.contains(v)) {
            genres.push(v);
        }
        let mut names = vec![];
        for row in doc.select(info)? {
            if row.text().contains("Author") || row.text().contains("Artist") {
                names.extend(values(&row, "span")?);
            }
        }
        Ok(BookDetails {
            key: key.into(),
            title: text(&doc, heading)?.ok_or(INVALID)?,
            genres,
            author: (!names.is_empty()).then(|| names.join(", ")),
            status: text(&doc, state)?,
            description: text(&doc, synopsis)?,
            cover_url: cover(s, &doc, thumb, key)?,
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

    fn images(&self, s: &Site, key: &str) -> ResultOf<Vec<String>> {
        let doc = s.get(key)?;
        if self.poi {
            images(&doc, key, "div.reader-area img[data-src]", &["data-src"])
        } else {
            images(
                &doc,
                key,
                "div.reader-area img:not(noscript img)",
                &["data-lazy-src", "src"],
            )
        }
    }
}

const GENRES: Select<'static> = Select {
    id: "genre",
    label: "Genre",
    options: &[
        ("All", ""),
        ("Action", "action"),
        ("Adult", "adult"),
        ("Adventure", "adventure"),
        ("Advneture", "advneture"),
        ("Comedy", "comedy"),
        ("Comic", "comic"),
        ("Comics", "comics"),
        ("Cooking", "cooking"),
        ("Croosover", "croosover"),
        ("Dojin", "dojin"),
        ("Doujinshi", "doujinshi"),
        ("Drama", "drama"),
        ("Ecchi", "ecchi"),
        ("Fantasy", "fantasy"),
        ("Gender Bender", "gender-bender"),
        ("Genderswap", "genderswap"),
        ("Harem", "harem"),
        ("Hentai", "hentai"),
        ("Historical", "historical"),
        ("Horror", "horror"),
        ("Isekai", "isekai"),
        ("Josei", "josei"),
        ("Ligth Novel", "ligth-novel"),
        ("Lolicon", "lolicon"),
        ("Manga", "manga"),
        ("Manhua", "manhua"),
        ("Manhwa", "manhwa"),
        ("Manhwa Hentai", "manhwa-hentai"),
        ("Martial Arts", "martial-arts"),
        ("Mature", "mature"),
        ("Mecha", "mecha"),
        ("Mitsuru Inoue", "mitsuru-inoue"),
        ("Murim", "murim"),
        ("Music", "music"),
        ("Mystery", "mystery"),
        ("One Shot", "one-shot"),
        ("Philosophical", "philosophical"),
        ("Psychological", "psychological"),
        ("Reincarnation", "reincarnation"),
        ("Revenge", "revenge"),
        ("Romance", "romance"),
        ("School Life", "school-life"),
        ("Sci-fi", "sci-fi"),
        ("Second Life", "second-life"),
        ("Seinen", "seinen"),
        ("Shotacon", "shotacon"),
        ("Shouji", "shouji"),
        ("Shoujo", "shoujo"),
        ("Shoujo Ai", "shoujo-ai"),
        ("Shounen", "shounen"),
        ("Shounen Ai", "shounen-ai"),
        ("Slice of Life", "slice-of-life"),
        ("Smut", "smut"),
        ("Sport", "sport"),
        ("Sports", "sports"),
        ("Superhero", "superhero"),
        ("Supernatural", "supernatural"),
        ("Survival", "survival"),
        ("Thriller", "thriller"),
        ("Tragedy", "tragedy"),
        ("Trap", "trap"),
        ("Webtoon", "webtoon"),
        ("Webtoons", "webtoons"),
        ("Yaoi", "yaoi"),
        ("Yuri", "yuri"),
        ("Zombie", "zombie"),
        ("การ์ตูนที่จบแล้ว", "การ์ตูนที่จบแล้ว"),
        ("ชัวิตในโรงเรียน", "ชัวิตในโรงเรียน"),
        ("ชีวิตประจำวัน", "ชีวิตประจำวัน"),
        ("ตลก", "ตลก"),
        ("เหนือธรรมชาติ", "เหนือธรรมชาติ"),
        ("แฟนตาซี", "แฟนตาซี"),
        ("โรแมนติก", "โรแมนติก"),
    ],
};
