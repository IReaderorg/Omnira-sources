use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sắp xếp",
    options: &[
        ("Top View", "views"),
        ("Mới cập nhật", "updated_at"),
        ("Truyện mới", "new"),
    ],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Thể loại",
    options: &[
        ("Tất cả", ""),
        ("Học Đường", "hoc-duong"),
        ("Lãng Mạn", "lang-man"),
        ("School Life", "school-life"),
        ("Romance", "romance"),
        ("Yaoi (BL)", "yaoi-bl"),
        ("Linh Dị", "linh-di"),
        ("Xuyên Không", "xuyen-khong"),
        ("Ngược", "nguoc"),
        ("ABO", "abo"),
        ("Drama", "drama"),
        ("Giới giải trí", "gioi-giai-tri"),
        ("Hài Hước", "hai-huoc"),
        ("19+", "19"),
        ("Manhwa", "manhwa"),
        ("Sủng", "sung"),
        ("Hiện Thực", "hien-thuc"),
        ("Full Trọn Bộ", "full-tron-bo"),
        ("eSports", "esports"),
        ("Niên Hạ", "nien-ha"),
        ("Sư Đồ Luyến", "su-do-luyen"),
        ("Trọng Sinh", "trong-sinh"),
        ("Báo Thù", "bao-thu"),
        ("Tổng Tài", "tong-tai"),
        ("Huyết Tộc", "huyet-toc"),
        ("Võng Du", "vong-du"),
        ("Hắc Bang", "hac-bang"),
        ("Tu Tiên", "tu-tien"),
        ("Ngôn Tình", "ngon-tinh"),
        ("Truyện Màu", "truyen-mau"),
        ("Shoujo", "shoujo"),
        ("Action", "action"),
        ("Fantasy", "fantasy"),
        ("Gender Bender", "gender-bender"),
        ("Shoujo Ai", "shoujo-ai"),
        ("Adventure", "adventure"),
        ("Comedy", "comedy"),
        ("Manga", "manga"),
        ("Slice of Life", "slice-of-life"),
        ("Historical", "historical"),
        ("Martial Arts", "martial-arts"),
        ("Webtoon", "webtoon"),
        ("Chuyển Sinh", "chuyen-sinh"),
        ("Horror", "horror"),
        ("Shounen", "shounen"),
        ("Supernatural", "supernatural"),
        ("Psychological", "psychological"),
        ("Mystery", "mystery"),
        ("Sports", "sports"),
        ("Cổ Đại", "co-dai"),
        ("Sci-fi", "sci-fi"),
        ("Comic", "comic"),
        ("Boys Love", "boys-love"),
        ("Đam Mỹ", "dam-my"),
        ("BL", "bl"),
        ("Cổ Trang", "co-trang"),
        ("Manhua", "manhua"),
        ("Hệ Thống", "he-thong"),
        ("Hiện Đại", "hien-dai"),
        ("Xuyên Nhanh", "xuyen-nhanh"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![SORT.definition(), GENRE.definition()]
}

fn thumbnail(node: &Node, selector: &str, path: &str) -> ResultOf<Option<String>> {
    let raw = attr(node, selector, "data-src")?.or(attr(node, selector, "src")?);
    let Some(raw) = raw else { return Ok(None) };
    if let Some((host, tail)) = raw.split_once("/images/comics/")
        && !host.is_empty()
        && host != SITE
        && !tail.is_empty()
    {
        let slug = path.trim_end_matches('/').rsplit('/').next().ok_or(BAD)?;
        return Ok(Some(format!("{SITE}/assets/images/covers/{slug}.jpg")));
    }
    Ok(Some(raw))
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "truyen/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut genre = GENRE.selected(filters)?.unwrap_or("");
    let mut sort = match mode {
        "popular" => "views",
        "latest" => "updated_at",
        _ => SORT.selected(filters)?.unwrap_or("views"),
    };
    let mut keyword = encode(q);
    if let Some(raw) = q
        .strip_prefix(&format!("{SITE}/"))
        .or_else(|| q.strip_prefix("https://www.ungtycomics.net/"))
    {
        let (path, query) = raw.split_once('?').unwrap_or((raw, ""));
        let mut segments = path.split('/');
        let first = segments.next().ok_or(BAD)?;
        keyword.clear();
        genre = "";
        match first {
            "truyen" => {
                let id = format!("truyen/{}", segments.next().ok_or(BAD)?);
                validate(&id)?;
                return Ok(one_book(details(&id)?));
            }
            "truyen-hot" => sort = "views",
            "truyen-tranh" => sort = "new",
            "tim-truyen" => {
                genre = segments.next().unwrap_or("");
                sort = "updated_at";
                for part in query.split('&') {
                    if let Some(value) = part.strip_prefix("keyword=") {
                        keyword = value.to_owned();
                    } else if let Some(value @ ("views" | "updated_at" | "new")) =
                        part.strip_prefix("sort=")
                    {
                        sort = value;
                    }
                }
            }
            _ => return Err(DENIED.into()),
        }
    }
    let mut url = format!("{SITE}/tim-truyen");
    if !genre.is_empty() {
        work_path(genre, "")?;
        url.push_str(&format!("/{genre}"));
    }
    url.push('?');
    if !keyword.is_empty() {
        url.push_str(&format!("keyword={keyword}&"));
    }
    url.push_str(&format!("sort={sort}&page={n}"));
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select(".list-comics .item-comics")? {
        let Some(link) = card.select_first(".content-title a")? else {
            continue;
        };
        let path = href(&link)?;
        validate(&path)?;
        let title = link.text();
        let thumbnail = thumbnail(&card, ".content-image img", &path)?;
        books.push(book(&path, &title, thumbnail.as_deref())?);
    }
    let has_next_page = doc
        .select_first(".pagination a:has(.fa-angle-double-right)")?
        .is_some();
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut author = None;
    let mut genres = vec![];
    let mut status = None;
    for row in doc.select(".comics-info .meta_item")? {
        let Some(label) = field(&row, ".meta_label")? else {
            continue;
        };
        if label.starts_with("Tác giả") {
            author = field(&row, ".meta_info")?.filter(|s| s != "Đang cập nhật");
        } else if label.starts_with("Thể loại") {
            genres.extend(row.select(".meta_info a")?.iter().map(Node::text));
        } else if label.starts_with("Trạng thái") {
            status = field(&row, ".meta_info")?;
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "h1.title-heading")?.ok_or(BAD)?,
        author,
        genres,
        status,
        cover_url: cover(thumbnail(&doc, ".comics-thumbnail img", path)?.as_deref()),
        description: field(&doc, ".comics-description")?,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::cards::index(
        path,
        n,
        "#chapter_list .item-chapter .episode-title a",
        |a| Ok(a.text()),
    )
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(
        id,
        ".content-container img.chapter-img",
        &["data-src", "src"],
        false,
    )
}
