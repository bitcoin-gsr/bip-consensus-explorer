use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BipIndexEntry {
    pub number: u32,
    pub file: Option<String>,
    pub title: String,
    pub layer: String,
    pub owner: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub status: String,
    pub github_url: Option<String>,
    pub raw_url: Option<String>,
    pub importance_score: u8,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BipIndexData {
    pub generated_at: Option<String>,
    pub source: String,
    pub bips: Vec<BipIndexEntry>,
}

/// Who runs the site and where corrections go.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SiteConfig {
    pub name: String,
    pub operator_name: String,
    pub operator_role: String,
    pub operator_url: String,
    /// Public repository holding the data, once there is one.
    pub repo_url: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Stance {
    For,
    Conditional,
    Research,
    AgainstPart,
    Against,
}

impl Stance {
    pub const ALL: [Stance; 5] = [
        Stance::For,
        Stance::Conditional,
        Stance::Research,
        Stance::AgainstPart,
        Stance::Against,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Stance::For => "For",
            Stance::Conditional => "Conditional",
            Stance::Research => "Wants more research",
            Stance::AgainstPart => "Against a part",
            Stance::Against => "Against the whole",
        }
    }

    pub fn css(self) -> &'static str {
        match self {
            Stance::For => "for",
            Stance::Conditional => "conditional",
            Stance::Research => "research",
            Stance::AgainstPart => "against-part",
            Stance::Against => "against",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    None,
    Early,
    Partial,
    Substantial,
    Complete,
}

impl Level {
    pub fn label(self) -> &'static str {
        match self {
            Level::None => "None found",
            Level::Early => "Early",
            Level::Partial => "Partial",
            Level::Substantial => "Substantial",
            Level::Complete => "Complete",
        }
    }

    /// Filled steps out of four.
    pub fn steps(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    Low,
    Medium,
    High,
}

impl Confidence {
    pub fn label(self) -> &'static str {
        match self {
            Confidence::Low => "low confidence",
            Confidence::Medium => "medium confidence",
            Confidence::High => "high confidence",
        }
    }
}

pub const DIMENSIONS: [(&str, &str); 6] = [
    ("specification", "Specification"),
    ("implementation", "Implementation"),
    ("testing", "Testing and measurement"),
    ("review", "Independent review"),
    ("positions", "Stated positions"),
    ("activation", "Activation path"),
];

pub const GROUPS: [(&str, &str); 4] = [
    ("gsr", "GSR"),
    ("alternative", "Other routes to expressive Script"),
    ("opcode", "Single-purpose opcodes"),
    ("other", "Other consensus proposals"),
];

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Source {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub url: String,
    pub author: Option<String>,
    pub date: Option<String>,
    pub summary: String,
    #[serde(default)]
    pub verified_manually: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Status {
    pub specification: String,
    pub implementation: String,
    pub test_networks: String,
    pub mainnet: String,
    pub source_ids: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Evidence {
    pub dimension: String,
    pub level: Level,
    pub confidence: Confidence,
    pub finding: String,
    pub source_ids: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Position {
    pub id: String,
    pub name: String,
    pub handle: Option<String>,
    pub stance: Stance,
    pub summary: String,
    pub quote: String,
    pub source_id: String,
    pub date: String,
    pub judgement: Option<String>,
    #[serde(default)]
    pub is_author: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Point {
    pub point: String,
    #[serde(default)]
    pub quote: Option<String>,
    #[serde(default)]
    pub by: Option<String>,
    #[serde(default)]
    pub source_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Argument {
    pub title: String,
    pub summary: String,
    pub source_ids: Vec<String>,
    #[serde(default)]
    pub position_ids: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Arguments {
    #[serde(rename = "for")]
    pub pro: Vec<Argument>,
    pub against: Vec<Argument>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Development {
    pub date: String,
    pub title: String,
    pub summary: String,
    pub source_id: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Compiled {
    pub by: String,
    pub date: String,
    pub reviewed_by: Option<String>,
    pub quotes_checked_at: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Brief {
    pub slug: String,
    pub bip: Option<u32>,
    pub title: String,
    pub group: String,
    pub authors: Vec<String>,
    pub spec_url: Option<String>,
    pub summary: String,
    pub technical_summary: String,
    pub status: Status,
    pub evidence: Vec<Evidence>,
    pub positions: Vec<Position>,
    pub settled: Vec<Point>,
    pub open: Vec<Point>,
    pub arguments: Arguments,
    pub developments: Vec<Development>,
    pub sources: Vec<Source>,
    pub gaps: Vec<String>,
    pub compiled: Compiled,
}

impl Brief {
    /// Site path of the brief's page, relative to the site root.
    pub fn path(&self) -> String {
        match self.bip {
            Some(number) => format!("bips/{number}/"),
            None => format!("proposals/{}/", self.slug),
        }
    }

    pub fn short_name(&self) -> String {
        match self.bip {
            Some(number) => format!("BIP {number}"),
            None => "Draft".to_string(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Column {
    pub key: String,
    pub label: String,
}

/// One way to look at the comparison table: a named group of columns.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct View {
    pub key: String,
    pub label: String,
    pub note: String,
    pub columns: Vec<Column>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Link {
    pub label: String,
    pub url: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Approach {
    pub key: String,
    pub name: String,
    pub by: String,
    pub summary: String,
    /// One cell per column key, over all views.
    pub cells: std::collections::BTreeMap<String, String>,
    pub links: Vec<Link>,
    /// One entry per person: their latest position on this approach.
    pub positions: Vec<Position>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Quote {
    pub quote: String,
    pub by: String,
    pub source_id: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DebatePoint {
    pub point: String,
    pub quotes: Vec<Quote>,
}

/// What the node's side of a walkthrough step shows.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Runs {
    Chain,
    Doubling,
    Summary,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Step {
    pub tag: String,
    pub title: String,
    /// Key of the approach the step belongs to, or empty.
    pub approach: String,
    pub text: String,
    pub written: Vec<String>,
    pub runs: Runs,
    pub stop: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Walkthrough {
    pub title: String,
    pub lead: String,
    pub note: String,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Debate {
    pub slug: String,
    pub title: String,
    pub question: String,
    /// How finished the page is, shown at the top.
    pub stage: Option<String>,
    pub background: String,
    pub views: Vec<View>,
    pub approaches: Vec<Approach>,
    pub settled: Vec<DebatePoint>,
    pub open: Vec<DebatePoint>,
    pub walkthrough: Option<Walkthrough>,
    pub sources: Vec<Source>,
    pub gaps: Vec<String>,
    pub compiled: Compiled,
}
