import json,subprocess,sys,itertools
class FC:
    def __init__(s):
        s.p=subprocess.Popen(['/Users/hhh/.local/share/figcraft-cli/figcraft-cli','mcp','--attach','7979','--timeout','600'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1)
        s.n=itertools.count(1)
        s.rpc('initialize',{'protocolVersion':'2025-06-18','capabilities':{},'clientInfo':{'name':'lead','version':'1'}})
        s.p.stdin.write(json.dumps({'jsonrpc':'2.0','method':'notifications/initialized'})+'\n');s.p.stdin.flush()
    def rpc(s,m,params):
        i=next(s.n);s.p.stdin.write(json.dumps({'jsonrpc':'2.0','id':i,'method':m,'params':params})+'\n');s.p.stdin.flush()
        while True:
            l=s.p.stdout.readline()
            if not l: raise SystemExit('closed')
            o=json.loads(l)
            if o.get('id')==i: return o
    def tool(s,name,args):
        o=s.rpc('tools/call',{'name':name,'arguments':args})
        if 'error' in o: raise RuntimeError(o['error'])
        c=o['result'];txt=''.join(x.get('text','') for x in c.get('content',[]))
        if c.get('isError'): raise RuntimeError(txt[:2000])
        try: return json.loads(txt)
        except: return txt
if __name__=='__main__':
    f=FC();t=f.rpc('tools/list',{})
    for x in t['result']['tools']: print(x['name'],'-',x.get('description','')[:150].replace('\n',' '))
