import json,sys,datetime,os
k=sys.argv[1]; B=os.path.dirname(os.path.abspath(__file__))
out=open(f'{B}/s{k[3:]}.json',encoding='utf-8',errors='replace').read()
d=json.loads(out[out.index('{'):])
print('now',datetime.datetime.utcnow().strftime('%H:%M:%S'),'current',d.get('current'),'status',d.get('status'))
st=d.get('def',{}).get('steps',[])
for s in d.get('def',{}).get('steps',[]): pass
for n,s in d.get('def',{}).get('entries',{}).items(): pass
for n,s in (d.get('steps') or {}).items() if isinstance(d.get('steps'),dict) else []: pass
for n,s in d.get('def',{}).get('steps',{}).items() if isinstance(d.get('def',{}).get('steps'),dict) else []: pass
for n,s in d.get('steps',{}).items() if isinstance(d.get('steps'),dict) else []: print(' ',n,s.get('status'),s.get('start_utc') or s.get('started_at'),s.get('end_utc') or s.get('finished_at'))
