use super::{Snapshot, safe_key, unique};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use toml::Value;
use url::Url;

static EMPTY: LazyLock<Value> = LazyLock::new(|| Value::Table(Default::default()));

pub(super) fn string<'a>(value: &'a Value, field: &str) -> &'a str {
    value.get(field).and_then(Value::as_str).unwrap_or("")
}

pub(super) fn list<'a>(value: &'a Value, field: &str) -> &'a [Value] {
    value
        .get(field)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn required(value: &Value, fields: &str, label: &str, errors: &mut Vec<String>) {
    for field in fields.split_whitespace() {
        if value.get(field).is_none_or(|v| match v {
            Value::String(s) => s.trim().is_empty(),
            Value::Array(a) => a.is_empty(),
            _ => false,
        }) {
            errors.push(format!("{label}: missing {field}"));
        }
    }
}

fn types(value: &Value, label: &str, errors: &mut Vec<String>) {
    let Some(table) = value.as_table() else {
        errors.push(format!("{label}: expected table"));
        return;
    };
    for (field, value) in table {
        let valid = match field.as_str() {
            "weight" | "order" | "width" | "height" => value.is_integer(),
            "render" | "draft" => value.is_bool(),
            "extra" => value.is_table(),
            "core" | "familiar" | "menu_social_ids" | "social_ids" | "entries" | "art_lines" => {
                value
                    .as_array()
                    .is_some_and(|a| a.iter().all(Value::is_str))
            }
            "groups" | "contacts" | "rules" | "tools" | "links" | "navigation" => value
                .as_array()
                .is_some_and(|a| a.iter().all(Value::is_table)),
            "title" | "slug" | "description" | "id" | "legacy_id" | "number" | "card_number"
            | "subtitle" | "period" | "status" | "group" | "category" | "image" | "image_alt"
            | "primary_link" | "stack" | "kind" | "label" | "url" | "body" | "name" | "icon"
            | "headline" | "employer" | "role" | "location" | "address" | "handle"
            | "social_label" | "social_image" | "social_image_alt" | "portrait"
            | "portrait_alt" | "heading" | "heading_emphasis" | "greeting" | "quote"
            | "connect_label" | "work_label" | "contact_label" | "eyebrow" | "signature"
            | "tagline" | "links_heading" | "art_label" | "link_label" | "cstacked_title"
            | "cstacked_body" => value.is_str(),
            _ => true,
        };
        if !valid {
            errors.push(format!("{label}.{field}: invalid type"));
        }
        if value.is_table() {
            types(value, &format!("{label}.{field}"), errors);
        }
        if let Some(array) = value.as_array() {
            for (index, item) in array.iter().enumerate().filter(|(_, v)| v.is_table()) {
                types(item, &format!("{label}.{field}[{index}]"), errors);
            }
        }
    }
}

#[derive(Clone)]
pub(super) struct Source {
    pub path: String,
    pub data: Value,
    pub body: String,
}

impl Source {
    fn parse(path: &str, text: &str) -> Result<Self, String> {
        let mut lines = text.split_inclusive('\n');
        let first = lines.next().unwrap_or("");
        if first.trim() != "+++" {
            return Err(format!("{path}: missing +++ TOML front matter"));
        }
        let start = first.len();
        let mut end = start;
        for line in lines {
            if line.trim() == "+++" {
                let data = toml::from_str(&text[start..end])
                    .map_err(|e| format!("{path}: invalid TOML: {e}"))?;
                return Ok(Self {
                    path: path.into(),
                    data,
                    body: text[end + line.len()..].trim().into(),
                });
            }
            end += line.len();
        }
        Err(format!("{path}: unclosed +++ TOML front matter"))
    }

    pub fn get(&self, field: &str) -> &str {
        string(&self.data, field)
    }
    pub fn extra(&self) -> &Value {
        self.data.get("extra").unwrap_or(&EMPTY)
    }
    pub fn fact(&self, field: &str) -> &str {
        string(self.extra(), field)
    }
}

pub(super) struct Portfolio {
    pub base: Url,
    pub sources: BTreeMap<String, Source>,
}

