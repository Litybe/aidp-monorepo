import json,sys,urllib.request
k=sys.argv[1]
tok=open('D:/AIDP/gateway/ui-token.txt',encoding='utf-8').read().strip()
req=urllib.request.Request(f'http://127.0.0.1:3001/api/tickets/{k}/cost/detail',headers={'Authorization':'Bearer '+tok})
try:
    raw=urllib.request.urlopen(req,timeout=20).read().decode()
except Exception as e:
    print('ERR',e); sys.exit(0)
open(f'{sys.argv[2]}','w',encoding='utf-8').write(raw)
d=json.loads(raw)
print(json.dumps(d,ensure_ascii=False)[:1500])
