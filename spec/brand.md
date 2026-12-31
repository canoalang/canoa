# The brand

Status: chapter of the Canoa specification, stage [0.1]. On 2026-12-30 the owner asked for the style "Nocturnal Charting & Precision" in every logo, icon and page. The files and the values are a first version, and the owner has not reviewed them.

## 1. The style

"Nocturnal Charting" is a nautical chart at night: a midnight indigo ground, alabaster lines, and one brass line that marks the course. "Precision" is exact geometry: thin lines, a regular grid and aligned numbers.

## 2. The colors

| Name | Value | Use |
| --- | --- | --- |
| Midnight indigo | `#14213a` | The ground of a dark page; text on a light page |
| Alabaster | `#f5f4ef` | The ground of a light page; text on a dark page |
| Brass | `#c9ad74` | Rules, focus and accents on indigo |
| Deep brass | `#856525` | The same on alabaster, where brass has too little contrast |
| Problem | `#a32638` on alabaster, `#ff9a9a` on indigo | The text of an error |

The values of indigo and alabaster are estimates from the brand images. Each text color has a contrast of at least 4.5 to 1 on its ground.

## 3. The logo and the icons

| File | Use |
| --- | --- |
| `brand/canoa-logo-positive.svg` | The logo on a light ground |
| `brand/canoa-logo-negative.svg` | The logo on a dark ground |
| `brand/canoa-app-icon.svg` | The source of the extension icon: the mark on a compass |
| `brand/canoa-favicon-16.svg` | The favicon, from 16 to 48 pixels |
| `../editors/vscode/images/file-light.svg`, `file-dark.svg` | The icon of a `.cn` or `.canoa` file, on a grid of 16 pixels |
| `../editors/zed/icons/file-light.svg`, `file-dark.svg` | The same icons for Zed, whose extension cannot use a file outside its folder |

1. A small icon uses the simple mark, with a wider hull and lines on whole pixels. The full mark turns gray at 16 pixels.
2. An interface does not use the wood version of the logo.
3. A command in an editor uses the icons of the editor, for example `$(play)` in VS Code. They follow the theme of the user.

## 4. The pages

1. An example page follows the light or the dark setting of the system, with each color in `light-dark()`. The site canoalang.org starts dark and has a button for the light chart.
2. The text uses the system font.
3. A line is 1 pixel wide, and a control has corners with a radius of 2 pixels.
4. Brass marks one rule on a page, the focus and the accents.
5. A template of `canoa init` has only the colors and the favicon, because the page belongs to the user.
