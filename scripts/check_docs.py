#!/usr/bin/env python3
"""Offline checks for local Markdown links and the static site's HTML references."""

from html.parser import HTMLParser
from pathlib import Path
import re
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]


class Page(HTMLParser):
    def __init__(self, path):
        super().__init__()
        self.path = path
        self.ids = set()
        self.links = []
        self.feed(path.read_text())
        self.close()

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if anchor := attrs.get("id"):
            if anchor in self.ids:
                raise SystemExit(f"{self.path} contains duplicate id {anchor}")
            self.ids.add(anchor)
        if tag == "img" and "alt" not in attrs:
            raise SystemExit(f"{self.path} missing image alt at line {self.getpos()[0]}")
        for key in ("href", "src", "poster"):
            if attrs.get(key):
                self.links.append(attrs[key])
        for key in ("aria-labelledby", "aria-describedby", "aria-controls"):
            self.links.extend("#" + anchor for anchor in attrs.get(key, "").split())


def check():
    anchors = {}
    links = {}
    for path in (ROOT / "pages").glob("*.html"):
        page = Page(path)
        anchors[path] = page.ids
        links[path] = page.links
    for path in [*ROOT.glob("*.md"), *(ROOT / "docs").rglob("*.md")]:
        text = path.read_text()
        headings = re.findall(r"^#+ (.+)$", text, re.M)
        anchors[path] = {re.sub(r"[^\w -]", "", h.lower()).replace(" ", "-") for h in headings}
        links[path] = re.findall(r"\]\(([^\s)]+)\)", text)
    count = 0
    for path, urls in links.items():
        for url in urls:
            link = urlsplit(url)
            if link.scheme or link.netloc:
                continue
            target = (path.parent / unquote(link.path)).resolve() if link.path else path
            if target == ROOT / "pages":
                target /= "index.html"
            if (not target.is_relative_to(ROOT) or not target.exists()
                    or (link.fragment and unquote(link.fragment) not in anchors.get(target, set()))):
                raise SystemExit(f"{path.relative_to(ROOT)} has a broken local reference to {url}")
            count += 1
    print(f"Checked {count} local references in {len(links)} documents")


if __name__ == "__main__":
    check()
