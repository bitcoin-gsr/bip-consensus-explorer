//! Renders a site from the fixture and from the checked-in data.

use bip_consensus::{
    model::{Approach, BipIndexData, Brief, Column, Debate, DebatePoint, Quote, SiteConfig, View},
    render::{pages, tally},
    research::validate_debate,
    site::Site,
};

fn fixture_site() -> Site {
    let brief: Brief = serde_json::from_str(include_str!("fixtures/brief.json")).unwrap();
    let mut numbered = brief.clone();
    numbered.slug = "bip-347".to_string();
    numbered.bip = Some(347);
    numbered.group = "gsr".to_string();
    numbered.positions[0].stance = bip_consensus::model::Stance::Against;
    numbered.positions[0].date = "2026-12-01".to_string();
    let quoted = |text: &str, source_id: &str| DebatePoint {
        point: "A point.".to_string(),
        quotes: vec![Quote { quote: text.to_string(), by: "Alice Example".to_string(), source_id: source_id.to_string() }],
    };
    let mut positions = brief.positions.clone();
    positions[2].date = "2026-11-02".to_string();
    let debate = Debate {
        slug: "example-debate".to_string(),
        title: "An example debate".to_string(),
        question: "Which way?".to_string(),
        stage: Some("First draft.".to_string()),
        background: "Background.".to_string(),
        views: vec![View {
            key: "how".to_string(),
            label: "How".to_string(),
            note: "How it works.".to_string(),
            columns: vec![Column { key: "machine".to_string(), label: "Machine".to_string() }],
        }],
        approaches: vec![Approach {
            key: "one".to_string(),
            name: "Approach one".to_string(),
            by: "A. Author".to_string(),
            summary: "One rule.".to_string(),
            cells: [("machine".to_string(), "One rule".to_string())].into(),
            links: vec![],
            positions,
        }],
        settled: vec![quoted("nobody disputes it is a soft fork", "s2")],
        open: vec![quoted("the limit is set too high", "s3")],
        walkthrough: None,
        sources: brief.sources.clone(),
        gaps: vec!["Nothing else was found.".to_string()],
        compiled: brief.compiled.clone(),
    };
    let index: BipIndexData = serde_json::from_str(include_str!("../src/data/generated/bips.json")).unwrap();
    let config = SiteConfig {
        name: "Test site".to_string(),
        operator_name: "Op Erator".to_string(),
        operator_role: "co-author of a proposal".to_string(),
        operator_url: "https://example.org".to_string(),
        repo_url: Some("https://github.com/example/site".to_string()),
    };
    Site::from_parts(config, index, vec![brief, numbered], vec![debate]).unwrap()
}

fn page<'a>(pages: &'a [bip_consensus::render::Page], path: &str) -> &'a str {
    &pages.iter().find(|page| page.path == path).unwrap_or_else(|| panic!("no page {path}")).body
}

#[test]
fn checked_in_data_loads_and_renders() {
    let site = Site::load().unwrap();
    let rendered = pages(&site);
    assert!(rendered.iter().any(|page| page.path == "index.html"));
    for brief in &site.briefs {
        assert!(brief.compiled.reviewed_by.is_some() || page(&rendered, &format!("{}index.html", brief.path())).contains("Not yet reviewed by a person"));
    }
}

#[test]
fn every_page_uses_relative_links_only() {
    let rendered = pages(&fixture_site());
    for page in rendered.iter().filter(|page| page.path.ends_with(".html")) {
        for attribute in ["href=\"/", "src=\"/"] {
            assert!(!page.body.contains(attribute), "{} has a root-relative link", page.path);
        }
    }
    let brief = page(&rendered, "bips/347/index.html");
    assert!(brief.contains(r#"href="../../assets/styles.css""#));
    assert!(page(&rendered, "bips/index.html").contains(r#"href="../bips/347/""#));
    assert!(page(&rendered, "bips/index.html").contains(r#"href="../proposals/example/""#));
    assert!(page(&rendered, "bips/index.html").contains(r#"src="../assets/index.js""#));
    assert!(page(&rendered, "index.html").contains(r#"href="assets/debate.css""#));
}

#[test]
fn pages_say_who_runs_the_site_and_that_a_model_compiled_it() {
    let rendered = pages(&fixture_site());
    for path in ["index.html", "bips/347/index.html", "proposals/example/index.html", "bips/index.html", "about/index.html"] {
        let body = page(&rendered, path);
        assert!(body.contains("Run by Op Erator, co-author of a proposal"), "{path}");
        assert!(body.contains("Compiled by a model"), "{path}");
    }
    let gsr = page(&rendered, "bips/347/index.html");
    assert!(gsr.contains("The person who runs this site co-authored GSR."));
    assert!(!page(&rendered, "proposals/example/index.html").contains("co-authored GSR"));
    assert!(gsr.contains("Not yet reviewed by a person"));
    assert!(gsr.contains("https://github.com/example/site/issues"));
}

#[test]
fn authors_are_shown_but_not_counted() {
    let site = fixture_site();
    let brief = site.brief("example").unwrap();
    let positions: Vec<_> = brief.positions.iter().collect();
    assert_eq!(tally(&positions), [1, 0, 0, 1, 0]);
    let body = pages(&site);
    let html = page(&body, "proposals/example/index.html");
    assert!(html.contains(r#"class="dot for author""#));
    assert!(html.contains("Judgement call."));
    assert!(html.contains("the limit is set too high &lt;for&gt; me"));
}

#[test]
fn the_debate_is_the_main_page_and_keeps_quote_and_source_together() {
    let rendered = pages(&fixture_site());
    let body = page(&rendered, "index.html");
    assert!(body.contains("<h1>An example debate</h1>"));
    assert!(body.contains(r##"href="#one-bob""##) && body.contains(r#"id="one-bob""#));
    assert!(body.contains("the limit is set too high &lt;for&gt; me"));
    assert!(body.contains(r#"href="https://gnusha.org/pi/bitcoindev/example/""#));
    assert!(body.contains("1 for · 1 against a part · 1 author not counted"));
    assert!(body.contains("How this was read"));
    assert!(body.contains("Not yet reviewed by a person"));
    assert!(body.contains("https://github.com/example/site/issues"));
}

#[test]
fn a_debate_rejects_a_position_dated_unlike_its_source() {
    let mut debate = fixture_site().debates.remove(0);
    assert!(validate_debate(&debate).is_ok());
    debate.approaches[0].positions[0].date = "2026-01-01".to_string();
    debate.approaches[0].cells.clear();
    let errors = validate_debate(&debate).unwrap_err().join("\n");
    assert!(errors.contains("alice is not dated like its source"), "{errors}");
    assert!(errors.contains("has no cell"), "{errors}");
}

#[test]
fn no_page_shows_a_percentage_or_score() {
    for page in pages(&fixture_site()).iter().filter(|page| page.path.ends_with(".html")) {
        assert!(!page.body.contains("/100"), "{}", page.path);
        assert!(!page.body.to_lowercase().contains("probability") || page.path == "about/index.html", "{}", page.path);
    }
}
