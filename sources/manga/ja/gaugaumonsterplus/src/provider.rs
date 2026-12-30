// SPDX-License-Identifier: Apache-2.0
//! Keiyoushi src/ja/gaugaumonsterplus. See NOTICE.
use crate::{SITE, plain, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;

const WORK: &str = "list/work/";
const TAGS: &[&str] = &[
    "なし",
    "転生・召喚",
    "少年向け",
    "青年向け",
    "大人向け",
    "少女向け",
    "追放",
    "女性向け",
    "チート",
    "もふもふ",
    "スローライフ",
    "時代物",
    "異世界転生",
    "官能",
    "歴史",
    "婚約破棄",
    "暮らし",
    "料理",
    "結婚",
    "医療",
    "恋",
    "溺愛",
    "教養",
    "ミリタリー",
    "逆ハーレム",
    "戦争",
    "寝取られ",
    "おっぱい",
    "趣味",
    "巨乳",
    "ファッション",
    "グルメ",
    "TS",
    "最強",
    "天才",
    "勇者",
    "癒し",
    "魔王",
    "雑学",
    "女主人公",
    "成り上がり",
    "探偵",
    "引きこもり",
    "社畜",
    "ツンデレ",
    "子育て",
    "ヤンデレ",
    "絵本",
    "青年",
    "女性",
    "少女",
    "少年",
    "アウトドア",
    "おっさん",
    "スポーツ",
    "トレーニング",
    "幼馴染",
    "同級生",
    "ダイエット",
    "高校生",
    "令嬢",
    "美少女",
    "エッセイ",
    "美人",
    "妹",
    "貴族",
    "イケメン",
    "ヒューマンドラマ",
    "双子",
    "冒険",
    "魔法",
    "4コマ",
    "魔女",
    "ショートショート",
    "サキュバス",
    "スライム",
    "エルフ",
    "ヤンキー",
    "ギャンブル",
    "獣人",
    "サブカル",
    "ミステリー",
    "乙女ゲーム",
    "サスペンス",
    "シリアス",
    "ホラー",
    "ラブコメ",
    "恋愛",
    "胸キュン",
    "いじめ",
    "アクション",
    "サバイバル",
    "バトル",
    "絶望",
    "アニメ",
    "ギャグ",
    "動物",
    "猫",
    "非異世界",
    "百合",
    "内政",
    "BL",
    "ダンジョン",
    "幼なじみ",
    "田舎",
    "学園",
    "悪役令嬢",
    "なろう",
    "異世界",
    "メディアミックス",
    "ファンタジー",
    "お仕事もの",
    "人外",
    "オフィスラブ",
    "日常",
    "夫婦",
    "家族",
    "アラサー",
    "アラフォー",
    "中高年",
    "老後",
    "話題",
    "重版",
    "音楽",
    "幕末",
    "お金",
    "長期連載",
    "読み切り",
    "1話完結",
    "ゲーム",
    "人情",
    "ハーレム",
];

pub fn filters() -> Vec<FilterDef> {
    // The publisher's manga tags exceed the host's per-field option cap.
    // Keep the single-choice behavior across two bounded groups.
    TAGS.chunks(72)
        .enumerate()
        .map(|(n, values)| FilterDef::Select {
            id: if n == 0 { "tag" } else { "tag2" }.into(),
            label: format!("ジャンル（{}/2）", n + 1),
            options: std::iter::once("なし")
                .chain(values.iter().copied())
                .map(str::to_owned)
                .collect(),
        })
        .collect()
}

pub fn validate(path: &str) -> ResultOf<()> {
    if path.ends_with('/') || path == WORK {
        return Err(DENIED.into());
    }
    work_path(path, WORK)
}

pub fn catalog(mode: &str, q: &str, n: u32, values: &[FilterValue]) -> ResultOf<BookPage> {
    let mut tags = ["tag", "tag2"]
        .into_iter()
        .map(|key| filter_text(values, key))
        .filter(|value| !value.is_empty() && *value != "なし");
    let mut url = if mode == "popular" {
        format!("{SITE}/list/works?page={n}")
    } else if !q.is_empty() {
        format!("{SITE}/list/search-result?word={}", encode(q))
    } else if let Some(tag) = tags.next() {
        if tags.next().is_some() {
            return Err(UNSUPPORTED.into());
        }
        format!("{SITE}/list/tag/{}", encode(tag))
    } else {
        format!("{SITE}/list/works")
    };
    if mode != "popular" && n > 1 {
        let join = if url.contains('?') { '&' } else { '?' };
        url.push_str(&format!("{join}page={n}"));
    }
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select(".works__grid .list__box")? {
        let link = card.select_first("h4 a")?.ok_or(BAD)?;
        let key = href(&link)?.trim_end_matches('/').to_owned();
        validate(&key)?;
        let src = attr(&card, ".thumbnail .img-books", "src")?;
        books.push(book(&key, &link.text(), src.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc
            .select_first("ol.pagination li.next a:not([href='#'])")?
            .is_some(),
    })
}

fn load(path: &str) -> ResultOf<(Node, String)> {
    let root = document(&format!("{SITE}/{path}/episodes"))?;
    let title = field(&root, ".mbOff h1")?.ok_or(BAD)?;
    Ok((root, title))
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let (doc, title) = load(path)?;
    let authors = doc
        .select(".list__text span a")?
        .iter()
        .map(Node::text)
        .collect::<Vec<_>>()
        .join(", ");
    let cover_url = cover(attr(&doc, ".list__box .thumbnail .img-books", "src")?.as_deref());
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title,
        author: (!authors.is_empty()).then_some(authors),
        cover_url,
        description: field(&doc, "p.mbOff")?,
        genres: doc
            .select(".list__text .tag__item")?
            .iter()
            .map(Node::text)
            .collect(),
        status: None,
    })
}

fn number(text: &str) -> Option<f32> {
    let (major, minor) = text
        .strip_prefix('第')?
        .strip_suffix(')')?
        .split_once("話(")?;
    Some(major.parse::<u32>().ok()? as f32 + minor.parse::<u32>().ok()? as f32 / 10.0)
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut page = ChapterPage {
        chapters: vec![],
        has_next_page: false,
    };
    if n != 1 {
        return Ok(page.into());
    }
    let (doc, title) = load(path)?;
    let prefix = format!("{path}/episodes/");
    for row in doc.select("#episodes .episode__grid")? {
        if row
            .select_first(".episode__button-app, .episode__button-complete")?
            .is_some()
        {
            continue;
        }
        for link in row.select("a")? {
            let url = href(&link)?;
            let id = url
                .trim_end_matches('/')
                .strip_prefix(&prefix)
                .filter(|s| !s.contains('/'))
                .ok_or(DENIED)?;
            let mut label = field(&link, ".episode__num")?.ok_or(BAD)?;
            let number = number(&label);
            if let Some(suffix) = field(&link, ".episode__title")? {
                label.push_str(&format!("「{suffix}」"));
            }
            page.chapters.push(chapter(path, id, &label, number)?);
        }
    }
    if page.chapters.is_empty() {
        return Err(DENIED.into());
    }
    page.chapters.reverse();
    Ok(Index {
        page,
        publication: Publication::titled(&title),
    })
}

pub fn images(selection: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let viewer = format!("{SITE}/{}/episodes/{id}", &**selection);
    plain::pages(&viewer, &document(&viewer)?)
}
