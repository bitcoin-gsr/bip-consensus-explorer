//! Deterministic checks on research data. Whether a quote really appears at
//! its link is checked over the network by `scripts/check_quotes.py`.

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use url::Url;

use crate::model::{Brief, Compiled, DIMENSIONS, Debate, GROUPS, Point, Position, Source};

/// Hosts whose posts can establish what a named person said.
pub const ATTRIBUTION_DOMAINS: &[&str] = &[
    "delvingbitcoin.org",
    "gnusha.org",
    "github.com",
    "groups.google.com",
    "lists.linuxfoundation.org",
    "x.com",
];

/// Hosts the quote checker cannot read; a quote from one needs `verifiedManually`.
pub const MANUAL_DOMAINS: &[&str] = &["x.com"];

pub const MAX_QUOTE_WORDS: usize = 25;

pub fn validate_brief(brief: &Brief) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    let sources = validate_sources(&brief.sources, &mut errors);

    if !is_slug(&brief.slug) {
        errors.push(format!("slug {:?} must be lowercase letters, digits and hyphens", brief.slug));
    }
    if let Some(number) = brief.bip
        && brief.slug != format!("bip-{number}")
    {
        errors.push(format!("slug {:?} must be bip-{number}", brief.slug));
    }
    if !GROUPS.iter().any(|(key, _)| *key == brief.group) {
        errors.push(format!("unknown group {:?}", brief.group));
    }
    check_text("summary", &brief.summary, 700, &mut errors);
    check_text("technicalSummary", &brief.technical_summary, 1100, &mut errors);
    for (label, value) in [
        ("status.specification", &brief.status.specification),
        ("status.implementation", &brief.status.implementation),
        ("status.testNetworks", &brief.status.test_networks),
        ("status.mainnet", &brief.status.mainnet),
    ] {
        check_text(label, value, 900, &mut errors);
    }
    check_ids("status", &brief.status.source_ids, &sources, &mut errors);

    let dimensions: Vec<_> = brief.evidence.iter().map(|e| e.dimension.as_str()).collect();
    let expected: Vec<_> = DIMENSIONS.iter().map(|(key, _)| *key).collect();
    if dimensions != expected {
        errors.push(format!("evidence must be exactly {expected:?} in that order"));
    }
    for evidence in &brief.evidence {
        let label = format!("evidence {}", evidence.dimension);
        check_text(&label, &evidence.finding, 500, &mut errors);
        check_ids(&label, &evidence.source_ids, &sources, &mut errors);
    }

    validate_positions("", &brief.positions, &sources, &mut errors);
    let position_ids: HashSet<_> = brief.positions.iter().map(|position| position.id.as_str()).collect();

    validate_points(&brief.settled, &brief.open, &sources, &mut errors);

    for (side, arguments) in [("for", &brief.arguments.pro), ("against", &brief.arguments.against)] {
        for argument in arguments {
            let label = format!("argument {side} {:?}", argument.title);
            check_text(&label, &argument.summary, 700, &mut errors);
            if argument.source_ids.is_empty() {
                errors.push(format!("{label} has no sources"));
            }
            check_ids(&label, &argument.source_ids, &sources, &mut errors);
            for id in &argument.position_ids {
                if !position_ids.contains(id.as_str()) {
                    errors.push(format!("{label} references unknown position {id}"));
                }
            }
        }
    }

    for development in &brief.developments {
        let label = format!("development {:?}", development.title);
        check_date(&label, &development.date, &mut errors);
        check_text(&label, &development.summary, 700, &mut errors);
        check_ids(&label, std::slice::from_ref(&development.source_id), &sources, &mut errors);
    }
    for gap in &brief.gaps {
        check_text("gap", gap, 500, &mut errors);
    }
    validate_compiled(&brief.compiled, &mut errors);

    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

