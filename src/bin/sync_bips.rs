use std::{fs, process::Command};

use bip_consensus::{model::BipIndexData, parser::parse_bip_table};

const SOURCE: &str = "https://raw.githubusercontent.com/bitcoin/bips/master/README.mediawiki";
const OUTPUT: &str = "src/data/generated/bips.json";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let response = Command::new("curl")
        .args(["--fail", "--location", "--silent", "--show-error", SOURCE])
        .output()?;
    if !response.status.success() {
        return Err(format!("curl failed with status {}", response.status).into());
    }

    let readme = String::from_utf8(response.stdout)?;
    let bips = parse_bip_table(&readme)?;
    if !bips.iter().any(|bip| bip.number == 347) {
        return Err("BIP 347 was not found in the parsed index".into());
    }

    let generated_at = Command::new("date")
        .args(["-u", "+%Y-%m-%dT%H:%M:%SZ"])
        .output()?;
    let generated_at = String::from_utf8(generated_at.stdout)?.trim().to_string();
    let data = BipIndexData {
        generated_at: Some(generated_at),
        source: SOURCE.to_string(),
        bips,
    };

    fs::write(
        OUTPUT,
        format!("{}\n", serde_json::to_string_pretty(&data)?),
    )?;
    println!("Synced {} BIPs to {OUTPUT}", data.bips.len());
    Ok(())
}
