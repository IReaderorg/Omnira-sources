//! Reviewed Commons file page IDs, permanent description revisions and file metadata.
//! Keep the original description revision as a stable link even after a metadata edit.
//! The archive's order is explicit. Page IDs and titles are not a sorting key.
use super::*;

pub(super) struct Series {
    pub key: &'static str,
    pub title: &'static str,
    pub author: Option<&'static str>,
    pub credit: &'static str,
    pub lang: &'static str,
    pub kind: &'static str,
    pub scans: &'static [Scan],
}

pub(super) struct Scan {
    pub id: u32,
    pub revision: u32,
    pub pages: u16,
    pub title: &'static str,
    pub sha1: &'static str,
}

macro_rules! scans {
    ($(($id:literal, $revision:literal, $pages:literal, $title:literal, $sha:literal)),+ $(,)?) => {
        &[$(Scan { id: $id, revision: $revision, pages: $pages, title: $title, sha1: $sha }),+]
    }
}

pub(super) const SERIES: &[Series] = &[
    Series {
        key: "w/rest.php/v1/revision/1064642407/html",
        title: "ノンキナトウサン文庫 · Nonki na Tōsan Bunko",
        author: None,
        credit: "Five Japanese manga booklets published by 田村書店 in 1925. National Diet Library, JPNO 42009621, NDL 915160–915164. Listed in library order.",
        lang: "ja",
        kind: "manga",
        scans: scans![
            (
                141286754,
                1064642407,
                19,
                "NDL915160 ノンキナトウサン文庫 映画の巻",
                "ac2265ed2a90eb057f093198bd4b19283006dbda"
            ),
            (
                141286144,
                1064637272,
                19,
                "NDL915161 ノンキナトウサン文庫 左官の巻",
                "0f30b575be11a77cfce93a5706c42102f45afdfd"
            ),
            (
                141286041,
                1064636337,
                19,
                "NDL915162 ノンキナトウサン文庫 花見の巻",
                "297fed23031d90b41eb8cd4a261a66f15f2bbc2c"
            ),
            (
                141286756,
                1064642443,
                19,
                "NDL915163 ノンキナトウサン文庫 昼寝の巻",
                "adf1656febc28bceebacd656688c746ba4bc8b2a"
            ),
            (
                141286230,
                1178955795,
                19,
                "NDL915164 ノンキナトウサン文庫 バラックの巻",
                "001d8e523ec3c5952516b0bac8fe04ffa13e310b"
            ),
        ],
    },
    Series {
        key: "w/rest.php/v1/revision/1295622157/html",
        title: "文農諷刺畫集 · Wennong’s Satirical Cartoons",
        author: Some("黃文農 · Huang Wennong"),
        credit: "An anthology of 73 satirical cartoons with prefaces by several writers. 光華書局, 1927. National Library of China, MG/948.1/169. All 210 scans are available for online reading only.",
        lang: "zh",
        kind: "manhua",
        scans: scans![(
            132856446,
            1295622157,
            210,
            "NLC416-16jh002004-90050 文農諷刺畫集",
            "5b2bdd3d3f94d2e45ff053e25e5d56b9fbdb1b93"
        ),],
    },
    Series {
        key: "w/rest.php/v1/revision/1177508621/html",
        title: "北斎漫画 · Hokusai Manga",
        author: Some("葛飾北斎 · Katsushika Hokusai"),
        credit: "A collection of historical Japanese sketchbooks in fifteen volumes. National Diet Library, NDL 851646–851660. Original scan order with facing pages intact.",
        lang: "ja",
        kind: "manga",
        scans: scans![
            (
                143965486,
                1177508621,
                33,
                "NDL851646 北斎漫画 １編",
                "b296c3d3695d04906686990301e49bdee6b9e3a1"
            ),
            (
                143965549,
                1234290877,
                34,
                "NDL851647 北斎漫画 ２編",
                "386e0f0c2a63ce1a6711ac5ed43530e7d867aeca"
            ),
            (
                143965509,
                1097533866,
                37,
                "NDL851648 北斎漫画 ３編",
                "8f8baeca39380af30f771f2e9fc5bdab7a2f0563"
            ),
            (
                143965532,
                1196847943,
                33,
                "NDL851649 北斎漫画 ４編",
                "ea1d746df1277a257fc64f329a03edccdd6c9992"
            ),
            (
                143965623,
                1073875864,
                33,
                "NDL851650 北斎漫画 ５編",
                "5847a04a8d3eef3e760903fdf71ff1847dfc9876"
            ),
            (
                143965634,
                1090450151,
                33,
                "NDL851651 北斎漫画 ６編",
                "54ea4eeb4894489396244d5833b3954f3f2a5fcf"
            ),
            (
                143965654,
                1139259376,
                34,
                "NDL851652 北斎漫画 ７編",
                "21dbc89fda8b4847de8d9ea28a143dc67b486293"
            ),
            (
                143965680,
                1073876045,
                35,
                "NDL851653 北斎漫画 ８編",
                "b6a3656d5ba34267d8478a7f2233f7ee09d7fb17"
            ),
            (
                143965691,
                1073876066,
                33,
                "NDL851654 北斎漫画 ９編",
                "f14b9263cea6e7c94587f0cca6ad95e9b90077f9"
            ),
            (
                143965705,
                1073876172,
                33,
                "NDL851655 北斎漫画 １０編",
                "b3450757e9c6f4a5391952fdb68016de7251b8ba"
            ),
            (
                143965707,
                1086196032,
                33,
                "NDL851656 北斎漫画 １１編",
                "4d8b8dd2a67ebbe86b9163fd75aa0b56e8d2c4d8"
            ),
            (
                143965741,
                1073876288,
                34,
                "NDL851657 北斎漫画 １２編",
                "e06304fcbfac7faa3bf763c2bba082660891cd6a"
            ),
            (
                143965734,
                1073876247,
                33,
                "NDL851658 北斎漫画 １３編",
                "c6e791ca8aa7383bb29f507792fadcc4efd6e2da"
            ),
            (
                143965761,
                1115271224,
                33,
                "NDL851659 北斎漫画 １４編",
                "2b689c12c4e5b157c203413822f22d70f0511254"
            ),
            (
                143965774,
                1073876401,
                33,
                "NDL851660 北斎漫画 １５編",
                "be5d0122ed823e1ba3bcdc705e972a69ed9515a0"
            ),
        ],
    },
];

