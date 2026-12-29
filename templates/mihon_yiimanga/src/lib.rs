//! Keiyoushi extensions-source@79b9d048914d lib-multisrc/yiimanga, Apache-2.0.
use mihon_madara::*;

#[derive(Default)]
pub struct YiiManga {
    pub path: &'static str,
    pub search: &'static str,
    pub popular: &'static str,
    pub buddy: bool,
    pub short_genre: bool,
    pub spanish: bool,
}

impl Reader for YiiManga {
    fn direct_directory(&self) -> Option<&'static str> {
        Some(self.path)
    }

    fn illustrated_index(
        &self,
        s: &Site,
        key: &str,
        info: &mut EditionInfo,
    ) -> ResultOf<Vec<ChapterItem>> {
        mihon_yiimadara::indexed_rows(s, key, true, Some(info))
    }

    fn filters(&self, _: &Site) -> Vec<FilterDef> {
        if self.spanish {
            return vec![GENRES.definition()];
        }
        let mut fields = vec![input("genre", "Genre slug or @name")];
        GenreMenu::YiiManga.fields(&mut fields);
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
        let base = s.base;
        if self.buddy && listing == "popular" {
            let url = format!("{base}/");
            let books = cards(s, &s.get(&url)?, &url, ".item-move", ".name a", "img")?;
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        let url = if !q.is_empty() {
            format!("{base}/search/?{}={}&page={page}", self.search, encode(q))
        } else if listing == "popular" && !self.popular.is_empty() {
            format!("{base}/{}/page/{page}/?order=views", self.popular)
        } else {
            let genre = if self.spanish {
                GENRES.selected(f)?.unwrap_or("").to_owned()
            } else {
                GenreMenu::YiiManga.selected(s, f)?
            };
            if genre.is_empty() {
                format!("{base}/page/{page}/")
            } else {
                let prefix = if self.spanish { "genero" } else { "genre" };
                let segment = if self.short_genre { "" } else { "page/" };
                format!("{base}/{prefix}/{}/{segment}{page}/", slug(&genre)?)
            }
        };
        let doc = s.get(&url)?;
        if page == 1 && !self.spanish {
            GenreMenu::YiiManga.observe(s, &doc);
        }
        let books = cards(
            s,
            &doc,
            &url,
            ".latest-list .latest-item, .list .list-item",
            ".latest-right a:has(h3, h4), .item-title a",
            ".latest-left img, .item-img img",
        )?;
        Ok(BookPage {
            books,
            has_next_page: doc.select_first("#pagination li.next a")?.is_some(),
        })
    }

    fn details(&self, s: &Site, key: &str) -> ResultOf<BookDetails> {
        if s.path(key)?.split('/').next() != Some(self.path) {
            return Err(DENIED.into());
        }
        mihon_yiimadara::details(s, key, true)
    }

    fn chapters(&self, s: &Site, key: &str) -> ResultOf<Vec<ChapterItem>> {
        mihon_yiimadara::chapter_rows(s, key, true)
    }

    fn images(&self, s: &Site, key: &str) -> ResultOf<Vec<String>> {
        images(
            &s.get(key)?,
            key,
            ".reading-content img, .read-content img",
            &["src"],
        )
    }
}

const GENRES: Select<'static> = Select {
    id: "genre",
    label: "Genre",
    options: &[
        ("All", ""),
        ("Todos", ""),
        ("Acción", "accion"),
        ("Adulto", "adulto"),
        ("Aventura", "aventura"),
        ("Ciencia ficción", "ciencia-ficcion"),
        ("Comedia", "comedia"),
        ("Drama", "drama"),
        ("Ecchi", "ecchi"),
        ("Familia", "familia"),
        ("Fantasía", "fantasia"),
        ("Harem", "harem"),
        ("Isekai", "isekai"),
        ("Josei", "josei"),
        ("Maduro", "maduro"),
        ("Magia", "magia"),
        ("Recuentos de la vida", "recuentos-de-la-vida"),
        ("Reencarnación", "reencarnacion"),
        ("Romance", "romance"),
        ("Seinen", "seinen"),
        ("Shonen", "shonen"),
        ("Sin censura", "sin-censura"),
        ("Smut", "smut"),
        ("Sobrenatural", "sobrenatural"),
        ("Supervivencia", "supervivencia"),
        ("Vida escolar", "vida-escolar"),
    ],
};
