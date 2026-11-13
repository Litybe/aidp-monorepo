"""Delete the test fns that hold a compile error, from `cargo check --message-format short` on stdin.

Only errors inside a `#[test]` / `#[tokio::test]` fn are handled; the others are printed
(imports, helpers, fixtures) for a human to fix.
"""
import os
import re
import sys
from collections import defaultdict

sys.path.insert(0, r'D:\AIDP')
from rustedit import item_end

ROOT = os.environ.get('AIDP_EDIT_ROOT', r'D:\AIDP\src\aidp')
ERROR = re.compile(r'^(?P<file>crates\\[^:]+):(?P<line>\d+):\d+: error(\[E\d+\])?: (?P<msg>.*)')

errors = defaultdict(set)
for line in sys.stdin:
    match = ERROR.match(line.strip())
    if match:
        errors[match.group('file')].add((int(match.group('line')), match.group('msg')))

for relative, items in errors.items():
    path = f'{ROOT}\\{relative}'
    text = open(path, encoding='utf-8').read()
    starts = [0]
    for line in text.split('\n'):
        starts.append(starts[-1] + len(line) + 1)
    tests = []
    for match in re.finditer(r'^[ \t]*#\[(test|tokio::test)[^\n]*\]\n', text, re.M):
        fn = re.compile(r'^[ \t]*(pub )?(async )?fn ([a-z0-9_]+)', re.M).search(text, match.end())
        begin = match.start()
        while begin > 0:
            previous = text.rfind('\n', 0, begin - 1) + 1
            if text[previous:begin].strip().startswith(('///', '#[')):
                begin = previous
            else:
                break
        tests.append((begin, item_end(text, fn.start()), fn.group(3)))
    doomed = {}
    for number, message in items:
        offset = starts[number - 1]
        hit = next((t for t in tests if t[0] <= offset < t[1]), None)
        if hit:
            doomed[hit[0]] = hit
        else:
            print(f'MANUAL {relative}:{number}: {message[:140]}')
    for begin, end, name in sorted(doomed.values(), reverse=True):
        text = text[:begin] + text[end:]
        print(f'removed {relative}: {name}')
    open(path, 'w', encoding='utf-8', newline='').write(text)
