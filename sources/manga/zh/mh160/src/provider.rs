use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const CATEGORY: Select<'static> = Select {
    id: "category",
    label: "分类",
    options: &[
        ("全部分类", "zaixian_hit.html"),
        ("连载中", "lianzai"),
        ("完结", "wanjie"),
        ("日韩", "zaixian_rhmh"),
        ("内地", "zaixian_dlmh"),
        ("港台", "zaixian_gtmh"),
        ("欧美", "zaixian_ommh"),
        ("其他", "zaixian_qita"),
        ("少年", "shaonianqu"),
        ("少女", "shaonvqu"),
        ("青年", "qingnian"),
        ("少儿", "shaoer"),
        ("热血", "rexue"),
        ("格斗", "gedou"),
        ("科幻", "kehuan"),
        ("竞技", "jingji"),
        ("搞笑", "gaoxiao"),
        ("推理", "tuili"),
        ("恐怖", "kongbu"),
        ("耽美", "danmei"),
        ("恋爱", "lianai"),
        ("生活", "shenghuo"),
        ("战争", "zhanzheng"),
        ("故事", "gushi"),
        ("冒险", "maoxian"),
        ("魔幻", "mohuan"),
        ("玄幻", "xuanhuan"),
        ("校园", "xiaoyuan"),
        ("悬疑", "xuanyi"),
        ("萌系", "mengxi"),
        ("穿越", "chuanyue"),
        ("后宫", "hougong"),
        ("都市", "dushi"),
        ("武侠", "wuxia"),
        ("历史", "lishi"),
        ("同人", "tongren"),
        ("励志", "lizhi"),
        ("百合", "baihe"),
        ("治愈", "zhiyu"),
        ("机甲", "jijia"),
        ("纯爱", "chunai"),
        ("美食", "meishi"),
        ("血腥", "xuexing"),
        ("僵尸", "jiangshi"),
        ("恶搞", "egao"),
        ("虐心", "nuexin"),
        ("动作", "dongzuo"),
        ("惊险", "jingxian"),
        ("唯美", "weimei"),
        ("震撼", "zhenhan"),
        ("复仇", "fuchou"),
        ("侦探", "zhentan"),
        ("脑洞", "naodong"),
        ("奇幻", "qihuan"),
        ("宫斗", "gongdou"),
        ("爆笑", "baoxiao"),
        ("运动", "yundong"),
        ("青春", "qingchun"),
        ("灵异", "lingyi"),
        ("古风", "gufeng"),
        ("权谋", "quanmou"),
        ("节操", "jiecao"),
        ("明星", "mingxing"),
        ("暗黑", "anhei"),
        ("社会", "shehui"),
        ("浪漫", "langman"),
        ("仙侠", "xianxia"),
        ("伪娘", "weiniang"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![CATEGORY.definition()]
}

const HOSTS: [&str; 5] = [
    "https://mhpic5er.tgmhfc.uk",
    "https://mhpic789-5.tgmhfc.uk",
    "https://mhpic7fr.tgmhfc.uk",
    "https://mhpicwt.tgmhfc.uk",
    "https://mhpicwx.tgmhfc.uk",
];
const MOBILE: &str = "https://m.mh160mh.com";

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "kanmanhua/")?;
    let slug = path
        .trim_end_matches('/')
        .strip_prefix("kanmanhua/")
        .ok_or(DENIED)?;
    if !slug.bytes().all(|c| c.is_ascii_alphanumeric()) {
        return Err(DENIED.into());
    }
    Ok(())
}

