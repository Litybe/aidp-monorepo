import json,datetime
d=json.load(open('D:/AIDP/Vault/Reports/bench-lite/s_GH-947.json',encoding='utf-8'))
print(datetime.datetime.utcnow().strftime('%H:%M:%S'),'current',d['current'],'status',d['status'],'pr',(d.get('pr') or {}).get('number'))
for k,v in d['steps'].items():
    if v.get('status') not in (None,'pending'):
        print(' ',k,v.get('status'),v.get('iteration'),(v.get('started_at') or '')[11:19],(v.get('finished_at') or '')[11:19],'R=',v.get('reason'),'D=',str(v.get('detail') or '')[:200])