pub fn validate_debate(debate: &Debate) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    let sources = validate_sources(&debate.sources, &mut errors);
    if !is_slug(&debate.slug) {
        errors.push(format!("slug {:?} is malformed", debate.slug));
    }
    check_text("question", &debate.question, 400, &mut errors);
    check_text("background", &debate.background, 1500, &mut errors);
    if let Some(stage) = &debate.stage {
        check_text("stage", stage, 300, &mut errors);
    }
    let columns: Vec<_> = debate.views.iter().flat_map(|view| &view.columns).map(|column| column.key.as_str()).collect();
    let mut keys = HashSet::new();
    for approach in &debate.approaches {
        let name = &approach.name;
        if !is_slug(&approach.key) || !keys.insert(approach.key.as_str()) {
            errors.push(format!("approach {name:?}: key is malformed or duplicated"));
        }
        check_text(&format!("{name} summary"), &approach.summary, 400, &mut errors);
        for column in &columns {
            match approach.cells.get(*column) {
                Some(cell) => check_text(&format!("{name} {column}"), cell, 200, &mut errors),
                None => errors.push(format!("approach {name:?} has no cell {column:?}")),
            }
        }
        for link in &approach.links {
            if !link.url.starts_with("https://") {
                errors.push(format!("{name}: link {:?} must be an https URL", link.label));
            }
        }
        validate_positions(&format!("{name}: "), &approach.positions, &sources, &mut errors);
        for position in &approach.positions {
            if sources.get(position.source_id.as_str()).is_some_and(|source| source.date.as_deref() != Some(position.date.as_str())) {
                errors.push(format!("{name}: position {} is not dated like its source", position.id));
            }
        }
    }
    for (kind, points, minimum) in [("settled", &debate.settled, 1), ("open", &debate.open, 0)] {
        for (index, point) in points.iter().enumerate() {
            let label = format!("{kind}[{index}]");
            check_text(&label, &point.point, 300, &mut errors);
            if point.quotes.len() < minimum {
                errors.push(format!("{label} needs a sourced quote"));
            }
            for quote in &point.quotes {
                if quote.by.trim().is_empty() {
                    errors.push(format!("{label}: quote names no one"));
                }
                check_quote(&label, &quote.quote, &quote.source_id, &sources, &mut errors);
            }
        }
    }
    for step in debate.walkthrough.iter().flat_map(|walk| &walk.steps) {
        check_text(&format!("step {:?}", step.title), &step.text, 400, &mut errors);
        if !step.approach.is_empty() && !keys.contains(step.approach.as_str()) {
            errors.push(format!("step {:?} names unknown approach {:?}", step.title, step.approach));
        }
    }
    validate_compiled(&debate.compiled, &mut errors);
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

fn validate_positions(owner: &str, positions: &[Position], sources: &HashMap<&str, &Source>, errors: &mut Vec<String>) {
    let mut position_ids = HashSet::new();
    for position in positions {
        let label = format!("{owner}position {}", position.id);
        if !is_slug(&position.id) || !position_ids.insert(position.id.as_str()) {
            errors.push(format!("{label}: id is malformed or duplicated"));
        }
        if position.name.trim().is_empty() {
            errors.push(format!("{label}: name is empty"));
        }
        check_text(&format!("{label} summary"), &position.summary, 500, errors);
        check_quote(&label, &position.quote, &position.source_id, sources, errors);
        check_date(&label, &position.date, errors);
        if position.judgement.as_deref().is_some_and(|note| note.trim().is_empty()) {
            errors.push(format!("{label}: judgement must be a sentence or null"));
        }
    }
}

fn validate_sources<'a>(sources: &'a [Source], errors: &mut Vec<String>) -> HashMap<&'a str, &'a Source> {
    let mut map = HashMap::new();
    for source in sources {
        if source.id.trim().is_empty() || map.insert(source.id.as_str(), source).is_some() {
            errors.push(format!("source ID {:?} is empty or duplicated", source.id));
        }
        match Url::parse(&source.url) {
            Ok(url) if url.scheme() == "https" && url.host_str().is_some() => {}
            Ok(_) => errors.push(format!("source {} must be an https URL", source.id)),
            Err(error) => errors.push(format!("source {} has an invalid URL: {error}", source.id)),
        }
        if let Some(date) = &source.date {
            check_date(&format!("source {}", source.id), date, errors);
        }
        if let Some(date) = &source.verified_manually {
            check_date(&format!("source {} verifiedManually", source.id), date, errors);
        }
    }
    map
}

fn validate_points(settled: &[Point], open: &[Point], sources: &HashMap<&str, &Source>, errors: &mut Vec<String>) {
    for (kind, points, quote_required) in [("settled", settled, true), ("open", open, false)] {
        for (index, point) in points.iter().enumerate() {
            let label = format!("{kind}[{index}]");
            check_text(&label, &point.point, 500, errors);
            match (&point.quote, &point.by, &point.source_id) {
                (Some(quote), Some(by), Some(source_id)) if !by.trim().is_empty() => {
                    check_quote(&label, quote, source_id, sources, errors);
                }
                (None, None, None) if !quote_required => {}
                (None, None, None) => errors.push(format!("{label} needs a sourced quote")),
                _ => errors.push(format!("{label}: quote, by and sourceId go together")),
            }
        }
    }
}

fn validate_compiled(compiled: &Compiled, errors: &mut Vec<String>) {
    if compiled.by.trim().is_empty() {
        errors.push("compiled.by must name the model or person".to_string());
    }
    check_date("compiled.date", &compiled.date, errors);
    if let Some(date) = &compiled.quotes_checked_at {
        check_date("compiled.quotesCheckedAt", date, errors);
    }
    if compiled.reviewed_by.as_deref().is_some_and(|name| name.trim().is_empty()) {
        errors.push("compiled.reviewedBy must be a name or null".to_string());
    }
}

