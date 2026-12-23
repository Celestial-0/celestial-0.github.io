use super::source::{Portfolio, Source, list, string};
use super::{Files, normalize, safe_key, unique};
use percent_encoding::percent_decode_str;
use scraper::{ElementRef, Html, Selector};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use url::Url;

pub(super) type Documents = BTreeMap<String, Rc<Html>>;

fn select<'a>(html: &'a Html, selector: &str) -> Vec<ElementRef<'a>> {
    html.select(&Selector::parse(selector).expect("static CSS selector"))
        .collect()
}

fn within<'a>(element: ElementRef<'a>, selector: &str) -> Vec<ElementRef<'a>> {
    element
        .select(&Selector::parse(selector).expect("static CSS selector"))
        .collect()
}

fn text(element: ElementRef<'_>) -> String {
    let mut text = String::new();
    for node in element.descendants() {
        if let scraper::Node::Text(value) = node.value()
            && !node
                .ancestors()
                .filter_map(ElementRef::wrap)
                .any(|e| matches!(e.value().name(), "script" | "style" | "svg"))
        {
            text.push_str(value);
        }
    }
    normalize(&text)
}

fn raw(element: ElementRef<'_>) -> String {
    element.text().collect()
}

fn expect(condition: bool, label: &str, issue: &str, errors: &mut Vec<String>) {
    if !condition {
        errors.push(format!("{label}: {issue}"));
    }
}

struct Audit<'a> {
    portfolio: &'a Portfolio,
    files: &'a Files,
    docs: Documents,
}

pub(super) fn documents(files: &Files) -> Documents {
    files
        .text
        .iter()
        .filter(|(key, _)| key.ends_with(".html"))
        .map(|(key, text)| (key.clone(), Rc::new(Html::parse_document(text))))
        .collect()
}

pub(super) fn check(portfolio: &Portfolio, files: &Files, errors: &mut Vec<String>) {
    check_documents(portfolio, files, documents(files), errors);
}

pub(super) fn check_documents(
    portfolio: &Portfolio,
    files: &Files,
    docs: Documents,
    errors: &mut Vec<String>,
) {
    let audit = Audit {
        portfolio,
        files,
        docs,
    };
    audit.inventory(errors);
    audit.links(errors);
    audit.pages(errors);
    audit.search(errors);
    audit.markdown(errors);
}

