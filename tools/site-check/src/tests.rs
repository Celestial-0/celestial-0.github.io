//! Shared real builds exercise the templates. Corruptions stay in memory: no cloned
//! builds, process-per-assertion checks, browser servers, or external URL probes.
use super::*;
use crate::site::markdown_sections;
use scraper::{ElementRef, Html, Selector};
use serde_json::Value as Json;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::OnceLock;
use std::time::Duration;
use tempfile::TempDir;
use wait_timeout::ChildExt;

const ORIGIN: &str = "https://celestial-0.github.io/";
const AUTHORED_ORIGIN: &str = "https://portfolio.example.test/folio/";
const LITERAL: &str = "Literal </pre><script>not-executable</script> & / Markdown";
const FENCES: &str = "````markdown\n## Keep this code heading\n```\n# Still fenced\n\n\n````\n\n~~~python\n# Keep this comment\n~~~";

fn temp() -> TempDir {
    let approved = std::env::var_os("LOCALAPPDATA").map(|s| PathBuf::from(s).join("Temp/opencode"));
    let mut builder = tempfile::Builder::new();
    builder.prefix("portfolio-rust-");
    match approved.filter(|p| p.is_dir()) {
        Some(path) => builder.tempdir_in(path).unwrap(),
        None => builder.tempdir().unwrap(),
    }
}

fn run(command: &mut Command, seconds: u64) -> Output {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| {
            panic!("Cannot run {command:?}: {e}. Tests require Zola {ZOLA_VERSION} and Node.js.")
        });
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let out = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout.read_to_end(&mut bytes).unwrap();
        bytes
    });
    let err = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        stderr.read_to_end(&mut bytes).unwrap();
        bytes
    });
    let status = child.wait_timeout(Duration::from_secs(seconds)).unwrap();
    let timed_out = status.is_none();
    let status = status.unwrap_or_else(|| {
        child.kill().unwrap();
        child.wait().unwrap()
    });
    let output = Output {
        status,
        stdout: out.join().unwrap(),
        stderr: err.join().unwrap(),
    };
    assert!(
        !timed_out && output.status.success(),
        "{command:?}\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn build(root: &Path) -> (TempDir, Snapshot) {
    static VERSION: OnceLock<()> = OnceLock::new();
    VERSION.get_or_init(|| {
        let output = run(Command::new("zola").arg("--version"), 10);
        assert_eq!(
            String::from_utf8(output.stdout).unwrap().trim(),
            format!("zola {ZOLA_VERSION}")
        );
    });
    let output = temp();
    run(
        Command::new("zola")
            .arg("--config")
            .arg("Config.toml")
            .arg("build")
            .arg("--output-dir")
            .arg(output.path().join("public"))
            .current_dir(root),
        60,
    );
    let snapshot = Snapshot::read(root, &output.path().join("public"), false);
    (output, snapshot)
}

fn pristine() -> &'static Snapshot {
    static SITE: OnceLock<Snapshot> = OnceLock::new();
    SITE.get_or_init(|| build(Path::new(ROOT)).1)
}

