use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const LANGUAGE: Select<'static> = Select {
    id: "language",
    label: "語言",
    options: &[("繁體中文", ""), ("简体中文", "cn/")],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "排序",
    options: &[
        ("最新上架", ""),
        ("最近更新", "-update"),
        ("最高人气", "-views"),
        ("日排行", "rank|"),
        ("週排行", "rank|-week"),
        ("月排行", "rank|-month"),
        ("歷史排行", "rank|-views"),
    ],
};
const COUNTRY: Select<'static> = Select {
    id: "country",
    label: "作品地区",
    options: &[
        ("所有", ""),
        ("日本", "japan"),
        ("港台", "hongkong"),
        ("歐美", "europe"),
        ("內地", "china"),
        ("韓國", "korea"),
        ("其他", "other"),
    ],
};
const TAG: Select<'static> = Select {
    id: "tag",
    label: "作品类型",
    options: &[
        ("所有", ""),
        ("魔幻", "mohuan"),
        ("魔法", "mofa"),
        ("熱血", "rexue"),
        ("冒險", "maoxian"),
        ("懸疑", "xuanyi"),
        ("偵探", "zhentan"),
        ("愛情", "aiqing"),
        ("校園", "xiaoyuan"),
        ("搞笑", "gaoxiao"),
        ("四格", "sige"),
        ("科幻", "kehuan"),
        ("神鬼", "shengui"),
        ("舞蹈", "wudao"),
        ("音樂", "yinyue"),
        ("百合", "baihe"),
        ("後宮", "hougong"),
        ("機戰", "jizhan"),
        ("格鬥", "gedou"),
        ("恐怖", "kongbu"),
        ("萌系", "mengxi"),
        ("武俠", "wuxia"),
        ("社會", "shehui"),
        ("歷史", "lishi"),
        ("耽美", "danmei"),
        ("勵志", "lizhi"),
        ("職場", "zhichang"),
        ("生活", "shenghuo"),
        ("治癒", "zhiyu"),
        ("偽娘", "weiniang"),
        ("黑道", "heidao"),
        ("戰爭", "zhanzheng"),
        ("競技", "jingji"),
        ("體育", "tiyu"),
        ("美食", "meishi"),
        ("腐女", "funv"),
        ("宅男", "zhainan"),
        ("推理", "tuili"),
        ("雜誌", "zazhi"),
    ],
};
const AUDIENCE: Select<'static> = Select {
    id: "audience",
    label: "适合受众",
    options: &[
        ("所有", ""),
        ("少女", "shaonv"),
        ("少年", "shaonian"),
        ("青年", "qingnian"),
        ("兒童", "ertong"),
        ("通用", "tongyong"),
    ],
};
const YEAR: Select<'static> = Select {
    id: "year",
    label: "出品年份",
    options: &[
        ("所有", ""),
        ("2026", "2026"),
        ("2025", "2025"),
        ("2024", "2024"),
        ("2023", "2023"),
        ("2022", "2022"),
        ("2021", "2021"),
        ("2020", "2020"),
        ("2019", "2019"),
        ("2018", "2018"),
        ("2017", "2017"),
        ("2016", "2016"),
        ("2015", "2015"),
        ("2014", "2014"),
        ("2013", "2013"),
        ("2012", "2012"),
        ("2011", "2011"),
        ("2010", "2010"),
        ("00年代", "200x"),
        ("90年代", "199x"),
        ("80年代", "198x"),
        ("70年代或更早", "197x"),
    ],
};
const END: Select<'static> = Select {
    id: "end",
    label: "目前进度",
    options: &[("所有", ""), ("連載中", "0"), ("已完結", "1")],
};

#[derive(Default)]
pub struct Preferences;

impl Profile for Preferences {
    fn fields() -> Vec<Field> {
        vec![choices(
            "pref_key_lang",
            "language",
            "語言",
            Some("zh-hant"),
            &[("zh-hant", "繁體中文"), ("cn", "简体中文")],
        )]
    }

    fn language(path: &str) -> &'static str {
        if path.starts_with("cn/") {
            "zh-Hans"
        } else {
            "zh-Hant"
        }
    }
}

fn saved_locale() -> ResultOf<&'static str> {
    match settings::get("pref_key_lang").as_deref() {
        None | Some("" | "zh-hant") => Ok(""),
        Some("cn" | "zh-hans") => Ok("cn/"),
        _ => Err(UNSUPPORTED.into()),
    }
}

