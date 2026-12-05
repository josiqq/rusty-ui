# Legal Notices and Third-Party Attributions

`rusty-ui` is licensed under the **GNU General Public License v3.0 only** (`GPL-3.0-only`). See [LICENSE](LICENSE) for the complete license text.

---

## 1. Upstream Derivation Notice (`ytm-rs`)

`rusty-ui` is a derivative work adapted from the user interface, theme engine, visual shaders, typography setup, and widget modules of **[ytm-rs](https://github.com/grapedjuice/ytm-rs)** by `grapedjuice` and contributors, distributed under `GPL-3.0-only`.

**Modification Notice (GNU GPLv3, Section 5a):**
- **Modified in 2026-12** to extract, decouple, and reorganize the UI components, context-scoped theme state, animation helpers, Dual-Kawase blur pipeline, Kawarp backdrop integration, and desktop shell patterns into a standalone, domain-independent `egui` library crate (`rusty-ui`).
- All YouTube Music application state, network/playback backends, localization macros, third-party community theme stylesheets, and commercial album cover thumbnails from `ytm-rs` were excluded.

---

## 2. Kawarp Animated Backdrop Shader (`MIT`)

The domain-warped simplex-noise backdrop shader (`Kawarp`, ported in GLSL and WGSL) is adapted from **Better Lyrics (`better-lyrics-shaders`)**:

- **Copyright:** MIT License © 2026 Better Lyrics (`https://github.com/better-lyrics/better-lyrics`)
- Used under the terms of the MIT License as incorporated in `ytm-rs`.

---

## 3. Bundled Typefaces (`SIL Open Font License 1.1`)

The following font families bundled in `assets/fonts/` are licensed under the **SIL Open Font License, Version 1.1 (`OFL-1.1`)**:

- **Inter** (`Inter-Light.ttf`, `Inter-Regular.ttf`, `Inter-Medium.ttf`, `Inter-SemiBold.ttf`, `Inter-ExtraBold.ttf`)  
  Copyright © 2016 The Inter Project Authors (`https://github.com/rsms/inter`) — see [assets/fonts/LICENSE-inter.txt](assets/fonts/LICENSE-inter.txt).
- **DM Sans** (`DMSans-Regular.ttf`, `DMSans-Medium.ttf`, `DMSans-SemiBold.ttf`, `DMSans-Bold.ttf`)  
  Copyright © 2014 The DM Sans Project Authors (`https://github.com/googlefonts/dm-fonts`) — see [assets/fonts/LICENSE-dmsans.txt](assets/fonts/LICENSE-dmsans.txt).
- **Figtree** (`Figtree-Regular.ttf`, `Figtree-Medium.ttf`, `Figtree-SemiBold.ttf`, `Figtree-ExtraBold.ttf`)  
  Copyright © 2022 The Figtree Project Authors (`https://github.com/erikdkennedy/figtree`) — see [assets/fonts/LICENSE-figtree.txt](assets/fonts/LICENSE-figtree.txt).
- **Google Sans Flex** (`GoogleSansFlex-Regular.ttf`, `GoogleSansFlex-Medium.ttf`, `GoogleSansFlex-SemiBold.ttf`, `GoogleSansFlex-Bold.ttf`)  
  Copyright © 2015 The Google Sans Flex Authors (`https://github.com/googlefonts/googlesans-flex`) — see [assets/fonts/LICENSE-googlesansflex.txt](assets/fonts/LICENSE-googlesansflex.txt).
- **Instrument Sans** (`InstrumentSans-Regular.ttf`, `InstrumentSans-Medium.ttf`, `InstrumentSans-SemiBold.ttf`)  
  Copyright © 2022 The Instrument Sans Project Authors (`https://github.com/Instrument/instrument-sans`) — see [assets/fonts/LICENSE-instrumentsans.txt](assets/fonts/LICENSE-instrumentsans.txt).

---

## 3a. Community Theme Preset (`GPL-3.0-only`, via `ytm-rs`)

- **AppleTify** (`assets/presets/ad-nextgen.json`) by **a-dogann**, from the Better Lyrics theme store (`a-dogann/-ADNEXTGEN-THEME 1.0.1`).
- The file is the native parameter preset that **ytm-rs** rebuilt from that CSS theme and distributes under `GPL-3.0-only`, with credit to the theme's creator. It is included unmodified; no CSS stylesheet from the original theme is bundled.

---

## 4. Bundled Icon Font (`ISC` and `MIT`)

- **Lucide Icons** (`assets/fonts/lucide.ttf`)  
  - **ISC License:** Copyright © 2026 Lucide Icons and Contributors (`https://lucide.dev`).  
  - **MIT License (Feather-derived icons):** Copyright © 2013-present Cole Bemis.  
  See [assets/fonts/LICENSE-lucide.txt](assets/fonts/LICENSE-lucide.txt) for the full ISC and MIT license texts.