fn check_quote(label: &str, quote: &str, source_id: &str, sources: &HashMap<&str, &Source>, errors: &mut Vec<String>) {
    let words = quote.split_whitespace().count();
    if words == 0 {
        errors.push(format!("{label}: quote is empty"));
    }
    if words > MAX_QUOTE_WORDS {
        errors.push(format!("{label}: quote has {words} words, limit is {MAX_QUOTE_WORDS}"));
    }
    if quote.contains('…') || quote.contains("...") {
        errors.push(format!("{label}: quote must be contiguous, without an ellipsis"));
    }
    let Some(source) = sources.get(source_id) else {
        errors.push(format!("{label} references unknown source {source_id}"));
        return;
    };
    let host = Url::parse(&source.url).ok().and_then(|url| url.host_str().map(str::to_string));
    match host.as_deref() {
        Some(host) if ATTRIBUTION_DOMAINS.contains(&host) => {
            if MANUAL_DOMAINS.contains(&host) && source.verified_manually.is_none() {
                errors.push(format!("{label}: source {source_id} needs verifiedManually"));
            }
        }
        _ => errors.push(format!("{label}: source {source_id} cannot establish what a person said")),
    }
}

fn check_ids(owner: &str, ids: &[String], sources: &HashMap<&str, &Source>, errors: &mut Vec<String>) {
    for id in ids {
        if !sources.contains_key(id.as_str()) {
            errors.push(format!("{owner} references unknown source {id}"));
        }
    }
}

/// Our own prose: bounded length, and sizes in weight units only.
fn check_text(label: &str, text: &str, limit: usize, errors: &mut Vec<String>) {
    let length = text.chars().count();
    if text.trim().is_empty() {
        errors.push(format!("{label} is empty"));
    }
    if length > limit {
        errors.push(format!("{label} has {length} characters, limit is {limit}"));
    }
    let lower = text.to_lowercase();
    if lower.contains("vbyte") || text.split(|c: char| !c.is_alphanumeric()).any(|word| word == "vB") {
        errors.push(format!("{label} gives a size in vbytes; use weight units (WU)"));
    }
}

fn check_date(label: &str, value: &str, errors: &mut Vec<String>) {
    if NaiveDate::parse_from_str(value, "%Y-%m-%d").is_err() {
        errors.push(format!("{label}: {value:?} is not a YYYY-MM-DD date"));
    }
}

fn is_slug(value: &str) -> bool {
    !value.is_empty()
        && value.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Stance;

    pub fn sample() -> Brief {
        serde_json::from_str(include_str!("../tests/fixtures/brief.json")).unwrap()
    }

    #[test]
    fn fixture_is_valid() {
        validate_brief(&sample()).unwrap();
    }

    #[test]
    fn rejects_long_stitched_or_unattributable_quotes() {
        let mut brief = sample();
        brief.positions[0].quote = "word ".repeat(26);
        let errors = validate_brief(&brief).unwrap_err().join("\n");
        assert!(errors.contains("26 words"));

        let mut brief = sample();
        brief.positions[0].quote = "first part ... second part".to_string();
        assert!(validate_brief(&brief).unwrap_err().join("\n").contains("ellipsis"));

        let mut brief = sample();
        brief.sources[1].url = "https://bitcoinops.org/en/newsletters/2026/01/02/".to_string();
        assert!(validate_brief(&brief).unwrap_err().join("\n").contains("cannot establish"));
    }

    #[test]
    fn x_posts_need_a_manual_check_date() {
        let mut brief = sample();
        brief.sources[1].url = "https://x.com/example/status/1".to_string();
        assert!(validate_brief(&brief).unwrap_err().join("\n").contains("verifiedManually"));
        brief.sources[1].verified_manually = Some("2026-12-22".to_string());
        validate_brief(&brief).unwrap();
    }

    #[test]
    fn rejects_vbytes_unknown_references_and_missing_dimensions() {
        let mut brief = sample();
        brief.summary = "A spend costs 100 vB.".to_string();
        brief.evidence.pop();
        brief.arguments.pro[0].source_ids.push("missing".to_string());
        let errors = validate_brief(&brief).unwrap_err().join("\n");
        assert!(errors.contains("weight units"));
        assert!(errors.contains("exactly"));
        assert!(errors.contains("unknown source missing"));
    }

    #[test]
    fn settled_points_need_a_quote_and_open_points_may_omit_it() {
        let mut brief = sample();
        brief.open[0].quote = None;
        brief.open[0].by = None;
        brief.open[0].source_id = None;
        validate_brief(&brief).unwrap();
        brief.settled[0].quote = None;
        assert!(validate_brief(&brief).is_err());
    }

    #[test]
    fn the_old_percentage_fields_are_rejected() {
        let mut value = serde_json::to_value(sample()).unwrap();
        value["consensus"] = serde_json::json!({ "score": 40 });
        assert!(serde_json::from_value::<Brief>(value).is_err());
        assert_eq!(Stance::ALL.len(), 5);
    }
}
