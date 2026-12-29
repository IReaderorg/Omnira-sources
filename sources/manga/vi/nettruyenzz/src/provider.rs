use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Thể loại",
    options: &[
        ("Tất cả", "truyen-tranh"),
        ("15+", "15"),
        ("16+", "16"),
        ("18+", "truyen-tranh-18"),
        ("Action", "action"),
        ("Adaptation", "adaptation"),
        ("Adult", "adult"),
        ("Adventure", "adventure"),
        ("Aliens", "aliens"),
        ("Anime", "anime"),
        ("Boy Love", "boy-love"),
        ("Chuyển Sinh", "chuyen-sinh"),
        ("Comedy", "comedy"),
        ("Comic", "comic"),
        ("Cooking", "cooking"),
        ("Crime", "crime"),
        ("Crossdress", "crossdress"),
        ("Cổ Trang", "co-trang"),
        ("Cổ Đại", "co-dai"),
        ("Doujinshi", "doujinshi"),
        ("Drama", "drama"),
        ("Ecchi", "ecchi"),
        ("Fantasy", "fantasy"),
        ("Full Color", "full-color"),
        ("Gender Bender", "gender-bender"),
        ("Giả Tưởng", "gia-tuong"),
        ("Gore", "gore"),
        ("HangTruyen", "hangtruyen"),
        ("Harem", "harem"),
        ("Historical", "historical"),
        ("Hiện Đại", "hien-dai"),
        ("Horror", "horror"),
        ("Huyền Bí", "huyen-bi"),
        ("Huyền Huyễn", "huyen-huyen"),
        ("Hành Động", "hanh-dong"),
        ("Isekai", "isekai"),
        ("Josei", "josei"),
        ("Live action", "live-action"),
        ("Mafia", "mafia"),
        ("Magic", "magic"),
        ("Manga", "manga"),
        ("Manhua", "manhua"),
        ("Manhwa", "manhwa"),
        ("Martial Arts", "martial-arts"),
        ("Mature", "mature"),
        ("Mecha", "mecha"),
        ("Mystery", "mystery"),
        ("NTR", "ntr"),
        ("Ngôn Tình", "ngon-tinh"),
        ("Ngọt", "ngot"),
        ("Ninja", "ninja"),
        ("One shot", "one-shot"),
        ("Phiêu Lưu", "phieu-luu"),
        ("Phép Thuật", "phep-thuat"),
        ("Psychological", "psychological"),
        ("Romance", "romance"),
        ("School Life", "school-life"),
        ("Sci-fi", "sci-fi"),
        ("Seinen", "seinen"),
        ("Sexual Violence", "sexual-violence"),
        ("Shoujo", "shoujo"),
        ("Shoujo Ai", "shoujo-ai"),
        ("Shounen", "shounen"),
        ("Shounen Ai", "shounen-ai"),
        ("Siêu Nhiên", "sieu-nhien"),
        ("Slice of Life", "slice-of-life"),
        ("Smut", "smut"),
        ("Soft Yaoi", "soft-yaoi"),
        ("Soft Yuri", "soft-yuri"),
        ("Sports", "sports"),
        ("Superhero", "superhero"),
        ("Supernatural", "supernatural"),
        ("Thiếu Nhi", "thieu-nhi"),
        ("Thriller", "thriller"),
        ("Tragedy", "tragedy"),
        ("Trinh Thám", "trinh-tham"),
        ("Truyện Màu", "truyen-mau"),
        ("Truyện scan", "truyen-scan"),
        ("Trọng Sinh", "trong-sinh"),
        ("Tu Tiên", "tu-tien"),
        ("Tình Cảm", "tinh-cam"),
        ("Tạp Chí Truyện Tranh", "tap-chi-truyen-tranh"),
        ("Video Games", "video-games"),
        ("Villainess", "villainess"),
        ("Việt Nam", "viet-nam"),
        ("Webtoon", "webtoon"),
        ("Xuyên Không", "xuyen-khong"),
        ("Yaoi", "yaoi"),
        ("Yuri", "yuri"),
        ("Zombies", "zombies"),
        ("kinh dị", "kinh-di"),
        ("oneshot", "oneshot"),
        ("web comic", "web-comic"),
        ("Âu Cổ", "au-co"),
        ("Đam Mỹ", "dam-my"),
        ("đời thường", "doi-thuong"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sắp xếp",
    options: &[("Mới cập nhật", ""), ("Mới đăng", "new")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![GENRE.definition(), SORT.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q
        .strip_prefix(&format!("{SITE}/"))
        .or_else(|| q.strip_prefix("https://www.nettruyen.com.co/"))
    {
        let path = raw.split('/').next().ok_or(BAD)?;
        validate(path)?;
        return Ok(one_book(details(path)?));
    }
    let mut books = vec![];
    let popular = mode == "popular";
    let (url, cards, title, cover) = if popular {
        if n > 1 {
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        (
            format!("{SITE}/"),
            ".rank-list a.rank-item",
            ".rank-name",
            ".rank-thumb",
        )
    } else {
        let mut section = "truyen-tranh";
        let mut args = vec![];
        if mode == "search" {
            if q.is_empty() {
                section = GENRE.selected(filters)?.unwrap_or(section);
            } else {
                args.push(format!("q={}", encode(q)));
            }
            if let Some(sort) = SORT.selected(filters)?.filter(|s| !s.is_empty()) {
                args.push(format!("sort={sort}"));
            }
        }
        if n > 1 {
            args.push(format!("page={n}"));
        }
        let mut url = format!("{SITE}/{section}");
        if !args.is_empty() {
            url.push('?');
            url.push_str(&args.join("&"));
        }
        (
            url,
            "article.manga-card a.manga-link",
            ".manga-title",
            ".cover-bg",
        )
    };
    let doc = document(&url)?;
    for a in doc.select(cards)? {
        let path = href(&a)?.trim_end_matches('/').to_owned();
        validate(&path)?;
        let style = attr(&a, cover, "style")?.unwrap_or_default();
        let src = style
            .split_once("url('")
            .and_then(|(_, rest)| rest.split_once("')"))
            .map(|(s, _)| s);
        books.push(book(&path, &field(&a, title)?.ok_or(BAD)?, src)?);
    }
    Ok(BookPage {
        books,
        has_next_page: !popular && doc.select_first("a.page-link[rel='next']")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut status = None;
    for row in doc.select(".stats-card .stat-row")? {
        if field(&row, ".stat-k")?.as_deref() == Some("Tình trạng") {
            status = field(&row, ".stat-v")?;
            break;
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "h1.manga-main-title")?.ok_or(BAD)?,
        status,
        author: None,
        cover_url: cover(attr(&doc, "img.cover-img", "src")?.as_deref()),
        genres: doc
            .select(".genre-tags a.genre-tag")?
            .iter()
            .map(Node::text)
            .collect(),
        description: field(&doc, ".panel-text")?
            .filter(|s| !s.contains("được cập nhật nhanh và đầy đủ nhất tại")),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        for a in doc.select("#chapter-list a.chapter-row")? {
            let route = href(&a)?;
            let id = route.strip_prefix(&format!("{path}/")).ok_or(DENIED)?;
            work_path(id, "")?;
            chapters.push(chapter(
                path,
                id,
                &field(&a, ".chapter-title")?.ok_or(BAD)?,
                None,
            )?);
        }
        if let Some(raw) = attr(&doc, "#load-more-btn", "data-page")? {
            let start = decimal(&raw)?.parse::<u32>().map_err(|_| BAD)?;
            for delta in 0..7 {
                let p = start.checked_add(delta).ok_or(LIMIT)?;
                let data = xhr_json(&format!("{SITE}/api/series/{path}/chapters?p={p}"))?;
                for row in array(&data["chapters"])? {
                    let id = required(&row["slug"])?;
                    work_path(id, "")?;
                    let index = required(&row["chapter_index"])?.trim_end_matches(".00");
                    let fallback = format!("Chapter {index}");
                    let name = row["name"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .unwrap_or(&fallback);
                    chapters.push(chapter(path, id, name, index.parse().ok())?);
                }
                if !data["has_more"].as_bool().ok_or(BAD)? {
                    break;
                }
                if delta == 6 {
                    return Err(LIMIT.into());
                }
            }
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    linked_images(
        &format!("{path}/{id}"),
        ".pages figure.page img",
        &["data-src", "src"],
        false,
    )
}
