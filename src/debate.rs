//! The debate page: one question, the approaches side by side, and where
//! named people stand. It has its own document shell and stylesheet.

use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
};

use crate::{
    model::{Approach, Debate, DebatePoint, Position, Runs, Source, Stance, Step, Walkthrough},
    render::{esc, plural, source_map, tally},
    site::Site,
};

type Sources<'a> = HashMap<&'a str, &'a Source>;

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// `2026-12-01` as `1 Dec 2026`. Dates are validated when the data loads.
fn day(date: &str) -> String {
    let mut parts = date.split('-');
    let (year, month, day) = (parts.next(), parts.next(), parts.next());
    match (year, month.and_then(|m| m.parse::<usize>().ok()), day) {
        (Some(year), Some(month @ 1..=12), Some(day)) => {
            format!("{} {} {year}", day.trim_start_matches('0'), MONTHS[month - 1])
        }
        _ => date.to_string(),
    }
}

/// Positions in stance order, then by name.
fn ordered(approach: &Approach) -> Vec<&Position> {
    let mut positions: Vec<_> = approach.positions.iter().collect();
    positions.sort_by_key(|position| (position.stance as usize, position.name.to_lowercase()));
    positions
}

fn card_id(approach: &Approach, position: &Position) -> String {
    format!("{}-{}", approach.key, position.id)
}

fn author_class(position: &Position) -> &'static str {
    if position.is_author { " author" } else { "" }
}

fn icon(key: &str) -> &'static str {
    match key {
        "as-is" => r#"<path d="M5 8h14M5 12h14M5 16h14"/>"#,
        "opcodes" => r#"<path d="M5 9h8M5 13h8M5 17h8M17 5v6M14 8h6"/>"#,
        "gsr" => r#"<path d="M4 18h4v-4H4zM10 18h4V9h-4zM16 18h4V5h-4z"/>"#,
        "bll" => r#"<path d="M9 5c-4 4-4 10 0 14M15 5c4 4 4 10 0 14"/>"#,
        "regscript" => r#"<path d="M5 5h5v5H5zM14 5h5v5h-5zM5 14h5v5H5zM14 14h5v5h-5z"/>"#,
        "simplicity" => r#"<path d="M12 5v5M12 10l-6 8M12 10l6 8"/>"#,
        _ => r#"<circle cx="12" cy="12" r="6"/>"#,
    }
}

fn badge(output: &mut String, approach: &Approach) {
    write!(
        output,
        r#"<svg class="badge k-{}" viewBox="0 0 24 24" aria-hidden="true">{}</svg>"#,
        esc(&approach.key),
        icon(&approach.key)
    )
    .unwrap();
}

