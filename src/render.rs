//! Renders the whole site to static pages. The server and the export command
//! both serve exactly these pages, so every link is relative.

use std::{collections::HashMap, fmt::Write};

use crate::{
    model::{
        Approach, BipIndexEntry, Brief, Compiled, DIMENSIONS, Debate, GROUPS, Point, Position,
        Source, Stance,
    },
    site::Site,
};

const STYLES: &str = include_str!("../static/styles.css");
const SCRIPT: &str = include_str!("../static/index.js");

pub struct Page {
    /// Path below the site root, for example `bips/441/index.html`.
    pub path: String,
    pub content_type: &'static str,
    pub body: String,
}

pub fn pages(site: &Site) -> Vec<Page> {
    let html = |path: String, body: String| Page {
        path,
        content_type: "text/html; charset=utf-8",
        body,
    };
    let mut pages = vec![
        html("index.html".to_string(), render_home(site)),
        html("about/index.html".to_string(), render_about(site)),
        html("404.html".to_string(), render_not_found(site)),
        Page {
            path: "assets/styles.css".to_string(),
            content_type: "text/css; charset=utf-8",
            body: STYLES.to_string(),
        },
        Page {
            path: "assets/index.js".to_string(),
            content_type: "text/javascript; charset=utf-8",
            body: SCRIPT.to_string(),
        },
    ];
    for brief in &site.briefs {
        pages.push(html(
            format!("{}index.html", brief.path()),
            render_brief(site, brief),
        ));
    }
    for debate in &site.debates {
        pages.push(html(
            format!("debates/{}/index.html", debate.slug),
            render_debate(site, debate),
        ));
    }
    pages
}

// ---------------------------------------------------------------- positions

/// Counts by stance. Authors are left out so a proposal's own authors cannot
/// make it look supported.
pub fn tally(positions: &[&Position]) -> [usize; 5] {
    let mut counts = [0; 5];
    for position in positions.iter().filter(|position| !position.is_author) {
        counts[position.stance as usize] += 1;
    }
    counts
}

/// Each person's latest position across the briefs an approach counts.
pub fn approach_positions<'a>(site: &'a Site, approach: &Approach) -> Vec<(&'a Brief, &'a Position)> {
    let mut latest: HashMap<&str, (&Brief, &Position)> = HashMap::new();
    for brief in approach.briefs.iter().filter_map(|slug| site.brief(slug)) {
        for position in &brief.positions {
            match latest.get(position.id.as_str()) {
                Some((_, held)) if held.date >= position.date => {}
                _ => {
                    latest.insert(&position.id, (brief, position));
                }
            }
        }
    }
    let mut people: Vec<_> = latest.into_values().collect();
    people.sort_by(|a, b| (a.1.stance as usize, &a.1.id).cmp(&(b.1.stance as usize, &b.1.id)));
    people
}