fn copy_tree(from: &Path, to: &Path) {
    for entry in WalkDir::new(from) {
        let entry = entry.unwrap();
        let target = to.join(entry.path().strip_prefix(from).unwrap());
        if entry.file_type().is_dir() {
            fs::create_dir_all(target).unwrap();
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn workspace() -> TempDir {
    let root = temp();
    for folder in ["content", "templates", "data", "sass", "static"] {
        copy_tree(&Path::new(ROOT).join(folder), &root.path().join(folder));
    }
    fs::copy(
        Path::new(ROOT).join("Config.toml"),
        root.path().join("Config.toml"),
    )
    .unwrap();
    root
}

fn replace(files: &mut Files, key: &str, before: &str, after: &str) {
    let text = files.get(key).unwrap();
    assert!(text.contains(before), "fixture drift in {key}: {before:?}");
    files
        .text
        .insert(key.into(), Arc::from(text.replacen(before, after, 1)));
}

fn edit(root: &Path, key: &str, before: &str, after: &str) {
    let text = fs::read_to_string(root.join(key))
        .unwrap()
        .replace("\r\n", "\n");
    assert!(text.contains(before), "fixture drift in {key}: {before:?}");
    fs::write(root.join(key), text.replacen(before, after, 1)).unwrap();
}

fn append(root: &Path, key: &str, body: &str) {
    let text = fs::read_to_string(root.join(key)).unwrap();
    fs::write(root.join(key), format!("{text}\n\n{body}\n")).unwrap();
}

fn nodes<'a>(html: &'a Html, selector: &str) -> Vec<ElementRef<'a>> {
    html.select(&Selector::parse(selector).unwrap()).collect()
}

fn html(snapshot: &Snapshot, key: &str) -> Html {
    Html::parse_document(snapshot.output.get(key).unwrap())
}

fn assert_link(doc: &Html, label: &str, href: &str) {
    assert!(
        nodes(doc, "a")
            .iter()
            .any(|n| normalize(&n.text().collect::<String>()) == label
                && n.attr("href") == Some(href)),
        "missing link {label:?} -> {href}"
    );
}

const HOME_BODIES: [(&str, &str); 6] = [
    ("about", "about-body"),
    ("products", "texforge-body"),
    ("orchestration", "orchestration-body"),
    ("contact", "contact-body"),
    ("experience/iit-delhi", "iit-delhi-body"),
    ("writing/websockets", "websockets-body"),
];

fn authored() -> &'static Snapshot {
    static SITE: OnceLock<Snapshot> = OnceLock::new();
    SITE.get_or_init(|| {
        let root = workspace();
        edit(root.path(), "Config.toml", ORIGIN, AUTHORED_ORIGIN);
        edit(root.path(), "content/_index.md", "Yash Kumar Singh · Software Engineer", LITERAL);
        edit(root.path(), "content/_index.md", "name = \"Yash Kumar Singh\"", &format!("name = \"{LITERAL}\""));
        edit(root.path(), "content/contact.md", "https://github.com/Celestial-0", "https://example.invalid/profile");
        edit(root.path(), "content/skills.md", "\"TypeScript\"]", "\"TypeScript\", \"OCaml sentinel\"]");
        edit(root.path(), "content/background.md", "CGPA 8.4", "CGPA 8.4 · background sentinel");
        edit(root.path(), "content/orchestration.md", "Its router picks", "Orchestration sentinel. Its router picks");
        let compact = "## Main\n\n[Local notes](#main) · [Contact me](#contact) · [External notes](https://example.invalid/#main)\n\n### Nested notes\n\n[More notes](#nested-notes)\n\n## Main\n\n[Repeated notes](#main-1)\n\n";
        edit(root.path(), "content/background.md", "**B.Tech, Computer Science & Engineering**", &format!("{compact}**B.Tech, Computer Science & Engineering**"));
        edit(root.path(), "content/orchestration.md", "body = \"Start with the goal", &format!("body = \"{}Start with the goal", compact.replace('\n', "\\n")));
        edit(root.path(), "content/orchestration.md", "cstacked_body = \"\"\"\n", &format!("cstacked_body = \"\"\"\n{compact}"));
        let mut cross = Vec::new();
        for (path, prefix) in HOME_BODIES {
            append(root.path(), &format!("content/{path}.md"), "## Evidence\n\nHomepage evidence.");
            cross.push(format!("[{prefix}](@/{path}.md#evidence)"));
        }
        edit(root.path(), "content/background.md", "**B.Tech, Computer Science & Engineering**", &format!("{} · [Compact Contact](@/contact.md#evidence)\n\n**B.Tech, Computer Science & Engineering**", cross[0]));
        edit(root.path(), "content/projects/bown.md", "id = \"bown\"", "id = \"bown-identity\"");
        append(root.path(), "content/projects/bown.md", &format!("## Evidence\n\n[Research evidence](@/research/claimledger.md#evidence) · [Research page](@/research/claimledger.md) · [External evidence](https://example.invalid/research/claimledger/#evidence) · {}\n\n## Contact\n\n[Local contact](#contact) · [Homepage contact](/folio/#contact) · [Later notes](#later-notes) · [CodeNotify evidence](@/projects/codenotify.md#evidence)\n\n<!-- more -->\n\n### Later notes\n\nquartz detail-only sentinel.\n\n{FENCES}", cross.join(" · ")));
        append(root.path(), "content/projects/codenotify.md", "## Evidence\n\nProject evidence.");
        append(root.path(), "content/research/claimledger.md", "## Main\n\nExtra research paragraph. [Jump](#main)\n\n<!-- more -->\n\n## Evidence\n\ncobalt research-only sentinel.\n\n[Project evidence](@/projects/bown.md#evidence)");
        append(root.path(), "content/products.md", "product sentinel.");
        append(root.path(), "content/experience/tadpole.md", "experience sentinel.");
        append(root.path(), "content/writing/websockets.md", "writing sentinel.");
        let mut errors = Vec::new();
        let portfolio = source::Portfolio::load(pristine(), &mut errors).unwrap();
        assert!(errors.is_empty(), "{errors:?}");
        let mut entry = portfolio.source("projects/bown.md").unwrap().data.clone();
        entry["title"] = "Agent fixture".into();
        entry["slug"] = "agent-fixture".into();
        entry["weight"] = 7.into();
        entry["extra"]["id"] = "agent-fixture".into();
        entry["extra"]["legacy_id"] = "agent-fixture-entry".into();
        fs::write(
            root.path().join("content/projects/agent-fixture.md"),
            format!(
                "+++\n{}+++\nNew entry narrative sentinel.\n",
                toml::to_string(&entry).unwrap()
            ),
        )
        .unwrap();
        build(root.path()).1
    })
}

