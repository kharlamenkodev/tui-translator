# tran brand guide

This directory is the canonical brand collection for **tran**: the **Dual Chevron Exchange**
symbol, solid JetBrains Mono lettering, and the **Terminal** palette. Use these masters for
repository, social, and release artwork rather than redrawing or recoloring the logo.

- Machine-readable tokens: [color-tokens.json](color-tokens.json)
- Asset inventory and checksums: [manifest.json](manifest.json)
- Applied GitHub description and topics: [github-metadata.md](github-metadata.md)
- Visual authority: the committed SVG masters and usage rules in this guide.

## The mark

The symbol is two interlocked chevrons on a 100-unit square field: a **blue** left chevron and a
**green** right chevron. Together they read as a terminal prompt pair and as a bidirectional
exchange (English ⇄ Russian). The wordmark is the lowercase `tran` set in JetBrains Mono Bold
and stored as an outlined path so it renders identically without any installed font.

## Variant selection

Every lockup is supplied in four treatments as an SVG master plus a PNG export:

- **Dark** (`*-dark`): blue `#79C0FF` + green `#3FB950` chevrons, paper `#E6EDF3` wordmark.
  Use on Ink `#0D1117` or other dark surfaces.
- **Light** (`*-light`): blue `#1F6FEB` + green `#238636` chevrons, ink `#0D1117` wordmark.
  Use on white or other light surfaces.
- **Black** (`*-black`): pure black `#000000` for single-color reproduction on light surfaces.
- **White** (`*-white`): pure white `#FFFFFF` for single-color reproduction on dark surfaces.

Choose the composition by surface:

| Composition           | Directory                              | Use case                                                        |
| --------------------- | -------------------------------------- | --------------------------------------------------------------- |
| Horizontal lockup     | [assets/lockups/](assets/lockups/)     | Default README header, documentation, and social cards.         |
| Stacked lockup        | [assets/stacked/](assets/stacked/)     | Narrow or square layouts such as title pages and splash cards.  |
| Dual Chevron symbol   | [assets/symbol/](assets/symbol/)       | Compact navigation, avatars, and icons (minimum 24 px).         |
| Wordmark              | [assets/wordmark/](assets/wordmark/)   | Situations where the symbol is already present nearby.          |
| Application icon      | [assets/icons/](assets/icons/)         | Symbol on a rounded Ink tile (`16`–`1024` px PNG + SVG).        |
| Browser favicon       | [assets/icons/](assets/icons/)         | Dedicated small-size Ink tile: SVG, `16/32/48` px PNG, and ICO. |
| GitHub social preview | [assets/social/](assets/social/)       | `1280×640` px Ink card with symbol, wordmark, and tagline.      |
| Clear-space diagram   | [assets/reference/](assets/reference/) | Construction and `x`-unit spacing reference.                    |

Keep the treatment flat: do not add gradients, glows, drop shadows, or outlines, and do not
introduce new accent colors. Preserve the two-chevron arrangement and the symbol's proportions;
do not rebuild the wordmark with live text.

## Typography

- **Wordmark and brand headlines:** JetBrains Mono Bold (weight 700), lowercase, restrained
  letter spacing.
- **Taglines and captions:** JetBrains Mono Medium (weight 500).
- **Supporting prose:** JetBrains Mono Regular (weight 400).
- **Interface text:** system sans-serif stack (`system-ui, sans-serif`).
- **Commands, identifiers, units, and numerical values:** system monospace stack
  (`ui-monospace, SFMono-Regular, Consolas, monospace`).

All SVGs in this collection store the wordmark lettering as outlined paths, so they render
identically without any installed font or external font service.

The JetBrains Mono faces are distributed unmodified in [fonts/](fonts/) under the
**SIL Open Font License 1.1**. Keep [fonts/JetBrainsMono-OFL.txt](fonts/JetBrainsMono-OFL.txt)
with any redistributed copies of the font files; the license does not restrict documents or
outlined artwork created with the fonts.

## Terminal color roles

| Token         | Hex       | Role                                                  |
| ------------- | --------- | ----------------------------------------------------- |
| Ink           | `#0D1117` | Primary dark surface; primary text on light surfaces. |
| Paper         | `#E6EDF3` | Primary light text on dark surfaces.                  |
| Blue          | `#79C0FF` | Left chevron and brand accent on dark surfaces.       |
| Blue (light)  | `#1F6FEB` | Left chevron and brand accent on light surfaces.      |
| Green         | `#3FB950` | Right chevron and status accent on dark surfaces.     |
| Green (light) | `#238636` | Right chevron and status accent on light surfaces.    |

Measured sRGB contrast ratios are recorded in [color-tokens.json](color-tokens.json). The
colored chevrons are non-text graphical elements and meet WCAG 2.1 SC 1.4.11 (3:1 non-text
contrast); wordmark text exceeds 4.5:1 on both surfaces.

## Clear space and minimum sizes

The symbol is drawn on a 100-unit construction field with a reference clear-space unit
**`x = 12` units**. Leave at least `x` of empty space around the visible bounds of the complete
lockup, and preserve the symbol-to-wordmark gap supplied in the horizontal SVG master. The
[clear-space diagram](assets/reference/tran-clearspace.svg) illustrates the boundary.

Screen minimums:

| Asset                   | Minimum screen size     |
| ----------------------- | ----------------------- |
| Standalone Dual Chevron | `24` px                 |
| Horizontal logo         | `160` px wide           |
| Browser favicon         | `16` px supplied export |

Use the dedicated favicon exports below the ordinary 24 px symbol minimum. At small sizes, judge
the rendered pixels rather than the vector file: both chevrons must remain distinct. If
rasterization merges them on a low-density or print surface, switch to a larger size or the
single-color treatment.

## Small icons

- **Browser:** prefer [assets/icons/tran-favicon.svg](assets/icons/tran-favicon.svg) with
  [assets/icons/tran-favicon.ico](assets/icons/tran-favicon.ico) (containing true `16×16`,
  `32×32`, and `48×48` frames) as the fallback for older browsers.
- **Repository avatar / application icon:**
  [assets/icons/tran-app-icon.svg](assets/icons/tran-app-icon.svg) uses the supplied rounded Ink
  tile and padding; do not substitute the bare symbol when a rounded tile is expected.

## Provenance

The SVG masters here are the single source of truth; PNG and ICO exports are derived artifacts
rendered from the outlined SVG masters at their exact pixel dimensions. The wordmark is outlined
from JetBrains Mono Bold via `opentype.js`; raster exports are produced with `@resvg/resvg-js`.
The SVG masters remain the authority for future exports.

`tran` is a TUI/CLI tool and embeds no browser or tray artwork; no such masters are produced.

- Keep the social preview at `1280×640` px; regenerate it only from
  [assets/social/tran-github-social.svg](assets/social/tran-github-social.svg).

The approved PNG exports and SVG masters in this collection were visually checked on Ink
(`#0D1117`), on white, in black and white monochrome, and at the `16` px, `24` px, `32` px, and
`48` px small-icon sizes.
