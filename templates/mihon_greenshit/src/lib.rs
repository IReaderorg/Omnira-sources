//! Keiyoushi lib-multisrc/greenshit 79b9d048914d, Apache-2.0.
//! Public scan catalogs only. No login exchange or member-only chapters.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::{html::Node, http},
    simple::encode_query_component as enc,
    templates::catalog::Select,
};
use serde_json::Value;
use std::{collections::HashSet, marker::PhantomData};

pub trait Config: Default {
    fn site() -> &'static Site;
    const SCAN: u64;
    const GENRE: u64;
}
#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

fn number(v: &Value) -> ResultOf<u64> {
    v.as_u64().filter(|n| *n > 0).ok_or_else(|| INVALID.into())
}
fn required(v: &Value) -> ResultOf<String> {
    v.as_str()
        .filter(|v| !v.is_empty())
        .map(String::from)
        .ok_or_else(|| INVALID.into())
}
fn selections(maid: bool) -> [Select<'static>; 3] {
    let format = Select {
        id: "formt_id",
        label: "Formato",
        options: if maid {
            &[("Todos", ""), ("Manhwa", "16")]
        } else {
            &[
                ("Todos", ""),
                ("Mangá", "3"),
                ("Manhua", "2"),
                ("Manhwa", "1"),
            ]
        },
    };
    let status = Select {
        id: "stt_id",
        label: "Status",
        options: if maid {
            &[
                ("Todos", ""),
                ("Cancelado", "13"),
                ("Completo", "12"),
                ("Em Andamento", "10"),
                ("Hiato", "11"),
            ]
        } else {
            &[
                ("Todos", ""),
                ("Cancelado", "4"),
                ("Concluído", "2"),
                ("Em Andamento", "1"),
                ("Hiato", "3"),
            ]
        },
    };
    let order = Select {
        id: "orderBy",
        label: "Ordenação",
        options: &[
            ("Última atualização", "ultima_atualizacao"),
            ("Lançamentos", "criacao"),
            ("Mais Visualizadas", "visualizacoes_geral"),
            ("Melhor avaliação", "rating"),
            ("A-Z", "nome"),
        ],
    };
    [format, status, order]
}

impl<C: Config> Family<C> {
    fn fetch(&self, path: &str) -> ResultOf<Value> {
        let url = format!("{}/{path}", C::site().origins[1]);
        let mut req = HostHttpRequest::get(&url);
        req.allow_redirects = false;
        req.use_cookies = false;
        req.headers.insert("scan-id".into(), C::SCAN.to_string());
        let response = http::request(&req)?;
        if response.final_url != url {
            return Err(DENIED.into());
        }
        match response.status {
            200 if response.body.len() <= 2 * 1024 * 1024 => {
                serde_json::from_str(&response.body).map_err(|_| INVALID.into())
            }
            200 => Err(LIMIT.into()),
            401 => Err("source.authentication".into()),
            403 => Err(DENIED.into()),
            404 => Err("source.removed".into()),
            429 => Err("source.rate_limited".into()),
            _ => Err("source.unavailable".into()),
        }
    }

    fn image(&self, src: &str, wp: bool, work: u64, chapter: Option<&str>) -> ResultOf<String> {
        let site = C::site();
        if src.starts_with("https://") {
            return site.image(src);
        }
        if src.is_empty() || src.contains(':') || src.starts_with("//") {
            return Err(DENIED.into());
        }
        let base = if chapter.is_some() {
            site.origins[2].to_owned()
        } else {
            format!("{}/cdn", site.origins[1])
        };
        let shard = src
            .strip_prefix('/')
            .and_then(|p| p.split_once('/'))
            .is_some_and(|(s, _)| s.len() == 32 && s.bytes().all(|c| c.is_ascii_hexdigit()));
        let path = if src.starts_with("WP-manga") {
            format!("wp-content/uploads/{src}")
        } else if src.starts_with("uploads/") {
            format!("wp-content/{src}")
        } else if src.starts_with("wp-content/") {
            src.into()
        } else if wp || shard || src.starts_with("manga_") {
            format!(
                "wp-content/uploads/WP-manga/data/{}",
                src.trim_start_matches('/')
            )
        } else {
            let prefix = format!("scans/{}/obras/{work}", C::SCAN);
            let name = src.trim_start_matches('/');
            match chapter {
                Some(n) => format!("{prefix}/capitulos/{n}/{name}"),
                None => format!("{prefix}/{name}?width=300"),
            }
        };
        site.image(&format!("{base}/{path}"))
    }

    fn item(&self, row: &Value) -> ResultOf<BookItem> {
        if number(&row["scan_id"])? != C::SCAN {
            return Err(DENIED.into());
        }
        let id = number(&row["obr_id"])?;
        Ok(BookItem {
            key: format!("obra/{id}"),
            title: required(&row["obr_nome"])?,
            author: None,
            cover_url: row["obr_imagem"]
                .as_str()
                .and_then(|s| self.image(s, false, id, None).ok()),
        })
    }

    fn work(&self, key: &str) -> ResultOf<Value> {
        let id: u64 = key
            .strip_prefix("obra/")
            .ok_or(DENIED)?
            .parse()
            .map_err(|_| DENIED)?;
        let row = self.fetch(&format!("obras/{id}"))?;
        if self.item(&row)?.key != key {
            return Err(DENIED.into());
        }
        Ok(row)
    }

