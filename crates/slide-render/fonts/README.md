# Bundled fonts

The fonts that come with OpenPresenter. Both programs read them from this one folder, which ships next to them (ADR-0002). Every family is under the SIL Open Font License 1.1; each folder has that family's `OFL.txt`, which must ship with the app (installers included).

All files come from [google/fonts](https://github.com/google/fonts) (`ofl/<family>/`). They were downloaded on 2026-11-22 (Inter on 2026-12-16) and renamed to drop the `[wght]`-style suffixes. Most are **variable fonts**: one file holds every weight.

| Folder | Family | Files | Changed? |
|---|---|---|---|
| `noto-sans` | Noto Sans | upright, italic | Trimmed (see below) |
| `noto-serif` | Noto Serif | upright, italic | Trimmed (see below) |
| `montserrat` | Montserrat | upright, italic | No |
| `oswald` | Oswald | upright | No (the family has no italic) |
| `open-sans` | Open Sans | upright, italic | No |
| `playfair-display` | Playfair Display | upright, italic | No (Reserved Font Name) |
| `source-sans-3` | Source Sans 3 | upright, italic | No (Reserved Font Name "Source") |
| `inter` | Inter | upright (it has an italic; left out to save space) | No |
| `bitter` | Bitter | upright, italic | No (Reserved Font Name "Bitter Pro") |
| `bebas-neue` | Bebas Neue | regular | No (single weight) |
| `raleway` | Raleway | upright, italic | No (Reserved Font Name) |
| `lora` | Lora | upright, italic | No (Reserved Font Name) |

## Trimming Noto Sans and Noto Serif

The published Noto files cover dozens of scripts (over 4 MB per family). They were trimmed to Latin, Greek and Cyrillic, with the width axis fixed at 100%. The weight axis was kept. Noto has no Reserved Font Name, so a trimmed copy may keep its name. The trimming used [fontTools](https://github.com/fonttools/fonttools) (`pip install fonttools brotli`), once; it isn't needed to build OpenPresenter.

```sh
U="U+0000-024F,U+0250-02FF,U+0300-036F,U+0370-03FF,U+0400-052F,U+1C80-1C8F,U+1E00-1EFF,U+1F00-1FFF,U+2000-206F,U+2070-209F,U+20A0-20CF,U+2100-214F,U+2150-218F,U+2190-21FF,U+2212,U+2215,U+25CC,U+2DE0-2DFF,U+A640-A69F,U+A720-A7FF,U+FB00-FB06,U+FEFF,U+FFFD"
fonttools varLib.instancer "NotoSans[wdth,wght].ttf" wdth=100 -o tmp.ttf
pyftsubset tmp.ttf --unicodes="$U" --layout-features='*' --output-file=NotoSans.ttf
# The same for NotoSans-Italic, NotoSerif and NotoSerif-Italic.
```

## Adding a font

Ask the project owner first (it grows the download). Then:
1. Add the files and `OFL.txt` in a new folder.
2. List the files in `BUNDLED_FONTS` in `src/fonts.rs`.
3. Add the `import` lines at the top of `apps/operator/ui/editor.slint`.
4. Add a row to the table above.