impl Portfolio {
    pub fn load(snapshot: &Snapshot, errors: &mut Vec<String>) -> Option<Self> {
        let config = match &snapshot.config {
            Ok(text) => text,
            Err(error) => {
                errors.push(error.clone());
                return None;
            }
        };
        let config: Value = match toml::from_str(config) {
            Ok(value) => value,
            Err(e) => {
                errors.push(format!("Config.toml: invalid TOML: {e}"));
                return None;
            }
        };
        let base = match Url::parse(string(&config, "base_url")) {
            Ok(mut url)
                if matches!(url.scheme(), "http" | "https")
                    && url.host_str().is_some()
                    && url.query().is_none()
                    && url.fragment().is_none() =>
            {
                url.set_path(&format!("{}/", url.path().trim_end_matches('/')));
                url
            }
            _ => {
                errors.push("Config.toml: base_url must be an absolute HTTP(S) URL".into());
                return None;
            }
        };
        let mut sources = BTreeMap::new();
        for (path, text) in &snapshot.content.text {
            match Source::parse(path, text) {
                Ok(source) => {
                    types(&source.data, path, errors);
                    sources.insert(path.clone(), source);
                }
                Err(error) => errors.push(error),
            }
        }
        Some(Self { base, sources })
    }

    pub fn source(&self, path: &str) -> Option<&Source> {
        self.sources.get(path)
    }
    pub fn url(&self, path: &str) -> String {
        self.base.join(path).unwrap().into()
    }
    pub fn entries(&self, folder: &str) -> Vec<&Source> {
        let mut entries: Vec<_> = self
            .sources
            .values()
            .filter(|s| {
                s.path.starts_with(&format!("{folder}/")) && !s.path.ends_with("/_index.md")
            })
            .collect();
        entries.sort_by_key(|s| {
            s.data
                .get("weight")
                .and_then(Value::as_integer)
                .unwrap_or(0)
        });
        entries
    }