#[test]
fn cli_paths_and_errors() {
    let defaults = arguments([]).unwrap().unwrap();
    assert_eq!(defaults.root, PathBuf::from(ROOT));
    assert!(defaults.site.is_none());
    assert!(!defaults.content_only);
    let args =
        arguments(["--root", "elsewhere", "--site", "built", "--content-only"].map(String::from))
            .unwrap()
            .unwrap();
    assert_eq!(args.root, PathBuf::from("elsewhere"));
    assert_eq!(args.site, Some(PathBuf::from("built")));
    assert!(args.content_only);
    assert!(arguments(["--site".into()]).is_err());
    assert!(arguments(["--unknown".into()]).is_err());
    assert!(arguments(["--help".into()]).unwrap().is_none());
}

#[test]
fn deployable_site_satisfies_all_contracts() {
    assert_eq!(pristine().verify(false), Vec::<String>::new());
    let mut sources_only = pristine().clone();
    sources_only.output = Files::default();
    assert_eq!(sources_only.verify(true), Vec::<String>::new());
    // Exercise the filesystem boundary with an external output path, not cwd/public.
    let root = temp();
    assert_eq!(
        verify(Path::new(ROOT), root.path(), true),
        Vec::<String>::new()
    );
}

#[test]
fn source_contracts_reject_malformed_and_conflicting_content() {
    type Mutation = fn(&mut Snapshot);
    let cases: &[(&str, Mutation)] = &[
        ("missing +++", |s| {
            replace(&mut s.content, "about.md", "+++", "")
        }),
        ("invalid TOML", |s| {
            replace(
                &mut s.content,
                "projects/bown.md",
                "weight = 1",
                "weight = [",
            )
        }),
        ("weight: invalid type", |s| {
            replace(
                &mut s.content,
                "projects/bown.md",
                "weight = 1",
                "weight = \"bad\"",
            )
        }),
        ("core: invalid type", |s| {
            replace(
                &mut s.content,
                "skills.md",
                "core = [\"Rust\", \"Python\", \"TypeScript\"]",
                "core = 7",
            )
        }),
        ("invalid contact reference", |s| {
            replace(
                &mut s.content,
                "about.md",
                "social_ids = [\"email\",",
                "social_ids = [\"missing\",",
            )
        }),
        ("duplicate", |s| {
            replace(
                &mut s.content,
                "projects/t3-shades.md",
                "weight = 2",
                "weight = 1",
            )
        }),
        ("unsafe image asset", |s| {
            replace(
                &mut s.content,
                "projects/bown.md",
                "images/projects/bown.svg",
                "../outside.svg",
            )
        }),
        ("unsafe image asset", |s| {
            replace(
                &mut s.content,
                "projects/bown.md",
                "images/projects/bown.svg",
                "//[invalid",
            );
        }),
        ("reference every record", |s| {
            replace(
                &mut s.content,
                "experience/_index.md",
                ", \"experience/iit-delhi.md\"",
                "",
            )
        }),
        ("missing icon asset", |s| {
            s.assets.paths.remove("logos/gmail.svg");
        }),
        ("conflicting technology", |s| {
            replace(
                &mut s.content,
                "skills.md",
                "familiar = [\"C++\",",
                "familiar = [\"Rust\",",
            )
        }),
        ("invalid primary_link", |s| {
            replace(
                &mut s.content,
                "projects/bown.md",
                "primary_link = \"\"",
                "primary_link = \"source\"",
            )
        }),
        ("base_url", |s| {
            s.config = Ok("base_url = \"not a URL\"".into())
        }),
    ];
    for (expected, mutate) in cases {
        let mut broken = pristine().clone();
        mutate(&mut broken);
        let errors = broken.verify(false).join("\n");
        assert!(errors.contains(expected), "{expected}: {errors}");
    }
}

