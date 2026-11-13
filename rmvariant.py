"""Remove top-level enum variants (with their doc comments) from a Rust file: rmvariant.py FILE Name..."""
import re, sys
path, names = sys.argv[1], sys.argv[2:]
text = open(path, encoding='utf-8').read()
for name in names:
    pattern = re.compile(r'((?:^[ \t]*(?:///|#\[)[^\n]*\n)*)^([ \t]*)' + re.escape(name) + r'\b[^\n]*\{\n.*?^\2\},?\n', re.S | re.M)
    text, count = pattern.subn('', text, count=1)
    if count == 0:
        pattern = re.compile(r'((?:^[ \t]*(?:///|#\[)[^\n]*\n)*)^[ \t]*' + re.escape(name) + r'\b[^\n{]*,\n', re.M)
        text, count = pattern.subn('', text, count=1)
    print(f'{name}: {"removed" if count else "NOT FOUND"}')
open(path, 'w', encoding='utf-8', newline='').write(text)
