import sys
sys.path.insert(0, '/Volumes/Builds/tmp/fc')
from fcmcp import FC
f = FC()
doc = f.tool('open_file', {'path': '/Volumes/Builds/tmp/fc/out/concept.figcraft'})['document']['id']
f.tool('run_command', {'command': 'page.select', 'document': doc, 'params': {'id': 6}})
# Tint only where the same colour sits behind the number; sunny and storm get neutral white.
f.tool('set_properties', {'document': doc, 'ids': [653, 581], 'fields': ['id'], 'props': {'fills': [{
    'type': 'linearGradient', 'from': [0.5, 0.0], 'to': [0.5, 1.0],
    'stops': [{'position': 0.18, 'color': '#FFFFFFFF'}, {'position': 0.6, 'color': '#FFFFFFB8'}, {'position': 1, 'color': '#00000000'}]}]}})
print(f.tool('save_file', {'document': doc}))