fn edit_search(snapshot: &mut Snapshot, mutate: impl FnOnce(&mut Json)) {
    let home = html(snapshot, "index.html");
    let payload = nodes(&home, "#portfolio-search-data")[0]
        .text()
        .collect::<String>();
    let mut data: Json = serde_json::from_str(&payload).unwrap();
    mutate(&mut data);
    let replacement = serde_json::to_string(&data).unwrap();
    for (key, text) in snapshot
        .output
        .text
        .iter_mut()
        .filter(|(key, _)| key.ends_with(".html") && key.as_str() != "404.html")
    {
        assert!(text.contains(&payload), "{key}: fixture payload differs");
        *text = Arc::from(text.replacen(&payload, &replacement, 1));
    }
}

#[test]
fn verifier_rejects_independent_artifact_corruptions() {
    let mut source_errors = Vec::new();
    let portfolio = source::Portfolio::load(pristine(), &mut source_errors).unwrap();
    portfolio.check(&pristine().assets.paths, &mut source_errors);
    assert!(source_errors.is_empty(), "{source_errors:?}");
    let baseline_docs = site::documents(&pristine().output);
    let verify_artifacts = |snapshot: &Snapshot| {
        // Reparse only changed documents; every invariant still runs against the
        // complete artifact. The baseline and all other tests remain immutable.
        let mut docs = baseline_docs.clone();
        docs.retain(|key, _| snapshot.output.text.contains_key(key));
        for (key, text) in &snapshot.output.text {
            if key.ends_with(".html")
                && pristine()
                    .output
                    .text
                    .get(key)
                    .is_none_or(|old| !Arc::ptr_eq(old, text))
            {
                docs.insert(key.clone(), std::rc::Rc::new(Html::parse_document(text)));
            }
        }
        let mut errors = Vec::new();
        site::check_documents(&portfolio, &snapshot.output, docs, &mut errors);
        errors.join("\n")
    };
    type Mutation = fn(&mut Snapshot);
    let cases: &[(&str, Mutation)] = &[
        ("missing local target", |s| {
            replace(
                &mut s.output,
                "index.html",
                "href=\"#experience\"",
                "href=\"/missing.html\"",
            )
        }),
        ("empty href", |s| {
            replace(
                &mut s.output,
                "index.html",
                "href=\"#experience\"",
                "href=\"\"",
            )
        }),
        ("invalid URL", |s| {
            replace(
                &mut s.output,
                "index.html",
                "href=\"#experience\"",
                "href=\"https://[broken\"",
            )
        }),
        ("duplicate contact", |s| {
            replace(
                &mut s.output,
                "index.html",
                "<main class=\"main\" id=\"main\">",
                "<main class=\"main\" id=\"main\"><span id=\"contact\"></span>",
            )
        }),
        ("missing fragment", |s| {
            replace(
                &mut s.output,
                "index.html",
                "href=\"#experience\"",
                "href=\"#nonexistent\"",
            )
        }),
        ("missing SVG symbol", |s| {
            replace(
                &mut s.output,
                "index.html",
                "skills.svg#rust",
                "skills.svg#missing-symbol",
            )
        }),
        ("missing compiled", |s| {
            s.output.paths.remove("portfolio.css");
        }),
        ("Missing route", |s| {
            s.output.text.remove("projects/bown/index.html");
            s.output.paths.remove("projects/bown/index.html");
        }),
        ("Unexpected route", |s| {
            s.output
                .text
                .insert("stray/index.html".into(), "<html></html>".into());
            s.output.paths.insert("stray/index.html".into());
        }),
        ("sitemap.xml", |s| {
            replace(&mut s.output, "sitemap.xml", "<urlset", "<broken")
        }),
        ("incorrect og:url", |s| {
            replace(
                &mut s.output,
                "projects/bown/index.html",
                "og:url",
                "og:broken",
            )
        }),
        ("omits published text", |s| {
            replace(
                &mut s.output,
                "research/claimledger/index.html",
                "Claim-level memory decomposition",
                "Missing search evidence sentinel",
            )
        }),
        ("search coverage differs", |s| {
            replace(
                &mut s.output,
                "agent/index.html",
                "\"section\": \"Home\"",
                "\"section\": \"Changed\"",
            )
        }),
        ("invalid JSON", |s| {
            for (key, text) in &mut s.output.text {
                if key.ends_with(".html") {
                    *text = Arc::from(text.replacen(
                        "id=\"portfolio-search-data\">[",
                        "id=\"portfolio-search-data\">[INVALID",
                        1,
                    ));
                }
            }
        }),
        ("duplicate", |s| {
            edit_search(s, |data| {
                let duplicate = data[0].clone();
                data.as_array_mut().unwrap().push(duplicate);
            })
        }),
        ("destination does not resolve", |s| {
            edit_search(s, |data| data[0]["url"] = "https://example.invalid/".into())
        }),
        ("missing published entry", |s| {
            edit_search(s, |data| {
                data.as_array_mut()
                    .unwrap()
                    .retain(|r| !r["url"].as_str().unwrap().ends_with("/projects/bown/"))
            })
        }),
        ("reader differs", |s| {
            replace(
                &mut s.output,
                "llms-full.txt",
                "# Yash Kumar Singh",
                "# Altered name",
            )
        }),
        ("llms.txt", |s| {
            s.output.text.remove("llms.txt");
            s.output.paths.remove("llms.txt");
        }),
        ("Markdown must be escaped", |s| {
            replace(
                &mut s.output,
                "agent/index.html",
                "# Yash Kumar Singh",
                "<strong>injected</strong>",
            )
        }),
    ];
    for (expected, mutate) in cases {
        let mut broken = pristine().clone();
        mutate(&mut broken);
        let errors = verify_artifacts(&broken);
        assert!(errors.contains(expected), "{expected}: {errors}");
    }
    // Equality alone cannot prove completeness: remove evidence from both views.
    let mut broken = pristine().clone();
    for key in ["llms-full.txt", "agent/index.html"] {
        replace(
            &mut broken.output,
            key,
            "Installation preserves local edits by default",
            "Removed source narrative",
        );
    }
    let errors = verify_artifacts(&broken);
    assert!(
        errors.contains("missing full narrative from projects/t3-shades.md"),
        "{errors}"
    );
    assert!(!errors.contains("reader differs"), "{errors}");
}