impl Audit<'_> {
    fn inventory(&self, errors: &mut Vec<String>) {
        let mut routes: BTreeSet<String> = ["index.html", "404.html", "agent/index.html"]
            .map(String::from)
            .into();
        let mut urls: BTreeSet<String> =
            [self.portfolio.url(""), self.portfolio.url("agent/")].into();
        for folder in ["projects", "research"] {
            routes.insert(format!("{folder}/index.html"));
            urls.insert(self.portfolio.url(&format!("{folder}/")));
            for entry in self.portfolio.entries(folder) {
                let route = format!("{folder}/{}/", entry.get("slug"));
                routes.insert(format!("{route}index.html"));
                urls.insert(self.portfolio.url(&route));
            }
        }
        let actual: BTreeSet<_> = self.docs.keys().cloned().collect();
        for route in routes.difference(&actual) {
            errors.push(format!("Missing route: {route}"));
        }
        for route in actual.difference(&routes) {
            errors.push(format!("Unexpected route: {route}"));
        }
        match self
            .files
            .get("sitemap.xml")
            .and_then(|s| roxmltree::Document::parse(s).ok())
        {
            Some(xml) => {
                let root = xml.root_element();
                let namespace = "http://www.sitemaps.org/schemas/sitemap/0.9";
                let locs: Vec<_> = xml
                    .descendants()
                    .filter(|n| n.has_tag_name((namespace, "loc")))
                    .filter_map(|n| n.text())
                    .map(str::to_owned)
                    .collect();
                let set: BTreeSet<_> = locs.iter().cloned().collect();
                expect(
                    root.tag_name().name() == "urlset"
                        && root.tag_name().namespace() == Some(namespace)
                        && set == urls
                        && set.len() == locs.len(),
                    "sitemap.xml",
                    "route mismatch or invalid urlset",
                    errors,
                );
            }
            None => errors.push("sitemap.xml: missing or invalid XML".into()),
        }
    }

    // Other GitHub Pages repositories legitimately share the portfolio's origin.
    fn target(&self, url: &Url) -> Result<Option<(String, String)>, String> {
        let base = &self.portfolio.base;
        if !matches!(url.scheme(), "http" | "https") || url.origin() != base.origin() {
            return Ok(None);
        }
        if ["t3-shades", "OpenTier", "Nyx", "CodeNotify", "CStacked"].contains(
            &url.path()
                .trim_start_matches('/')
                .split('/')
                .next()
                .unwrap_or(""),
        ) {
            return Ok(None);
        }
        let path = percent_decode_str(url.path())
            .decode_utf8()
            .map_err(|_| "invalid UTF-8 URL path")?;
        let key = path
            .strip_prefix(base.path())
            .ok_or("local URL leaves portfolio root")?;
        let mut key = if key.is_empty() {
            "index.html".into()
        } else {
            key.to_owned()
        };
        if key.ends_with('/') {
            key.push_str("index.html");
        } else if self.files.paths.contains(&format!("{key}/index.html")) {
            key.push_str("/index.html");
        }
        if !safe_key(&key) {
            return Err("local URL leaves output directory".into());
        }
        let fragment = percent_decode_str(url.fragment().unwrap_or(""))
            .decode_utf8()
            .map_err(|_| "invalid UTF-8 fragment")?
            .into_owned();
        Ok(Some((key, fragment)))
    }

    fn links(&self, errors: &mut Vec<String>) {
        let mut ids = BTreeMap::new();
        for (key, html) in &self.docs {
            let values: Vec<_> = select(html, "[id]")
                .iter()
                .filter_map(|n| n.attr("id"))
                .collect();
            unique(values.iter().copied(), &format!("{key}: ID"), errors);
            ids.insert(
                key.clone(),
                values
                    .into_iter()
                    .map(String::from)
                    .collect::<BTreeSet<_>>(),
            );
        }
        let mut svg_ids: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (key, html) in &self.docs {
            let base = self.portfolio.base.join(key).unwrap();
            for node in select(html, "[href], [src]") {
                for attr in ["href", "src"] {
                    let Some(href) = node.attr(attr) else {
                        continue;
                    };
                    if href.is_empty() {
                        errors.push(format!("{key}: empty {attr}"));
                        continue;
                    }
                    let url = match base.join(href) {
                        Ok(url) => url,
                        Err(error) => {
                            errors.push(format!("{key}: invalid URL {href}: {error}"));
                            continue;
                        }
                    };
                    let (target, fragment) = match self.target(&url) {
                        Ok(Some(target)) => target,
                        Ok(None) => continue,
                        Err(error) => {
                            errors.push(format!("{key}: {error}: {href}"));
                            continue;
                        }
                    };
                    if !self.files.paths.contains(&target) {
                        errors.push(format!("{key}: missing local target: {href}"));
                        continue;
                    }
                    if fragment.is_empty() {
                        continue;
                    }
                    if let Some(target_ids) = ids.get(&target) {
                        expect(
                            target_ids.contains(&fragment),
                            key,
                            &format!("missing fragment: {href}"),
                            errors,
                        );
                    } else if target.ends_with(".svg") {
                        let target_ids =
                            svg_ids.entry(target.clone()).or_insert_with(|| {
                                match self
                                    .files
                                    .get(&target)
                                    .and_then(|s| roxmltree::Document::parse(s).ok())
                                {
                                    Some(svg) => svg
                                        .descendants()
                                        .filter_map(|n| n.attribute("id").map(String::from))
                                        .collect(),
                                    None => {
                                        errors.push(format!("{target}: invalid SVG XML"));
                                        BTreeSet::new()
                                    }
                                }
                            });
                        expect(
                            target_ids.contains(&fragment),
                            key,
                            &format!("missing SVG symbol: {href}"),
                            errors,
                        );
                    }
                }
            }
        }
    }

    fn metadata(
        &self,
        html: &Html,
        key: &str,
        source: &Source,
        home: &Source,
        errors: &mut Vec<String>,
    ) {
        let title = if key == "index.html" {
            source.get("title").to_owned()
        } else {
            format!("{} · {}", source.get("title"), home.get("title"))
        };
        let route = key.strip_suffix("index.html").unwrap_or(key);
        let url = self.portfolio.url(route);
        expect(
            select(html, "title").first().map(|n| text(*n)).as_deref() == Some(&title),
            key,
            "incorrect title",
            errors,
        );
        expect(
            select(html, "link[rel='canonical']")
                .iter()
                .any(|n| n.attr("href") == Some(&url)),
            key,
            "incorrect canonical URL",
            errors,
        );
        let image = self.portfolio.url(home.fact("social_image"));
        for (name, value) in [
            ("description", source.get("description")),
            ("author", home.fact("name")),
            ("og:title", &title),
            ("twitter:title", &title),
            ("og:description", source.get("description")),
            ("twitter:description", source.get("description")),
            ("og:url", &url),
            ("og:image", &image),
            ("twitter:image", &image),
            ("og:image:alt", home.fact("social_image_alt")),
            ("twitter:image:alt", home.fact("social_image_alt")),
        ] {
            expect(
                select(html, "meta").iter().any(|n| {
                    n.attr("property").or(n.attr("name")) == Some(name)
                        && n.attr("content") == Some(value)
                }),
                key,
                &format!("incorrect {name} metadata"),
                errors,
            );
        }
    }

    fn pages(&self, errors: &mut Vec<String>) {
        expect(
            self.files.paths.contains("portfolio.css"),
            "styles",
            "missing compiled portfolio.css",
            errors,
        );
        for (key, html) in self
            .docs
            .iter()
            .filter(|(key, _)| key.as_str() != "404.html")
        {
            let styles: Vec<_> = select(html, "link[rel='stylesheet']")
                .iter()
                .filter_map(|n| self.portfolio.base.join(n.attr("href")?).ok())
                .filter(|u| u.origin() == self.portfolio.base.origin())
                .collect();
            expect(
                styles.len() == 1
                    && styles[0].path()
                        == self.portfolio.base.join("portfolio.css").unwrap().path()
                    && styles[0].query().is_some_and(|q| !q.is_empty()),
                key,
                "expected one cache-busted portfolio stylesheet",
                errors,
            );
            let menus = select(html, "#site-menu");
            expect(menus.len() == 1, key, "missing site-menu", errors);
            if key != "index.html"
                && let Some(menu) = menus.first()
            {
                expect(
                    within(*menu, "a")
                        .iter()
                        .all(|n| !n.attr("href").unwrap_or("").starts_with('#')),
                    key,
                    "menu must address homepage sections",
                    errors,
                );
            }
            let destination = if key == "agent/index.html" {
                ""
            } else {
                "agent/"
            };
            expect(
                select(html, "a.nav__mode").iter().any(|n| {
                    n.attr("href") == Some(self.portfolio.url(destination).as_str())
                        && n.attr("aria-label").is_some_and(|s| !s.trim().is_empty())
                        && within(*n, "svg[aria-hidden='true']").len() == 1
                }),
                key,
                "missing accessible mode navigation",
                errors,
            );
            expect(
                select(html, "link[rel='alternate'][type='text/markdown']")
                    .iter()
                    .any(|n| n.attr("href") == Some(self.portfolio.url("llms-full.txt").as_str())),
                key,
                "missing Markdown discovery link",
                errors,
            );
        }
        let Some(home) = self.portfolio.source("_index.md") else {
            return;
        };
        for (key, source) in [
            ("index.html", "_index.md"),
            ("projects/index.html", "projects/_index.md"),
            ("research/index.html", "research/_index.md"),
            ("agent/index.html", "agent.md"),
        ] {
            if let (Some(html), Some(source)) = (self.docs.get(key), self.portfolio.source(source))
            {
                self.metadata(html, key, source, home, errors);
            }
        }
        let projects = self.portfolio.entries("projects");
        let selected: Vec<_> = projects
            .iter()
            .filter(|e| e.fact("group") == "selected")
            .copied()
            .collect();
        if let Some(html) = self.docs.get("index.html") {
            let sections: Vec<_> = select(html, "section[id], footer[id]")
                .iter()
                .filter_map(|n| n.attr("id"))
                .collect();
            expect(
                sections
                    == [
                        "top",
                        "about",
                        "products",
                        "experience",
                        "projects",
                        "skills",
                        "orchestration",
                        "research",
                        "blogs",
                        "background",
                        "contact",
                    ],
                "homepage",
                "section order changed",
                errors,
            );
            expect(
                select(html, ".project-card").len() == selected.len().min(4)
                    && select(html, ".deprecated-entry").is_empty(),
                "homepage",
                "incorrect selected project preview",
                errors,
            );
        }
        for (folder, selector, attr) in [
            (
                "projects",
                ".project-card, .deprecated-entry",
                "data-project-id",
            ),
            ("research", ".research-entry", "data-research-id"),
        ] {
            let entries = self.portfolio.entries(folder);
            if let Some(html) = self.docs.get(&format!("{folder}/index.html")) {
                // Projects intentionally group selected work before deprecated work.
                let expected: Vec<_> = if folder == "projects" {
                    selected
                        .iter()
                        .copied()
                        .chain(
                            entries
                                .iter()
                                .filter(|e| e.fact("group") == "deprecated")
                                .copied(),
                        )
                        .collect()
                } else {
                    entries.clone()
                };
                let actual: Vec<_> = select(html, selector)
                    .iter()
                    .map(|n| n.attr(attr).unwrap_or(""))
                    .collect();
                expect(
                    actual == expected.iter().map(|e| e.fact("id")).collect::<Vec<_>>(),
                    folder,
                    "listing order/coverage mismatch",
                    errors,
                );
                if folder == "projects" {
                    expect(
                        select(html, ".project-card__number")
                            .iter()
                            .map(|n| text(*n))
                            .collect::<Vec<_>>()
                            == selected
                                .iter()
                                .map(|e| e.fact("card_number"))
                                .collect::<Vec<_>>(),
                        folder,
                        "listing card numbers mismatch",
                        errors,
                    );
                }
            }
            for entry in entries {
                let key = format!("{folder}/{}/index.html", entry.get("slug"));
                let Some(html) = self.docs.get(&key) else {
                    continue;
                };
                self.metadata(html, &key, entry, home, errors);
                let body = select(html, ".entry-page__body");
                expect(
                    body.len() == 1,
                    &key,
                    "missing published entry body",
                    errors,
                );
                let suffix = if folder == "research" || entry.fact("group") == "deprecated" {
                    "-entry"
                } else {
                    ""
                };
                let overview_id = format!("{}{suffix}", entry.fact("legacy_id"));
                let overview = ["index.html", "projects/index.html"]
                    .into_iter()
                    .filter_map(|key| self.docs.get(key))
                    .flat_map(|h| select(h, "article[id]"))
                    .find(|n| n.attr("id") == Some(&overview_id));
                let main = select(html, "main").first().copied();
                expect(main.is_some(), &key, "missing main element", errors);
                if let (Some(overview), Some(main)) = (overview, main) {
                    let full = text(main);
                    for block in within(overview, "p, li") {
                        expect(
                            full.contains(&text(block)),
                            &key,
                            "missing overview narrative",
                            errors,
                        );
                    }
                } else {
                    errors.push(format!("{key}: missing overview #{overview_id}"));
                }
                let links: BTreeSet<_> = select(html, "a")
                    .iter()
                    .filter_map(|n| n.attr("href"))
                    .collect();
                for target in [
                    self.portfolio.url(&format!("{folder}/")),
                    format!("{}#{overview_id}", self.portfolio.base),
                ] {
                    expect(
                        links.contains(target.as_str()),
                        &key,
                        "missing return navigation",
                        errors,
                    );
                }
                if folder == "projects"
                    && let Some(body) = body.first()
                {
                    let children: Vec<_> = body.children().filter_map(ElementRef::wrap).collect();
                    let facts = children.last().copied().filter(|n| {
                        n.value()
                            .has_class("project-facts", scraper::CaseSensitivity::CaseSensitive)
                    });
                    expect(
                        facts.is_some(),
                        &key,
                        "missing terminal project facts",
                        errors,
                    );
                    if let Some(facts) = facts {
                        let items = within(facts, "li");
                        let expected_count = if list(entry.extra(), "links").is_empty() {
                            1
                        } else {
                            2
                        };
                        expect(
                            items.len() == expected_count
                                && items.first().is_some_and(|n| {
                                    text(*n)
                                        == normalize(&format!("Stack: {}", entry.fact("stack")))
                                }),
                            &key,
                            "incorrect generated project stack",
                            errors,
                        );
                        let actual: Vec<_> = within(facts, "a")
                            .into_iter()
                            .map(|n| (text(n), n.attr("href").unwrap_or("").to_owned()))
                            .collect();
                        let expected: Vec<_> = list(entry.extra(), "links")
                            .iter()
                            .map(|v| (string(v, "label").to_owned(), string(v, "url").to_owned()))
                            .collect();
                        expect(
                            actual == expected,
                            &key,
                            "incorrect generated project links",
                            errors,
                        );
                    }
                    expect(
                        select(html, "main img").first().and_then(|n| n.attr("src"))
                            == Some(self.portfolio.url(entry.fact("image")).as_str()),
                        &key,
                        "missing project artwork",
                        errors,
                    );
                }
            }
        }
    }

    fn search(&self, errors: &mut Vec<String>) {
        let mut payload = None;
        for (key, html) in self
            .docs
            .iter()
            .filter(|(key, _)| key.as_str() != "404.html")
        {
            for id in ["searchToggle", "searchInput", "searchStatus"] {
                expect(
                    select(html, &format!("#{id}")).len() == 1,
                    key,
                    "missing shared search controls",
                    errors,
                );
            }
            if let Some(data) = select(
                html,
                "script#portfolio-search-data[type='application/json']",
            )
            .first()
            {
                let data = raw(*data);
                if let Some(previous) = &payload {
                    expect(
                        previous == &data,
                        key,
                        "search coverage differs between routes",
                        errors,
                    );
                } else {
                    payload = Some(data);
                }
            } else {
                errors.push(format!("{key}: missing static search data"));
            }
        }
        #[derive(Deserialize)]
        struct Record {
            title: String,
            section: String,
            text: String,
            url: String,
        }
        let records: Vec<Record> = match payload.as_deref().map(serde_json::from_str) {
            Some(Ok(records)) => records,
            _ => {
                errors.push("search: invalid JSON payload".into());
                return;
            }
        };
        expect(!records.is_empty(), "search", "empty JSON payload", errors);
        unique(
            records.iter().map(|r| r.url.as_str()),
            "search destinations",
            errors,
        );
        let mut by_key = BTreeMap::new();
        for record in &records {
            expect(
                [&record.title, &record.section, &record.text, &record.url]
                    .iter()
                    .all(|s| !s.trim().is_empty()),
                "search",
                "empty record field",
                errors,
            );
            match Url::parse(&record.url)
                .ok()
                .and_then(|u| self.target(&u).ok().flatten())
            {
                Some((key, fragment)) if self.docs.contains_key(&key) => {
                    if fragment.is_empty() {
                        by_key.insert(key, record);
                    } else {
                        expect(
                            select(&self.docs[&key], "[id]")
                                .iter()
                                .any(|n| n.attr("id") == Some(&fragment)),
                            "search",
                            &format!("missing fragment: {}", record.url),
                            errors,
                        );
                    }
                }
                _ => errors.push(format!(
                    "search: destination does not resolve: {}",
                    record.url
                )),
            }
        }
        for folder in ["projects", "research"] {
            for entry in self.portfolio.entries(folder) {
                let key = format!("{folder}/{}/index.html", entry.get("slug"));
                let (Some(html), Some(record)) = (self.docs.get(&key), by_key.get(&key)) else {
                    errors.push(format!("search: missing published entry {key}"));
                    continue;
                };
                let searchable = normalize(&record.text);
                if let Some(body) = select(html, ".entry-page__body").first() {
                    for block in within(*body, "p, li, h2, h3, h4, h5, h6, pre, blockquote, td, th")
                    {
                        if block.ancestors().filter_map(ElementRef::wrap).any(|n| {
                            n.value()
                                .has_class("project-facts", scraper::CaseSensitivity::CaseSensitive)
                        }) {
                            continue;
                        }
                        expect(
                            searchable.contains(&text(block)),
                            "search",
                            &format!("omits published text from {key}"),
                            errors,
                        );
                    }
                }
                if folder == "projects" {
                    expect(
                        searchable.contains(&normalize(entry.fact("stack")))
                            && list(entry.extra(), "links")
                                .iter()
                                .all(|v| searchable.contains(&normalize(string(v, "label")))),
                        "search",
                        &format!("omits project metadata from {key}"),
                        errors,
                    );
                }
            }
        }
    }

    fn markdown(&self, errors: &mut Vec<String>) {
        let Some(markdown) = self.files.get("llms-full.txt") else {
            errors.push("llms-full.txt: missing raw Markdown".into());
            return;
        };
        expect(
            markdown.starts_with("# "),
            "llms-full.txt",
            "expected raw Markdown",
            errors,
        );
        expect(
            self.files.get("llms.txt").is_some_and(|s| {
                s.starts_with("# ") && s.contains(&self.portfolio.url("llms-full.txt"))
            }),
            "llms.txt",
            "missing or invalid discovery index",
            errors,
        );
        if let Some(html) = self.docs.get("agent/index.html") {
            let reader = select(html, "pre#agent-markdown");
            expect(
                reader.len() == 1,
                "agent",
                "missing server-rendered Markdown reader",
                errors,
            );
            if let Some(reader) = reader.first() {
                expect(
                    reader.children().all(|n| ElementRef::wrap(n).is_none()),
                    "agent",
                    "Markdown must be escaped text",
                    errors,
                );
                expect(
                    raw(*reader) == markdown,
                    "agent",
                    "reader differs from raw Markdown export",
                    errors,
                );
            }
            expect(
                select(html, "button#agent-copy").len() == 1,
                "agent",
                "missing copy control",
                errors,
            );
            expect(
                select(html, "a[download]").iter().any(|n| {
                    n.attr("download").unwrap_or("").ends_with(".md")
                        && n.attr("href") == Some(self.portfolio.url("llms-full.txt").as_str())
                }),
                "agent",
                "missing Markdown download",
                errors,
            );
        }
        if let Some(home) = self.portfolio.source("_index.md") {
            let expected: Vec<_> = list(home.extra(), "navigation")
                .iter()
                .map(|v| string(v, "label"))
                .collect();
            let mut headings = markdown_sections(markdown).into_iter();
            expect(
                expected
                    .iter()
                    .all(|label| headings.by_ref().any(|heading| heading == *label)),
                "agent",
                "section order/coverage mismatch",
                errors,
            );
        }
        let narrative_text = narrative(markdown);
        let plain = normalize(markdown);
        for source in self
            .portfolio
            .sources
            .values()
            .filter(|s| s.path != "agent.md")
        {
            expect(
                narrative_text.contains(&narrative(&source.body)),
                "agent",
                &format!("missing full narrative from {}", source.path),
                errors,
            );
            let mut facts = vec![source.get("description")];
            if !source.path.ends_with("_index.md") {
                facts.push(source.get("title"));
            }
            facts.extend(
                [
                    "subtitle",
                    "period",
                    "status",
                    "stack",
                    "employer",
                    "role",
                    "location",
                    "supervisor",
                    "url",
                    "cstacked_title",
                    "cstacked_body",
                ]
                .map(|key| source.fact(key)),
            );
            for group in ["groups", "rules", "tools", "links", "contacts"] {
                for item in list(source.extra(), group) {
                    facts.extend(
                        [
                            "name",
                            "title",
                            "headline",
                            "body",
                            "description",
                            "label",
                            "url",
                            "address",
                            "handle",
                            "classification",
                        ]
                        .map(|key| string(item, key)),
                    );
                    facts.extend(
                        list(item, "core")
                            .iter()
                            .chain(list(item, "familiar"))
                            .filter_map(toml::Value::as_str),
                    );
                }
            }
            if let Some(example) = source.extra().get("claim_example") {
                facts.extend(["question", "description"].map(|key| string(example, key)));
                for memory in list(example, "memories") {
                    facts.extend(
                        ["city", "quote", "source", "validity"].map(|key| string(memory, key)),
                    );
                }
            }
            if source.path == "_index.md" {
                facts = vec![source.get("description")];
            }
            for fact in facts.into_iter().filter(|s| !s.is_empty()) {
                expect(
                    plain.contains(&normalize(fact)) || narrative_text.contains(&narrative(fact)),
                    "agent",
                    &format!(
                        "missing authored fact from {}: {}",
                        source.path,
                        fact.chars().take(60).collect::<String>()
                    ),
                    errors,
                );
            }
        }
    }
}

