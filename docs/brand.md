# Brand

## The idea

Every rule code starts with `KL`. K and L are also two flags of the International Code of
Signals, the code ships use to talk to each other:

| | Flag | Meaning | In kubelint |
| --- | --- | --- | --- |
| <img src="../assets/flags/info.svg" width="32" alt="Flag K"> | K, Kilo | "I wish to communicate with you." | `info` |
| <img src="../assets/flags/error.svg" width="32" alt="Flag L"> | L, Lima | "You should stop your vessel instantly." | `error` |

The logo is these two flags folded along the edge they share, which makes a cube: a kube.

Two more flags complete the set of results:

| | Flag | Meaning | In kubelint |
| --- | --- | --- | --- |
| <img src="../assets/flags/warning.svg" width="32" alt="Flag U"> | U, Uniform | "You are running into danger." | `warning` |
| <img src="../assets/flags/clean.svg" width="32" alt="Flag Q"> | Q, Quebec | "My vessel is healthy and I request free pratique." | no findings |

The meanings come from
[Pub. 102](https://www.dco.uscg.mil/Portals/9/NMC/pdfs/examinations/Pub102_2020.pdf), the
United States edition of the code.

## Which file to use

The files are in [`assets/`](../assets). A logo file is named after the
background it goes on, `light` or `dark`. The color of the background is left out of the
cube, and the eye fills it in.

| Need | File |
| --- | --- |
| Logo with the name | `logo/horizontal/` |
| Cube alone | `logo/mark/` |
| README banner (animated) | `github/readme-banner.svg` |
| Badge for other projects | `github/badge.svg` |
| Result flags | `flags/` |
| VS Code extension icon | [`editors/vscode/icon.png`](../editors/vscode/icon.png) |

## Colors

| Name | Hex | Use |
| --- | --- | --- |
| Signal yellow | `#FFC917` | The main background. Text on it is ink. |
| Ink | `#10131A` | Text, dark backgrounds. |
| White | `#FFFFFF` | Pages, the top of the cube. |
| Kilo blue | `#1546D6` | Links and buttons, in small amounts. |
| Flag red | `#E0202E` | The warning flag and broken objects, never decoration. |

## Type

- **Archivo**, width 125 and weight 800, for headlines. Normal width for text.
- **JetBrains Mono** for code.

Both are free under the Open Font License. The text in the SVG files is already converted
to shapes, so they need no font.

## Rules

- Write kubelint in lowercase, even at the start of a sentence.
- Keep one cube edge of empty space around the logo.
- The cube works down to 16 px. Under 100 px wide, use the cube without the name.
- Do not stretch, recolor or tilt the logo.
- Do not use the Kubernetes wheel or heptagon: they are trademarks of the Linux
  Foundation.

## Badge

Projects that use kubelint can show it in their README:

[![linted with kubelint](../assets/github/badge.svg)](https://github.com/YassWorks/kubelint)

```markdown
[![linted with kubelint](https://raw.githubusercontent.com/YassWorks/kubelint/main/assets/github/badge.svg)](https://github.com/YassWorks/kubelint)
```
