# System 4: device UI screens

The approved look of the 5-inch device (1280 x 720): system, everyday, apps,
weather and settings. Read `STYLE.md` before drawing a new screen.

- `screens/`: exported screens. `overview.webp` shows them on one sheet.
- `assets/`: images and rendered light used by the screens.
- `build.py`: the generator. Its output paths and the FigCraft kit are local to
  the design machine, so adjust them before running it.

Five of the 73 screens are left out because they use photographs whose rights
are not confirmed: message, reply, accounts and the two video settings screens.
The build also needs those photographs (`b.jpg`, `lea_evening.jpg`, `press.jpg`).
The editable FigCraft file embeds them, so it is not in the repository either.
