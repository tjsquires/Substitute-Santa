"""Hearken's prepare step (Cargo.toml's `prepare`): before a release, writes
README.html from README.md, the copy of the readme that ships in the download
(without the system requirements). GitHub shows README.md itself. Handles only
what README.md uses: headings, paragraphs, bullet lists, code blocks, `code`,
*emphasis*, **bold** and links.
Links to files that don't ship point at the repo on GitHub instead."""

import html
import re
import sys
from pathlib import Path

REPO = "https://github.com/tjsquires/Substitute-Santa/blob/main/"
# Files a release ships beside the readme (Cargo.toml's include).
SHIPPED = {"LICENSE.md", "THIRD-PARTY-NOTICES.txt", "OpenAL-Soft-LICENSE.txt"}


def inline(text):
    parts = re.split(r"(`[^`]+`)", text)
    out = []
    for part in parts:
        if part.startswith("`") and part.endswith("`") and len(part) > 1:
            out.append("<code>" + html.escape(part[1:-1]) + "</code>")
            continue
        part = html.escape(part, quote=False)

        def link(m):
            href = m.group(2)
            if not re.match(r"[a-z]+:", href) and href not in SHIPPED:
                href = REPO + href
            return '<a href="%s">%s</a>' % (html.escape(href), m.group(1))

        part = re.sub(r"\[([^\]]+)\]\(([^)]+)\)", link, part)
        part = re.sub(r"\*\*([^*]+)\*\*", r"<strong>\1</strong>", part)
        part = re.sub(r"\*([^*]+)\*", r"<em>\1</em>", part)
        out.append(part)
    return "".join(out)


# Sections GitHub shows but the download leaves out: whoever has the
# download already got the game running.
SKIP = {"System requirements"}


def convert(md):
    body, para, items, code = [], [], [], None
    skipping = False
    title = "Substitute Santa"

    def flush():
        if para:
            body.append("<p>" + inline(" ".join(para)) + "</p>")
            para.clear()
        if items:
            body.append("<ul>\n" + "\n".join("<li>" + inline(i) + "</li>" for i in items) + "\n</ul>")
            items.clear()

    for line in md.splitlines():
        if code is None and (m := re.match(r"(#{1,2}) (.*)", line)):
            skipping = m.group(2) in SKIP
        if skipping:
            continue
        if code is not None:
            if line.startswith("```"):
                body.append("<pre><code>" + html.escape("\n".join(code)) + "</code></pre>")
                code = None
            else:
                code.append(line)
            continue
        if line.startswith("```"):
            flush()
            code = []
        elif m := re.match(r"(#{1,6}) (.*)", line):
            flush()
            level = len(m.group(1))
            if level == 1:
                title = m.group(2)
            body.append("<h%d>%s</h%d>" % (level, inline(m.group(2)), level))
        elif line.startswith("- "):
            if para:
                flush()
            items.append(line[2:])
        elif not line.strip():
            flush()
        elif items:
            items[-1] += " " + line.strip()
        else:
            para.append(line.strip())
    flush()
    return (
        '<!DOCTYPE html>\n<html lang="en">\n<head>\n<meta charset="utf-8">\n'
        '<meta name="viewport" content="width=device-width, initial-scale=1">\n'
        "<title>%s</title>\n"
        "<style>body{font-family:system-ui,sans-serif;max-width:46em;margin:2em auto;"
        "padding:0 1em;line-height:1.5}code,pre{font-family:ui-monospace,monospace}"
        "pre{background:#f3f3f3;padding:.75em;overflow-x:auto}</style>\n"
        "</head>\n<body>\n<main>\n%s\n</main>\n</body>\n</html>\n"
    ) % (html.escape(title), "\n".join(body))


if __name__ == "__main__":
    if sys.argv[-1] == "release":
        Path("README.html").write_text(convert(Path("README.md").read_text(encoding="utf-8")), encoding="utf-8")
        print("Wrote README.html from README.md.")