impl Scan {
    pub fn key(&self) -> String {
        format!("w/rest.php/v1/revision/{}", self.revision)
    }

    pub fn label(&self) -> String {
        let name = self
            .title
            .split_once(' ')
            .map_or(self.title, |(_, title)| title);
        format!("{name} · {} scans", self.pages)
    }

    pub fn urls(&self, template: &str) -> Vec<String> {
        (1..=self.pages)
            .map(|n| template.replacen("/page1-", &format!("/page{n}-"), 1))
            .collect()
    }

    pub fn offline(&self) -> bool {
        self.pages <= 128
    }
}

pub(super) fn catalog(query: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
    if page == 0 || query.len() > 512 {
        return Err("source.limit".into());
    }
    let (mut lang, mut kind) = ("all", "all");
    let mut seen = std::collections::BTreeSet::new();
    for filter in filters {
        if !seen.insert(&filter.id) {
            return Err(Failure::InvalidResponse.into());
        }
        match (filter.id.as_str(), filter.value.as_str()) {
            ("language", v @ ("all" | "ja" | "zh")) => lang = v,
            ("format", v @ ("all" | "manga" | "manhua")) => kind = v,
            _ => return Err(Failure::InvalidResponse.into()),
        }
    }
    let needle = query.trim().to_lowercase().replace('ō', "o");
    let books = SERIES
        .iter()
        .filter(|s| {
            page == 1 && (lang == "all" || s.lang == lang) && (kind == "all" || s.kind == kind)
        })
        .filter(|s| {
            [s.title, s.author.unwrap_or_default(), s.key, s.kind]
                .into_iter()
                .chain(s.scans.iter().map(|v| v.title))
                .any(|v| v.to_lowercase().replace('ō', "o").contains(&needle))
        })
        .map(|s| BookItem {
            key: format!("{SITE}/{}", s.key),
            title: s.title.into(),
            author: s.author.map(String::from),
            cover_url: None,
        })
        .collect();
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}
