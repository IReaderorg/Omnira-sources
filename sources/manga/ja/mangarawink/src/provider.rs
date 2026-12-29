use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const GENRE: Select<'static> = Select {
    id: "genre",
    label: "ジャンル",
    options: &[
        ("全てのジャンル", ""),
        ("コメディ", "コメディ"),
        ("ファンタジー", "ファンタジー"),
        ("アクション", "アクション"),
        ("ロマンス", "ロマンス"),
        ("ドラマ", "ドラマ"),
        ("青年", "青年"),
        ("少年", "少年"),
        ("冒険", "冒険"),
        ("ギャグ・コメディ", "ギャグ・コメディ"),
        ("SF・ファンタジー", "SF・ファンタジー"),
        ("アドベンチャー", "アドベンチャー"),
        ("アクション・アドベンチャー", "アクション・アドベンチャー"),
        ("ハーレム", "ハーレム"),
        ("エッチ", "エッチ"),
        ("学園", "学園"),
        ("くらし・生活", "くらし・生活"),
        ("超自然的な", "超自然的な"),
        ("ホラー", "ホラー"),
        ("フルカラー", "フルカラー"),
        ("人生のひとこま", "人生のひとこま"),
        ("学校生活", "学校生活"),
        ("神秘", "神秘"),
        ("スポーツ", "スポーツ"),
        ("成熟した", "成熟した"),
        ("異世界", "異世界"),
        ("歴史的", "歴史的"),
        ("高校生", "高校生"),
        ("バトル", "バトル"),
        ("アニメ化", "アニメ化"),
        ("メディア化", "メディア化"),
        ("Action", "Action"),
        ("Adventure", "Adventure"),
        ("Business", "Business"),
        ("Comedy", "Comedy"),
        ("Cooking", "Cooking"),
        ("Drama", "Drama"),
        ("Ecchi", "Ecchi"),
        ("Fantasy", "Fantasy"),
        ("Harem", "Harem"),
        ("Horror", "Horror"),
        ("Isekai", "Isekai"),
        ("Mecha", "Mecha"),
        ("Mystery", "Mystery"),
        ("Romance", "Romance"),
        ("School", "School"),
        ("Seinen", "Seinen"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "状態",
    options: &[("全て", ""), ("連載中", "0"), ("完結済み", "1")],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "並び替え",
    options: &[
        ("トップ", "10"),
        ("最終更新", "-1"),
        ("最新", "15"),
        ("トップ月別", "11"),
        ("トップ週間", "12"),
        ("トップ日別", "13"),
        ("フォロー", "20"),
        ("章", "30"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![GENRE.definition(), STATUS.definition(), SORT.definition()]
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
    let mut url = format!("{SITE}/search/manga?");
    let sort = match mode {
        "latest" => "-1",
        "popular" => "10",
        _ => {
            if !q.is_empty() {
                url.push_str(&format!("keyword={}&", encode(q)));
            }
            for (name, value) in [
                ("genre", GENRE.selected(filters)?),
                ("status", STATUS.selected(filters)?),
            ] {
                if let Some(id) = value.filter(|id| !id.is_empty()) {
                    url.push_str(&format!("{name}={}&", encode(id)));
                }
            }
            SORT.selected(filters)?.unwrap_or("10")
        }
    };
    url.push_str(&format!("sort={sort}&page={n}"));
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select("ul.list_grid > li")? {
        let Some(link) = card.select_first(".book_name a")? else {
            continue;
        };
        let path = href(&link)?;
        validate(&path)?;
        let title = link.text();
        let thumbnail = attr(&card, ".book_avatar img", "data-original")?;
        books.push(book(&path, &title, thumbnail.as_deref())?);
    }
    let has_next_page = doc
        .select_first(".page_redirect a:has(p.active) + a")?
        .is_some();
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let info = doc.select_first(".book_info")?.ok_or(BAD)?;
    let mut lines: Vec<_> = doc
        .select(".story-detail-info p")?
        .iter()
        .map(Node::text)
        .filter(|p| !p.is_empty() && !p.ends_with("Raw free"))
        .collect();
    lines.extend(field(&info, ".other-name")?);
    Ok(BookDetails {
        key,
        title: field(&info, "h1")?.ok_or(BAD)?,
        author: field(&info, ".author .col-xs-9")?.filter(|s| s != "更新中"),
        status: None,
        genres: info.select(".list01 a")?.iter().map(Node::text).collect(),
        cover_url: cover(attr(&info, ".book_avatar img", "src")?.as_deref()),
        description: (!lines.is_empty()).then(|| lines.join("\n\n")),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::cards::index(
        path,
        n,
        ".works-chapter-item .name-chap a",
        |a| Ok(a.text()),
    )
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, ".page-chapter img", &["data-original"], false)
}