pub fn filters() -> Vec<FilterDef> {
    vec![
        LANGUAGE.definition(),
        SORT.definition(),
        COUNTRY.definition(),
        TAG.definition(),
        AUDIENCE.definition(),
        YEAR.definition(),
        END.definition(),
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path.strip_prefix("cn/").unwrap_or(path), "comics/")
}

fn src(img: &Node) -> Option<String> {
    img.attr("data-src").or_else(|| img.attr("src"))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/")) {
        let mut path = local_path(q)?;
        if path.starts_with("chapters/") || path.starts_with("cn/chapters/") {
            let doc = document(&format!("{SITE}/{path}"))?;
            path = href(&doc.select_first("a[data-flux-button]")?.ok_or(BAD)?)?;
        }
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let locale = LANGUAGE.selected(filters)?.unwrap_or(saved_locale()?);
    let order = match mode {
        "popular" => "-views",
        "latest" => "-update",
        _ => SORT.selected(filters)?.unwrap_or(""),
    };
    let ranking = order.starts_with("rank|");
    let section = if ranking { "rank" } else { "comics" };
    let mut url = format!("{SITE}/{locale}{section}");
    let mut args = vec![];
    if !ranking && !q.is_empty() {
        args.push(format!("q={}", encode(q)));
    }
    let sort = order.trim_start_matches("rank|");
    if !sort.is_empty() {
        args.push(format!("sort={sort}"));
    }
    for choice in [COUNTRY, TAG, AUDIENCE, YEAR, END] {
        if let Some(value) = choice.selected(filters)?.filter(|s| !s.is_empty()) {
            args.push(format!("filter%5B{}%5D={value}", choice.id));
        }
    }
    if !ranking && n > 1 {
        args.push(format!("page={n}"));
    }
    if !args.is_empty() {
        url.push('?');
        url.push_str(&args.join("&"));
    }
    let mut books = vec![];
    if ranking && n > 1 {
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let doc = document(&url)?;
    if ranking {
        for a in doc.select("table > tbody > tr > td:nth-child(2) a")? {
            let path = href(&a)?;
            validate(&path)?;
            books.push(book(&path, &a.text(), None)?);
        }
    } else {
        for row in doc.select("div.grid > div.group")? {
            let path = href(&row.select_first("a")?.ok_or(BAD)?)?;
            validate(&path)?;
            let img = row.select_first("img")?.ok_or(BAD)?;
            books.push(book(
                &path,
                &img.attr("alt").ok_or(BAD)?,
                src(&img).as_deref(),
            )?);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: !ranking
            && doc
                .select_first("nav[role='navigation'] a[rel='next']")?
                .is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let info = doc.select_first("div[data-flux-card]")?.ok_or(BAD)?;
    let img = info
        .select_first("img.object-cover")?
        .as_ref()
        .and_then(src);
    let title = field(&info, "div[data-flux-heading]")?.ok_or(BAD)?;
    let status = field(&info, "div[data-flux-badge]")?;
    let description = field(&info, "div[data-flux-badge] + div + div div[x-show='show']")?
        .or(attr(&doc, "meta[name='description']", "content")?);
    let author = field(&info, "div[data-flux-badge] + div > :first-child a")?;
    let genres = info
        .select("div[data-flux-badge] + div > div:nth-child(2) ~ div a")?
        .iter()
        .map(Node::text)
        .collect();
    Ok(BookDetails {
        key,
        title,
        author,
        genres,
        status,
        description,
        cover_url: cover(img.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut publication = Publication::default();
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        publication.title = field(&doc, "div[data-flux-card] div[data-flux-heading]")?;
        let date = field(&doc, "time[datetime]")?;
        for group in doc.select("div[data-flux-card] + div div[x-data]")? {
            let note = field(&group, ":scope > div:first-child > div:first-child")?;
            let data = group.attr("x-data").ok_or(BAD)?;
            let Some((_, list)) = data.split_once("chapters: ") else {
                continue;
            };
            let mut stream = serde_json::Deserializer::from_str(list).into_iter::<Value>();
            let records = stream.next().ok_or(BAD)?.map_err(|_| BAD)?;
            for row in array(&records)? {
                let id = row["id"].as_u64().ok_or(BAD)?.to_string();
                let item = chapter(path, &id, required(&row["title"])?, None)?;
                publication.credit(&item, note.as_deref());
                chapters.push(item);
            }
        }
        if let (Some(label), Some((first, rest))) = (date, chapters.split_first_mut()) {
            upload_dates(std::slice::from_mut(first), &[label]);
            for item in rest {
                item.date_upload = first.date_upload;
            }
        }
    }
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(
        &format!("chapters/{}", decimal(id)?),
        "img[x-ref]",
        &["data-src", "src"],
        false,
    )
}
