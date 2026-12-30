use crate::{SITE, reader::*};
use omnira_source_sdk::host::utilities::join;
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const RANKING: Select<'static> = Select {
    id: "ranking",
    label: "ランキング",
    options: &[
        ("累計", "all"),
        ("年間", "yearly"),
        ("月間", "monthly"),
        ("週間", "weekly"),
        ("新着", "new"),
        ("オススメ", "fuatured"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "状態",
    options: &[("すべて", ""), ("連載中", "0"), ("完結済み", "1")],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "カテゴリー",
    options: &[
        ("すべて", ""),
        ("ファンタジー", "1"),
        ("恋愛・ラブコメ", "2"),
        ("アクション", "3"),
        ("スポーツ", "4"),
        ("ヤンキー／喧嘩", "5"),
        ("ホラー", "6"),
        ("ミステリー／サスペンス", "7"),
        ("歴史", "8"),
        ("SF", "9"),
        ("ギャグ", "10"),
        ("エッセイコミック", "11"),
        ("ノンフィクション", "12"),
        ("職業もの", "13"),
        ("BL", "14"),
        ("百合", "16"),
        ("日常系", "17"),
        ("その他", "19"),
    ],
};

const THEMES: &[(&str, &str)] = &[
    ("HIKE UP", "46"),
    ("青年誌志望", "1"),
    ("女性誌志望", "2"),
    ("少年誌志望", "13"),
    ("少女漫画志望", "15"),
    ("漫画歴浅め", "3"),
    ("デビュー済み", "4"),
    ("平成生まれ", "5"),
    ("未成年", "14"),
    ("プロ志望!!", "6"),
    ("アドバイス希望", "7"),
    ("アシスタント希望", "8"),
    ("原作者志望", "9"),
    ("作画志望", "10"),
    ("NEO初投稿", "12"),
    ("GL・百合", "17"),
    ("BL", "18"),
    ("タテ読み", "19"),
    ("４コマ", "21"),
];

pub fn filters() -> Vec<FilterDef> {
    let mut fields = vec![
        RANKING.definition(),
        STATUS.definition(),
        GENRE.definition(),
    ];
    for &(name, id) in THEMES {
        fields.push(FilterDef::Select {
            id: format!("theme_{id}"),
            label: name.into(),
            options: vec!["指定なし".into(), "含む".into()],
        });
    }
    fields
}

fn hex32(id: &str) -> ResultOf<&str> {
    if id.len() != 32
        || !id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(DENIED.into());
    }
    Ok(id)
}

fn work(path: &str) -> ResultOf<&str> {
    hex32(
        path.strip_prefix("works/")
            .and_then(|s| s.strip_suffix(".html"))
            .ok_or(DENIED)?,
    )
}

pub fn validate(path: &str) -> ResultOf<()> {
    work(path).map(|_| ())
}

// Accept the publisher's mobile and desktop links, but never interpret
// a work path embedded in a foreign URL or query as a local episode.
fn linked_work(href: &str) -> ResultOf<String> {
    let raw = href.split(['?', '#']).next().ok_or(DENIED)?;
    let raw = raw.strip_prefix("https://www.daysneo.com/").unwrap_or(raw);
    let route = local_path(raw)?;
    let path = route.strip_prefix("sp/").unwrap_or(&route);
    let tail = path.strip_prefix("works/").ok_or(DENIED)?;
    Ok(tail.strip_suffix(".html").unwrap_or(tail).to_owned())
}

fn work_link(href: &str) -> ResultOf<String> {
    let path = linked_work(href)?;
    let id = if let Some((parent, episode)) = path.split_once("/episode/") {
        hex32(episode)?;
        hex32(parent)?
    } else {
        hex32(&path)?
    };
    Ok(format!("works/{id}.html"))
}

fn ranking(kind: &str, page: u32) -> ResultOf<String> {
    if !RANKING.options.iter().any(|(_, v)| *v == kind) {
        return Err(UNSUPPORTED.into());
    }
    Ok(format!("{SITE}/sp/ranking/{kind}/?page_num={page}"))
}

