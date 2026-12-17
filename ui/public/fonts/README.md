# Fonts

`Web437_IBM_VGA_8x16.woff` is the web version of **Px437 IBM VGA 8x16** from
[The Ultimate Oldschool PC Font Pack](https://int10h.org/oldschool-pc-fonts/) v2.2 by VileR,
copied unchanged from `oldschool_pc_font_pack_v2.2_web.zip`
(`woff - Web (webfonts)/Web437_IBM_VGA_8x16.woff`, sha256 `0f09694548cd0190408ffd60d64f105f6784025980c20bca796efbf16632c5a3`). It is
licensed under the Creative Commons Attribution-ShareAlike 4.0 International licence, whose
text is in [LICENSE.TXT](LICENSE.TXT) (from the same zip).

The UI declares it as the font family `Px437 IBM VGA 8x16` (`src/app.css`).

## The themes' fonts (C-165)

Each is under the SIL Open Font License 1.1, whose text with each family's copyright line is
in the `OFL-*.txt` beside it. The files are the Latin subsets from the
[Fontsource](https://fontsource.org/) npm packages, copied unchanged from each package's
`files/` directory; the licence files are those packages' `LICENSE`.

| Family | Files | Package | Licence | Used by |
|---|---|---|---|---|
| Inter | `inter-latin-400-normal.woff2`, `inter-latin-600-normal.woff2` | `@fontsource/inter` 5.3.2 | [OFL-Inter.txt](OFL-Inter.txt) | Modern: the page's text |
| JetBrains Mono | `jetbrains-mono-latin-400-normal.woff2`, `jetbrains-mono-latin-700-normal.woff2` | `@fontsource/jetbrains-mono` 5.3.1 | [OFL-JetBrainsMono.txt](OFL-JetBrainsMono.txt) | Modern and Cartographer: numbers and code |
| Alegreya | `alegreya-latin-400-normal.woff2`, `alegreya-latin-700-normal.woff2` | `@fontsource/alegreya` 5.3.1 | [OFL-Alegreya.txt](OFL-Alegreya.txt) | Cartographer: the page's text |
| Alegreya SC | `alegreya-sc-latin-400-normal.woff2`, `alegreya-sc-latin-700-normal.woff2` | `@fontsource/alegreya-sc` 5.3.1 | [OFL-AlegreyaSC.txt](OFL-AlegreyaSC.txt) | Cartographer: places and titles, in true small capitals |

Alegreya SC is Alegreya's own small-capitals family, so places get drawn small capitals rather
than synthesised ones. The terminal keeps the VGA font in every theme.
