#!/usr/bin/env python3
"""Verify every intra-book `#fragment` link points at an anchor that exists.

`mdbook-linkcheck2` validates files and not fragments. It is explicit about
this, logging "fragment resolution isn't implemented" once per link, but the
message only appears at warn level so nothing surfaces in a normal build. The
result is that a link to a renamed heading renders as a working link that lands
at the top of the page, and a reader following it cannot tell they were sent
somewhere else.

Reads the built HTML rather than the Markdown source, because the anchor ids
are literally present in the output. Deriving them from the source would mean
reimplementing mdbook's heading-to-id slugification and matching it exactly,
which is a second thing to keep in step.

Usage: check-fragments.py [book-html-dir]
"""

import os
import re
import sys
from pathlib import Path

# mdbook renders the whole book a second time into one page. Its links are
# duplicates of links already checked, so counting them would inflate the
# total and report every failure twice.
DUPLICATE_PAGES = {"print.html"}

# Rustdoc is built separately and copied in afterwards, so it is absent while
# the book builds. `book.toml` excludes the same prefix from linkcheck2.
EXTERNAL_PREFIXES = ("http://", "https://", "mailto:", "/rakata/api/")

# mdbook renders a self-link beside every heading, pointing at that heading's
# own id. They cannot be broken and there are more of them than authored links,
# so counting them would report a number that looks like coverage and is not.
HEADER_SELF_LINK = re.compile(r'<a class="header" href="#[^"]+"', re.I)

HREF = re.compile(r'<a\s[^>]*?href="([^"]+)"', re.I)
ANCHOR_ID = re.compile(r'\sid="([^"]+)"', re.I)
ANCHOR_NAME = re.compile(r'<a\s[^>]*?name="([^"]+)"', re.I)


def load_pages(root: Path) -> dict[str, set[str]]:
    """Maps each page's book-relative path to the anchor ids it defines."""
    pages = {}
    for path in root.rglob("*.html"):
        rel = path.relative_to(root).as_posix()
        if rel in DUPLICATE_PAGES:
            continue
        text = path.read_text(encoding="utf-8", errors="replace")
        pages[rel] = set(ANCHOR_ID.findall(text)) | set(ANCHOR_NAME.findall(text))
    return pages


def main() -> int:
    root = Path(sys.argv[1] if len(sys.argv) > 1 else "docs/book/html")
    if not root.is_dir():
        print(f"{root} is not a directory; run `mdbook build` first", file=sys.stderr)
        return 2

    pages = load_pages(root)
    examined = 0
    failures = []

    for rel, _ in sorted(pages.items()):
        text = HEADER_SELF_LINK.sub("<a", (root / rel).read_text(encoding="utf-8", errors="replace"))
        for href in HREF.findall(text):
            if href.startswith(EXTERNAL_PREFIXES) or "#" not in href:
                continue
            target, _, fragment = href.partition("#")
            if not fragment:
                continue
            if target:
                page = os.path.normpath(os.path.join(os.path.dirname(rel), target))
            else:
                page = rel
            examined += 1
            if page not in pages:
                failures.append(f"{rel} -> {page}#{fragment} (no such page)")
            elif fragment not in pages[page]:
                failures.append(f"{rel} -> {page} has no anchor #{fragment}")

    print(f"checked {examined} intra-book fragment links across {len(pages)} pages")

    # A check that examined nothing passes for the wrong reason. The book has
    # hundreds of these, so zero means the HTML was not where we looked.
    if examined == 0:
        print("examined no fragment links, so this proved nothing", file=sys.stderr)
        return 2

    for failure in failures:
        print(f"  broken: {failure}", file=sys.stderr)
    if failures:
        print(f"{len(failures)} broken fragment link(s)", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
