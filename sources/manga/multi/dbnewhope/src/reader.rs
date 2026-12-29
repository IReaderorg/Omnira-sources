//! Keiyoushi src/all/dbnewhope, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

struct Edition {
    lang: &'static str,
    name: &'static str,
    index: &'static str,
    landing: &'static str,
}
const EDITIONS: &[Edition] = &[
    Edition {
        lang: "en",
        name: "English",
        index: "english/chapters.php",
        landing: "english.php",
    },
    Edition {
        lang: "fr",
        name: "Français",
        index: "francais/chapitres.php",
        landing: "francais.php",
    },
    Edition {
        lang: "es",
        name: "Español",
        index: "espanol/capitulos.php",
        landing: "espanol.php",
    },
];

fn edition(key: &str) -> ResultOf<&'static Edition> {
    EDITIONS
        .iter()
        .find(|v| v.lang == key)
        .ok_or_else(|| DENIED.into())
}

fn page(path: &str) -> ResultOf<Node> {
    Node::parse(&get(&format!("{}/{path}", SITE.base()))?)
}

fn image(doc: &Node, path: &str) -> ResultOf<String> {
    let src = doc
        .select_first("img.manga-page")?
        .and_then(|img| img.attr("src"))
        .ok_or(INVALID)?;
    links::absolute(&SITE, path, &src)
}

fn number(title: &str) -> Option<f32> {
    let name = title.to_lowercase();
    for label in ["chapter", "chapitre", "capítulo", "capitulo"] {
        if let Some((_, tail)) = name.split_once(label) {
            let digits = tail
                .trim_start()
                .split(|c: char| !c.is_ascii_digit())
                .next()?;
            return digits.parse::<u32>().ok().map(|n| n as f32);
        }
    }
    None
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        edition(key).map(|v| v.lang).unwrap_or(SITE.lang)
    }
    fn browse(&self, _: &str, q: &str, p: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let books = EDITIONS
            .iter()
            .map(|e| BookItem {
                key: e.lang.into(),
                title: format!("DB New Hope ({})", e.name),
                author: None,
                cover_url: None,
            })
            .filter(|v| p == 1 && v.title.to_lowercase().contains(&q.to_lowercase()))
            .collect();
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let e = edition(key)?;
        let doc = page(e.landing)?;
        let lines = doc
            .select("header p.masthead-subheading, section#sagas p")?
            .iter()
            .map(Node::text)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>();
        let description = if lines.is_empty() {
            doc.select_first("meta[name=description]")?
                .and_then(|m| m.attr("content"))
        } else {
            Some(lines.join("\n\n"))
        };
        Ok(BookDetails {
            key: key.into(),
            title: format!("DB New Hope ({})", e.name),
            description,
            cover_url: doc
                .select_first("img.masthead-avatar")?
                .and_then(|img| links::absolute(&SITE, e.landing, &img.attr("src")?).ok()),
            status: None,
            author: None,
            genres: vec![],
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let path = edition(key)?.index;
        let mut chapters = vec![];
        for row in page(path)?.select("div.card")? {
            let Some(link) = row.select_first("a[href$='/01.php']")? else {
                continue;
            };
            let Some(title) = row
                .select_first("h5.card-title")?
                .map(|n| n.text())
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let url = links::path(&SITE, path, &link.attr("href").ok_or(INVALID)?)?;
            chapters.push(ChapterItem {
                key: chapter_key(key, &url),
                number: number(&title),
                title,
                date_upload: None,
            });
        }
        chapters.sort_by(|a, b| {
            a.number
                .unwrap_or_default()
                .total_cmp(&b.number.unwrap_or_default())
        });
        Ok(chapters)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|v| v.key == part) {
            return Err(DENIED.into());
        }
        let route = part.split_once("/chapter/").ok_or(DENIED)?.1;
        let first = page(route)?;
        let count = first.select("div.nav select option")?.len().max(1);
        if count > 24 {
            return Err(LIMIT.into());
        }
        let mut images = vec![image(&first, route)?];
        for i in 2..=count {
            images.push(image(&page(&format!("{route}?page={i}"))?, route)?);
        }
        Ok(images)
    }
}
