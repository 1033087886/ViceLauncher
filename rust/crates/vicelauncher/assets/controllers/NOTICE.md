# Controller diagram artwork — attribution

The button layouts in `rust/crates/vl-services/data/controller-layouts.txt` are not artwork, but come from
[SDL_GameControllerDB](https://github.com/mdqinc/SDL_GameControllerDB) (zlib licence, see
`LICENSE-controller-layouts.txt` beside them). They were shortened. Retrieved 2026-12-27.

The layers in `steam/` and `steam2015/` were drawn for ViceLauncher after the shape of the two
Steam Controllers. Steam is a trademark of Valve Corporation, which has no part in this project.

The layers in `dualshock4/` are derived from the DualShock 4 drawings (`templates/ds4`) in
[e7d/gamepad-viewer](https://github.com/e7d/gamepad-viewer), copyright (c) 2017-2020 Michaël "e7d"
Ferrand, used under the MIT License in `LICENSE-MIT-gamepad-viewer.txt`. They were redrawn as line
art and split into the same kind of layers as the others. Retrieved 2026-12-27.

All other SVG layers in this folder are derived from the gamepad silhouette SVGs in
[makecindy/cindy](https://github.com/makecindy/cindy) (Apache License 2.0):

- `docs/design-rules/playstation-dualsense-gamepad.silhouette.svg`
- `docs/design-rules/xbox-series-gamepad.silhouette.svg`
- `docs/design-rules/gamepads/nintendo-switch-pro/controller.svg`
- `docs/design-rules/gamepads/switch-joy-con/controller.svg`

Retrieved 2026-12-22. See `LICENSE-Apache-2.0.txt` in this folder for the license.

Changes made for ViceLauncher: style classes were inlined; each drawing was split into
a base line-art layer, separate stick-knob layers and per-input press-fill layers; the
Switch 2 Pro C/GL/GR and Joy-Con 2 C/SL/SR controls were added; the single Joy-Con
layers were cropped from the pair drawing. ViceLauncher renders these layers as tinted
alpha masks, so the original colours are not used.
