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
        ("アクション", "action"),
        ("メカ", "mecha"),
        ("オルタナティブワールド", "alternative-world"),
        ("神秘", "mystery"),
        ("アダルト", "adult"),
        ("ワンショット (one-shot)", "one-shot"),
        ("アニメ", "anime"),
        ("心理的", "psychological"),
        ("コメディ", "comedy"),
        ("ロマンス", "romance"),
        ("漫画", "comic"),
        ("学校生活", "school-life"),
        ("同人誌", "doujinshi"),
        ("SF", "sci-fi"),
        ("ドラマ", "drama"),
        ("青年", "seinen"),
        ("エッチ", "Ecchi"),
        ("少女", "Shoujo"),
        ("ファンタジー", "Fantasy"),
        ("少女愛 (shojou-ai)", "shojou-ai"),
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
        ("やおい", "Yaoi"),
        ("成熟した", "Mature"),
        ("異世界", "Isekai"),
        ("魔法", "Magic"),
        ("ロリコン", "Lolicon"),
        ("ワンショット (Oneshot)", "Oneshot"),
        ("該当なし", "N-A"),
        ("食べ物", "Food"),
        ("ゲーム", "Game"),
        ("戦争", "War"),
        ("エルフ", "Elves"),
        ("武道 (martial-arts)", "martial-arts"),
        ("少女愛 (shoujo-ai)", "shoujo-ai"),
        ("更新中", "updating"),
        ("百合", "yuri"),
        ("ショタコン", "shotacon"),
        ("SMARTOON", "SMARTOON"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![SORT.definition(), GENRE.definition()]
}

fn thumbnail(row: &Node) -> ResultOf<Option<String>> {
    Ok(attr(row, "img.img-fluid", "src")?.map(|s| {
        s.replace(
            "https://i0.wp.com/cdn.kumaraw.com/",
            "https://cdn.hachiraw.net/",
        )
    }))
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
    let suffix = if n > 1 {
        format!("/{n}")
    } else {
        String::new()
    };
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
    for card in doc.select("div.ng-scope > div.top-15")? {
        let Some(link) = card.select_first("a.ng-binding.SeriesName")? else {
            continue;
        };
        let path = href(&link)?;
        validate(&path)?;
        let title = link.text();
        let thumbnail = thumbnail(&card)?;
        books.push(book(&path, &title, thumbnail.as_deref())?);
    }
    let has_next_page = doc
        .select("ul.pagination li")?
        .iter()
        .any(|li| li.text().contains('→'));
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let row = doc.select_first("div.BoxBody > div.row")?.ok_or(BAD)?;
    let mut genres = vec![];
    let mut author = None;
    let mut lines = vec![];
    for li in row.select("li.list-group-item")? {
        let text = li.text();
        if text.contains("著者") {
            author = Some(
                text.replace("著者", "")
                    .trim_matches([' ', ':', '：'])
                    .into(),
            );
        } else if text.contains("ジャンル") {
            genres.extend(li.select("a")?.iter().map(Node::text));
        } else if li.select_first("span.mlabel")?.is_some() {
            lines.push(text);
        }
    }
    lines.extend(field(&row, "div.Content")?);
    Ok(BookDetails {
        key,
        author,
        genres,
        status: None,
        title: field(&row, "h1")?.ok_or(BAD)?,
        cover_url: cover(thumbnail(&row)?.as_deref()),
        description: (!lines.is_empty()).then(|| lines.join("\n\n")),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::cards::index(path, n, "a.ChapterLink", |a| {
        field(a, "span")?.ok_or_else(|| BAD.into())
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, "#TopPage img", &["src"], false)
}
