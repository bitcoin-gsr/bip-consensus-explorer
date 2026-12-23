#!/usr/bin/env python3
"""Check every quote in the research data against the page it links to.

Usage:
    scripts/check_quotes.py [--stamp] [--refresh] FILE.json [FILE.json ...]

A quote passes when, after whitespace and markup are normalised, it is a
contiguous substring of the linked post and is at most 25 words long.
Fetched pages are cached under target/quote-cache. With --stamp, a file
whose quotes all pass gets compiled.quotesCheckedAt set to today.

Sources that a script cannot read without signing in (x.com) are reported
as MANUAL: a person or the compiling session has to read the post in a
browser and set "verifiedManually" on the source to the date it was read.

Only the Python standard library, curl and (optionally) gh are used.
"""

import datetime
import email
import email.policy
import hashlib
import html
import json
import pathlib
import re
import shutil
import subprocess
import sys

CACHE = pathlib.Path("target/quote-cache")
MAX_WORDS = 25


def run(args):
    result = subprocess.run(args, capture_output=True, timeout=90)
    if result.returncode != 0:
        raise RuntimeError(result.stderr.decode("utf-8", "replace").strip()[:300])
    return result.stdout.decode("utf-8", "replace")


def curl(url):
    return run(["curl", "-sS", "-L", "--fail", "-m", "60", "-A", "quote-checker", url])


def github_api(path):
    if shutil.which("gh"):
        try:
            return json.loads(run(["gh", "api", path]))
        except RuntimeError:
            pass
    return json.loads(curl("https://api.github.com/" + path))


def strip_html(text):
    text = re.sub(r"(?is)<(script|style)\b.*?</\1>", " ", text)
    text = re.sub(r"(?s)<[^>]+>", " ", text)
    return html.unescape(text)


def fetch_delving(url):
    match = re.search(r"delvingbitcoin\.org/t/(?:[^/]+/)?(\d+)(?:/(\d+))?", url)
    if not match:
        raise RuntimeError("not a Delving topic URL")
    topic, post = match.group(1), match.group(2) or "1"
    return curl(f"https://delvingbitcoin.org/raw/{topic}/{post}")


def fetch_github(url):
    match = re.match(
        r"https://github\.com/([^/]+)/([^/]+)/(pull|issues|blob|commit|releases/tag|discussions)/([^#?]+)(?:#(.*))?",
        url,
    )
    if not match:
        return strip_html(curl(url))
    owner, repo, kind, rest, fragment = match.groups()
    base = f"repos/{owner}/{repo}"
    fragment = fragment or ""
    if kind == "blob":
        return curl(f"https://raw.githubusercontent.com/{owner}/{repo}/{rest}")
    if kind == "commit":
        return github_api(f"{base}/commits/{rest}")["commit"]["message"]
    if kind == "releases/tag":
        return github_api(f"{base}/releases/tags/{rest}").get("body") or ""
    if kind in ("pull", "issues"):
        number = rest.split("/")[0]
        if fragment.startswith("issuecomment-"):
            return github_api(f"{base}/issues/comments/{fragment.split('-')[1]}")["body"]
        if fragment.startswith("discussion_r"):
            return github_api(f"{base}/pulls/comments/{fragment[len('discussion_r'):]}")["body"]
        if fragment.startswith("pullrequestreview-"):
            return github_api(f"{base}/pulls/{number}/reviews/{fragment.split('-')[1]}")["body"]
        issue = github_api(f"{base}/issues/{number}")
        return (issue.get("title") or "") + "\n" + (issue.get("body") or "")
    return strip_html(curl(url))


def fetch_gnusha(url):
    raw = curl(url.rstrip("/") + "/raw")
    message = email.message_from_string(raw, policy=email.policy.default)
    body = message.get_body(preferencelist=("plain", "html"))
    text = body.get_content() if body else raw
    return strip_html(text) if body and body.get_content_type() == "text/html" else text