#[test]
fn authored_content_remains_complete_searchable_and_escaped() {
    let site = authored();
    assert_eq!(site.verify(false), Vec::<String>::new());
    let markdown = site.output.get("llms-full.txt").unwrap();
    let reader = html(site, "agent/index.html");
    let pre = nodes(&reader, "#agent-markdown")[0];
    assert_eq!(pre.text().collect::<String>(), markdown);
    assert!(pre.children().all(|n| ElementRef::wrap(n).is_none()));
    assert!(markdown.contains(LITERAL));
    assert!(markdown.contains(FENCES));
    assert!(markdown.contains("## From preview to install"));
    assert!(!markdown.contains("<!-- more -->") && !markdown.contains("render = false"));
    let home = html(site, "index.html");
    assert!(nodes(&home, "script:not([src]):not([type='application/json'])").is_empty());
    assert!(nodes(&reader, "script:not([src]):not([type='application/json'])").is_empty());
    let payload = nodes(&home, "#portfolio-search-data")[0]
        .text()
        .collect::<String>();
    let records: Vec<Json> = serde_json::from_str(&payload).unwrap();
    assert!(records.iter().any(|r| r["title"] == LITERAL));
    for (route, phrase) in [
        ("projects/bown/", "quartz detail-only sentinel"),
        ("research/claimledger/", "cobalt research-only sentinel"),
    ] {
        assert!(
            !nodes(&home, "main")[0]
                .text()
                .collect::<String>()
                .contains(phrase)
        );
        let matches: Vec<_> = records
            .iter()
            .filter(|r| r["text"].as_str().unwrap().contains(phrase))
            .map(|r| r["url"].as_str().unwrap())
            .collect();
        assert_eq!(matches, [format!("{AUTHORED_ORIGIN}{route}")]);
        assert!(markdown.contains(phrase));
    }
    for phrase in [
        "product sentinel",
        "experience sentinel",
        "writing sentinel",
        "OCaml sentinel",
        "background sentinel",
        "Orchestration sentinel",
        "Group: Deprecated",
        "Validity: Jan–Dec 2024",
        "From Jan 2025",
    ] {
        assert!(markdown.contains(phrase), "{phrase}");
    }
    for selector in [
        "#site-menu",
        ".social-links",
        ".section-heading__links",
        "footer#contact",
    ] {
        assert!(
            nodes(&home, selector).iter().any(|scope| scope
                .select(&Selector::parse("a").unwrap())
                .any(|a| a.attr("href") == Some("https://example.invalid/profile"))),
            "canonical contact missing from {selector}"
        );
    }
    assert!(markdown.contains("https://example.invalid/profile"));
}

