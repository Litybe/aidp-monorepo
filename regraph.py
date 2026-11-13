"""Rebuilds the graphify graph of D:\AIDP\src\aidp from code (AST only, cached), allowing it to shrink."""
import json, os
from pathlib import Path
os.chdir(r'D:\AIDP\src\aidp')
from graphify.detect import detect
from graphify.paths import out_path
from graphify.watch import _read_build_excludes, _read_build_gitignore
from graphify.extract import collect_files, extract
from graphify.build import build_from_json
from graphify.cluster import cluster
from graphify.export import to_json
result = detect(Path('.'), extra_excludes=_read_build_excludes(out_path()), gitignore=_read_build_gitignore(out_path()))
files = []
for f in result['files'].get('code', []):
    files.extend(collect_files(Path(f)) if Path(f).is_dir() else [Path(f)])
ast = extract(files, cache_root=Path('.'), root=Path('.'))
graph = build_from_json({'nodes': ast['nodes'], 'edges': ast['edges'], 'hyperedges': []}, root='.', directed=False)
communities = cluster(graph)
to_json(graph, communities, 'graphify-out/graph.json', force=True)
print(f'graph: {graph.number_of_nodes()} nodes, {graph.number_of_edges()} edges, {len(files)} files')