    pub fn check(&self, assets: &BTreeSet<String>, errors: &mut Vec<String>) {
        for (path, fields) in [
            (
                "_index.md",
                "name greeting role quote connect_label work_label social_image social_image_alt menu_social_ids navigation",
            ),
            (
                "about.md",
                "heading heading_emphasis role location portrait portrait_alt contact_label social_ids",
            ),
            (
                "products.md",
                "heading heading_emphasis art_label art_lines link_label url status stack",
            ),
            (
                "contact.md",
                "eyebrow signature tagline links_heading groups contacts",
            ),
            ("skills.md", "groups"),
            ("background.md", "groups"),
            (
                "orchestration.md",
                "status cstacked_title cstacked_body rules tools",
            ),
            ("experience/_index.md", "entries"),
            ("writing/_index.md", "entries"),
            ("projects/_index.md", ""),
            ("research/_index.md", ""),
            ("agent.md", ""),
        ] {
            if let Some(source) = self.source(path) {
                required(&source.data, "title", path, errors);
                required(source.extra(), fields, path, errors);
                if matches!(
                    path,
                    "_index.md" | "agent.md" | "projects/_index.md" | "research/_index.md"
                ) {
                    required(&source.data, "description", path, errors);
                }
            } else {
                errors.push(format!("{path}: missing source"));
            }
        }
        for source in self.sources.values() {
            for key in ["image", "portrait", "social_image"] {
                let asset = source.fact(key);
                if !asset.is_empty() && (!safe_key(asset) || !assets.contains(asset)) {
                    errors.push(format!(
                        "{}: missing or unsafe {key} asset: {asset}",
                        source.path
                    ));
                }
            }
            for group in ["groups", "rules", "tools", "contacts"] {
                let records = list(source.extra(), group);
                unique(
                    records.iter().map(|v| string(v, "id")),
                    &format!("{} {group}", source.path),
                    errors,
                );
                for item in records {
                    let fields = match (source.path.as_str(), group) {
                        ("contact.md", "groups") => "id label",
                        ("contact.md", "contacts") => {
                            "id order label address handle group kind icon"
                        }
                        ("skills.md", "groups") => "id name icon headline core familiar",
                        ("background.md", "groups") => "id title kind body",
                        (_, "rules") => "id title body",
                        (_, "tools") => "id title url description icon width height",
                        _ => "id",
                    };
                    required(item, fields, &source.path, errors);
                    if group == "tools" || group == "contacts" {
                        let icon = string(item, "icon");
                        if !safe_key(icon) || !assets.contains(icon) {
                            errors.push(format!("{}: missing icon asset: {icon}", source.path));
                        }
                    }
                    if source.path == "skills.md" {
                        unique(
                            list(item, "core")
                                .iter()
                                .chain(list(item, "familiar"))
                                .filter_map(Value::as_str),
                            "skills: conflicting technology qualification",
                            errors,
                        );
                    }
                }
            }
        }
        for folder in ["projects", "research", "experience", "writing"] {
            let entries = self.entries(folder);
            unique(entries.iter().map(|e| e.fact("id")), folder, errors);
            if matches!(folder, "projects" | "research") {
                unique(entries.iter().map(|e| e.get("slug")), folder, errors);
                let weights: Vec<_> = entries
                    .iter()
                    .map(|e| {
                        e.data
                            .get("weight")
                            .map(ToString::to_string)
                            .unwrap_or_default()
                    })
                    .collect();
                unique(
                    weights.iter().map(String::as_str),
                    &format!("{folder} weights"),
                    errors,
                );
            } else if let Some(section) = self.source(&format!("{folder}/_index.md")) {
                let refs: Vec<_> = list(section.extra(), "entries")
                    .iter()
                    .filter_map(Value::as_str)
                    .collect();
                unique(refs.iter().copied(), &section.path, errors);
                if refs.into_iter().collect::<BTreeSet<_>>()
                    != entries.iter().map(|e| e.path.as_str()).collect()
                {
                    errors.push(format!(
                        "{folder}: entries must reference every record once"
                    ));
                }
            }
            for entry in entries {
                required(
                    &entry.data,
                    if matches!(folder, "projects" | "research") {
                        "title slug weight description"
                    } else {
                        "title render"
                    },
                    &entry.path,
                    errors,
                );
                required(entry.extra(), "id legacy_id period", &entry.path, errors);
                if matches!(folder, "projects" | "research") {
                    required(entry.extra(), "subtitle", &entry.path, errors);
                }
                if folder == "research" {
                    required(entry.extra(), "status", &entry.path, errors);
                }
                if folder == "experience" {
                    required(entry.extra(), "employer role location", &entry.path, errors);
                }
                if matches!(folder, "experience" | "writing")
                    && entry.data.get("render").and_then(Value::as_bool) != Some(false)
                {
                    errors.push(format!(
                        "{}: homepage-only entry requires render = false",
                        entry.path
                    ));
                }
                if folder == "projects" {
                    required(
                        entry.extra(),
                        "group category image image_alt stack",
                        &entry.path,
                        errors,
                    );
                    for key in ["number", "card_number", "status", "primary_link", "links"] {
                        if entry.extra().get(key).is_none() {
                            errors.push(format!("{}: missing {key}", entry.path));
                        }
                    }
                    if !matches!(entry.fact("group"), "selected" | "deprecated") {
                        errors.push(format!("{}: invalid project group", entry.path));
                    }
                    let links = list(entry.extra(), "links");
                    unique(links.iter().map(|v| string(v, "kind")), &entry.path, errors);
                    for link in links {
                        required(link, "kind label url", &entry.path, errors);
                    }
                    if links.is_empty() != entry.fact("primary_link").is_empty()
                        || (!links.is_empty()
                            && !links
                                .iter()
                                .any(|v| string(v, "kind") == entry.fact("primary_link")))
                    {
                        errors.push(format!("{}: invalid primary_link", entry.path));
                    }
                }
            }
        }
        if let Some(contact) = self.source("contact.md") {
            let contacts = list(contact.extra(), "contacts");
            let groups: BTreeSet<_> = list(contact.extra(), "groups")
                .iter()
                .map(|v| string(v, "id"))
                .collect();
            let orders: Vec<_> = contacts
                .iter()
                .filter_map(|v| v.get("order"))
                .map(ToString::to_string)
                .collect();
            unique(orders.iter().map(String::as_str), "contact orders", errors);
            for item in contacts {
                if !groups.contains(string(item, "group"))
                    || !matches!(string(item, "kind"), "email" | "profile")
                {
                    errors.push("contact.md: invalid contact group/kind".into());
                }
            }
            for (path, key) in [("_index.md", "menu_social_ids"), ("about.md", "social_ids")] {
                if let Some(source) = self.source(path) {
                    for id in list(source.extra(), key).iter().filter_map(Value::as_str) {
                        if !contacts.iter().any(|v| {
                            string(v, "id") == id
                                && (key != "social_ids" || !string(v, "social_label").is_empty())
                        }) {
                            errors.push(format!("{path}: invalid contact reference {id}"));
                        }
                    }
                }
            }
        }
    }
}
