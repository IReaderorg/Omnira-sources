use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "並び替え",
    options: &[
        ("最も多くのビュー", "views"),
        ("最新", "lastest"),
        ("A-Z", "name"),
    ],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "ジャンル",
    options: &[
        ("すべて", ""),
        ("ドラマ", "drama"),
        ("ファンタジー", "fantasy"),
        ("アクション", "action"),
        ("メカ", "mecha"),
        ("オルタナティブワールド", "alternative-world"),
        ("神秘", "mystery"),
        ("アダルト", "adult"),
        ("ワンショット", "one-shot"),
        ("アニメ", "anime"),
        ("心理的", "psychological"),
        ("コメディ", "comedy"),
        ("ロマンス", "romance"),
        ("漫画", "comic"),
        ("学校生活", "school-life"),
        ("同人誌", "doujinshi"),
        ("SF", "sci-fi"),
        ("青年", "seinen"),
        ("エッチ", "ecchi"),
        ("少女", "Shoujo"),
        ("少女愛 (shojou-ai)", "shojou-ai"),
        ("少女愛 (shoujo-ai)", "shoujo-ai"),
        ("ジェンダーベンダー", "Gender-Bender"),
        ("少年", "Shounen"),
        ("ハーレム", "Harem"),
        ("少年愛", "shounen-ai"),
        ("歴史的", "historical"),
        ("人生のひとこま", "slice-of-life"),
        ("ホラー", "Horror"),
        ("汚い", "Smut"),
        ("じょうせい", "Josei"),
        ("スポーツ", "Sports"),
        ("ライブアクション", "live-action"),
        ("超自然的な", "supernatural"),
        ("マンファ", "Manhua"),
        ("悲劇", "Tragedy"),
        ("医学", "Medical"),
        ("冒険", "Adventure"),
        ("武道 (Martial-art)", "Martial-art"),
        ("武道 (martial-arts)", "martial-arts"),
        ("やおい", "Yaoi"),
        ("成熟した", "Mature"),
        ("異世界", "Isekai"),
        ("魔法", "Magic"),
        ("ロリコン", "Lolicon"),
        ("食べ物", "Food"),
        ("ゲーム", "Game"),
        ("戦争", "War"),
        ("エルフ", "Elves"),
        ("百合", "yuri"),
        ("ショタコン", "shotacon"),
        ("SMARTOON", "SMARTOON"),
        ("フルカラー", "full-color"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![SORT.definition(), GENRE.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/manga/")) {
        let slug = raw.split(['/', '?', '#']).next().ok_or(BAD)?;
        let path = format!("manga/{slug}");
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let sort = match mode {
        "popular" => "views",
        "latest" => "lastest",
        _ => SORT.selected(filters)?.unwrap_or("views"),
    };
    let suffix = format!("/{n}");
    let genre = GENRE.selected(filters)?.unwrap_or("");
    let url = if !q.is_empty() {
        format!(
            "{SITE}/list-manga{suffix}?search={}&order_by={sort}",
            encode(q)
        )
    } else if mode == "search" && !genre.is_empty() {
        format!("{SITE}/manga-list/{genre}{suffix}?order_by={sort}")
    } else {
        format!("{SITE}/list-manga{suffix}?order_by={sort}")
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select(".original .unit")? {
        let Some(link) = card.select_first(".info > a")? else {
            continue;
        };
        let path = href(&link)?;
        validate(&path)?;
        let title = link.text();
        let thumbnail = attr(&card, ".poster img", "src")?;
        books.push(book(&path, &title, thumbnail.as_deref())?);
    }
    let has_next_page = doc.select_first(".pagination a[rel=next]")?.is_some();
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let info = doc.select_first(".manga-detail .info")?.ok_or(BAD)?;
    let mut lines = vec![];
    lines.extend(field(&info, ".description")?);
    lines.extend(field(&info, "h6")?);
    Ok(BookDetails {
        key,
        title: field(&info, "h1")?.ok_or(BAD)?,
        author: None,
        status: field(&doc, ".manga-detail .info > p")?,
        genres: doc
            .select(".manga-detail .meta a[href*='/manga-list/']")?
            .iter()
            .map(Node::text)
            .collect(),
        cover_url: cover(attr(&doc, ".manga-detail .poster img", "src")?.as_deref()),
        description: (!lines.is_empty()).then(|| lines.join("\n\n")),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::cards::index(path, n, ".m-list li.item a", |a| {
        field(a, "span")?.ok_or_else(|| BAD.into())
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(
        id,
        ".ImageGallery img[data-original]",
        &["data-original"],
        false,
    )
}