#[test]
fn body_anchors_keep_local_precedence_and_cross_entry_destinations() {
    let site = authored();
    let home = html(site, "index.html");
    for (owner, prefix) in [
        ("education-entry", "education-body"),
        ("agent-rule-frame", "agent-rule-frame-body"),
        ("cstacked", "cstacked-body"),
    ] {
        let scope = nodes(&home, &format!("#{owner}"))[0];
        let doc = Html::parse_fragment(&scope.html());
        for (label, id) in [
            ("Local notes", "main"),
            ("More notes", "nested-notes"),
            ("Repeated notes", "main-1"),
        ] {
            assert_link(&doc, label, &format!("#{prefix}-{id}"));
        }
        assert_link(&doc, "Contact me", "#contact");
        assert_link(&doc, "External notes", "https://example.invalid/#main");
    }
    for route in [
        "index.html",
        "projects/index.html",
        "projects/bown/index.html",
    ] {
        let doc = html(site, route);
        assert_link(
            &doc,
            "Research evidence",
            &format!("{AUTHORED_ORIGIN}research/claimledger/#claimledger-body-evidence"),
        );
        assert_link(
            &doc,
            "Research page",
            &format!("{AUTHORED_ORIGIN}research/claimledger/"),
        );
        assert_link(
            &doc,
            "External evidence",
            "https://example.invalid/research/claimledger/#evidence",
        );
        assert_link(&doc, "Local contact", "#bown-identity-body-contact");
        assert_link(&doc, "Homepage contact", "/folio/#contact");
        let later = "#bown-identity-body-later-notes";
        assert_link(
            &doc,
            "Later notes",
            &if route == "projects/bown/index.html" {
                later.into()
            } else {
                format!("{AUTHORED_ORIGIN}projects/bown/{later}")
            },
        );
        assert_link(
            &doc,
            "CodeNotify evidence",
            &format!("{AUTHORED_ORIGIN}projects/codenotify/#codenotify-body-evidence"),
        );
        for (_, prefix) in HOME_BODIES {
            assert_link(
                &doc,
                prefix,
                &format!("{AUTHORED_ORIGIN}#{prefix}-evidence"),
            );
        }
    }
    assert_link(
        &home,
        "Compact Contact",
        &format!("{AUTHORED_ORIGIN}#contact-body-evidence"),
    );
    for route in [
        "index.html",
        "research/index.html",
        "research/claimledger/index.html",
    ] {
        assert_eq!(nodes(&html(site, route), "#claimledger-body-main").len(), 1);
    }
    assert_link(
        &html(site, "research/claimledger/index.html"),
        "Project evidence",
        &format!("{AUTHORED_ORIGIN}projects/bown/#bown-identity-body-evidence"),
    );
}

