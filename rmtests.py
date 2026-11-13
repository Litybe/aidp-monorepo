"""Remove every test fn of FILE whose text matches one of the regexes: rmtests.py FILE regex..."""
import re
import sys
sys.path.insert(0, r'D:\AIDP')
from rustedit import item_end

path, patterns = sys.argv[1], [re.compile(p) for p in sys.argv[2:]]
text = open(path, encoding='utf-8').read()
removed = []
pos = 0
while True:
    match = re.compile(r'^([ \t]*)#\[(test|tokio::test)[^\n]*\]\n', re.M).search(text, pos)
    if not match:
        break
    start = match.start()
    fn = re.compile(r'^[ \t]*(pub )?(async )?fn ([a-z0-9_]+)', re.M).search(text, match.end())
    end = item_end(text, fn.start())
    body = text[start:end]
    if any(p.search(body) for p in patterns):
        while start > 0:
            previous = text.rfind('\n', 0, start - 1) + 1
            line = text[previous:start].strip()
            if line.startswith('///') or line.startswith('#['):
                start = previous
            else:
                break
        removed.append(fn.group(3))
        text = text[:start] + text[end:]
        pos = start
    else:
        pos = end
open(path, 'w', encoding='utf-8', newline='').write(text)
print(f'{path}: removed {len(removed)} tests: {", ".join(removed)}')