fn legend(output: &mut String) {
    output.push_str(r#"<ul class="legend">"#);
    for stance in Stance::ALL {
        write!(output, r#"<li><i class="dot {}"></i>{}</li>"#, stance.css(), stance.label()).unwrap();
    }
    output.push_str(r#"<li><i class="dot for author"></i>Ringed: wrote the proposal</li></ul>"#);
}

/// The hero panel: one dot per person and approach.
fn overview(output: &mut String, debate: &Debate) {
    output.push_str(r#"<div class="overview panel"><h2>Where people stand</h2><div class="dot-rows">"#);
    for approach in &debate.approaches {
        write!(
            output,
            r##"<div class="dot-row"><a href="#a-{}">{}</a><span class="dots">"##,
            esc(&approach.key),
            esc(&approach.name)
        )
        .unwrap();
        if approach.positions.is_empty() {
            output.push_str(r#"<span class="none">No one yet</span>"#);
        }
        for position in ordered(approach) {
            let label = format!(
                "{}, {}: {}{}",
                position.name,
                approach.name,
                position.stance.label(),
                if position.is_author { " (author)" } else { "" }
            );
            write!(
                output,
                r##"<a class="dot {}{}" href="#{}" aria-label="{}" data-quote="{}"></a>"##,
                position.stance.css(),
                author_class(position),
                esc(&card_id(approach, position)),
                esc(&label),
                esc(&position.quote)
            )
            .unwrap();
        }
        output.push_str("</span></div>");
    }
    output.push_str(r#"</div><p class="peek" id="peek" aria-hidden="true">One dot per person, by their latest statement on that approach. Pick a dot to read it.</p>"#);
    legend(output);
    output.push_str("</div>");
}

fn stance_bar(output: &mut String, approach: &Approach) {
    let positions: Vec<_> = approach.positions.iter().collect();
    let counts = tally(&positions);
    let authors = positions.iter().filter(|position| position.is_author).count();
    let total: usize = counts.iter().sum();
    if total > 0 {
        output.push_str(r#"<span class="bar" aria-hidden="true">"#);
        for stance in Stance::ALL {
            for _ in 0..counts[stance as usize] {
                write!(output, r#"<i class="{}"></i>"#, stance.css()).unwrap();
            }
        }
        output.push_str("</span>");
    }
    let mut parts: Vec<String> = Stance::ALL
        .iter()
        .filter(|stance| counts[**stance as usize] > 0)
        .map(|stance| format!("{} {}", counts[*stance as usize], stance.label().to_lowercase()))
        .collect();
    if total == 0 {
        parts.push(if authors > 0 { "No one besides its authors yet" } else { "No one yet" }.to_string());
    }
    if authors > 0 {
        parts.push(format!("{} not counted", plural(authors, "author", "authors")));
    }
    write!(output, r#"<span class="bar-text">{}</span>"#, esc(&parts.join(" · "))).unwrap();
}

fn compare(output: &mut String, debate: &Debate) {
    output.push_str(r#"<section id="compare" class="panel compare"><div class="panel-head"><h2>Compare the approaches</h2><fieldset class="tabs"><legend class="sr">Show</legend>"#);
    for (index, view) in debate.views.iter().enumerate() {
        write!(
            output,
            r#"<label><input type="radio" name="view" value="{}"{}><span>{}</span></label>"#,
            esc(&view.key),
            if index == 0 { " checked" } else { "" },
            esc(&view.label)
        )
        .unwrap();
    }
    output.push_str("</fieldset></div>");
    for view in &debate.views {
        write!(output, r#"<p class="view-note v-{}">{}</p>"#, esc(&view.key), esc(&view.note)).unwrap();
    }
    output.push_str(r#"<table><thead><tr><th scope="col">Approach</th>"#);
    for view in &debate.views {
        for column in &view.columns {
            write!(output, r#"<th scope="col" class="v-{}">{}</th>"#, esc(&view.key), esc(&column.label)).unwrap();
        }
    }
    output.push_str(r#"<th scope="col" class="stand">Where people stand</th></tr></thead><tbody>"#);
    for approach in &debate.approaches {
        output.push_str(r#"<tr><th scope="row"><div class="who">"#);
        badge(output, approach);
        write!(
            output,
            r##"<div><a href="#a-{}">{}</a><small>{}</small></div></div></th>"##,
            esc(&approach.key),
            esc(&approach.name),
            esc(&approach.by)
        )
        .unwrap();
        for view in &debate.views {
            for column in &view.columns {
                write!(
                    output,
                    r#"<td class="v-{}" data-label="{}">{}</td>"#,
                    esc(&view.key),
                    esc(&column.label),
                    esc(approach.cells.get(&column.key).map(String::as_str).unwrap_or(""))
                )
                .unwrap();
            }
        }
        output.push_str(r#"<td class="stand" data-label="Where people stand">"#);
        stance_bar(output, approach);
        output.push_str("</td></tr>");
    }
    output.push_str("</tbody></table></section>");
}

fn points(output: &mut String, class: &str, heading: &str, items: &[DebatePoint], sources: &Sources) {
    write!(output, r#"<div class="points {class}"><h2>{heading}</h2><ul>"#).unwrap();
    for item in items {
        write!(output, "<li><p>{}</p>", esc(&item.point)).unwrap();
        for quote in &item.quotes {
            let url = sources.get(quote.source_id.as_str()).map(|source| source.url.as_str()).unwrap_or("");
            write!(
                output,
                r#"<blockquote>“{}” <a href="{}" rel="noopener">{}&nbsp;↗</a></blockquote>"#,
                esc(&quote.quote),
                esc(url),
                esc(&quote.by)
            )
            .unwrap();
        }
        output.push_str("</li>");
    }
    output.push_str("</ul></div>");
}

fn card(output: &mut String, approach: &Approach, position: &Position, sources: &Sources) {
    let url = sources.get(position.source_id.as_str()).map(|source| source.url.as_str()).unwrap_or("");
    write!(
        output,
        r#"<article class="card" id="{}"><header><i class="dot {}{}"></i><div><h4>{}</h4><p>{}{}</p></div></header><blockquote>“{}”</blockquote><p class="gist">{}</p>"#,
        esc(&card_id(approach, position)),
        position.stance.css(),
        author_class(position),
        esc(&position.name),
        position.stance.label(),
        if position.is_author { " · author" } else { "" },
        esc(&position.quote),
        esc(&position.summary)
    )
    .unwrap();
    if let Some(note) = &position.judgement {
        write!(output, r#"<details><summary>How this was read</summary><p>{}</p></details>"#, esc(note)).unwrap();
    }
    write!(
        output,
        r#"<a class="source" href="{}" rel="noopener">{} ↗</a></article>"#,
        esc(url),
        esc(&day(&position.date))
    )
    .unwrap();
}

fn people(output: &mut String, debate: &Debate, sources: &Sources) {
    output.push_str(r#"<section id="people"><h2 class="section-title">In their own words</h2><p class="section-lead">One entry per person and approach. The heading above each quote is this site's reading; the quote and the linked post are what counts.</p>"#);
    for approach in &debate.approaches {
        write!(output, r#"<section class="approach" id="a-{}"><div class="approach-head"><div class="who">"#, esc(&approach.key)).unwrap();
        badge(output, approach);
        write!(
            output,
            r#"<h3>{}</h3></div><p>{}</p><p class="links">"#,
            esc(&approach.name),
            esc(&approach.summary)
        )
        .unwrap();
        for link in &approach.links {
            write!(output, r#"<a href="{}" rel="noopener">{}&nbsp;↗</a>"#, esc(&link.url), esc(&link.label)).unwrap();
        }
        output.push_str(r#"</p></div><div class="cards">"#);
        if approach.positions.is_empty() {
            output.push_str(r#"<p class="none">No sourced statement found yet.</p>"#);
        }
        for position in ordered(approach) {
            card(output, approach, position, sources);
        }
        output.push_str("</div></section>");
    }
    output.push_str("</section>");
}

fn step_run(output: &mut String, step: &Step, all: &[Step], debate: &Debate) {
    match step.runs {
        Runs::Chain => {
            output.push_str(r#"<div class="run chain" role="img" aria-label="The node runs 15 hashes, one after the other">"#);
            for number in 1..=15 {
                write!(output, r#"<i style="--n:{number}">{number}</i>"#).unwrap();
            }
            output.push_str("</div>");
        }
        Runs::Doubling => {
            output.push_str(r#"<div class="run doubling" role="img" aria-label="The value doubles with every pair of opcodes">"#);
            for power in 0..8 {
                let size = 1 << power;
                write!(output, r#"<i style="--h:{}"><b>{size}</b></i>"#, f64::from(size) / 128.0).unwrap();
            }
            output.push_str("</div>");
        }
        Runs::Summary => {
            output.push_str(r#"<ul class="run summary">"#);
            for other in all.iter().filter(|other| other.runs == Runs::Chain) {
                if let Some(approach) = debate.approaches.iter().find(|approach| approach.key == other.approach) {
                    output.push_str("<li>");
                    badge(output, approach);
                    write!(output, "<b>{}</b><span>{}</span></li>", esc(&approach.name), esc(&other.stop)).unwrap();
                }
            }
            output.push_str("</ul>");
        }
    }
}

fn walkthrough(output: &mut String, debate: &Debate, walk: &Walkthrough) {
    let count = walk.steps.len();
    write!(
        output,
        r#"<section id="walkthrough" class="walk"><p class="kicker">Step by step</p><h2 class="section-title">{}</h2><p class="section-lead">{}</p><div class="stepper" hidden><ol>"#,
        esc(&walk.title),
        esc(&walk.lead)
    )
    .unwrap();
    for (index, step) in walk.steps.iter().enumerate() {
        write!(
            output,
            r#"<li><button type="button" data-step="{index}" aria-label="Step {}: {}"><b>{}</b><span>{}</span></button></li>"#,
            index + 1,
            esc(&step.tag),
            index + 1,
            esc(&step.tag)
        )
        .unwrap();
    }
    output.push_str(r#"</ol></div><div class="steps" aria-live="polite">"#);
    for (index, step) in walk.steps.iter().enumerate() {
        write!(
            output,
            r#"<article class="step panel"><div class="step-text"><p class="kicker">Step {} of {count} · {}</p><h3>{}</h3><p>{}</p></div><div class="stage">"#,
            index + 1,
            esc(&step.tag),
            esc(&step.title),
            esc(&step.text)
        )
        .unwrap();
        if !step.written.is_empty() {
            output.push_str(r#"<h4>Written in the block</h4><div class="written">"#);
            for part in &step.written {
                write!(output, "<code>{}</code>", esc(part)).unwrap();
            }
            output.push_str("</div>");
        }
        write!(
            output,
            "<h4>{}</h4>",
            match step.runs {
                Runs::Chain => "Run by every node: 15 hashes",
                Runs::Doubling => "Bytes on the stack after each pair",
                Runs::Summary => "What stops a script that asks for too much",
            }
        )
        .unwrap();
        step_run(output, step, &walk.steps, debate);
        if step.runs != Runs::Summary {
            write!(output, r#"<p class="stop"><b>What stops it</b>{}</p>"#, esc(&step.stop)).unwrap();
        }
        output.push_str("</div></article>");
    }
    write!(
        output,
        r#"</div><div class="step-nav" hidden><button type="button" data-move="-1">← Back</button><button type="button" data-move="1">Next →</button></div><p class="fine">{}</p></section>"#,
        esc(&walk.note)
    )
    .unwrap();
}

fn method(output: &mut String, site: &Site, debate: &Debate) {
    let compiled = &debate.compiled;
    write!(
        output,
        r#"<section id="method" class="method"><div><h2>Background</h2><p>{}</p></div><div><h2>How this was compiled</h2><p>Written by a model ({}) from public posts on Delving Bitcoin, the bitcoindev list and GitHub, on {}. "#,
        esc(&debate.background),
        esc(&compiled.by),
        esc(&day(&compiled.date))
    )
    .unwrap();
    match &compiled.reviewed_by {
        Some(name) => write!(output, "Reviewed by {}. ", esc(name)).unwrap(),
        None => output.push_str("<strong>Not yet reviewed by a person.</strong> "),
    }
    match &compiled.quotes_checked_at {
        Some(date) => write!(output, "A script compared every quote with its linked post on {}. ", esc(&day(date))).unwrap(),
        None => output.push_str("The quotes have not yet been compared with the linked posts. "),
    }
    output.push_str("Writing, reviewing or testing a proposal does not count as a position; only the person's own public words do. This is not a poll, and people who have not spoken are not counted either way.</p>");
    if let Some(url) = &site.config.repo_url {
        write!(
            output,
            r#"<p>Is your position wrong, out of date or missing? <a href="{0}/issues" rel="noopener">Open an issue</a> with a link to your own words, or <a href="{0}/blob/main/src/data/debates/{1}.json" rel="noopener">see the data</a>.</p>"#,
            esc(url),
            esc(&debate.slug)
        )
        .unwrap();
    }
    if !debate.gaps.is_empty() {
        output.push_str("<h3>Known gaps</h3><ul>");
        for gap in &debate.gaps {
            write!(output, "<li>{}</li>", esc(gap)).unwrap();
        }
        output.push_str("</ul>");
    }
    output.push_str("</div></section>");
}

/// Renders the page for a location `root` below the site root.
pub fn render(site: &Site, debate: &Debate, root: &str) -> String {
    let config = &site.config;
    let sources = source_map(&debate.sources);
    let people_count = debate
        .approaches
        .iter()
        .flat_map(|approach| &approach.positions)
        .map(|position| position.id.as_str())
        .collect::<HashSet<_>>()
        .len();
    let mut body = String::new();
    write!(
        body,
        r#"<div class="hero"><div class="intro"><p class="kicker">Debate · updated {}</p><h1>{}</h1><p class="lead">{}</p><p class="disclosure">Run by {}, {}. GSR is one of the approaches compared here.</p>"#,
        esc(&day(&debate.compiled.date)),
        esc(&debate.title),
        esc(&debate.question),
        esc(&config.operator_name),
        esc(&config.operator_role)
    )
    .unwrap();
    if let Some(stage) = &debate.stage {
        write!(
            body,
            r#"<p class="stage-note"><b>{}</b> {}</p>"#,
            esc(&format!("{} so far.", plural(people_count, "person", "people"))),
            esc(stage)
        )
        .unwrap();
    }
    body.push_str("</div>");
    overview(&mut body, debate);
    body.push_str("</div>");
    compare(&mut body, debate);
    body.push_str(r#"<section id="points" class="two">"#);
    points(&mut body, "settled", "Settled, so far", &debate.settled, &sources);
    points(&mut body, "open", "Still open", &debate.open, &sources);
    body.push_str("</section>");
    people(&mut body, debate, &sources);
    if let Some(walk) = &debate.walkthrough {
        walkthrough(&mut body, debate, walk);
    }
    method(&mut body, site, debate);

    let mut hidden_views = String::new();
    for view in &debate.views {
        write!(
            hidden_views,
            r#".compare:has(input[value="{0}"]:not(:checked)) .v-{0}{{display:none}}"#,
            esc(&view.key)
        )
        .unwrap();
    }
    format!(
        r##"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><meta name="color-scheme" content="dark"><meta name="description" content="{question}"><title>{title}</title><link rel="stylesheet" href="{root}assets/debate.css"><style>{hidden_views}</style><script src="{root}assets/debate.js" defer></script></head><body><header class="top"><a class="brand" href="#top">Script upgrade</a><nav aria-label="On this page"><a href="#compare">Compare</a><a href="#points">Open questions</a><a href="#people">People</a><a href="#walkthrough">Step by step</a><a href="#method">Method</a></nav></header><main id="top">{body}</main><footer><p>Run by {operator}, {role}. Compiled by a model from public posts.</p></footer></body></html>"##,
        question = esc(&debate.question),
        title = esc(&debate.title),
        operator = esc(&config.operator_name),
        role = esc(&config.operator_role),
    )
}
