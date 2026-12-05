#!/usr/bin/env python3
"""Turn a `device-shell --bench` stderr log into a frame-time table.

Run the shell with
  SLINT_BACKEND=winit-software \
  SLINT_DEBUG_PERFORMANCE=refresh_full_speed,console \
  device-shell --bench 2> bench.log
then
  python3 scripts/bench_frames.py bench.log [--compare before.log]

Slint prints "average frames per second: N" once a second. Each scenario
starts with a "[bench] begin <label>" line; the first fps report after a
marker straddles the previous scenario and is dropped. The frame time shown
is 1000 / mean(fps) in ms (renderer-bound, because refresh_full_speed draws
continuously).
"""
import re
import sys

FPS = re.compile(r"average frames per second: (\d+)")
MARK = re.compile(r"\[bench\] begin (.+)")


def parse(path):
    out, cur, seen = {}, None, 0
    for line in open(path, encoding="utf-8", errors="replace"):
        m = MARK.search(line)
        if m:
            cur, seen = m.group(1).strip(), 0
            out[cur] = []
            continue
        m = FPS.search(line)
        if m and cur:
            seen += 1
            if seen > 1:
                out[cur].append(int(m.group(1)))
    return {k: (sum(v) / len(v)) for k, v in out.items() if v}


def ms(fps):
    return 1000.0 / fps if fps else float("inf")


def main():
    args = sys.argv[1:]
    before = None
    if "--compare" in args:
        i = args.index("--compare")
        before = parse(args[i + 1])
        del args[i : i + 2]
    after = parse(args[0])
    if before:
        print("| scenario | before fps | before ms | after fps | after ms | change |")
        print("|---|---:|---:|---:|---:|---:|")
        for k in after:
            b = before.get(k)
            a = after[k]
            if b:
                ch = (ms(a) - ms(b)) / ms(b) * 100
                print(f"| {k} | {b:.0f} | {ms(b):.2f} | {a:.0f} | {ms(a):.2f} | {ch:+.0f}% |")
            else:
                print(f"| {k} | - | - | {a:.0f} | {ms(a):.2f} | new |")
    else:
        print("| scenario | fps | ms/frame |")
        print("|---|---:|---:|")
        for k, a in after.items():
            print(f"| {k} | {a:.0f} | {ms(a):.2f} |")


if __name__ == "__main__":
    main()
