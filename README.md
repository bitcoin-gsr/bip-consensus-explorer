# BIP Consensus Explorer

A small Rust site that shows where named people stand on changes to Bitcoin's consensus rules, in their own words, with a link to every quote. Its main page is planned to be one question: should Bitcoin Script be upgraded, and how? That page is being written; until it lands, this repository holds the code and an index of consensus-layer BIPs, without research content.

Run by Julian Moik, who co-authors BIP 440 and BIP 441 (GSR) with Rusty Russell. GSR is one of the approaches the site compares.

## Run

```sh
cargo run                                  # http://localhost:3000, or set PORT
cargo run -- export <dir>                  # the same pages as static files
```

## Check

```sh
cargo test
cargo clippy --all-targets -- -D warnings
scripts/check_quotes.py <file.json>        # compares quotes with the linked posts
```

## Data

`research/GUIDE.md` has the rules and the schema. In short: a position needs the person's own public words, an exact quote of at most 25 words and a link to the single post. Authorship, review or taking part in a thread is not a position. There are no scores, percentages or forecasts.

`cargo run --bin sync_bips` refreshes the BIP index.

If your position is recorded wrongly or has changed, open an issue with a link to your own words.
