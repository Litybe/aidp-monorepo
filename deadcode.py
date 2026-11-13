"""Delete the items rustc reports as never used, from `cargo check --message-format short` on stdin.

Handles `constant|static|function|associated function|struct|enum|type alias X is never used`
(one item per warning, and the `associated items A and B are never used` form). Each item
is deleted from its first line through its closing brace or semicolon, with its docs and
attributes. Prints what it removed; anything else is left for a human.
"""
import os
import re
import sys
from collections import defaultdict

sys.path.insert(0, r'D:\AIDP')
from rustedit import item_end

ROOT = os.environ.get('AIDP_EDIT_ROOT', r'D:\AIDP\src\aidp')
WARNING = re.compile(r'^(?P<file>crates\\[^:]+):(?P<line>\d+):\d+: warning: (?P<what>.*?) (is|are) never used')
NAME = re.compile(r'`([A-Za-z0-9_]+)`')

targets = defaultdict(set)
for line in sys.stdin:
    match = WARNING.match(line.strip())
    if not match or ('tests' in match.group('file').split('\\') and '--tests' not in sys.argv):
        continue
    what = match.group('what')
    if not re.match(r'(constant|static|function|associated function|associated items|associated constant|struct|enum|type alias|method)', what):
        continue
    for name in NAME.findall(what):
        targets[match.group('file')].add((int(match.group('line')), name))

for relative, items in targets.items():
    path = f'{ROOT}\\{relative}'
    text = open(path, encoding='utf-8').read()
    lines = text.split('\n')
    offsets = [0]
    for line in lines:
        offsets.append(offsets[-1] + len(line) + 1)
    spans = []
    for line_number, name in items:
        index = line_number - 1
        while index < len(lines) and not re.search(r'\b' + re.escape(name) + r'\b', lines[index]):
            index += 1
        if index >= len(lines):
            print(f'NOT FOUND {relative}: {name}')
            continue
        start = offsets[index]
        while index > 0 and lines[index - 1].strip().startswith(('///', '#[')):
            index -= 1
        spans.append((offsets[index], item_end(text, start), name))
    for begin, end, name in sorted(spans, reverse=True):
        text = text[:begin] + text[end:]
        print(f'removed {relative}: {name}')
    open(path, 'w', encoding='utf-8', newline='').write(text)
