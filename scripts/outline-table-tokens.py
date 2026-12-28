#!/usr/bin/env python3
"""Count the tokens of three outline spellings of the repository's table fixtures (ledger #5397).

Run with tiktoken installed: python3 -I scripts/outline-table-tokens.py [encoding]
(default o200k_base). Prints each spelling, then a count per fixture and spelling."""
import json
import re
import sys

import tiktoken

FIXTURES = [
    ("fruit (assets/example/table.json)", "assets/example/table.json"),
    ("contact edges (assets/example/scene.json)", "assets/example/scene.json"),
]


def table(node):
    if isinstance(node, dict):
        if node.get("kind") == "table":
            return node
        values = node.values()
    elif isinstance(node, list):
        values = node
    else:
        return None
    for v in values:
        found = table(v)
        if found:
            return found
    return None


BARE = re.compile(r"^[^\s\"|=]+$")


def value(text):
    if BARE.match(text):
        return text
    return '"' + text.replace("\\", "\\\\").replace('"', '\\"') + '"'


def props(p):
    return " ".join(f"{k}={value(v)}" for k, v in p.items())


def cell(text):
    if text and "|" not in text and not text.startswith('"') and not re.match(r"^[a-z][a-z0-9-]*=", text) \
            and text == text.strip():
        return text
    return '"' + text.replace("\\", "\\\\").replace('"', '\\"') + '"'


def long_form(t):
    lines = [f"table {props(t['properties'])}"]
    for row in t["children"]:
        lines.append(f"  group {props(row['properties'])}")
        for c in row["children"]:
            lines.append(f"    text {props(c['properties'])}")
    return "\n".join(lines) + "\n"


def pipe_form(t):
    lines = [f"table {props(t['properties'])}"]
    for row in t["children"]:
        cells = " | ".join(cell(c["properties"]["content"]) for c in row["children"])
        rest = props(row["properties"])
        lines.append(f"  | {cells} |" + (f" {rest}" if rest else ""))
    return "\n".join(lines) + "\n"


def word_form(t):
    lines = [f"table {props(t['properties'])}"]
    for row in t["children"]:
        cells = " ".join(value(c["properties"]["content"]) for c in row["children"])
        rest = props(row["properties"])
        lines.append(f"  row {rest} : {cells}")
    return "\n".join(lines) + "\n"


def main():
    name = sys.argv[1] if len(sys.argv) > 1 else "o200k_base"
    enc = tiktoken.get_encoding(name)
    print(f"tokenizer: tiktoken {tiktoken.__version__}, {name}\n")
    rows = []
    for label, path in FIXTURES:
        t = table(json.load(open(path)))
        spellings = [("A long", long_form(t)), ("B pipe row", pipe_form(t)), ("C row word", word_form(t))]
        for s, text in spellings:
            print(f"--- {label}, {s}\n{text}")
        rows.append((label, [(s, len(enc.encode(text)), len(text)) for s, text in spellings]))
    print("| Table | Spelling | Tokens | Bytes |")
    print("|---|---|---|---|")
    for label, counts in rows:
        for s, n, b in counts:
            print(f"| {label} | {s} | {n} | {b} |")


main()