#[test]
fn agent_mode_navigation_and_no_script_access_are_preserved() {
    let site = pristine();
    for route in ["index.html", "projects/bown/index.html", "agent/index.html"] {
        let doc = html(site, route);
        let mode = nodes(&doc, "a.nav__mode")[0];
        let destination = if route == "agent/index.html" {
            "human"
        } else {
            "agent"
        };
        assert_eq!(
            mode.attr("aria-label"),
            Some(format!("Switch to {destination} mode").as_str())
        );
        // Keep the custom hint without a second, browser-native tooltip.
        assert!(mode.attr("title").is_none());
        assert_eq!(
            mode.attr("data-cursor"),
            Some(format!("switch to {destination} mode").as_str())
        );
        // Test the accessible contract, not exact SVG paths, colors or CSS class names.
        assert!(
            mode.select(&Selector::parse("svg[aria-hidden='true'][focusable='false']").unwrap())
                .next()
                .is_some()
        );
    }
    let reader = html(site, "agent/index.html");
    let button = nodes(&reader, "#agent-copy")[0];
    assert!(button.attr("hidden").is_some());
    let scripts: Vec<_> = nodes(&reader, "script[src]")
        .iter()
        .filter_map(|n| n.attr("src"))
        .collect();
    assert!(scripts.iter().any(|s| s.contains("agent.js?")));
    assert!(
        !scripts
            .iter()
            .any(|s| s.contains("motion.js") || s.contains("lenis"))
    );
}

#[test]
fn new_entries_and_prefixed_base_urls_propagate_to_agent_exports() {
    let site = authored();
    let markdown = site.output.get("llms-full.txt").unwrap();
    for expected in [
        "### Agent fixture",
        "New entry narrative sentinel.",
        "https://portfolio.example.test/folio/agent/",
        "https://portfolio.example.test/folio/llms-full.txt",
        "https://portfolio.example.test/folio/projects/agent-fixture/",
    ] {
        assert!(markdown.contains(expected), "{expected}");
    }
}

