import sys, base64, json
sys.path.insert(0, '/Volumes/Builds/tmp/fc')
from fcmcp import FC
O = '/Volumes/Builds/tmp/fc/out/motion/'
f = FC()
doc = f.tool('open_file', {'path': '/Volumes/Builds/tmp/fc/out/concept.figcraft'})['document']['id']
f.tool('run_command', {'command': 'page.select', 'document': doc, 'params': {'id': 6}})
def shot(ids, path):
    s = f.rpc('tools/call', {'name': 'screenshot', 'arguments': {'document': doc, 'ids': ids, 'scale': 1, 'maxSize': 1280}})
    for c in s['result']['content']:
        if c.get('type') == 'image': open(path, 'wb').write(base64.b64decode(c['data']))
d = f.tool('inspect_document', {'document': doc, 'depth': 2, 'fields': ['name', 'type']})
for fr in d['pages'][0]['children']:
    if fr['id'] == 444: continue
    kids = fr['children']
    txt = [k['id'] for k in kids if k['type'] == 'TEXT']
    fx = [k['id'] for k in kids if k['name'].startswith('Precipitation')]
    f.tool('set_properties', {'document': doc, 'ids': txt + fx, 'props': {'visible': False}, 'fields': ['id']})
    shot([fr['id']], f'{O}sky-{fr["id"]}.png')
    f.tool('set_properties', {'document': doc, 'ids': txt + fx, 'props': {'visible': True}, 'fields': ['id']})
    shot([fr['id']], f'{O}full-{fr["id"]}.png')
    # text only: hide everything else
    other = [k['id'] for k in kids if k['id'] not in txt]
    f.tool('set_properties', {'document': doc, 'ids': other, 'props': {'visible': False}, 'fields': ['id']})
    f.tool('set_properties', {'document': doc, 'ids': [fr['id']], 'props': {'fills': []}, 'fields': ['id']})
    shot([fr['id']], f'{O}text-{fr["id"]}.png')
print('done')