fn stance_bar(output: &mut String, counts: [usize; 5]) {
    let total: usize = counts.iter().sum();
    if total == 0 {
        output.push_str(r#"<p class="bar-empty">No sourced positions yet</p>"#);
        return;
    }
    let described: Vec<String> = Stance::ALL
        .iter()
        .filter(|stance| counts[**stance as usize] > 0)
        .map(|stance| format!("{} {}", counts[*stance as usize], stance.label().to_lowercase()))
        .collect();
    write!(
        output,
        r#"<div class="bar" role="img" aria-label="{}">"#,
        esc(&described.join(", "))
    )
    .unwrap();
    for stance in Stance::ALL {
        let count = counts[stance as usize];
        if count > 0 {
            write!(
                output,
                r#"<span class="seg {}" style="flex-grow:{count}" title="{}: {count}"></span>"#,
                stance.css(),
                stance.label()
            )
            .unwrap();
        }
    }
    write!(
        output,
        r#"</div><p class="bar-counts">{}</p>"#,
        esc(&described.join(" · "))
    )
    .unwrap();
}

fn legend(output: &mut String) {
    output.push_str(r#"<ul class="legend">"#);
    for stance in Stance::ALL {
        write!(
            output,
            r#"<li><span class="dot {}"></span>{}</li>"#,
            stance.css(),
            stance.label()
        )
        .unwrap();
    }
    output.push_str(
        r#"<li><span class="dot for author"></span>Ringed: an author of the proposal, not counted in the bar</li></ul>"#,
    );
}

fn dot(output: &mut String, position: &Position, href: &str) {
    write!(
        output,
        r#"<a class="dot {}{}" href="{}" title="{}: {}{}, {}"><span class="sr">{}: {}</span></a>"#,
        position.stance.css(),
        if position.is_author { " author" } else { "" },
        esc(href),
        esc(&position.name),
        position.stance.label(),
        if position.is_author { " (author)" } else { "" },
        esc(&position.date),
        esc(&position.name),
        position.stance.label(),
    )
    .unwrap();
}

fn quote(output: &mut String, text: &str, by: &str, source: Option<&Source>) {
    write!(output, r#"<blockquote><p>“{}”</p><footer>{}"#, esc(text), esc(by)).unwrap();
    if let Some(source) = source {
        if let Some(date) = &source.date {
            write!(output, ", {}", esc(date)).unwrap();
        }
        write!(
            output,
            r#" · <a href="{}" rel="noopener">source ↗</a>"#,
            esc(&source.url)
        )
        .unwrap();
    }
    output.push_str("</footer></blockquote>");
}

fn points(output: &mut String, heading: &str, class: &str, items: &[Point], sources: &HashMap<&str, &Source>, empty: &str) {
    write!(output, r#"<div class="points {class}"><h3>{heading}</h3>"#).unwrap();
    if items.is_empty() {
        write!(output, r#"<p class="muted">{empty}</p>"#).unwrap();
    }
    for item in items {
        write!(output, "<article><p>{}</p>", esc(&item.point)).unwrap();
        if let (Some(text), Some(by)) = (&item.quote, &item.by) {
            let source = item.source_id.as_deref().and_then(|id| sources.get(id).copied());
            quote(output, text, by, source);
        }
        output.push_str("</article>");
    }
    output.push_str("</div>");
}

fn citations(output: &mut String, ids: &[String], sources: &HashMap<&str, &Source>) {
    if ids.is_empty() {
        return;
    }
    output.push_str(r#"<p class="citations">"#);
    for id in ids {
        if let Some(source) = sources.get(id.as_str()) {
            write!(
                output,
                r#"<a href="{}" rel="noopener">{}</a>"#,
                esc(&source.url),
                esc(&source.title)
            )
            .unwrap();
        }
    }
    output.push_str("</p>");
}

fn source_map(sources: &[Source]) -> HashMap<&str, &Source> {
    sources.iter().map(|source| (source.id.as_str(), source)).collect()
}

fn compiled_note(output: &mut String, site: &Site, root: &str, compiled: &Compiled) {
    write!(
        output,
        r#"<aside class="method-note"><h2>How this page was compiled</h2><p>Written by a model ({}) on {} from the public posts linked above. "#,
        esc(&compiled.by),
        esc(&compiled.date)
    )
    .unwrap();
    match &compiled.reviewed_by {
        Some(name) => write!(output, "Reviewed by {}. ", esc(name)).unwrap(),
        None => output.push_str("<strong>Not yet reviewed by a person.</strong> "),
    }
    match &compiled.quotes_checked_at {
        Some(date) => write!(
            output,
            "Every quote was compared by script with the linked post on {}. ",
            esc(date)
        )
        .unwrap(),
        None => output.push_str("The quotes have not yet been compared with the linked posts. "),
    }
    write!(
        output,
        r#"Each stance is this site's reading of what the person wrote; where that reading is a judgement call, it is marked. The people listed are those found with a sourced statement, not a poll or a complete list.</p><p>{} <a href="{root}about/">How the data is compiled and how to correct it</a>.</p></aside>"#,
        correction_sentence(site)
    )
    .unwrap();
}

fn correction_sentence(site: &Site) -> String {
    match &site.config.repo_url {
        Some(url) => format!(
            r#"If your position is recorded wrongly or has changed, <a href="{}/issues" rel="noopener">open an issue</a> with a link to your own words."#,
            esc(url)
        ),
        None => "If your position is recorded wrongly or has changed, the data can be corrected.".to_string(),
    }
}

// --------------------------------------------------------------------- home

fn render_home(site: &Site) -> String {
    let root = "";
    let mut body = String::new();
    write!(
        body,
        r#"<section class="intro">
<p class="kicker">Bitcoin consensus proposals</p>
<h1>Who has said what, with the source.</h1>
<p class="lead">For each proposal: what it changes, how far it has come, and where named developers stand in their own words. Every stance links to the post it was read from. There are no scores, votes or forecasts here.</p>
{}
</section>"#,
        disclosure(site, root, false)
    )
    .unwrap();

    for debate in &site.debates {
        write!(
            body,
            r#"<section class="card debate-card"><p class="kicker">Debate</p><h2><a href="debates/{}/">{}</a></h2><p>{}</p><div class="approach-bars">"#,
            esc(&debate.slug),
            esc(&debate.title),
            esc(&debate.question)
        )
        .unwrap();
        for approach in &debate.approaches {
            let people = approach_positions(site, approach);
            let positions: Vec<_> = people.iter().map(|(_, position)| *position).collect();
            write!(body, r#"<div><h3>{}</h3>"#, esc(&approach.name)).unwrap();
            stance_bar(&mut body, tally(&positions));
            body.push_str("</div>");
        }
        write!(
            body,
            r#"</div><p><a class="more" href="debates/{}/">Compare the approaches →</a></p></section>"#,
            esc(&debate.slug)
        )
        .unwrap();
    }

    body.push_str(r#"<section id="proposals"><h2>Proposals with a research brief</h2><p class="muted">Bars count people with a sourced statement, by their latest position. A proposal's authors are not counted.</p>"#);
    legend(&mut body);
    body.push_str(r#"<div class="table-wrap"><table class="compare"><thead><tr><th>Proposal</th><th>How far along</th><th>Where people stand</th><th>Compiled</th></tr></thead><tbody>"#);
    for (group, label) in GROUPS {
        let briefs: Vec<_> = site.briefs.iter().filter(|brief| brief.group == group).collect();
        if briefs.is_empty() {
            continue;
        }
        write!(body, r#"<tr class="group"><th colspan="4">{label}</th></tr>"#).unwrap();
        for brief in briefs {
            write!(
                body,
                r#"<tr><td><a class="row-title" href="{}"><span class="mono">{}</span> {}</a><small>{}</small></td><td class="stage">"#,
                esc(&brief.path()),
                esc(&brief.short_name()),
                esc(&brief.title),
                esc(&brief.authors.join(", "))
            )
            .unwrap();
            for evidence in brief.evidence.iter().take(3) {
                let label = dimension_label(&evidence.dimension);
                write!(body, "<div><span>{label}</span>").unwrap();
                meter(&mut body, evidence.level.steps(), evidence.level.label());
                body.push_str("</div>");
            }
            body.push_str("</td><td>");
            let positions: Vec<_> = brief.positions.iter().collect();
            stance_bar(&mut body, tally(&positions));
            write!(body, r#"</td><td class="mono">{}</td></tr>"#, esc(&brief.compiled.date)).unwrap();
        }
    }
    body.push_str("</tbody></table></div></section>");

    let consensus: Vec<_> = site.index.bips.iter().filter(|bip| is_consensus_fork(&bip.layer)).collect();
    let updated = site.index.generated_at.as_deref().and_then(|date| date.get(..10)).unwrap_or("not synced");
    write!(
        body,
        r#"<section class="index-section" aria-labelledby="index-title">
<div class="index-heading"><div><h2 id="index-title">All consensus-layer BIPs</h2><p class="muted">{} soft-fork and hard-fork BIPs from <a href="{}" rel="noopener">bitcoin/bips</a>, synced {}. Those without a brief link to the BIP text.</p></div><output id="result-count">{} results</output></div>
<div class="filters">
<label><span>Search</span><input id="search" type="search" placeholder="Number, title, author" autocomplete="off"></label>
<label><span>Fork type</span><select id="layer"><option value="">All consensus</option><option value="soft fork">Soft fork</option><option value="hard fork">Hard fork</option></select></label>
<label><span>Status</span><select id="status"><option value="">All statuses</option><option value="draft">Draft</option><option value="complete">Complete</option><option value="deployed">Deployed</option><option value="closed">Closed</option></select></label>
</div><div class="bip-list" id="bip-list">"#,
        consensus.len(),
        esc(&site.index.source),
        esc(updated),
        consensus.len()
    )
    .unwrap();
    for bip in consensus {
        bip_row(&mut body, bip, site.brief_for_bip(bip.number));
    }
    body.push_str(r#"</div><p class="empty-state" id="empty-state" hidden>No BIPs match these filters.</p></section><script src="assets/index.js" defer></script>"#);

    document(site, root, &site.config.name, &body)
}

fn is_consensus_fork(layer: &str) -> bool {
    layer.eq_ignore_ascii_case("Consensus (soft fork)") || layer.eq_ignore_ascii_case("Consensus (hard fork)")
}

fn bip_row(output: &mut String, bip: &BipIndexEntry, brief: Option<&Brief>) {
    let search = format!("{} {} {}", bip.number, bip.title, bip.owner).to_lowercase();
    let (href, external, note) = match brief {
        Some(brief) => (brief.path(), "", "brief"),
        None => (bip.github_url.clone().unwrap_or_default(), r#" rel="noopener""#, "BIP text ↗"),
    };
    write!(
        output,
        r#"<article class="bip-row" data-search="{}" data-layer="{}" data-status="{}"><a class="bip-main" href="{}"{}><span class="mono">BIP {}</span><span class="bip-title">{}</span><span class="bip-owner">{}</span></a><span class="bip-layer">{}</span><span class="status">{}</span><span class="has-brief">{}</span></article>"#,
        esc(&search),
        esc(&bip.layer.to_lowercase()),
        esc(&bip.status.to_lowercase()),
        esc(&href),
        external,
        bip.number,
        esc(&bip.title),
        esc(if bip.owner.is_empty() { "Owner not listed" } else { &bip.owner }),
        esc(bip.layer.trim_start_matches("Consensus ").trim_matches(|c| c == '(' || c == ')')),
        esc(&bip.status),
        note
    )
    .unwrap();
}

fn dimension_label(key: &str) -> &'static str {
    DIMENSIONS.iter().find(|(k, _)| *k == key).map(|(_, label)| *label).unwrap_or("Evidence")
}

/// A four-step meter with its level written next to it.
fn meter(output: &mut String, steps: usize, label: &str) {
    write!(output, r#"<span class="meter" role="img" aria-label="{label}">"#).unwrap();
    for step in 1..=4 {
        output.push_str(if step <= steps { r#"<i class="on"></i>"# } else { "<i></i>" });
    }
    write!(output, "</span><em>{label}</em>").unwrap();
}

// -------------------------------------------------------------------- brief

fn render_brief(site: &Site, brief: &Brief) -> String {
    let root = "../../";
    let sources = source_map(&brief.sources);
    let mut body = String::new();
    let index_entry = brief.bip.and_then(|number| site.index.bips.iter().find(|bip| bip.number == number));

    write!(body, r#"<article class="brief"><header class="brief-header"><p class="kicker">{}"#, esc(&brief.short_name())).unwrap();
    if let Some(entry) = index_entry {
        write!(body, " · {} · {}", esc(&entry.layer), esc(&entry.status)).unwrap();
    } else {
        body.push_str(" · no BIP number");
    }
    write!(
        body,
        r#"</p><h1>{}</h1><p class="byline">Proposed by {}"#,
        esc(&brief.title),
        esc(&brief.authors.join(", "))
    )
    .unwrap();
    if let Some(url) = &brief.spec_url {
        write!(body, r#" · <a href="{}" rel="noopener">specification ↗</a>"#, esc(url)).unwrap();
    }
    body.push_str("</p>");
    if brief.group == "gsr" {
        body.push_str(&disclosure(site, root, true));
    }
    write!(
        body,
        r#"<p class="lead">{}</p><details><summary>Technical detail</summary><p>{}</p></details></header>"#,
        esc(&brief.summary),
        esc(&brief.technical_summary)
    )
    .unwrap();

    // Where people stand.
    let positions: Vec<_> = brief.positions.iter().collect();
    body.push_str(r#"<section><h2>Where people stand</h2>"#);
    if positions.is_empty() {
        body.push_str(r#"<p class="muted">No statement by a named person about this proposal was found in the sources read. See “Not found” below.</p>"#);
    } else {
        write!(
            body,
            r#"<p class="muted">{} with a sourced statement, by latest position. Not a poll and not a complete list.</p>"#,
            plural(positions.len(), "person", "people")
        )
        .unwrap();
        stance_bar(&mut body, tally(&positions));
        body.push_str(r#"<div class="dots">"#);
        let mut ordered = positions.clone();
        ordered.sort_by_key(|position| (position.stance as usize, position.is_author, position.id.clone()));
        for position in &ordered {
            dot(&mut body, position, &format!("#p-{}", position.id));
        }
        body.push_str("</div>");
        legend(&mut body);
        for stance in Stance::ALL {
            let group: Vec<_> = ordered.iter().filter(|position| position.stance == stance).collect();
            if group.is_empty() {
                continue;
            }
            write!(body, r#"<h3 class="stance-heading"><span class="dot {}"></span>{}</h3><div class="people">"#, stance.css(), stance.label()).unwrap();
            for position in group {
                person(&mut body, position, &sources);
            }
            body.push_str("</div>");
        }
    }
    body.push_str("</section>");

    body.push_str(r#"<section><h2>The discussion so far</h2><div class="two">"#);
    points(&mut body, "Settled, so far", "settled", &brief.settled, &sources, "Nothing the sources show as settled.");
    points(&mut body, "Still open", "open", &brief.open, &sources, "No open points recorded.");
    body.push_str("</div></section>");

    body.push_str(r#"<section><h2>How far along</h2><p class="muted">What the public record shows on six dimensions. Levels describe the record, not merit; confidence is how sure the compiler is of the finding.</p><div class="evidence">"#);
    for evidence in &brief.evidence {
        write!(body, r#"<article><header><h3>{}</h3><div>"#, dimension_label(&evidence.dimension)).unwrap();
        meter(&mut body, evidence.level.steps(), evidence.level.label());
        write!(body, r#"<small>{}</small></div></header><p>{}</p>"#, evidence.confidence.label(), esc(&evidence.finding)).unwrap();
        citations(&mut body, &evidence.source_ids, &sources);
        body.push_str("</article>");
    }
    body.push_str(r#"</div><dl class="state-list">"#);
    for (label, value) in [
        ("Specification", &brief.status.specification),
        ("Implementation", &brief.status.implementation),
        ("Test networks", &brief.status.test_networks),
        ("Mainnet", &brief.status.mainnet),
    ] {
        write!(body, "<div><dt>{label}</dt><dd>{}</dd></div>", esc(value)).unwrap();
    }
    body.push_str("</dl>");
    citations(&mut body, &brief.status.source_ids, &sources);
    body.push_str("</section>");

    body.push_str(r#"<section><h2>Arguments</h2><div class="two"><div><h3>For</h3>"#);
    arguments(&mut body, &brief.arguments.pro, brief, &sources);
    body.push_str("</div><div><h3>Against</h3>");
    arguments(&mut body, &brief.arguments.against, brief, &sources);
    body.push_str("</div></div></section>");

    if !brief.developments.is_empty() {
        body.push_str(r#"<section><h2>Developments</h2><div class="news-list">"#);
        let mut developments: Vec<_> = brief.developments.iter().collect();
        developments.sort_by(|a, b| b.date.cmp(&a.date));
        for item in developments {
            let url = sources.get(item.source_id.as_str()).map(|source| source.url.as_str()).unwrap_or("#");
            write!(
                body,
                r#"<a href="{}" rel="noopener"><time>{}</time><div><h3>{}</h3><p>{}</p></div></a>"#,
                esc(url),
                esc(&item.date),
                esc(&item.title),
                esc(&item.summary)
            )
            .unwrap();
        }
        body.push_str("</div></section>");
    }

    if !brief.gaps.is_empty() {
        body.push_str(r#"<section><h2>Not found</h2><p class="muted">What the compiler looked for and did not find.</p><ul class="gaps">"#);
        for gap in &brief.gaps {
            write!(body, "<li>{}</li>", esc(gap)).unwrap();
        }
        body.push_str("</ul></section>");
    }

    body.push_str(r#"<section class="sources"><h2>Sources</h2><ol>"#);
    for source in &brief.sources {
        source_item(&mut body, source);
    }
    body.push_str("</ol></section>");
    compiled_note(&mut body, site, root, &brief.compiled);
    body.push_str("</article>");

    document(site, root, &format!("{} · {}", brief.short_name(), brief.title), &body)
}

fn source_item(output: &mut String, source: &Source) {
    write!(
        output,
        r#"<li><a href="{}" rel="noopener">{}</a><span>{}{}{}</span><p>{}</p></li>"#,
        esc(&source.url),
        esc(&source.title),
        esc(&source.kind),
        source.author.as_deref().map(|author| format!(" · {}", esc(author))).unwrap_or_default(),
        source.date.as_deref().map(|date| format!(" · {}", esc(date))).unwrap_or_default(),
        esc(&source.summary)
    )
    .unwrap();
    if let Some(date) = &source.verified_manually {
        let length = output.len() - "</li>".len();
        output.truncate(length);
        write!(output, r#"<p class="muted">Not readable by the quote checker; read in a browser on {}.</p></li>"#, esc(date)).unwrap();
    }
}

fn person(output: &mut String, position: &Position, sources: &HashMap<&str, &Source>) {
    write!(
        output,
        r#"<article id="p-{}"><h4>{}{}</h4><small>{}{}</small><p>{}</p>"#,
        esc(&position.id),
        esc(&position.name),
        if position.is_author { r#" <span class="tag">author</span>"# } else { "" },
        position.handle.as_deref().map(|handle| format!("{} · ", esc(handle))).unwrap_or_default(),
        esc(&position.date),
        esc(&position.summary)
    )
    .unwrap();
    quote(output, &position.quote, &position.name, sources.get(position.source_id.as_str()).copied());
    if let Some(note) = &position.judgement {
        write!(output, r#"<p class="judgement"><strong>Judgement call.</strong> {}</p>"#, esc(note)).unwrap();
    }
    output.push_str("</article>");
}

fn arguments(output: &mut String, items: &[crate::model::Argument], brief: &Brief, sources: &HashMap<&str, &Source>) {
    if items.is_empty() {
        output.push_str(r#"<p class="muted">None recorded from the sources read.</p>"#);
    }
    for argument in items {
        write!(output, "<article><h4>{}</h4><p>{}</p>", esc(&argument.title), esc(&argument.summary)).unwrap();
        let names: Vec<String> = argument
            .position_ids
            .iter()
            .filter_map(|id| brief.positions.iter().find(|position| &position.id == id))
            .map(|position| format!(r##"<a href="#p-{}">{}</a>"##, esc(&position.id), esc(&position.name)))
            .collect();
        if !names.is_empty() {
            write!(output, r#"<p class="linked-people">Made by: {}</p>"#, names.join(", ")).unwrap();
        }
        citations(output, &argument.source_ids, sources);
        output.push_str("</article>");
    }
}

// ------------------------------------------------------------------- debate

fn render_debate(site: &Site, debate: &Debate) -> String {
    let root = "../../";
    let sources = source_map(&debate.sources);
    let mut body = String::new();
    write!(
        body,
        r#"<article class="debate"><header class="brief-header"><p class="kicker">Debate · updated {}</p><h1>{}</h1><p class="lead">{}</p>{}</header>"#,
        esc(&debate.compiled.date),
        esc(&debate.title),
        esc(&debate.question),
        disclosure(site, root, true)
    )
    .unwrap();

    body.push_str(r#"<section><h2>Compare the approaches</h2><div class="table-wrap"><table class="compare"><thead><tr><th>Approach</th>"#);
    for column in &debate.columns {
        write!(body, "<th>{}</th>", esc(&column.label)).unwrap();
    }
    body.push_str("<th>Where people stand</th></tr></thead><tbody>");
    let mut people_rows = String::new();
    for approach in &debate.approaches {
        let main = approach.briefs.first().and_then(|slug| site.brief(slug));
        let href = main.map(|brief| format!("{root}{}", brief.path())).unwrap_or_default();
        write!(
            body,
            r#"<tr><td><a class="row-title" href="{}">{}</a><small>{}</small></td>"#,
            esc(&href),
            esc(&approach.name),
            esc(&approach.by)
        )
        .unwrap();
        for column in &debate.columns {
            write!(body, "<td>{}</td>", esc(approach.cells.get(&column.key).map(String::as_str).unwrap_or(""))).unwrap();
        }
        let people = approach_positions(site, approach);
        let positions: Vec<_> = people.iter().map(|(_, position)| *position).collect();
        body.push_str("<td>");
        stance_bar(&mut body, tally(&positions));
        body.push_str("</td></tr>");

        write!(people_rows, r#"<div class="approach-row"><h3><a href="{}">{}</a></h3><div class="dots">"#, esc(&href), esc(&approach.name)).unwrap();
        if people.is_empty() {
            people_rows.push_str(r#"<span class="muted">No one yet</span>"#);
        }
        for (brief, position) in &people {
            dot(&mut people_rows, position, &format!("{root}{}#p-{}", brief.path(), position.id));
        }
        people_rows.push_str(r#"</div><p class="approach-links">"#);
        for slug in approach.briefs.iter().chain(&approach.related) {
            if let Some(brief) = site.brief(slug) {
                write!(people_rows, r#"<a href="{root}{}">{}</a>"#, esc(&brief.path()), esc(&brief_link_name(brief))).unwrap();
            }
        }
        people_rows.push_str("</p></div>");
    }
    body.push_str("</tbody></table></div></section>");

    body.push_str(r#"<section><h2>The discussion so far</h2><div class="two">"#);
    points(&mut body, "Settled, so far", "settled", &debate.settled, &sources, "Nothing the sources show as settled.");
    points(&mut body, "Still open", "open", &debate.open, &sources, "No open points recorded.");
    body.push_str("</div></section>");

    body.push_str(r#"<section><h2>Where people stand</h2><p class="muted">One circle per person, by their latest sourced position on each approach. Follow a circle to their words. A person appears under an approach only if they made a statement about it.</p>"#);
    body.push_str(&people_rows);
    legend(&mut body);
    body.push_str("</section>");

    write!(body, r#"<section><h2>Background</h2><p>{}</p></section>"#, esc(&debate.background)).unwrap();
    if !debate.sources.is_empty() {
        body.push_str(r#"<section class="sources"><h2>Sources</h2><ol>"#);
        for source in &debate.sources {
            source_item(&mut body, source);
        }
        body.push_str("</ol></section>");
    }
    compiled_note(&mut body, site, root, &debate.compiled);
    body.push_str("</article>");
    document(site, root, &debate.title, &body)
}

fn brief_link_name(brief: &Brief) -> String {
    match brief.bip {
        Some(number) => format!("BIP {number}"),
        None => brief.title.clone(),
    }
}

// -------------------------------------------------------------------- about

fn render_about(site: &Site) -> String {
    let root = "../";
    let config = &site.config;
    let reviewed = site.briefs.iter().filter(|brief| brief.compiled.reviewed_by.is_some()).count();
    let checked = site.briefs.iter().filter(|brief| brief.compiled.quotes_checked_at.is_some()).count();
    let mut body = String::new();
    write!(
        body,
        r#"<article class="brief prose"><header class="brief-header"><p class="kicker">About</p><h1>Who runs this, and how the data is compiled</h1></header>
<section><h2>Who runs it</h2><p>This site is run by <a href="{}" rel="noopener">{}</a>, {}. It covers competing proposals, so read it knowing that. The safeguards are structural: every stance links to the person's own post, a proposal's authors are never counted as support for it, critics are recorded with their main objection in their own terms, and anyone can correct an entry.</p></section>
<section><h2>What it shows</h2><p>For each proposal: what it changes, how far the specification, implementation, testing and review have come, and where named people stand. There is no score, vote count, probability or forecast. The bars count the people found with a sourced statement; they are not a poll, and the people who have not spoken are not counted either way.</p></section>
<section><h2>How it is compiled</h2><p>A language model reads the primary sources: Delving Bitcoin, the bitcoindev mailing list, pull requests in bitcoin/bips and the implementation repositories, and public posts on X that can be read without signing in. Bitcoin Optech is used for context and dates, never to establish what someone thinks. The model writes one data file per proposal.</p>
<ul><li>A stance needs the person's own public words. Writing, implementing, reviewing or acknowledging a proposal is not a stance.</li>
<li>Each person has one entry per proposal: their latest position.</li>
<li>Every quote is an exact copy of at most 25 words, compared by script with the linked post.</li>
<li>Where choosing a stance required interpretation, the entry carries a “Judgement call” note saying why.</li></ul>
<p>Of {} briefs, {} have had their quotes compared by script with the linked posts and {} have been reviewed by a person. Each page states its own compile date and review state.</p></section>
<section><h2>The five positions</h2><dl class="state-list">
<div><dt>For</dt><dd>Wants the proposal to go ahead as proposed.</dd></div>
<div><dt>Conditional</dt><dd>Would support it if a stated condition is met or a stated change is made.</dd></div>
<div><dt>Wants more research</dt><dd>Says more research, measurement or review is needed before taking a side.</dd></div>
<div><dt>Against a part</dt><dd>Objects to a named part, such as a parameter, the scope or the timing, without rejecting the whole.</dd></div>
<div><dt>Against the whole</dt><dd>Objects to the proposal as such.</dd></div></dl></section>
<section><h2>What can be wrong</h2><p>A model can misread tone, miss a later post, or file a nuanced view under the wrong heading. People change their minds. A page is only as current as its compile date. Treat each entry as a pointer to the linked post, and read the post.</p></section>
<section><h2>Correct the data</h2><p>{}</p></section></article>"#,
        esc(&config.operator_url),
        esc(&config.operator_name),
        esc(&config.operator_role),
        site.briefs.len(),
        checked,
        reviewed,
        match &config.repo_url {
            Some(url) => format!(
                r#"The data is one JSON file per proposal in <a href="{0}" rel="noopener">the site's repository</a>. If your position is recorded wrongly, has changed, or is missing, <a href="{0}/issues" rel="noopener">open an issue</a> or a pull request with a link to your own words. A statement by you about your own position is always accepted."#,
                esc(url)
            ),
            None => "The data is one JSON file per proposal. Corrections need a link to the person's own words.".to_string(),
        }
    )
    .unwrap();
    document(site, root, "About", &body)
}

fn render_not_found(site: &Site) -> String {
    format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Not found · {}</title></head><body style="font-family:system-ui,sans-serif;max-width:40rem;margin:4rem auto;padding:0 1rem"><h1>Page not found</h1><p>There is no page at this address.</p></body></html>"#,
        esc(&site.config.name)
    )
}

// ------------------------------------------------------------------- layout

fn disclosure(site: &Site, root: &str, about_gsr: bool) -> String {
    let config = &site.config;
    format!(
        r#"<p class="disclosure"><strong>{}</strong> This site is run by {}, {}. Compiled by a model from public posts. <a href="{root}about/">Who runs this and how to correct it</a>.</p>"#,
        if about_gsr { "The person who runs this site co-authored GSR." } else { "Who runs this." },
        esc(&config.operator_name),
        esc(&config.operator_role),
    )
}

fn document(site: &Site, root: &str, title: &str, body: &str) -> String {
    let config = &site.config;
    let name = esc(&config.name);
    let full_title = if title == config.name { name.clone() } else { format!("{} · {name}", esc(title)) };
    let home = if root.is_empty() { "./" } else { root };
    let debate_link = site
        .debates
        .first()
        .map(|debate| format!(r#"<a href="{root}debates/{}/">Debate</a>"#, esc(&debate.slug)))
        .unwrap_or_default();
    format!(
        r##"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><meta name="description" content="Where named Bitcoin developers stand on consensus proposals, each stance linked to its source."><title>{full_title}</title><link rel="stylesheet" href="{root}assets/styles.css"></head><body><header class="site-header"><a class="brand" href="{home}">{name}</a><nav><a href="{home}#proposals">Proposals</a>{debate_link}<a href="{root}about/">About</a></nav></header><main>{body}</main><footer><p>Run by {operator}, {role}. Compiled by a model from public posts; stances are this site's reading of the linked sources, not votes.</p><p><a href="{root}about/">About and corrections</a></p></footer></body></html>"##,
        operator = esc(&config.operator_name),
        role = esc(&config.operator_role),
    )
}

fn plural(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

pub fn esc(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
