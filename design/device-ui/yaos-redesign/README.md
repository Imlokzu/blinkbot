# YaOS-style redesign mockups

`../yaos-redesign.figcraft` holds the mockups: 60 frames at 1280×720 on six pages (Weather, Music, Home & system, Video, Apps, Settings).
Direction: the BORK/YaOS look from `research/yaos-bork`. That means pure black, a huge thin temperature and clock in Onest, one cloud with falling
rain on the weather sky, frosted glass (background blur) cards, and colour taken from the album cover or the weather.

The frames were generated with these scripts through FigCraft's MCP server. Run FigCraft with `--control 7979`, open the file, then run
`python p_weather.py`. Each script rebuilds its page. `kit.py` holds the shared parts: glass card, pill, button, icon, rail, status bar.
`gen/` holds the Qwen-generated skies and covers the frames use. The scripts read them from `/Volumes/Builds/tmp/fc/gen/`, so change `GEN`
in `kit.py` to point here if that folder is gone. Font: Onest (OFL, Cyrillic), installed in `~/Library/Fonts`.