def fetch(url):
    host = re.sub(r"^https://([^/]+).*$", r"\1", url)
    if host in ("x.com", "twitter.com"):
        return None
    if host == "delvingbitcoin.org":
        return fetch_delving(url)
    if host == "github.com":
        return fetch_github(url)
    if host == "raw.githubusercontent.com":
        return curl(url)
    if host == "gnusha.org":
        return fetch_gnusha(url)
    return strip_html(curl(url))


def cached_fetch(url, refresh):
    CACHE.mkdir(parents=True, exist_ok=True)
    path = CACHE / (hashlib.sha256(url.encode()).hexdigest()[:24] + ".txt")
    if path.exists() and not refresh:
        return path.read_text()
    text = fetch(url)
    if text is not None:
        path.write_text(text)
    return text


def normalise(text):
    text = html.unescape(text)
    for old, new in (("\u2018", "'"), ("\u2019", "'"), ("\u201c", '"'), ("\u201d", '"'), ("\u00a0", " ")):
        text = text.replace(old, new)
    text = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", text)  # markdown links keep their text
    text = re.sub(r"(?m)^\s*>+\s?", "", text)  # quote markers at line starts
    text = re.sub(r"[*_`]", "", text)
    return re.sub(r"\s+", " ", text).strip()


def quotes_in(data):
    """Yield (label, quote, source id) for every quote in a brief or debate."""
    for position in data.get("positions", []):
        yield f"position {position.get('id')}", position.get("quote"), position.get("sourceId")
    for approach in data.get("approaches", []):
        for position in approach.get("positions", []):
            yield f"{approach.get('key')}: {position.get('id')}", position.get("quote"), position.get("sourceId")
    for key in ("settled", "open"):
        for index, item in enumerate(data.get(key, [])):
            for quote in item.get("quotes", [item] if item.get("quote") else []):
                yield f"{key}[{index}]", quote.get("quote"), quote.get("sourceId")


def check_file(path, stamp, refresh):
    data = json.loads(path.read_text())
    sources = {source["id"]: source for source in data.get("sources", [])}
    failures = manual = passed = 0
    for label, quote, source_id in quotes_in(data):
        source = sources.get(source_id)
        if not quote or not source:
            print(f"FAIL   {path.name}: {label}: missing quote or unknown source {source_id!r}")
            failures += 1
            continue
        words = len(quote.split())
        if words > MAX_WORDS:
            print(f"FAIL   {path.name}: {label}: quote has {words} words (limit {MAX_WORDS})")
            failures += 1
            continue
        try:
            page = cached_fetch(source["url"], refresh)
        except Exception as error:  # noqa: BLE001 - report and continue
            print(f"FAIL   {path.name}: {label}: could not fetch {source['url']}: {error}")
            failures += 1
            continue
        if page is None:
            if source.get("verifiedManually"):
                print(f"MANUAL {path.name}: {label}: read by hand on {source['verifiedManually']}")
                manual += 1
            else:
                print(f"FAIL   {path.name}: {label}: {source['url']} needs a manual check")
                failures += 1
            continue
        if normalise(quote) in normalise(page):
            passed += 1
        else:
            print(f"FAIL   {path.name}: {label}: quote not found at {source['url']}\n         {quote!r}")
            failures += 1
    print(f"{path.name}: {passed} checked by script, {manual} by hand, {failures} failed")
    if stamp and failures == 0:
        data.setdefault("compiled", {})["quotesCheckedAt"] = datetime.date.today().isoformat()
        path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n")
    return failures


def main():
    arguments = sys.argv[1:]
    stamp = "--stamp" in arguments
    refresh = "--refresh" in arguments
    files = [pathlib.Path(a) for a in arguments if not a.startswith("--")]
    if not files:
        print(__doc__)
        return 2
    failures = sum(check_file(path, stamp, refresh) for path in files)
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
