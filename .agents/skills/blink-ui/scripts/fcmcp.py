"""Tiny MCP client for a headless FigCraft. FC_HEADLESS is the only folder it may write to."""
import json,subprocess,sys,itertools,os
from pathlib import Path
CLI=os.environ.get('FIGCRAFT_CLI',str(Path.home()/'.local/share/figcraft-cli/figcraft-cli'))
DESIGN=str(Path(__file__).resolve().parents[4]/'design/device-ui')
class FC:
    def __init__(s):
        out=os.environ['FC_HEADLESS']   # never attach to the owner's open window
        args=['mcp','--headless','--automation-write-root',out,'--automation-read-root',DESIGN]
        s.p=subprocess.Popen([CLI]+args,stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1)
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
