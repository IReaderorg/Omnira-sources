//! Apache-2.0. Keiyoushi src/fr/mangaplexe and src/pt/{taosect,animexnovel}.
//! Published posts, galleries and chapter lists only. No view count mutations.
use crate::{reader::*,shared::*,MODULE,SITE};
use std::collections::BTreeSet;
const WP:&str="wp-json/wp/v2";
pub fn filters()->Vec<FilterDef> {
    match MODULE {
        "mangaplexe"=>option_fields(&[("series","Série"),("themes","Thèmes")]),
        "animexnovel"=>option_fields(&[("letra","Ordem"),("terms","Categorias")]),
        _=>vec![],
    }
}
pub fn validate(path:&str)->ResultOf<()> {
    match MODULE {
        "taosect"=>clean(path).map(|_|()),
        "mangaplexe"=>work_path(path,"category/"),
        _=>if local_path(&format!("{SITE}/{path}"))?==path {Ok(())} else {Err(DENIED.into())},
    }
}
fn archive(themes:bool,q:&str,series:&str)->ResultOf<Vec<BookItem>> {
    let name=if themes {"porno-hentai"} else {"heroines-hentai"};
    let doc=page(&format!("{SITE}/{name}/"))?;
    let mut books=vec![];
    for figure in doc.select("figure.wp-caption:has(a[href*='/category/'])")? {
        let path=local_path(&need(&figure,"a@href")?)?;
        if !series.is_empty() && path.split('/').nth(2)!=Some(series) {continue;}
        let caption=need(&figure,"figcaption")?;
        if !caption.to_lowercase().contains(&q.to_lowercase()){continue;}
        let title=field(&figure,"figcaption b")?.unwrap_or(caption);
        let cover=select(&figure,"img@src")?.map(|v|{
            if let Some((base,rest))=v.rsplit_once('-') && let Some((size,ext))=rest.split_once('.')
                && let Some((width,height))=size.split_once('x') && width.parse::<usize>().is_ok() && height.parse::<usize>().is_ok() {
                return format!("{base}.{ext}");
            }
            v
        });
        books.push(book(&path,&title,cover.as_deref())?);
    }
    Ok(books)
}
fn project_slug(item:&Value)->ResultOf<String> {
    let path=local_path(required(&item["link"])?)?;
    Ok(clean(path.split_once("projeto/").ok_or(BAD)?.1.trim_end_matches('/'))?.to_owned())
}
fn tao(mode:&str,q:&str,n:u32)->ResultOf<BookPage> {
    let (data,more)=if mode=="latest" {
        let (list,total)=wordpress_posts(&format!("{SITE}/{WP}/capitulos?order=desc&orderby=date&page={n}&per_page=100&_fields=post_id"))?;
        let mut seen=BTreeSet::new();
        let mut ids=vec![];
        for row in array(&list)? {
            let Some(id)=string(&row["post_id"]) else {continue;};
            if seen.insert(id.clone()) {ids.push(decimal(&id)?.to_owned());}
        }
        if ids.is_empty() {return Ok(BookPage {books:vec![],has_next_page:n<total});}
        (xhr_json(&format!("{SITE}/{WP}/projetos?include={}&per_page={}&orderby=include&_fields=title,thumbnail,link",ids.join(","),ids.len()))?,n<total)
    } else {
        let mut url=format!("{SITE}/{WP}/projetos?page={n}&per_page=18&_fields=title,thumbnail,link");
        if mode=="popular" {url.push_str("&order=desc&orderby=views");}
        if !q.is_empty() {parameter(&mut url,"search",q);}
        let (data,total)=wordpress_posts(&url)?;
        (data,n<total)
    };
    let mut books=vec![];
    for row in array(&data)? {
        let title=Node::parse(required(&row["title"]["rendered"])?)?.text();
        books.push(book(&project_slug(row)?,&title,row["thumbnail"].as_str())?);
    }
    Ok(BookPage {books,has_next_page:more})
}
pub fn catalog(mode:&str,q:&str,n:u32,f:&[FilterValue])->ResultOf<BookPage> {
    if MODULE=="taosect" {return tao(mode,q,n);}
    if MODULE=="mangaplexe" {
        let books=archive(filter_text(f,"themes")=="1",q,filter_text(f,"series"))?;
        return Ok(BookPage {books,has_next_page:false});
    }
    let latest=mode=="latest";
    let cards=if latest {
        let mut cards=vec![];
        let doc=page(SITE)?;
        let headings=doc.select("div:has(+ .axn-piz-container)")?;
        for (heading,container) in headings.into_iter().zip(doc.select("div + .axn-piz-container")?) {
            if heading.text().contains("Últimos Mangás") {cards.extend(container.select(".axn-piz-card")?);}
        }
        cards
    } else {
        let mut body=format!("?action=axn_filter_obras&posts_per_page=21&paged={n}");
        parameter(&mut body,"search",q);
        let letter=filter_text(f,"letra");
        if !letter.is_empty(){parameter(&mut body,"letra",letter);}
        let terms=filter_text(f,"terms");
        for term in if terms.is_empty() {"Mangá,Manhwa,Manhua"} else {terms}.split(',') {
            parameter(&mut body,"terms[]",term.trim());
        }
        public(form_document(&format!("{SITE}/wp-admin/admin-ajax.php"),body.trim_start_matches('?'))?)?.select("a.axn-card")?
    };
    let mut books=vec![];
    let more=!latest && cards.len()>1;
    for card in cards {
        let Some(link)=card.attr("href").or(select(&card,"a@href")?) else {continue;};
        let title=need(&card,"h2, h3, .search-content")?;
        books.push(book(&local_path(&link)?,&title,select(&card,"img@src")?.as_deref())?);
    }
    Ok(BookPage {books,has_next_page:more})
}
fn category(path:&str)->ResultOf<Value> {
    let slug=path.trim_end_matches('/').rsplit('/').next().ok_or(BAD)?;
    let mut data=xhr_json(&format!("{SITE}/{WP}/categories?slug={slug}&_embed=up"))?;
    if data[0]["id"].is_null() {return Err(BAD.into());}
    Ok(data[0].take())
}
pub fn details(path:&str)->ResultOf<BookDetails> {
    let key=format!("{SITE}/{path}");
    if MODULE=="mangaplexe" {
        let category=category(path)?;
        let card=archive(path.contains("/porno-hentai/"),"","")?.into_iter().find(|e|e.key==key).ok_or(BAD)?;
        let genres=list(&category["_embedded"]["up"],"name").into_iter().map(|s|s.trim_end_matches(" Hentai").to_owned()).collect();
        let description=Node::parse(category["description"].as_str().unwrap_or(""))?.text();
        return Ok(BookDetails {key,title:card.title,cover_url:card.cover_url,genres,author:None,status:None,
            description:Some(description.split('[').next().unwrap_or("").trim().to_owned())});
    }
    if MODULE=="taosect" {
        let data=xhr_json(&format!("{SITE}/{WP}/projetos?per_page=1&slug={path}&_fields=title,informacoes,content,thumbnail,link"))?;
        let row=&data[0];
        if project_slug(row)?!=path {return Err(DENIED.into());}
        let details=&row["informacoes"];
        let creators=["roteiro","arte"].into_iter().filter_map(|k|string(&details[k])).collect::<Vec<_>>().join(", ");
        return Ok(BookDetails {key,title:Node::parse(required(&row["title"]["rendered"])?)?.text(),
            author:(!creators.is_empty()).then_some(creators),cover_url:cover(row["thumbnail"].as_str()),
            genres:list(&details["generos"],"nome"),status:string(&details["status_scan"]["nome"]),
            description:Some(Node::parse(row["content"]["rendered"].as_str().unwrap_or(""))?.text())});
    }
    let raw=need(&page(&key)?,"#axn-data")?;
    let data:Value=serde_json::from_str(&raw).map_err(|_|BAD)?;
    let mut title=string(&data["name"]).or_else(||string(&data["name"][0])).ok_or(BAD)?;
    for suffix in ["(Mangá)","(Manhwa)","(Manhua)"] {title=title.replace(suffix,"");}
    Ok(BookDetails {key,title:title.trim().to_owned(),author:string(&data["author"]["name"]),cover_url:None,
        genres:list(&data["genre"],""),status:string(&data["creativeWorkStatus"]),description:string(&data["description"])})
}
fn posts(path:&str)->Result<Value,String> {
    let id=scalar(&category(path)?["id"])?;
    xhr_json(&format!("{SITE}/{WP}/posts?categories={}&order=asc&per_page=100&_fields=date_gmt,featured_media",decimal(&id)?))
}
pub fn chapters(path:&str,n:u32)->ResultOf<ChapterPage> {
    let mut chapters=vec![];
    let mut dates=vec![];
    let mut more=false;
    if MODULE!="animexnovel" && n>1 {return Err("source.removed".into());}
    match MODULE {
        "taosect"=>{
            let data=xhr_json(&format!("{SITE}/{WP}/capitulos?projeto={path}&per_page=1000&order=desc&orderby=sequencia&_fields=nome_capitulo,post_id,slug,data_insercao"))?;
            for row in array(&data)?.iter().rev() {
                chapters.push(chapter(path,clean(required(&row["slug"])?)?,required(&row["nome_capitulo"])?,None)?);
                dates.push(string(&row["data_insercao"]).unwrap_or_default());
            }
        }
        "mangaplexe"=>{
            let data=posts(path)?;
            let last=array(&data)?.last().ok_or(BAD)?;
            dates.push(scalar(&last["date_gmt"])?);
            chapters.push(chapter(path,path,"Images",None)?);
        }
        _=>{
            let category=need(&page(&format!("{SITE}/{path}"))?,"[data-categoria]@data-categoria")?;
            let url=format!("{SITE}/wp-json/axn/v1/chapters/{}",clean(&category)?);
            let response=xhr_json(&format!("{url}?page={n}"))?;
            for row in array(&response)? {
                let title=required(&row["title"])?;
                let name=title.split_once('–').map(|t|t.1).unwrap_or(title).trim();
                if !name.to_lowercase().contains("capítulo") && !name.to_lowercase().contains("capitulo") {continue;}
                chapters.push(chapter(path,&local_path(required(&row["link"])?)?,name,None)?);
            }
            more=!chapters.is_empty() && !array(&xhr_json(&format!("{url}?page={}",n+1))?)?.is_empty();
        }
    }
    times(&mut chapters,&dates,None)?;
    Ok(ChapterPage {chapters,has_next_page:more})
}
pub fn images(path:&str,id:&str)->ResultOf<Images> {
    match MODULE {
        "taosect"=>{
            let data=xhr_json(&format!("{SITE}/{WP}/capitulos/{path}/{}?_fields=id_capitulo,paginas,post_id",clean(id)?))?;
            direct(array(&data["paginas"])?.iter().map(|v|image(SITE,required(v)?)).collect::<ResultOf<Vec<_>>>()?)
        }
        "mangaplexe"=>{
            let data=posts(path)?;
            let ids=array(&data)?.iter().map(|v|v["featured_media"].as_u64().filter(|id|*id>0).map(|id|id.to_string()).ok_or(BAD)).collect::<Result<Vec<_>,_>>()?;
            if ids.is_empty() || ids.len()>100 {return Err(BAD.into());}
            let media=xhr_json(&format!("{SITE}/{WP}/media?include={}&orderby=include&per_page=100&_fields=source_url",ids.join(",")))?;
            if array(&media)?.len()!=ids.len() {return Err(BAD.into());}
            direct(array(&media)?.iter().map(|v|image(SITE,required(&v["source_url"])?)).collect::<ResultOf<Vec<_>>>()?)
        }
        _=>{
            let url=format!("{SITE}/{id}");
            let block=page(&url)?.select_first(".spice-block-img-gallery, .wp-block-gallery, .spnc-entry-content, .leitor-cascata")?.ok_or(BAD)?;
            gallery(&block,&url,"img","src")
        }
    }
}