fn fence_marker(line: &str) -> Option<(char, usize, &str)> {
    let trimmed = line.trim_start_matches(' ');
    if line.len() - trimmed.len() > 3 {
        return None;
    }
    let marker = trimmed.chars().next()?;
    if !matches!(marker, '`' | '~') {
        return None;
    }
    let length = trimmed.chars().take_while(|c| *c == marker).count();
    (length >= 3).then(|| (marker, length, &trimmed[length..]))
}

pub(super) fn markdown_sections(markdown: &str) -> Vec<&str> {
    let mut fence = None;
    let mut sections = Vec::new();
    for line in markdown.lines() {
        match (fence, fence_marker(line)) {
            (Some((kind, length)), Some((close, size, rest)))
                if close == kind && size >= length && rest.trim().is_empty() =>
            {
                fence = None
            }
            (None, Some((kind, length, _))) => fence = Some((kind, length)),
            (None, None) => {
                if let Some(heading) = line.strip_prefix("## ") {
                    sections.push(heading);
                }
            }
            _ => {}
        }
    }
    sections
}

fn narrative(markdown: &str) -> String {
    normalize(
        &markdown
            .lines()
            .filter(|line| line.trim() != "<!-- more -->")
            .map(|line| {
                let line = line.trim_start();
                let count = line.chars().take_while(|c| *c == '#').count();
                if (1..=6).contains(&count) && line[count..].starts_with(char::is_whitespace) {
                    &line[count..]
                } else {
                    line
                }
            })
            .collect::<Vec<_>>()
            .join("\n"),
    )
}