#[test]
fn markdown_section_scanner_ignores_fences_and_utf8_errors_fail_closed() {
    assert_eq!(
        markdown_sections(&format!("## Before\n{FENCES}\n## After")),
        ["Before", "After"]
    );
    assert_eq!(
        markdown_sections("## Before\n```\n## Not a section"),
        ["Before"]
    );
    let root = temp();
    fs::write(root.path().join("index.html"), [0xff, 0xfe]).unwrap();
    assert!(Files::read(root.path(), &["html"]).errors[0].contains("UTF-8"));
    for key in ["../outside", "/absolute", "dir\\escape", "C:/outside"] {
        assert!(!safe_key(key), "{key}");
    }
}

#[test]
fn clipboard_behavior_executes_real_javascript_without_optional_skips() {
    // Node is an execution engine only. Assertions and test ownership stay in Rust;
    // duplicating the production behavior in Rust would not test the shipped JS.
    let script = r#"
const fs = require('node:fs'), vm = require('node:vm');
const source = fs.readFileSync(process.argv[1], 'utf8');
async function scenario(kind) {
  let click, finish, copied = null, selected = false;
  const button = { hidden: true, disabled: false, addEventListener(_, listener) { click = listener; } };
  const markdown = { textContent: '# Markdown\n\nReadable & complete.' }, status = { textContent: '' };
  const navigator = {};
  if (kind !== 'unavailable') navigator.clipboard = { writeText(text) {
    copied = text;
    if (kind === 'denied' || kind === 'no-selection') return Promise.reject(new Error('Denied'));
    if (kind === 'pending') return new Promise(resolve => { finish = resolve; });
    return Promise.resolve();
  } };
  const document = {
    getElementById(id) { return id === kind ? null : ({ 'agent-copy': button, 'agent-markdown': markdown, 'agent-copy-status': status })[id]; },
    createRange() { return { selectNodeContents(node) { selected = node === markdown; } }; }
  };
  const window = { getSelection() { return kind === 'no-selection' ? null : { removeAllRanges() {}, addRange() {} }; } };
  vm.runInNewContext(source, { document, navigator, window });
  let pending = false;
  if (click) {
    const completed = click();
    if (kind === 'pending') { pending = button.disabled; finish(); }
    await completed;
  }
  return { kind, copied, selected, pending, hidden: button.hidden, disabled: button.disabled, status: status.textContent, listener: !!click, expected: markdown.textContent };
}
Promise.all(['success', 'denied', 'unavailable', 'no-selection', 'pending', 'agent-copy', 'agent-markdown', 'agent-copy-status'].map(scenario))
  .then(results => console.log(JSON.stringify(results))).catch(e => { console.error(e); process.exitCode = 1; });
"#;
    let output = run(
        Command::new("node")
            .arg("-e")
            .arg(script)
            .arg(Path::new(ROOT).join("static/agent.js")),
        10,
    );
    let results: Vec<Json> = serde_json::from_slice(&output.stdout).unwrap();
    for result in results {
        assert_eq!(result["disabled"], false, "{result}");
        match result["kind"].as_str().unwrap() {
            "success" | "pending" => {
                assert_eq!(result["copied"], result["expected"]);
                assert!(result["status"].as_str().unwrap().contains("copied"));
                assert_eq!(result["hidden"], false);
                if result["kind"] == "pending" {
                    assert_eq!(result["pending"], true);
                }
            }
            "denied" | "unavailable" => {
                assert_eq!(result["selected"], true);
                assert!(result["status"].as_str().unwrap().contains("blocked"));
            }
            "no-selection" => assert!(result["status"].as_str().unwrap().contains("Download .md")),
            _ => {
                assert_eq!(result["listener"], false);
                assert_eq!(result["hidden"], true);
            }
        }
    }
}