fn search(query: &str, n: u32, filters: &[FilterValue]) -> ResultOf<String> {
    let mut args = vec![];
    if !query.is_empty() {
        args.push(format!("free_word={}", encode(query)));
    }
    for (key, choice) in [
        ("status", STATUS.selected(filters)?),
        ("genre_id", GENRE.selected(filters)?),
    ] {
        if let Some(value) = choice.filter(|s| !s.is_empty()) {
            args.push(format!("{key}={value}"));
        }
    }
    for &(_, id) in THEMES {
        if filter_text(filters, &format!("theme_{id}")) == "含む" {
            args.push(format!("theme_id%5B%5D={id}"));
        }
    }
    if args.is_empty() {
        return ranking(RANKING.selected(filters)?.unwrap_or("all"), n);
    }
    args.push(format!("search=&page_num={n}"));
    Ok(format!("{SITE}/sp/search/?{}", args.join("&")))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let link = q
        .strip_prefix("https://daysneo.com/")
        .or_else(|| q.strip_prefix("https://www.daysneo.com/"))
        .map(|path| path.strip_prefix("sp/").unwrap_or(path));
    let url = match (mode, link) {
        ("popular", _) => ranking("all", n)?,
        ("latest", _) => ranking("new", n)?,
        (_, Some(path)) if path.starts_with("works/") => {
            return Ok(one_book(details(&work_link(q)?)?));
        }
        (_, Some(path)) if path.starts_with("ranking/") => {
            let kind = path[8..]
                .split('/')
                .next()
                .filter(|s| !s.is_empty())
                .unwrap_or("all");
            ranking(kind, n)?
        }
        (_, Some(_)) => return Err(UNSUPPORTED.into()),
        _ => search(q, n, filters)?,
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select("ul.tile > li")? {
        let link = card.select_first("strong a[href*='/works/']")?.ok_or(BAD)?;
        let path = work_link(&link.attr("href").ok_or(BAD)?)?;
        let mut row = book(
            &path,
            &link.text(),
            attr(&card, "div.img img", "src")?.as_deref(),
        )?;
        row.author = field(&card, "p.author a")?;
        books.push(row);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first("li.last a")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let doc = document(&format!("{SITE}/sp/{path}"))?;
    let info = doc.select_first("div.inner.top")?.ok_or(BAD)?;
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: field(&info, "p.f150")?.ok_or(BAD)?,
        author: field(&info, "p.author a")?,
        cover_url: cover(attr(&info, "div.img img", "src")?.as_deref()),
        genres: info
            .select("ul.dspFbx li a span")?
            .iter()
            .map(Node::text)
            .collect(),
        description: field(&info, "div.p10:not(#favorite) > div:not([class])")?,
        status: None,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut page = ChapterPage {
        chapters: vec![],
        has_next_page: false,
    };
    if n != 1 {
        return Ok(page.into());
    }
    let doc = document(&format!("{SITE}/sp/{path}"))?;
    let parent = work(path)?;
    // Only the table of contents advertises public episodes. Other heading
    // sections also contain links, including recommendations.
    let sections = doc.select("h3, h3 + div")?;
    let contents = sections
        .windows(2)
        .find(|pair| {
            pair[0].text().contains("もくじ")
                && pair[0].outer_html().starts_with("<h3")
                && pair[1].outer_html().starts_with("<div")
        })
        .ok_or(DENIED)?;
    let mut dates = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for item in contents[1].select("li")?.iter().rev() {
        let Some(link) = item.select_first("strong a[href*='/episode/']")? else {
            continue;
        };
        let route = linked_work(&link.attr("href").ok_or(BAD)?)?;
        let (series, id) = route.split_once("/episode/").ok_or(DENIED)?;
        if series != parent {
            continue;
        }
        let id = hex32(id)?;
        if !seen.insert(id.to_owned()) {
            continue;
        }
        page.chapters.push(chapter(path, id, &link.text(), None)?);
        let text = field(item, "p.date")?.unwrap_or_default();
        let date = text
            .rsplit('：')
            .next()
            .unwrap_or_default()
            .trim()
            .replace(['年', '月'], "-");
        dates.push(
            date.strip_suffix('日')
                .map(|day| format!("{day}T00:00:00+09:00"))
                .unwrap_or_default(),
        );
    }
    upload_dates(&mut page.chapters, &dates);
    let publication = Publication {
        title: field(&doc, "div.inner.top p.f150")?,
        ..Default::default()
    };
    Ok(Index { page, publication })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let url = format!(
        "{SITE}/sp/works/{}/episode/{}.html",
        work(path)?,
        hex32(id)?
    );
    let doc = document(&url)?;
    let mut slides = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for script in doc.select("script")? {
        let raw = script.outer_html();
        for chunk in raw.split("#page_' + ").skip(1) {
            let Some((number, tail)) = chunk.split_once(").attr(\"src\", \"") else {
                continue;
            };
            let Ok(n) = number.parse::<u32>() else {
                continue;
            };
            let (src, _) = tail.split_once("\")").ok_or(BAD)?;
            let pair = (n, image(SITE, &join(&url, src)?)?);
            if seen.insert(pair.clone()) {
                slides.push(pair);
            }
        }
    }
    slides.sort_by_key(|pair| pair.0);
    let mut urls: Vec<_> = slides.into_iter().map(|(_, url)| url).collect();
    if urls.is_empty() {
        for img in doc.select("img.lazy[src*='/work/p_']")? {
            urls.push(image(SITE, &join(&url, &img.attr("src").ok_or(BAD)?)?)?);
        }
    }
    Ok(Images::Direct(urls))
}
