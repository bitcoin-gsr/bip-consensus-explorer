//! Installs a research candidate after the deterministic checks pass.
//! The research itself follows research/GUIDE.md.

use std::{env, fs, path::PathBuf, process::ExitCode};

use bip_consensus::{model::Brief, research::validate_brief};

const USAGE: &str = "usage:\n  generate_research check --input <candidate.json>\n  generate_research install --input <candidate.json>";

fn main() -> ExitCode {
    match run() {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<String, String> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [action, flag, input] = arguments.as_slice() else {
        return Err(USAGE.to_string());
    };
    if flag != "--input" {
        return Err(USAGE.to_string());
    }
    let input = PathBuf::from(input);
    let payload = fs::read_to_string(&input).map_err(|e| format!("could not read {}: {e}", input.display()))?;
    let brief: Brief = serde_json::from_str(&payload).map_err(|e| format!("{} does not match the schema: {e}", input.display()))?;
    validate_brief(&brief).map_err(|errors| errors.join("\n"))?;
    match action.as_str() {
        "check" => Ok(format!("{} is valid", input.display())),
        "install" => {
            let output = PathBuf::from("src/data/research").join(format!("{}.json", brief.slug));
            let text = serde_json::to_string_pretty(&brief).map_err(|e| e.to_string())?;
            fs::write(&output, format!("{text}\n")).map_err(|e| e.to_string())?;
            Ok(format!("Installed {}", output.display()))
        }
        _ => Err(USAGE.to_string()),
    }
}
