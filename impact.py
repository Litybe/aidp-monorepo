"""Impact of deleting files, from the graphify graph of D:\\AIDP\\src\\aidp.

Usage: python impact.py <regex> [<regex> ...] [--keep <regex> ...]
Doomed set = nodes whose source_file matches a regex (and no --keep regex).
Prints every file outside the set that has a calls / imports_from / references /
implements / method / inherits edge to a doomed node, with the line and the symbol.
"""
import json
import re
import sys
from collections import defaultdict
from pathlib import Path

GRAPH = Path(r"D:\AIDP\src\aidp\graphify-out\graph.json")
RELATIONS = {"calls", "imports_from", "references", "implements", "method", "inherits", "indirect_call"}

args = sys.argv[1:]
keep = []
if "--keep" in args:
    index = args.index("--keep")
    args, keep = args[:index], args[index + 1:]
doomed_patterns = [re.compile(a) for a in args]
keep_patterns = [re.compile(a) for a in keep]

graph = json.loads(GRAPH.read_text(encoding="utf-8"))
nodes = {n["id"]: n for n in graph["nodes"]}


def source(node_id):
    return (nodes.get(node_id) or {}).get("source_file", "").replace("\\", "/")


def is_doomed(path):
    return any(p.search(path) for p in doomed_patterns) and not any(p.search(path) for p in keep_patterns)


doomed_files = sorted({source(i) for i in nodes if source(i) and is_doomed(source(i))})
sites = defaultdict(set)
for edge in graph["links"]:
    if edge.get("relation") not in RELATIONS:
        continue
    src, dst = edge["source"], edge["target"]
    for here, there in ((src, dst), (dst, src)):
        here_file, there_file = source(here), source(there)
        if there_file and is_doomed(there_file) and here_file and not is_doomed(here_file):
            where = edge.get("source_file", here_file).replace("\\", "/")
            if is_doomed(where):
                where = here_file
            label = nodes[there]["label"]
            sites[where].add(f"{edge.get('source_location', '?')} {edge['relation']} {label} ({Path(there_file).name})")

print(f"doomed files: {len(doomed_files)}")
for path in doomed_files:
    print(f"  - {path}")
print(f"\nimpacted files: {len(sites)}")
for path in sorted(sites):
    entries = sorted(sites[path], key=lambda s: int(re.sub(r"\D", "", s.split()[0]) or 0))
    print(f"\n{path}  ({len(entries)})")
    for entry in entries[:12]:
        print(f"    {entry}")
    if len(entries) > 12:
        print(f"    ... +{len(entries) - 12}")
