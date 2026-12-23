use crate::model::BipIndexEntry;

const GITHUB_ROOT: &str = "https://github.com/bitcoin/bips/blob/master";
const RAW_ROOT: &str = "https://raw.githubusercontent.com/bitcoin/bips/master";

pub fn parse_bip_table(input: &str) -> Result<Vec<BipIndexEntry>, String> {
    let table = input
        .find("{|")
        .map(|start| &input[start..])
        .ok_or_else(|| "BIP table not found".to_string())?;

    let mut bips: Vec<_> = table.split("|-").skip(1).filter_map(parse_row).collect();

    bips.sort_by_key(|bip| (std::cmp::Reverse(bip.importance_score), bip.number));
    Ok(bips)
}

pub fn score_bip(layer: &str, kind: &str, status: &str) -> u8 {
    let layer = layer.to_lowercase();
    let kind = kind.to_lowercase();
    let status = status.to_lowercase();
    let mut score: i16 = 12;

    score += if layer.contains("consensus") && layer.contains("hard fork") {
        65
    } else if layer.contains("consensus") && layer.contains("soft fork") {
        62
    } else if layer.contains("consensus") {
        55
    } else if layer.contains("peer services") {
        32
    } else if layer.contains("api") || layer.contains("rpc") {
        28
    } else if layer.contains("applications") {
        20
    } else if layer.is_empty() {
        8
    } else {
        0
    };

    score += if kind.contains("specification") {
        11
    } else if kind.contains("standard") {
        8
    } else if kind.contains("informational") {
        5
    } else if kind.contains("process") {
        3
    } else {
        0
    };

    score += if status.contains("draft") {
        17
    } else if status.contains("complete") {
        15
    } else if status.contains("deployed") {
        10
    } else if status.contains("allocated") {
        6
    } else if status.contains("closed") {
        -18
    } else {
        0
    };

    score.clamp(0, 100) as u8
}

fn parse_row(row: &str) -> Option<BipIndexEntry> {
    let row = row.trim().trim_end_matches("|}").trim();
    if row.is_empty() || row.starts_with('!') {
        return None;
    }

    let row = strip_row_style(row);
    let raw_cells = split_cells(row);
    let cells: Vec<_> = raw_cells.iter().map(|cell| clean_cell(cell)).collect();
    if cells.len() < 6 {
        return None;
    }

    let (number, file) = parse_number(&raw_cells[0])?;
    let layer = cells[1].clone();
    let title = cells[2].clone();
    let owner = cells[3].clone();
    let kind = cells[4].clone();
    let status = cells[5].clone();
    let github_url = file.as_ref().map(|file| format!("{GITHUB_ROOT}/{file}"));
    let raw_url = file.as_ref().map(|file| format!("{RAW_ROOT}/{file}"));
    let importance_score = score_bip(&layer, &kind, &status);

    Some(BipIndexEntry {
        number,
        file,
        title,
        layer,
        owner,
        kind,
        status,
        github_url,
        raw_url,
        importance_score,
    })
}

fn strip_row_style(row: &str) -> &str {
    let row = row.trim();
    if let Some(rest) = row.strip_prefix("style=\"")
        && let Some(end) = rest.find('"')
    {
        return rest[end + 1..].trim().trim_start_matches('|').trim();
    }
    row.trim_start_matches('|').trim()
}

fn split_cells(row: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut current = String::new();
    let mut chars = row.chars().peekable();
    let mut in_link = false;

    while let Some(ch) = chars.next() {
        if ch == '[' && chars.peek() == Some(&'[') {
            in_link = true;
            current.push(ch);
            continue;
        }
        if ch == ']' && chars.peek() == Some(&']') {
            in_link = false;
            current.push(ch);
            continue;
        }
        if ch == '|' && !in_link {
            if !current.trim().is_empty() || !cells.is_empty() {
                cells.push(current.trim().to_string());
            }
            current.clear();
        } else {
            current.push(ch);
        }
    }
    cells.push(current.trim().to_string());
    cells
}

fn clean_cell(cell: &str) -> String {
    let mut result = cell.trim().to_string();
    while let Some(start) = result.find("[[") {
        let Some(relative_end) = result[start + 2..].find("]]") else {
            break;
        };
        let end = start + 2 + relative_end;
        let link = &result[start + 2..end];
        let label = link.rsplit('|').next().unwrap_or(link).to_string();
        result.replace_range(start..end + 2, &label);
    }
    result.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn parse_number(cell: &str) -> Option<(u32, Option<String>)> {
    let cell = cell.trim();
    if let Some(inner) = cell
        .strip_prefix("[[")
        .and_then(|value| value.strip_suffix("]]"))
    {
        let (file, number) = inner.split_once('|')?;
        return Some((number.trim().parse().ok()?, Some(file.trim().to_string())));
    }
    Some((cell.parse().ok()?, None))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = r#"Intro
{| class="wikitable sortable"
!Number !Layer !Title !Owner !Type !Status
|- style="background-color: #ffcfcf" | [[bip-0001.mediawiki|1]] | | BIP Purpose and Guidelines | Amir Taaki | Process | Closed
|- style="background-color: #cfffcf" | [[bip-0034.mediawiki|34]] | Consensus (soft fork) | Block v2, Height in Coinbase | Gavin Andresen | Specification | Deployed
|- | 40 | API/RPC | Stratum wire protocol | Marek Palatinus | Standard | BIP number allocated
|- style="background-color: #ffffcf" | [[bip-0347.mediawiki|347]] | Consensus (soft fork) | OP_CAT in Tapscript | Ethan Heilman, Armin Sabouri | Specification | Complete
|}
"#;

    #[test]
    fn parses_linked_plain_and_empty_layer_rows() {
        let bips = parse_bip_table(FIXTURE).unwrap();
        assert_eq!(bips.len(), 4);
        let bip1 = bips.iter().find(|bip| bip.number == 1).unwrap();
        assert_eq!(bip1.layer, "");
        assert_eq!(bip1.file.as_deref(), Some("bip-0001.mediawiki"));
        let bip40 = bips.iter().find(|bip| bip.number == 40).unwrap();
        assert_eq!(bip40.github_url, None);
        assert_eq!(bip40.layer, "API/RPC");
    }

    #[test]
    fn ranks_consensus_changes_above_closed_process_bips() {
        let bips = parse_bip_table(FIXTURE).unwrap();
        assert_eq!(bips[0].number, 347);
        let closed = bips.iter().position(|bip| bip.number == 1).unwrap();
        let allocated = bips.iter().position(|bip| bip.number == 40).unwrap();
        assert!(closed > allocated);
    }

    #[test]
    fn score_is_metadata_priority_not_consensus_support() {
        assert!(score_bip("Consensus (soft fork)", "Specification", "Draft") > 85);
        assert!(score_bip("Applications", "Informational", "Closed") < 30);
    }
}
