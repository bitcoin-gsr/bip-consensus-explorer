//! The data embedded in the binary: BIP index, briefs, debates, site config.

use std::collections::HashSet;

use crate::{
    model::{BipIndexData, Brief, Debate, SiteConfig},
    research::{validate_brief, validate_debate},
};

const INDEX_JSON: &str = include_str!("data/generated/bips.json");
const SITE_JSON: &str = include_str!("data/site.json");
const RESEARCH_FILES: &[&str] = include!(concat!(env!("OUT_DIR"), "/research_files.rs"));
const DEBATE_FILES: &[&str] = include!(concat!(env!("OUT_DIR"), "/debate_files.rs"));

pub struct Site {
    pub config: SiteConfig,
    pub index: BipIndexData,
    pub briefs: Vec<Brief>,
    pub debates: Vec<Debate>,
}

impl Site {
    pub fn load() -> Result<Self, String> {
        let config = serde_json::from_str(SITE_JSON).map_err(|e| format!("site.json: {e}"))?;
        let index = serde_json::from_str(INDEX_JSON).map_err(|e| format!("bips.json: {e}"))?;
        let briefs = RESEARCH_FILES
            .iter()
            .map(|payload| serde_json::from_str::<Brief>(payload).map_err(|e| format!("brief: {e}")))
            .collect::<Result<Vec<_>, _>>()?;
        let debates = DEBATE_FILES
            .iter()
            .map(|payload| serde_json::from_str::<Debate>(payload).map_err(|e| format!("debate: {e}")))
            .collect::<Result<Vec<_>, _>>()?;
        Self::from_parts(config, index, briefs, debates)
    }

    pub fn from_parts(
        config: SiteConfig,
        index: BipIndexData,
        mut briefs: Vec<Brief>,
        debates: Vec<Debate>,
    ) -> Result<Self, String> {
        let mut errors = Vec::new();
        let mut slugs = HashSet::new();
        for brief in &briefs {
            if !slugs.insert(brief.slug.clone()) {
                errors.push(format!("duplicate brief {}", brief.slug));
            }
            if let Err(found) = validate_brief(brief) {
                errors.extend(found.into_iter().map(|e| format!("{}: {e}", brief.slug)));
            }
        }
        for debate in &debates {
            if let Err(found) = validate_debate(debate) {
                errors.extend(found.into_iter().map(|e| format!("{}: {e}", debate.slug)));
            }
            for approach in &debate.approaches {
                for slug in approach.briefs.iter().chain(&approach.related) {
                    if !slugs.contains(slug) {
                        errors.push(format!("{}: approach {:?} names unknown brief {slug}", debate.slug, approach.name));
                    }
                }
            }
        }
        if !errors.is_empty() {
            return Err(errors.join("\n"));
        }
        briefs.sort_by_key(|brief| (brief.bip.unwrap_or(u32::MAX), brief.slug.clone()));
        Ok(Self { config, index, briefs, debates })
    }

    pub fn brief(&self, slug: &str) -> Option<&Brief> {
        self.briefs.iter().find(|brief| brief.slug == slug)
    }

    pub fn brief_for_bip(&self, number: u32) -> Option<&Brief> {
        self.briefs.iter().find(|brief| brief.bip == Some(number))
    }
}
