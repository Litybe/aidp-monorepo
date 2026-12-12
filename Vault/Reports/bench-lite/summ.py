import json,sys
k=sys.argv[1]; B='D:/AIDP/Vault/Reports/bench-lite'
t=open(f'{B}/s{k[3:]}.json',encoding='utf-8',errors='replace').read(); d=json.loads(t[t.index('{'):])
for n,e in d['steps'].items():
  if n in ('test','merge_review','fix','review_fix','ci','test_comment'):
    o=e.get('outputs') or {}
    o={a:b for a,b in o.items() if not isinstance(b,(list,dict)) or a in ('ko','known_on_main','failed_ids')}
    print(n,e.get('status'),e.get('iteration'),e.get('start_utc') or e.get('started_at'),e.get('end_utc') or e.get('finished_at'),json.dumps(o,ensure_ascii=False)[:250])
