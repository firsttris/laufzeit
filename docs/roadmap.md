---
description: >-
  Upscaling features Laufzeit could get next: hints for FSR 3.1 games, frame generation in the Flatpak and more.
---

# Ideas: upscaling

Features Laufzeit could get. Nothing is promised; pull requests are welcome.

## Hints for FSR 3.1 games

**What:** the FSR 4 upgrade only works in games with FSR 3.1. One whose files contain
`amd_fidelityfx_dx12.dll` could say so next to the switch.

## Frame generation in the Flatpak

**What:** [MAKO](https://github.com/eugeniosegala/MAKO) loads through its own launcher, which Laufzeit's
Flatpak can't use. MAKO has runtime extensions for Flatpak apps instead.

**Watch out:** there is an extension for Laufzeit's runtime (26.08), from MAKO's own downloads. It wants
the Vulkan layers' path set to its own folder, which would leave out MangoHud; that has to be tried
with a graphics card, together with umu's container inside the Flatpak.

## Spatial and temporal upscaling

| | Works with | Quality | Needs from the game |
| --- | --- | --- | --- |
| **FSR 1** (spatial), via Gamescope | every game | fine at small factors, soft at large ones | nothing, it scales the finished image |
| **FSR 2/3/4** (temporal) | games that ship it, or OptiScaler | close to native resolution | motion vectors and depth from the engine |
| **Frame generation**, the game's own | games that ship it, OptiScaler in some cases | more frames, a little more latency | the same as temporal upscaling |
| **Frame generation**, via MAKO | almost every game | more frames, more artifacts and latency | nothing, it works on the finished image |

Temporal upscalers need the engine's knowledge of how each pixel moved, so they can't be added from
outside. In the *Graphics* settings:

- **No upscaler in the game:** Gamescope's FSR 1.
- **Upscaler in the game:** the Proton switches for FSR 4 and OptiScaler.
- **Frame generation for any game:** MAKO estimates motion from the finished picture, so a game's own looks
  better.