    fn search_path(&self, q: &str, page: u32, filters: &[FilterValue]) -> ResultOf<String> {
        let mut url = format!("obras/buscar?limite=26&pagina={page}");
        if !q.is_empty() {
            url.push_str(&format!("&obr_nome={}", enc(q)));
        }
        for select in selections(C::SCAN == 3) {
            if let Some(v) = select.selected(filters)?.filter(|s| !s.is_empty()) {
                url.push_str(&format!("&{}={v}", select.id));
            }
        }
        let mut data = None;
        for (field, array, id, label) in [
            ("gen_id", "generos", "gen_id", "gen_nome"),
            ("tag_ids", "tags", "tag_id", "tag_nome"),
        ] {
            let Some(value) = filters
                .iter()
                .find(|f| f.id == field && !f.value.is_empty())
            else {
                if field == "gen_id" {
                    url.push_str("&todos_generos=1");
                }
                continue;
            };
            if data.is_none() {
                data = Some(self.fetch("obras/filtros")?);
            }
            let choices = data.as_ref().ok_or(INVALID)?[array]
                .as_array()
                .ok_or(INVALID)?;
            for input in value.value.split(',') {
                let row = choices
                    .iter()
                    .find(|r| r[label].as_str() == Some(input.trim()))
                    .ok_or(INVALID)?;
                url.push_str(&format!("&{field}={}", number(&row[id])?));
            }
        }
        Ok(url)
    }
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn filters(&self) -> Vec<FilterDef> {
        let mut fields: Vec<_> = selections(C::SCAN == 3)
            .iter()
            .map(|s| s.definition())
            .collect();
        for (id, label) in [("gen_id", "Gêneros"), ("tag_ids", "Tags")] {
            fields.push(FilterDef::Text {
                id: id.into(),
                label: label.into(),
            });
        }
        fields
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if page == 0 {
            return Err(INVALID.into());
        }
        let path = match listing {
            "popular" => format!(
                "obras/ranking?tipo=visualizacoes_geral&limite=26&pagina={page}&gen_id={}",
                C::GENRE
            ),
            "latest" => format!(
                "obras/atualizacoes?pagina={page}&limite=26&gen_id={}",
                C::GENRE
            ),
            "search" => self.search_path(q, page, filters)?,
            _ => return Err(UNSUPPORTED.into()),
        };
        let data = self.fetch(&path)?;
        let books = data["obras"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|v| self.item(v))
            .collect::<ResultOf<_>>()?;
        let total = ["totalPages", "paginas", "totalPaginas"]
            .iter()
            .find_map(|k| data[*k].as_u64())
            .unwrap_or(0);
        Ok(BookPage {
            books,
            has_next_page: total > u64::from(page),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let row = self.work(key)?;
        let item = self.item(&row)?;
        let mut genres = vec![];
        if let Some(s) = row["genero"]["gen_nome"].as_str() {
            genres.push(s.to_owned());
        }
        if let Some(tags) = row["tags"].as_array() {
            genres.extend(
                tags.iter()
                    .filter_map(|v| v["tag_nome"].as_str().map(String::from)),
            );
        }
        Ok(BookDetails {
            key: key.into(),
            title: item.title,
            author: None,
            cover_url: item.cover_url,
            genres,
            description: row["obr_descricao"]
                .as_str()
                .map(Node::parse)
                .transpose()?
                .map(|d| d.text()),
            status: row["status"]["stt_nome"].as_str().map(String::from),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let row = self.work(key)?;
        let mut seen = HashSet::new();
        let mut chapters = vec![];
        for c in row["capitulos"].as_array().ok_or(INVALID)? {
            let id = number(&c["cap_id"])?;
            if c["cap_liberado"] != true || !seen.insert(id) {
                continue;
            }
            chapters.push(ChapterItem {
                key: chapter_key(key, &id.to_string()),
                title: required(&c["cap_nome"])?,
                number: c["cap_numero"]
                    .as_f64()
                    .map(|n| n as f32)
                    .filter(|n| n.is_finite()),
                date_upload: None,
            });
        }
        chapters.sort_by(|a, b| a.number.unwrap_or(0.0).total_cmp(&b.number.unwrap_or(0.0)));
        Ok(chapters)
    }
    fn images(&self, key: &str, chapter: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|c| c.key == chapter) {
            return Err(DENIED.into());
        }
        let id = chapter.split_once("/chapter/").ok_or(DENIED)?.1;
        let row = self.fetch(&format!("capitulos/{id}"))?;
        if number(&row["cap_id"])?.to_string() != id
            || row["cap_liberado"] == false
            || self.item(&row["obra"])?.key != key
        {
            return Err(DENIED.into());
        }
        let work = number(&row["obra"]["obr_id"])?;
        let n = row["cap_numero"]
            .as_f64()
            .ok_or(INVALID)?
            .to_string()
            .replace('.', "_");
        row["cap_paginas"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|p| {
                let src = p.as_str().or_else(|| p["src"].as_str()).ok_or(INVALID)?;
                self.image(src, p["is_wp"] == true, work, Some(&n))
            })
            .collect()
    }
}
