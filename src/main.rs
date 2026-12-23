use std::{collections::HashMap, env, fs, path::Path, process::ExitCode, sync::Arc};

use axum::{
    Router,
    extract::State,
    http::{StatusCode, Uri, header},
    response::{IntoResponse, Redirect, Response},
};
use bip_consensus::{
    render::{Page, pages},
    site::Site,
};

type Pages = Arc<HashMap<String, Page>>;

const USAGE: &str = "usage:\n  bip-consensus                 serve the site on 127.0.0.1:$PORT (default 3000)\n  bip-consensus export <dir>    write the site as static files";

#[tokio::main]
async fn main() -> ExitCode {
    let site = match Site::load() {
        Ok(site) => site,
        Err(error) => {
            eprintln!("checked-in data is invalid:\n{error}");
            return ExitCode::FAILURE;
        }
    };
    let rendered = pages(&site);
    let arguments: Vec<String> = env::args().skip(1).collect();
    match arguments.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] => serve(rendered).await,
        ["export", directory] => match export(&rendered, Path::new(directory)) {
            Ok(()) => {
                println!("Wrote {} files to {directory}", rendered.len() + 1);
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("export failed: {error}");
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("{USAGE}");
            ExitCode::FAILURE
        }
    }
}

/// Writes every page below `directory`, replacing what an earlier export left.
fn export(rendered: &[Page], directory: &Path) -> std::io::Result<()> {
    if directory.join("index.html").exists() || directory.join(".nojekyll").exists() {
        fs::remove_dir_all(directory)?;
    } else if directory.exists() && fs::read_dir(directory)?.next().is_some() {
        return Err(std::io::Error::other(format!(
            "{} is not empty and is not an earlier export",
            directory.display()
        )));
    }
    for page in rendered {
        let target = directory.join(&page.path);
        fs::create_dir_all(target.parent().expect("page paths are files"))?;
        fs::write(target, &page.body)?;
    }
    // GitHub Pages must serve the files as they are, without a Jekyll build.
    fs::write(directory.join(".nojekyll"), "")
}

async fn serve(rendered: Vec<Page>) -> ExitCode {
    let pages: Pages = Arc::new(rendered.into_iter().map(|page| (page.path.clone(), page)).collect());
    let app = Router::new().fallback(page).with_state(pages);
    let port = env::var("PORT").unwrap_or_else(|_| "3000".to_string());
    let address = format!("127.0.0.1:{port}");
    let listener = match tokio::net::TcpListener::bind(&address).await {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("could not listen on {address}: {error}");
            return ExitCode::FAILURE;
        }
    };
    println!("BIP Consensus Explorer: http://{address}");
    match axum::serve(listener, app).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("server failed: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Serves the rendered pages the way a static host would.
async fn page(State(pages): State<Pages>, uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let key = if path.is_empty() || path.ends_with('/') {
        format!("{path}index.html")
    } else {
        path.to_string()
    };
    if let Some(page) = pages.get(&key) {
        return ([(header::CONTENT_TYPE, page.content_type)], page.body.clone()).into_response();
    }
    if pages.contains_key(&format!("{path}/index.html")) {
        return Redirect::permanent(&format!("/{path}/")).into_response();
    }
    let body = pages.get("404.html").map(|page| page.body.clone()).unwrap_or_default();
    (StatusCode::NOT_FOUND, [(header::CONTENT_TYPE, "text/html; charset=utf-8")], body).into_response()
}
