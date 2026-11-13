"""Remove match arms whose first line matches a regex: rmarm.py FILE regex [regex ...].

An arm runs from its pattern line to the end of its body: the closing `}` of a block body,
or the first `,` at depth 0 of an expression body. Leading `//` comments go with it.
"""
import re
import sys

sys.path.insert(0, r'D:\AIDP')
from rustedit import skip_literal


def arm_end(text, start):
    arrow = text.index('=>', start) + 2
    i = arrow
    while text[i] in ' \t\n':
        i += 1
    depth = 0
    block = text[i] == '{'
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
            if block and depth == 0:
                i += 1
                break
            if depth < 0:
                break
        elif c == ',' and depth == 0 and not block:
            i += 1
            break
        i += 1
    rest = re.match(r'[ \t]*,?[ \t]*\n?', text[i:])
    return i + rest.end()


path, patterns = sys.argv[1], sys.argv[2:]
text = open(path, encoding='utf-8').read()
total = 0
for pattern in patterns:
    regex = re.compile(pattern, re.M)
    while True:
        match = regex.search(text)
        if not match:
            break
        start = text.rfind('\n', 0, match.start()) + 1
        while start > 0:
            previous = text.rfind('\n', 0, start - 1) + 1
            if text[previous:start].strip().startswith('//'):
                start = previous
            else:
                break
        text = text[:start] + text[arm_end(text, match.start()):]
        total += 1
open(path, 'w', encoding='utf-8', newline='').write(text)
print(f'{path}: removed {total} arms')
