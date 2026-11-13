"""Remove Rust items (fn, struct, enum, impl, const, match arm...) from a file.

Usage: python rmitem.py FILE 'signature regex' ['signature regex' ...]
Each regex must match the first line of one item (searched with re.M, first match).
The item's leading `///` docs and `#[...]` attributes go with it. The end is the brace
that closes the first `{` after the signature (strings, chars and comments skipped), or
the first `;` at depth 0 when the item has no body. A trailing `,` is removed too.
"""
import re
import sys


def skip_literal(text, i):
    """Index just past the literal or comment starting at i, or i when there is none."""
    if text.startswith('//', i):
        return text.index('\n', i) if '\n' in text[i:] else len(text)
    if text.startswith('/*', i):
        return text.index('*/', i) + 2
    raw = re.match(r'b?r(#*)"', text[i:])
    if raw:
        closing = '"' + raw.group(1)
        return text.index(closing, i + raw.end()) + len(closing)
    if text[i] == '"' or text.startswith('b"', i):
        j = i + (2 if text[i] == 'b' else 1)
        while text[j] != '"':
            j += 2 if text[j] == '\\' else 1
        return j + 1
    char = re.match(r"'(\\.|[^\\'])'", text[i:])
    if char:
        return i + char.end()
    return i


def item_end(text, start):
    i, depth = start, 0
    while i < len(text):
        nxt = skip_literal(text, i)
        if nxt != i:
            i = nxt
            continue
        c = text[i]
        if c in '{([':
            depth += 1
        elif c in '})]':
            depth -= 1
            if depth == 0 and c == '}':
                end = i + 1
                break
        elif c == ';' and depth == 0:
            end = i + 1
            break
        i += 1
    else:
        raise ValueError('no end found')
    rest = re.match(r'[ \t]*,?[ \t]*\n?', text[end:])
    return end + rest.end()


def remove(text, signature):
    match = re.search(signature, text, re.M)
    if not match:
        return text, False
    line_start = text.rfind('\n', 0, match.start()) + 1
    start = line_start
    while True:
        previous = text.rfind('\n', 0, start - 1) + 1
        line = text[previous:start].strip()
        if start > 0 and (line.startswith('///') or line.startswith('#[')):
            start = previous
        else:
            break
    end = item_end(text, match.start())
    return text[:start] + text[end:], True


path, signatures = sys.argv[1], sys.argv[2:]
source = open(path, encoding='utf-8').read()
for signature in signatures:
    source, found = remove(source, signature)
    print(f"{'removed  ' if found else 'NOT FOUND'} {signature}")
open(path, 'w', encoding='utf-8', newline='').write(source)