fn series(raw: &str) -> ResultOf<String> {
    let raw = raw.strip_prefix(MOBILE).unwrap_or(raw);
    let local = local_path(raw)?;
    let slug = local
        .strip_prefix("kanmanhua/")
        .ok_or(DENIED)?
        .split('/')
        .next()
        .ok_or(DENIED)?;
    let path = format!("kanmanhua/{slug}/");
    validate(&path)?;
    Ok(path)
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/kanmanhua/")) {
        return Ok(one_book(details(&series(q)?)?));
    }
    let (url, selector, link, img) = if !q.is_empty() {
        (
            format!(
                "{SITE}/statics/searchelxt1e1.aspx?key={}&page={n}",
                encode(q)
            ),
            "ul.mh-search-list > li",
            ".mh-works-title h4 a",
            ".mh-nlook-w img",
        )
    } else if mode == "search" {
        (
            format!(
                "{MOBILE}/kanmanhua/{}",
                CATEGORY.selected(filters)?.unwrap_or("zaixian_hit.html")
            ),
            "#listbody li",
            "a.ImgA",
            "a.ImgA img",
        )
    } else {
        let ranking = if mode == "latest" { "recent" } else { "hit" };
        (
            format!("{MOBILE}/kanmanhua/zaixian_{ranking}.html"),
            ".itemBox",
            ".itemTxt a.title",
            ".itemImg img",
        )
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for row in doc.select(selector)? {
        let Some(a) = row.select_first(link)? else {
            continue;
        };
        let path = series(&a.attr("href").ok_or(BAD)?)?;
        let title = if link == "a.ImgA" {
            field(&row, "a.txtA")?.unwrap_or_else(|| {
                path.trim_end_matches('/')
                    .trim_start_matches("kanmanhua/")
                    .into()
            })
        } else {
            a.text()
        };
        let src = attr(&row, img, "src")?;
        let src = src
            .as_deref()
            .map(|s| image(origin(&url)?, s))
            .transpose()?;
        books.push(book(&path, &title, src.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let title = field(&doc, ".mh-date-info-name h4 a")?
        .or(field(&doc, ".txtItme.h1")?)
        .or(field(&doc, "title")?.and_then(|s| s.split("漫画,").next().map(str::to_string)))
        .ok_or(BAD)?;
    let author = field(&doc, ".works-info-tc .one em")?;
    let author = if author.is_none() {
        doc.select(".sub_r .txtItme")?.iter().find_map(|el| {
            el.text()
                .split_once("作者：")
                .map(|(_, s)| s.trim().to_owned())
        })
    } else {
        author
    };
    let mut status = None;
    for row in doc.select("p.works-info-tc span")? {
        if row.text().contains("状态") {
            status = field(&row, "em")?;
            break;
        }
    }
    Ok(BookDetails {
        key,
        title,
        author,
        status,
        genres: vec![],
        description: field(&doc, "#workint")?.or(field(&doc, ".detailContent p")?),
        cover_url: cover(
            attr(&doc, ".mh-date-bgpic img", "src")?
                .or(attr(&doc, "#Cover img", "src")?)
                .as_deref(),
        ),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::cards::index(
        path,
        n,
        "ul[id^='mh-chapter-list-ol'] li a, ul[id^='chapterList_ul'] li a",
        |a| Ok(field(a, "p")?.unwrap_or_else(|| a.text())),
    )
}

fn quoted<'a>(html: &'a str, field: &str) -> Option<&'a str> {
    html.split_once(field)?
        .1
        .trim_start()
        .strip_prefix('=')?
        .trim_start()
        .strip_prefix('"')?
        .split_once('"')
        .map(|v| v.0)
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let html = fetch(&format!("{SITE}/{id}"), false)?;
    let data = crate::text64::decode(quoted(&html, "qTcms_S_m_murl_e").ok_or(BAD)?)?;
    if data.contains("+http://") || data.contains("+https://") {
        return Err("source.removed".into());
    }
    let pid = quoted(&html, "qTcms_S_p_id")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    let host = if pid > 542724 {
        HOSTS[(pid % 5) as usize]
    } else {
        "https://mhpic6.tgmhfc.uk"
    };
    let mut urls = vec![];
    for raw in data.split("$qingtiandy$").filter(|s| !s.trim().is_empty()) {
        let url = if raw.starts_with("http") {
            raw.to_owned()
        } else if raw.starts_with('/') {
            format!(
                "{host}{}",
                raw.split('/').map(encode).collect::<Vec<_>>().join("/")
            )
        } else {
            format!("{SITE}/statics/pic/?p={}", encode(raw).replace("%20", "+"))
        };
        origin(&url)?;
        urls.push(url);
    }
    Ok(Images::Direct(urls))
}
