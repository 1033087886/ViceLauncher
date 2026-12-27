"""Writes Languages/en.json: every text the launcher shows, grouped by the file it comes from.

Run it from the repository after the texts changed: python scripts/strings.py
"""

import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SOURCES = ["rust/crates/vicelauncher/src/ui", "rust/crates/vl-services/src"]
TOKEN = re.compile(r'//[^\n]*|/\*.*?\*/|r(?:#"(.*?)"#|"[^"]*")|"((?:[^"\\]|\\.)*)"|\'(?:[^\'\\]|\\.)\'', re.S)
# Self checks, font names, and answers for programs instead of players.
SKIPPED = {"selftest", "fonts", "mcp", "debug_log"}
# Text for developers, and calls that take a name instead of a text.
NOT_SHOWN = re.compile(
    r'(expect|panic!|assert\w*!|unreachable!|env|var|var_os|set|header|get|join|id|starts_with|ends_with'
    r'|contains|contains_ci|strip_prefix|strip_suffix|split_once|find|arg|args|Command::new)\(\s*$'
)


def unescape(text):
    text = re.sub(r"\\\r?\n\s*", "", text)
    text = re.sub(r"\\u\{([0-9a-fA-F]+)\}", lambda m: chr(int(m[1], 16)), text)
    for code, char in (("\\n", "\n"), ("\\r", "\r"), ("\\t", "\t"), ('\\"', '"'), ("\\\\", "\\")):
        text = text.replace(code, char)
    return text


def shown(text):
    if not re.search(r"[A-Za-z]{2}", text) or re.match(r"https?://|SOFTWARE|SYSTEM|HK", text):
        return False
    if re.search(r"[\\<>|=]|\.(exe|dll|json|rs|svg|png|zip)$", text):
        return False
    if " " in text.strip():
        return bool(re.search(r"[A-Za-z]{3}", re.sub(r"\{.*?\}", "", text)))
    return bool(re.fullmatch(r"[A-Z][a-z]+[.…!?:]?|[A-Z]{4,}", text))


def texts(source):
    source = re.split(r"#\[cfg\(test\)\]\s*mod ", source)[0]
    for match in TOKEN.finditer(source):
        raw = match[1] if match[1] is not None else match[2]
        if raw is None or NOT_SHOWN.search(source[max(0, match.start() - 40) : match.start()]):
            continue
        text = raw if match[1] is not None else unescape(raw)
        if shown(text):
            yield text


def main():
    groups, seen = {}, set()
    for folder in SOURCES:
        for path in sorted((ROOT / folder).rglob("*.rs")):
            if path.stem in SKIPPED:
                continue
            found = {t: t for t in texts(path.read_text(encoding="utf-8")) if t not in seen}
            seen.update(found)
            if found:
                groups[path.relative_to(ROOT / folder).with_suffix("").as_posix()] = found
    out = ROOT / "Languages" / "en.json"
    out.parent.mkdir(exist_ok=True)
    out.write_text(json.dumps(groups, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(seen)} texts in {len(groups)} groups")


if __name__ == "__main__":
    main()
