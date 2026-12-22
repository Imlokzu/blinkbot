"""Six reference screens, one per pattern. Run: python example.py <new output folder>"""
import sys
import blink as b

s = b.Set(sys.argv[1])
s.add('volume', 'One level', [*b.wall(1280, 720, .64), b.I('volume', 995, 214, 72), b.C('64%', 377, 161, x=1031, w=404),
                              b.swipe(0, 0, 1280, 720, 'Change volume')])
s.add('brightness', 'One level, neutral', [*b.wall(1280, 720, .40, True), b.I('sun', 995, 214, 72), b.C('40%', 377, 161, x=1031, w=404)])
s.add('quick', 'Two levels', [b.heading('Quick controls'), *b.eyes(1170, 78, 'idle', .85),
                              b.slider('Volume', 'volume', .64, 222), b.slider('Brightness', 'sun', .42, 405),
                              b.item('Wi-Fi', 'Studio', 64, 540, w=540, size=44), b.item('Do not disturb', 'Off', 662, 540, w=540, size=44)])
s.add('missed', 'Blink speaks', [*b.eyes(640, 212, 'confused', 4.2), b.C('I didn’t catch that.', 419, 87, 600), b.pill('Say it again', 640, 570)])
s.add('timer', 'Hero number', [*b.ring(360, 300, 235, .77), b.numeral('07:42', 360, 285, 137, 436), b.C('Pasta', 386, 40, 500, b.SOFT, 360, 330),
                               b.T('12:15', 729, 123, 98), b.T('Garlic bread', 734, 248, 39, 500, b.SOFT),
                               b.glyph('pause', 188, 610, 48, 164, 4), b.btn('+1 min', 360, 610, 164), b.glyph('stop', 532, 610, 48, 164)])
s.add('alarms', 'Picture as time of day', [b.pic('g_dawn.jpg'), b.shade(0, 0, 1280, 720, [(0, '30'), (.5, '40'), (.68, 'CF'), (1, 'F7')], True),
                                           b.heading('Alarms'), b.numeral('07:00', 397, 270, 258, 706), b.T('Tomorrow', 64, 498, 52, 600),
                                           b.T('Rings in 11 h 18 min', 65, 569, 34, 500, b.SOFT), b.item('08:30', 'Weekdays', 872, 134, w=344, size=61),
                                           b.item('10:00', 'Saturdays, off', 872, 313, False, w=344, size=61), b.btn('New alarm', 999, 562, 270, 'plus')])
s.render()
