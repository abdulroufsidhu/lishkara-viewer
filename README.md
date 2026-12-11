# Lishkara Viewer

COSMIC Viewer with [Lishkara](https://github.com/abdulroufsidhu/Lishkara)'s
features built in, installed next to COSMIC's own viewer (its own name, app
ID and settings), so COSMIC updates never break it:

- **Live Text**: the text in every picture is read on its own; drag over it
  to select, Ctrl+C to copy
- **Enhance**: Auto fix, Clean up, Upscale 2×/4×, Copy subject, Blur
  background and Object eraser, all on this computer, with hold to compare

The AI work is done by Lishkara (`lishkaractl`), with small local models;
nothing leaves the computer. Without Lishkara these buttons are hidden and it
works as COSMIC Viewer does.

They follow **Lishkara AI Settings**: a feature turned off there keeps its
button, dimmed, and pressing it says so, with a button to the settings (Auto
fix needs no AI and always works). Open the settings from View → *Lishkara
AI settings…*, the Enhance menu or the viewer's own settings.

Branch `master` is COSMIC Viewer's release tag plus Lishkara's commits on
top; each new COSMIC Viewer release is merged in (remote `upstream`,
https://github.com/pop-os/cosmic-viewer). Install it with Lishkara's
`scripts/install-viewer.sh`, or by hand:

```sh
just build-release
just prefix=~/.local install    # for you only; or: sudo just install
```

Made by Abdul Rauf Sidhu, based on COSMIC Viewer by Bryan Hyland and
System76. GPL-3.0-only, as COSMIC Viewer.

The rest of this page is COSMIC Viewer's own description.

---

# cosmic-viewer
Image viewer for the COSMIC desktop environment.  
<br/>

![Browsing a folder in COSMIC Viewer](screenshots/viewing.png)

COSMIC Viewer is a fast image viewer and markup tool for the COSMIC desktop
environment. It opens a wide range of formats, browses folders with a thumbnail sidebar,
and provides non-destructive editing and markup, following the
COSMIC design language with light and dark theming.  

## Features
- **Browse and view** an image or a whole folder with a thumbnail sidebar
- **Navigation** sorted by name, date, or size, with an adjustable thumbnail size
- **Viewing** with zoom, pan, fit-to-window, actual size, and fullscreen
- **EXIF-aware image details**
- **Non-destructive editing**: crop, rotate, undo/redo, and revert all
- **Annotation**: freehand pen, highlighter, shapes (rectangle, ellipse, arrow,
  line, star, polygon), and text
- **Custom colors** via a hex/RGB picker with recent colors
- **Clipboard**: copy the image or its file path
- **Save** in place
- **Save As** a new file
- **Set as wallpaper** on the current or all displays
- **Move to trash** from within the viewer

## Screenshots
| | |
|---|---|
| ![Marking up a reference image](screenshots/markup-complete.png) | ![Shape tools](screenshots/markup-shape-picker.png) |
| Freehand, highlighter, shapes, and text markup | Shapes: rectangle, ellipse, arrow, line, star, polygon |
| ![Custom color picker](screenshots/markup-custom-color-picker.png) | ![Cropping](screenshots/custom-crop.png) |
| Custom hex/RGB colors with recent swatches | Non-destructive cropping with custom and aspect-ratio presets |
| ![Right-click actions](screenshots/set-as-wallpaper.png) | ![Wallpaper applied to the desktop](screenshots/after-set-as-wallpaper.png) |
| Copy, image details, set as wallpaper, move to trash | Any image, set as the COSMIC desktop wallpaper |  

## Supported formats

JPEG, PNG, GIF, WebP, BMP, TIFF, ICO, AVIF, HEIF/HEIC, JPEG XL, SVG, QOI,
Radiance HDR, the Netpbm family (PPM, PGM, PBM, PNM), and Farbfeld.

## Build the project from source

```bash
# Clone the project using `git`
git clone https://github.com/pop-os/cosmic-viewer
# Change to the directory that was created
cd cosmic-viewer
# Build and run an optimized version using `just`, this may take a while
just run-release
```

## Install

```bash
# Build and install to /usr using the bundled recipe (requires `just`)
just install
```

## Community and Contributing

The COSMIC desktop environment is maintained by System76 for use in Pop!_OS. A list of all COSMIC projects can be found in the [cosmic-epoch](https://github.com/pop-os/cosmic-epoch)
project's README. If you would like to discuss COSMIC and Pop!_OS, please consider joining the [Pop!_OS Chat](https://chat.pop-os.org/). More information and links can be found on the [Pop!_OS Website](https://pop.system75.com).

## License

This project is licensed under [GPLv3](LICENSE)
