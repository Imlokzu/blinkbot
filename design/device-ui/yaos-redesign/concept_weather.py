"""Apply the owner's weather direction to every weather frame of a copy.

Owner's rule (from their +24 edit): the big number is tinted from the sky at the
top, turns half-transparent white in the middle and dissolves to nothing at the
bottom, so it sits *in* the picture instead of on top of it.
"""
import sys, json
sys.path.insert(0, '/Volumes/Builds/tmp/fc')
from fcmcp import FC
DOC = '/Volumes/Builds/tmp/fc/out/concept.figcraft'
FX = '/Volumes/Builds/tmp/fc/gen/fx/'
# frame id -> (temperature id, condition id, sky-tint, precipitation overlay, overlay opacity)
F = {
    420: (428, 429, '#A9C3E6', 'rain-light.png', 0.22),
    573: (581, 582, '#C7A4FF', 'rain-storm.png', 0.28),
    597: (605, 606, '#D6EBFF', 'snow-heavy.png', 0.35),
    621: (629, 630, '#FFB784', None, 0),
    645: (653, 654, '#FFB000', None, 0),
    669: (677, 678, '#FF9C00', None, 0),   # the owner's own gradient
    693: (701, 702, '#93A9FF', None, 0),
    717: (725, 726, '#C9D1DB', None, 0),
    741: (749, 750, '#AFCBDD', None, 0),
}
f = FC()
doc = f.tool('open_file', {'path': DOC})['document']['id']
f.tool('run_command', {'command': 'page.select', 'document': doc, 'params': {'id': 6}})

def sp(ids, props):
    return f.tool('set_properties', {'document': doc, 'ids': ids, 'props': props, 'fields': ['id']})

for fr, (temp, cond, tint, fx, op) in F.items():
    sp([temp], {'x': 0, 'width': 1280, 'fontFamily': 'Onest', 'fontStyle': 'Medium', 'fills': [{
        'type': 'linearGradient', 'from': [0.5, 0.0], 'to': [0.5, 1.0],
        'stops': [{'position': 0.18, 'color': tint + 'FF'},
                  {'position': 0.6, 'color': '#FFFFFFB8'},
                  {'position': 1, 'color': '#00000000'}]}]})
    sp([cond], {'x': 0, 'width': 1280, 'fontFamily': 'Onest'})
    if fx:
        n = f.tool('create_node', {'document': doc, 'parent': fr, 'type': 'rectangle', 'name': 'Precipitation · motion blur (loops)',
                                   'x': 0, 'y': 0, 'width': 1280, 'height': 720, 'props': {'fill': '#00000000', 'opacity': op}})
        nid = n['id'] if isinstance(n, dict) else json.loads(n)['id']
        f.tool('run_command', {'command': 'node.reorder', 'document': doc, 'params': {'id': nid, 'index': 2}})
        f.tool('run_command', {'command': 'image.place', 'document': doc, 'params': {'path': FX + fx, 'target': nid, 'mode': 'fill'}})
sp([679], {'x': 0, 'width': 1280})
print(f.tool('save_file', {'document': doc}))
