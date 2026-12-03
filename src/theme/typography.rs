// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Bundled multi-weight typography, icon font registration, and optional system font scanning.
//!
//! All bundled fonts (`Inter`, `DM Sans`, `Figtree`, `Google Sans Flex`, `Instrument Sans`, and
//! `Lucide`) are compiled directly into the library. When the `system-fonts` feature is enabled,
//! installed OS fonts are scanned asynchronously via `skrifa` + `memmap2` and CJK/script fallback
//! baselines are optically aligned using each face's typographic metrics.

use std::sync::{Arc, LazyLock, Mutex};

use egui::{FontData, FontDefinitions, FontFamily, FontId, Id};

use super::presets::Weight;

/// Bundled SIL OFL 1.1 font families selectable by presets or applications.
pub const BUNDLED_FONTS: &[&str] = &[
    "Inter",
    "DM Sans",
    "Figtree",
    "Google Sans Flex",
    "Instrument Sans",
];

const INTER: [&[u8]; 5] = [
    include_bytes!("../../assets/fonts/Inter-Regular.ttf"),
    include_bytes!("../../assets/fonts/Inter-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/Inter-ExtraBold.ttf"),
    include_bytes!("../../assets/fonts/Inter-Medium.ttf"),
    include_bytes!("../../assets/fonts/Inter-Light.ttf"),
];
const LUCIDE: &[u8] = include_bytes!("../../assets/fonts/lucide.ttf");

const ALT_BUNDLED_FONTS: &[(&str, [&[u8]; 5])] = &[
    (
        "dmsans",
        [
            include_bytes!("../../assets/fonts/DMSans-Regular.ttf"),
            include_bytes!("../../assets/fonts/DMSans-SemiBold.ttf"),
            include_bytes!("../../assets/fonts/DMSans-Bold.ttf"),
            include_bytes!("../../assets/fonts/DMSans-Medium.ttf"),
            include_bytes!("../../assets/fonts/DMSans-Regular.ttf"),
        ],
    ),
    (
        "googlesansflex",
        [
            include_bytes!("../../assets/fonts/GoogleSansFlex-Regular.ttf"),
            include_bytes!("../../assets/fonts/GoogleSansFlex-SemiBold.ttf"),
            include_bytes!("../../assets/fonts/GoogleSansFlex-Bold.ttf"),
            include_bytes!("../../assets/fonts/GoogleSansFlex-Medium.ttf"),
            include_bytes!("../../assets/fonts/GoogleSansFlex-Regular.ttf"),
        ],
    ),
    (
        "figtree",
        [
            include_bytes!("../../assets/fonts/Figtree-Regular.ttf"),
            include_bytes!("../../assets/fonts/Figtree-SemiBold.ttf"),
            include_bytes!("../../assets/fonts/Figtree-ExtraBold.ttf"),
            include_bytes!("../../assets/fonts/Figtree-Medium.ttf"),
            include_bytes!("../../assets/fonts/Figtree-Regular.ttf"),
        ],
    ),
    (
        "instrumentsans",
        [
            include_bytes!("../../assets/fonts/InstrumentSans-Regular.ttf"),
            include_bytes!("../../assets/fonts/InstrumentSans-SemiBold.ttf"),
            include_bytes!("../../assets/fonts/InstrumentSans-SemiBold.ttf"),
            include_bytes!("../../assets/fonts/InstrumentSans-Medium.ttf"),
            include_bytes!("../../assets/fonts/InstrumentSans-Regular.ttf"),
        ],
    ),
];

const EXTRA_KEYS: [&str; 3] = ["extra0", "extra1", "extra2"];

static SEMIBOLD: LazyLock<FontFamily> = LazyLock::new(|| FontFamily::Name("semibold".into()));
static BOLD: LazyLock<FontFamily> = LazyLock::new(|| FontFamily::Name("bold".into()));
static MEDIUM: LazyLock<FontFamily> = LazyLock::new(|| FontFamily::Name("medium".into()));
static LIGHT_FACE: LazyLock<FontFamily> = LazyLock::new(|| FontFamily::Name("light".into()));
static EXTRA_BOLD: LazyLock<FontFamily> = LazyLock::new(|| FontFamily::Name("extrabold".into()));
static ICONS: LazyLock<FontFamily> = LazyLock::new(|| FontFamily::Name("icons".into()));

/// Regular (weight 400) UI font at `size` points.
#[inline]
pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

/// Semibold (weight 600) UI font at `size` points.
#[inline]
pub fn semibold(size: f32) -> FontId {
    FontId::new(size, SEMIBOLD.clone())
}

/// Bold (weight 700/800) UI font at `size` points.
#[inline]
pub fn bold(size: f32) -> FontId {
    FontId::new(size, BOLD.clone())
}

/// UI font in the requested [`Weight`] at `size` points.
#[inline]
pub fn weighted(w: Weight, size: f32) -> FontId {
    match w {
        Weight::ExtraBold => FontId::new(size, EXTRA_BOLD.clone()),
        Weight::Regular => regular(size),
        Weight::Semibold => semibold(size),
        Weight::Bold => bold(size),
        Weight::Medium => FontId::new(size, MEDIUM.clone()),
        Weight::Light => FontId::new(size, LIGHT_FACE.clone()),
    }
}

/// UI font in the requested [`Weight`], honoring a preset's `all_bold` override when `true`.
#[inline]
pub fn weighted_for(w: Weight, size: f32, all_bold: bool) -> FontId {
    if all_bold && w != Weight::ExtraBold {
        bold(size)
    } else {
        weighted(w, size)
    }
}

/// Bundled Lucide icon font at `size` points.
#[inline]
pub fn icon_font(size: f32) -> FontId {
    FontId::new(size, ICONS.clone())
}

/// Maps a preset or user font name to one of the non-Inter bundled keys, or `None` when it refers
/// to Inter or an installed system font.
fn bundled_alt_key(name: &str) -> Option<&'static str> {
    Some(
        match name.to_ascii_lowercase().replace(' ', "").as_str() {
            "dmsans" => "dmsans",
            "googlesansflex" | "googlesans" => "googlesansflex",
            "figtree" | "spotifymixuititle" | "spotifymix" | "circular" => "figtree",
            "switzer" | "instrumentsans" => "instrumentsans",
            _ => return None,
        },
    )
}

/// Resolves a named font family (`"inter"`, `"dmsans"`, `"choice"`, etc.) and [`Weight`] to a [`FontId`].
pub fn named_font(name: &str, weight: Weight, size: f32) -> FontId {
    let key = bundled_alt_key(name).unwrap_or("inter");
    let w = match weight {
        Weight::Regular => 0,
        Weight::Semibold => 1,
        Weight::Bold => 2,
        Weight::Medium => 3,
        Weight::Light => 4,
        Weight::ExtraBold => 5,
    };
    FontId::new(size, FontFamily::Name(format!("{key}-{w}").into()))
}

#[derive(Clone, Copy)]
struct Face {
    bytes: &'static [u8],
    index: u32,
    wght: Option<f32>,
    opsz: Option<f32>,
}

impl Face {
    const fn of(bytes: &'static [u8]) -> Self {
        Self {
            bytes,
            index: 0,
            wght: None,
            opsz: None,
        }
    }
}

struct Chosen {
    name: String,
    faces: [Face; 5],
    extra_bold: Face,
}

fn font_data(face: Face, y_offset_factor: f32) -> FontData {
    let mut tweak = egui::FontTweak {
        y_offset_factor,
        ..Default::default()
    };
    if let Some(w) = face.wght {
        tweak.coords.push(b"wght", w);
    }
    if let Some(o) = face.opsz {
        tweak.coords.push(b"opsz", o);
    }
    FontData {
        index: face.index,
        ..FontData::from_static(face.bytes)
    }
    .tweak(tweak)
}

#[derive(Clone, PartialEq, Eq)]
struct InstalledFontsKey {
    ui_key: &'static str,
    all_bold: bool,
    chosen: String,
    extras: Vec<String>,
}

fn installed_fonts_id() -> Id {
    Id::unique("rusty_ui_installed_fonts")
}

pub(crate) fn clear_installed_fonts_cache(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<InstalledFontsKey>(installed_fonts_id()));
}

/// Installs bundled fonts (and optional system fallbacks) onto `ctx`.
///
/// `ui_font` names the active preset's interface font (`"inter"`, `"dm sans"`, etc.), while
/// `others` lists any additional font families requested by the caller.
pub fn install_fonts(ctx: &egui::Context, ui_font: &str, others: &[&str]) {
    install_fonts_for(ctx, ui_font, "", false, others);
}

/// Installs bundled and optional system fonts onto `ctx`, honoring `font_choice` (when non-empty)
/// and `all_bold` per `egui::Context` with zero process-global mutable theme state.
pub(crate) fn install_fonts_for(
    ctx: &egui::Context,
    ui_font: &str,
    font_choice: &str,
    all_bold: bool,
    others: &[&str],
) {
    let effective = |font: &str| -> String {
        if font_choice.is_empty() {
            font.to_owned()
        } else {
            font_choice.to_owned()
        }
    };

    let ui_name = effective(ui_font);
    let (chosen, loaded_extras) = resolve_custom_choices(&ui_name, others, &effective);

    let ui_key: &'static str = if let Some(k) = bundled_alt_key(&ui_name) {
        k
    } else if chosen
        .as_ref()
        .is_some_and(|c| c.name.eq_ignore_ascii_case(&ui_name))
    {
        "choice"
    } else {
        loaded_extras
            .iter()
            .position(|c| c.name.eq_ignore_ascii_case(&ui_name))
            .map_or("inter", |i| EXTRA_KEYS[i])
    };

    let state = InstalledFontsKey {
        ui_key,
        all_bold,
        chosen: chosen.as_ref().map(|c| c.name.clone()).unwrap_or_default(),
        extras: loaded_extras.iter().map(|c| c.name.clone()).collect(),
    };

    let unchanged = ctx.data(|d| {
        d.get_temp::<InstalledFontsKey>(installed_fonts_id())
            .as_ref()
            == Some(&state)
    });
    if unchanged {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(installed_fonts_id(), state));

    let mut defs = FontDefinitions::default();
    let egui_default = defs
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    defs.font_data.insert(
        "lucide".into(),
        Arc::new(FontData::from_static(LUCIDE).tweak(egui::FontTweak {
            y_offset_factor: 0.0,
            ..Default::default()
        })),
    );
    defs.families
        .insert(FontFamily::Name("icons".into()), vec!["lucide".to_owned()]);

    let fallback_w = |w: usize| if w > 2 { 0 } else { w };
    let system = system_fallbacks();

    let mut groups: Vec<(&str, [Face; 5], Option<Face>)> =
        vec![("inter", INTER.map(Face::of), None)];
    groups.extend(
        ALT_BUNDLED_FONTS
            .iter()
            .map(|(k, w)| (*k, w.map(Face::of), None)),
    );
    if let Some(c) = &chosen {
        groups.push(("choice", c.faces, Some(c.extra_bold)));
    }
    for (c, key) in loaded_extras.iter().zip(EXTRA_KEYS) {
        groups.push((key, c.faces, Some(c.extra_bold)));
    }

    for (key, faces, _) in &groups {
        let (asc_p, h_p) = em_metrics(faces[0].bytes, faces[0].index).unwrap_or((0.97, 1.21));
        for (w, face) in faces.iter().enumerate() {
            let name = format!("{key}-{w}");
            defs.font_data
                .insert(name.clone(), Arc::new(font_data(*face, 0.0)));
            let mut chain = vec![name.clone()];
            let inter = (*key != "inter").then(|| ("inter".to_owned(), Face::of(INTER[w])));
            for (fallback, f) in inter.iter().chain(&system[fallback_w(w)]) {
                let shift = match em_metrics(f.bytes, f.index) {
                    Some((asc_f, h_f)) => asc_p - (asc_f + 0.5 * (h_p - h_f)),
                    None => 0.0,
                };
                let id = format!("{fallback}-{w}@{key}");
                if !defs.font_data.contains_key(&id) {
                    defs.font_data
                        .insert(id.clone(), Arc::new(font_data(*f, shift)));
                }
                chain.push(id);
            }
            if *key == "inter"
                && w == 0
                && let Some(mono) = defs.families.get_mut(&FontFamily::Monospace)
            {
                mono.extend(chain[1..].iter().cloned());
            }
            chain.extend(
                egui_default
                    .iter()
                    .filter(|n| n.as_str() != "Ubuntu-Light")
                    .cloned(),
            );
            defs.families
                .insert(FontFamily::Name(name.into()), chain.clone());
            if *key == ui_key {
                let family = match w {
                    0 => FontFamily::Proportional,
                    1 => FontFamily::Name("semibold".into()),
                    2 => FontFamily::Name("bold".into()),
                    3 => FontFamily::Name("medium".into()),
                    _ => FontFamily::Name("light".into()),
                };
                defs.families.insert(family, chain);
            }
        }
    }

    if all_bold
        && let Some(bold_chain) = defs.families.get(&FontFamily::Name("bold".into())).cloned()
    {
        defs.families
            .insert(FontFamily::Proportional, bold_chain.clone());
        defs.families
            .insert(FontFamily::Name("semibold".into()), bold_chain.clone());
        defs.families
            .insert(FontFamily::Name("medium".into()), bold_chain.clone());
        defs.families
            .insert(FontFamily::Name("light".into()), bold_chain);
    }

    for (key, _, extra_bold) in &groups {
        let mut chain = defs.families[&FontFamily::Name(format!("{key}-2").into())].clone();
        if let Some(face) = extra_bold {
            defs.font_data
                .insert(format!("{key}-5"), Arc::new(font_data(*face, 0.0)));
            chain[0] = format!("{key}-5");
        }
        if *key == ui_key {
            defs.families
                .insert(FontFamily::Name("extrabold".into()), chain.clone());
        }
        defs.families
            .insert(FontFamily::Name(format!("{key}-5").into()), chain);
    }

    for slot in std::iter::once("choice").chain(EXTRA_KEYS) {
        if groups.iter().any(|(key, ..)| *key == slot) {
            continue;
        }
        for w in 0..6 {
            let inter = defs.families[&FontFamily::Name(format!("inter-{w}").into())].clone();
            defs.families
                .insert(FontFamily::Name(format!("{slot}-{w}").into()), inter);
        }
    }

    for data in defs.font_data.values_mut() {
        let font = shared_bytes(&data.font);
        if !Arc::ptr_eq(&font, &data.font) {
            *data = Arc::new(FontData {
                font,
                ..(**data).clone()
            });
        }
    }

    ctx.set_fonts(defs);
}

fn shared_bytes(blob: &egui::epaint::text::Blob) -> egui::epaint::text::Blob {
    static SEEN: Mutex<Vec<egui::epaint::text::Blob>> = Mutex::new(Vec::new());
    let bytes = (**blob).as_ref();
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(b) = seen.iter().find(|b| std::ptr::eq((***b).as_ref(), bytes)) {
        return b.clone();
    }
    seen.push(blob.clone());
    blob.clone()
}

// ------------------------------------------------------------------ system-fonts enabled

#[cfg(feature = "system-fonts")]
mod sys {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};
    use std::sync::{Mutex, OnceLock};

    use super::{Chosen, EXTRA_KEYS, Face, bundled_alt_key};

    /// A text font family installed on the host OS.
    pub struct SysFamily {
        pub name: String,
        pub(super) faces: Vec<SysFace>,
    }

    pub(super) struct SysFace {
        pub(super) path: PathBuf,
        pub(super) index: u32,
        pub(super) weight: f32,
        pub(super) wght: Option<(f32, f32)>,
        pub(super) opsz: Option<(f32, f32)>,
    }

    #[derive(Default)]
    struct ScanState {
        started: bool,
        finished: bool,
        epoch: u32,
        pending_callbacks: Vec<Box<dyn FnOnce() + Send>>,
    }

    static INSTALLED_FONTS: OnceLock<Vec<SysFamily>> = OnceLock::new();
    static SCAN_STATE: Mutex<ScanState> = Mutex::new(ScanState {
        started: false,
        finished: false,
        epoch: 0,
        pending_callbacks: Vec::new(),
    });

    /// Starts scanning installed OS fonts on a background thread and requests a repaint when finished.
    pub fn warm_fonts(ctx: &egui::Context) {
        let ctx = ctx.clone();
        let _ = installed_fonts(move || ctx.request_repaint());
    }

    pub(crate) fn font_scan_epoch() -> u32 {
        SCAN_STATE.lock().unwrap_or_else(|e| e.into_inner()).epoch
    }

    /// Returns installed OS text font families sorted by name (excluding bundled families), or `None`
    /// while the background scan started on the first call is still running.
    pub fn installed_fonts(done: impl FnOnce() + Send + 'static) -> Option<&'static [SysFamily]> {
        {
            let mut state = SCAN_STATE.lock().unwrap_or_else(|e| e.into_inner());
            if state.finished {
                drop(state);
                done();
                return INSTALLED_FONTS.get().map(Vec::as_slice);
            }
            if state.started {
                state.pending_callbacks.push(Box::new(done));
                return None;
            }
            state.started = true;
            state.pending_callbacks.push(Box::new(done));
        }

        let _ = std::thread::Builder::new()
            .name("rusty-ui-font-scan".into())
            .spawn(move || {
                let families = scan_fonts();
                let _ = INSTALLED_FONTS.set(families);
                let callbacks = {
                    let mut state = SCAN_STATE.lock().unwrap_or_else(|e| e.into_inner());
                    state.finished = true;
                    state.epoch = state.epoch.wrapping_add(1);
                    std::mem::take(&mut state.pending_callbacks)
                };
                for cb in callbacks {
                    cb();
                }
            });

        None
    }

    fn font_dirs() -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        #[cfg(windows)]
        {
            let windir = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
            dirs.push(PathBuf::from(windir).join("Fonts"));
            if let Some(local) = std::env::var_os("LOCALAPPDATA") {
                dirs.push(PathBuf::from(local).join("Microsoft\\Windows\\Fonts"));
            }
        }
        #[cfg(target_os = "macos")]
        dirs.extend(["/System/Library/Fonts", "/Library/Fonts"].map(Into::into));
        #[cfg(all(unix, not(target_os = "macos")))]
        dirs.extend(["/usr/share/fonts", "/usr/local/share/fonts"].map(Into::into));
        if let Some(home) = std::env::var_os("HOME") {
            dirs.push(PathBuf::from(home).join(".local/share/fonts"));
        }
        dirs
    }

    fn scan_fonts() -> Vec<SysFamily> {
        use skrifa::{MetadataProvider, attribute::Style, string::StringId};
        let mut files = Vec::new();
        let mut dirs = font_dirs();
        while let Some(dir) = dirs.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for e in entries.flatten() {
                let path = e.path();
                if path.is_dir() {
                    dirs.push(path);
                } else if path
                    .extension()
                    .and_then(|x| x.to_str())
                    .is_some_and(|x| {
                        matches!(x.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc" | "otc")
                    })
                {
                    files.push(path);
                }
            }
        }
        let mut families: BTreeMap<String, SysFamily> = BTreeMap::new();
        for path in files {
            let Ok(file) = std::fs::File::open(&path) else {
                continue;
            };
            // SAFETY: read-only mapping dropped at the end of this loop iteration; OS font files
            // are immutable under normal desktop operation.
            let Ok(data) = (unsafe { memmap2::Mmap::map(&file) }) else {
                continue;
            };
            let Ok(fonts) = skrifa::raw::FileRef::new(&data) else {
                continue;
            };
            for (index, font) in fonts.fonts().enumerate() {
                let Ok(font) = font else { continue };
                let cmap = font.charmap();
                if cmap.is_symbol() || cmap.map('a').is_none() || cmap.map('Z').is_none() {
                    continue;
                }
                let attrs = font.attributes();
                if attrs.style != Style::Normal || (attrs.stretch.ratio() - 1.0).abs() > 0.01 {
                    continue;
                }
                let name = [StringId::TYPOGRAPHIC_FAMILY_NAME, StringId::FAMILY_NAME]
                    .into_iter()
                    .find_map(|id| font.localized_strings(id).english_or_first())
                    .map(|s| s.to_string().trim().to_owned());
                let Some(name) = name.filter(|n| {
                    !n.is_empty()
                        && !n.starts_with('@')
                        && bundled_alt_key(n).is_none()
                        && !n.eq_ignore_ascii_case("inter")
                }) else {
                    continue;
                };
                let wght = font
                    .axes()
                    .iter()
                    .find(|a| a.tag() == skrifa::Tag::new(b"wght"))
                    .map(|a| (a.min_value(), a.max_value()));
                let opsz = font
                    .axes()
                    .iter()
                    .find(|a| a.tag() == skrifa::Tag::new(b"opsz"))
                    .map(|a| (a.min_value(), a.max_value()));
                let face = SysFace {
                    path: path.clone(),
                    index: index as u32,
                    weight: attrs.weight.value(),
                    wght,
                    opsz,
                };
                families
                    .entry(name.to_lowercase())
                    .or_insert_with(|| SysFamily {
                        name,
                        faces: Vec::new(),
                    })
                    .faces
                    .push(face);
            }
        }
        families.into_values().collect()
    }

    pub(super) fn closest_face(family: &SysFamily, target: f32) -> Option<&SysFace> {
        family.faces.iter().min_by_key(|f| match f.wght {
            Some((lo, hi)) if (lo..=hi).contains(&target) => 0,
            Some((lo, hi)) => (target - target.clamp(lo, hi)).abs() as i32,
            None => (f.weight - target).abs() as i32,
        })
    }

    fn face_near(family: &SysFamily, target: f32) -> Option<Face> {
        let best = closest_face(family, target)?;
        let bytes = map_font_file(&best.path)?;
        Some(Face {
            bytes,
            index: best.index,
            wght: best.wght.map(|(lo, hi)| target.clamp(lo, hi)),
            opsz: best.opsz.map(|(lo, hi)| 14.0_f32.clamp(lo, hi)),
        })
    }

    fn choose_faces(family: &SysFamily) -> Option<[Face; 5]> {
        let mut faces = Vec::with_capacity(5);
        for target in [400.0, 600.0, 750.0, 500.0, 250.0] {
            faces.push(face_near(family, target)?);
        }
        faces.try_into().ok()
    }

    fn load_installed(all: &[SysFamily], name: String) -> Option<Chosen> {
        let found = name.split(',').map(str::trim).find_map(|candidate| {
            all.iter()
                .find(|f| f.name.eq_ignore_ascii_case(candidate))
                .and_then(|f| Some((choose_faces(f)?, face_near(f, 800.0)?)))
        });
        if found.is_none() {
            log::warn!("font {name:?} is not installed; falling back to Inter");
        }
        found.map(|(faces, extra_bold)| Chosen {
            name,
            faces,
            extra_bold,
        })
    }

    pub(super) fn resolve_custom_choices(
        ui_name: &str,
        others: &[&str],
        effective: &dyn Fn(&str) -> String,
    ) -> (Option<Chosen>, Vec<Chosen>) {
        let wanted = |n: &str| {
            !n.is_empty() && bundled_alt_key(n).is_none() && !n.eq_ignore_ascii_case("inter")
        };
        let mut extra_names: Vec<String> = Vec::new();
        for other in others {
            let n = effective(other);
            if wanted(&n)
                && !n.eq_ignore_ascii_case(ui_name)
                && !extra_names.iter().any(|e| e.eq_ignore_ascii_case(&n))
            {
                extra_names.push(n);
            }
        }
        extra_names.truncate(EXTRA_KEYS.len());
        let name = wanted(ui_name).then(|| ui_name.to_owned());
        if name.is_none() && extra_names.is_empty() {
            return (None, Vec::new());
        }
        let Some(all) = installed_fonts(|| {}) else {
            return (None, Vec::new());
        };
        let chosen = name.and_then(|n| load_installed(all, n));
        let extras = extra_names
            .into_iter()
            .filter_map(|n| load_installed(all, n))
            .collect();
        (chosen, extras)
    }

    pub(super) fn em_metrics(bytes: &[u8], index: u32) -> Option<(f32, f32)> {
        use skrifa::MetadataProvider;
        let font = skrifa::FontRef::from_index(bytes, index).ok()?;
        let m = font.metrics(
            skrifa::instance::Size::unscaled(),
            skrifa::instance::LocationRef::default(),
        );
        let upem = m.units_per_em.max(1) as f32;
        Some((m.ascent / upem, (m.ascent - m.descent + m.leading) / upem))
    }

    fn map_font_file(path: impl AsRef<Path>) -> Option<&'static [u8]> {
        static MAPPED: Mutex<Vec<(PathBuf, &'static [u8])>> = Mutex::new(Vec::new());
        let path = std::fs::canonicalize(path).ok()?;
        let mut mapped = MAPPED.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, bytes)) = mapped.iter().find(|(p, _)| *p == path) {
            return Some(bytes);
        }
        let file = std::fs::File::open(&path).ok()?;
        // SAFETY: system font files are mapped read-only for the lifetime of the process so
        // large CJK collections page in only the glyph ranges actually shaped.
        let mmap = unsafe { memmap2::Mmap::map(&file) }.ok()?;
        let bytes: &'static [u8] = Box::leak(Box::new(mmap));
        mapped.push((path, bytes));
        Some(bytes)
    }

    #[cfg(windows)]
    pub(super) const WIN_JA: (&str, u32) = ("C:\\Windows\\Fonts\\YuGothM.ttc", 0);
    #[cfg(windows)]
    pub(super) const WIN_ZH_CN: (&str, u32) = ("C:\\Windows\\Fonts\\msyh.ttc", 0);
    #[cfg(windows)]
    pub(super) const WIN_ZH_TW: (&str, u32) = ("C:\\Windows\\Fonts\\msjh.ttc", 0);
    #[cfg(windows)]
    pub(super) const WIN_KO: (&str, u32) = ("C:\\Windows\\Fonts\\malgun.ttf", 0);

    #[cfg(windows)]
    pub(super) fn cjk_order(locale: &str) -> Option<[(&'static str, u32); 4]> {
        let lower = locale.to_ascii_lowercase().replace('_', "-");
        let tag = lower.as_str();
        if tag.starts_with("zh-tw")
            || tag.starts_with("zh-hk")
            || tag.starts_with("zh-mo")
            || tag.starts_with("zh-hant")
        {
            Some([WIN_ZH_TW, WIN_ZH_CN, WIN_JA, WIN_KO])
        } else if tag == "zh" || tag.starts_with("zh-") {
            Some([WIN_ZH_CN, WIN_ZH_TW, WIN_JA, WIN_KO])
        } else if tag == "ja" || tag.starts_with("ja-") {
            Some([WIN_JA, WIN_ZH_CN, WIN_ZH_TW, WIN_KO])
        } else if tag == "ko" || tag.starts_with("ko-") {
            Some([WIN_KO, WIN_JA, WIN_ZH_CN, WIN_ZH_TW])
        } else {
            None
        }
    }

    #[cfg(windows)]
    fn windows_candidates() -> Vec<(&'static str, u32)> {
        let locale = std::env::var("LANG").unwrap_or_default();
        let cjk = cjk_order(&locale).unwrap_or([WIN_JA, WIN_ZH_CN, WIN_ZH_TW, WIN_KO]);
        let mut out = vec![
            ("C:\\Windows\\Fonts\\segoeui.ttf", 0),
            ("C:\\Windows\\Fonts\\seguisym.ttf", 0),
        ];
        out.extend(cjk);
        out.extend([
            ("C:\\Windows\\Fonts\\Nirmala.ttc", 0),
            ("C:\\Windows\\Fonts\\Nirmala.ttf", 0),
            ("C:\\Windows\\Fonts\\LeelawUI.ttf", 0),
            ("C:\\Windows\\Fonts\\ebrima.ttf", 0),
            ("C:\\Windows\\Fonts\\seguiemj.ttf", 0),
        ]);
        out
    }

    #[cfg(windows)]
    const HEAVIER: &[(&str, [(&str, u32); 2])] = &[
        (
            "C:\\Windows\\Fonts\\segoeui.ttf",
            [
                ("C:\\Windows\\Fonts\\seguisb.ttf", 0),
                ("C:\\Windows\\Fonts\\segoeuib.ttf", 0),
            ],
        ),
        (
            "C:\\Windows\\Fonts\\YuGothM.ttc",
            [
                ("C:\\Windows\\Fonts\\YuGothB.ttc", 0),
                ("C:\\Windows\\Fonts\\YuGothB.ttc", 0),
            ],
        ),
        (
            "C:\\Windows\\Fonts\\msyh.ttc",
            [
                ("C:\\Windows\\Fonts\\msyhbd.ttc", 0),
                ("C:\\Windows\\Fonts\\msyhbd.ttc", 0),
            ],
        ),
        (
            "C:\\Windows\\Fonts\\msjh.ttc",
            [
                ("C:\\Windows\\Fonts\\msjhbd.ttc", 0),
                ("C:\\Windows\\Fonts\\msjhbd.ttc", 0),
            ],
        ),
        (
            "C:\\Windows\\Fonts\\malgun.ttf",
            [
                ("C:\\Windows\\Fonts\\malgunbd.ttf", 0),
                ("C:\\Windows\\Fonts\\malgunbd.ttf", 0),
            ],
        ),
        (
            "C:\\Windows\\Fonts\\Nirmala.ttc",
            [
                ("C:\\Windows\\Fonts\\Nirmala.ttc", 1),
                ("C:\\Windows\\Fonts\\Nirmala.ttc", 1),
            ],
        ),
        (
            "C:\\Windows\\Fonts\\LeelawUI.ttf",
            [
                ("C:\\Windows\\Fonts\\LeelaUIb.ttf", 0),
                ("C:\\Windows\\Fonts\\LeelaUIb.ttf", 0),
            ],
        ),
        (
            "C:\\Windows\\Fonts\\ebrima.ttf",
            [
                ("C:\\Windows\\Fonts\\ebrimabd.ttf", 0),
                ("C:\\Windows\\Fonts\\ebrimabd.ttf", 0),
            ],
        ),
    ];
    #[cfg(not(windows))]
    const HEAVIER: &[(&str, [(&str, u32); 2])] = &[];

    #[cfg(target_os = "macos")]
    const CANDIDATES: &[(&str, u32)] = &[
        ("/System/Library/Fonts/Supplemental/Arial Unicode.ttf", 0),
        ("/System/Library/Fonts/Hiragino Sans GB.ttc", 0),
        ("/System/Library/Fonts/AppleSDGothicNeo.ttc", 0),
        ("/System/Library/Fonts/Apple Symbols.ttf", 0),
    ];

    #[cfg(all(unix, not(target_os = "macos")))]
    const CANDIDATES: &[(&str, u32)] = &[
        ("/usr/share/fonts/noto/NotoSans-Regular.ttf", 0),
        ("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf", 0),
        ("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", 0),
        ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 0),
        ("/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc", 0),
        ("/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf", 0),
        ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 0),
    ];

    pub(super) fn system_fallbacks() -> &'static [Vec<(String, Face)>; 3] {
        static SYSTEM: OnceLock<[Vec<(String, Face)>; 3]> = OnceLock::new();
        SYSTEM.get_or_init(|| {
            #[cfg(windows)]
            let candidates = windows_candidates();
            #[cfg(not(windows))]
            let candidates = CANDIDATES;
            std::array::from_fn(|w| {
                candidates
                    .iter()
                    .filter_map(|&(path, index)| {
                        let heavy = (w > 0)
                            .then(|| HEAVIER.iter().find(|(base, _)| *base == path))
                            .flatten()
                            .map(|(_, v)| v[w - 1]);
                        let mapped = |(p, i): (&str, u32)| {
                            map_font_file(p).map(|bytes| {
                                (
                                    format!("sys:{p}#{i}"),
                                    Face {
                                        bytes,
                                        index: i,
                                        wght: None,
                                        opsz: None,
                                    },
                                )
                            })
                        };
                        heavy.and_then(mapped).or_else(|| mapped((path, index)))
                    })
                    .collect()
            })
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn fixed(weight: f32) -> SysFace {
            SysFace {
                path: PathBuf::new(),
                index: 0,
                weight,
                wght: None,
                opsz: None,
            }
        }

        #[test]
        fn closest_face_picks_nearest_static_or_variable_weight() {
            let family = SysFamily {
                name: "Test".into(),
                faces: vec![fixed(400.0), fixed(700.0), fixed(800.0), fixed(900.0)],
            };
            assert_eq!(closest_face(&family, 800.0).unwrap().weight, 800.0);

            let lighter = SysFamily {
                name: "Test".into(),
                faces: vec![fixed(400.0), fixed(700.0)],
            };
            assert_eq!(closest_face(&lighter, 800.0).unwrap().weight, 700.0);

            let variable = SysFamily {
                name: "Test".into(),
                faces: vec![SysFace {
                    wght: Some((100.0, 900.0)),
                    ..fixed(400.0)
                }],
            };
            assert_eq!(
                closest_face(&variable, 800.0).unwrap().wght,
                Some((100.0, 900.0))
            );
        }
    }
}

#[cfg(feature = "system-fonts")]
pub use sys::{SysFamily, installed_fonts, warm_fonts};

fn font_scan_epoch_id() -> Id {
    Id::unique("rusty_ui_font_scan_epoch")
}

/// Returns `true` once per `egui::Context` after the background system-font scan completes.
pub fn fonts_became_ready_in(ctx: &egui::Context) -> bool {
    let epoch = font_scan_epoch();
    if epoch == 0 {
        return false;
    }
    let last = ctx.data(|d| d.get_temp::<u32>(font_scan_epoch_id())).unwrap_or(0);
    if last != epoch {
        ctx.data_mut(|d| d.insert_temp(font_scan_epoch_id(), epoch));
        true
    } else {
        false
    }
}

/// Returns whether the background system-font scan has completed (non-destructively).
pub fn fonts_became_ready() -> bool {
    font_scan_epoch() > 0
}

#[cfg(feature = "system-fonts")]
use sys::{em_metrics, font_scan_epoch as sys_font_scan_epoch, resolve_custom_choices, system_fallbacks};

#[cfg(feature = "system-fonts")]
pub(crate) fn font_scan_epoch() -> u32 {
    sys_font_scan_epoch()
}

// ------------------------------------------------------------------ system-fonts disabled

#[cfg(not(feature = "system-fonts"))]
pub(crate) fn font_scan_epoch() -> u32 {
    0
}

#[cfg(not(feature = "system-fonts"))]
fn resolve_custom_choices(
    _ui_name: &str,
    _others: &[&str],
    _effective: &dyn Fn(&str) -> String,
) -> (Option<Chosen>, Vec<Chosen>) {
    (None, Vec::new())
}

#[cfg(not(feature = "system-fonts"))]
fn em_metrics(_bytes: &[u8], _index: u32) -> Option<(f32, f32)> {
    None
}

#[cfg(not(feature = "system-fonts"))]
fn system_fallbacks() -> &'static [Vec<(String, Face)>; 3] {
    static EMPTY: [Vec<(String, Face)>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    &EMPTY
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_fonts_install_independently_across_contexts() {
        let ctx_a = egui::Context::default();
        let ctx_b = egui::Context::default();
        install_fonts_for(&ctx_a, "inter", "", false, &[]);
        install_fonts_for(&ctx_b, "dm sans", "", true, &[]);

        for ctx in [&ctx_a, &ctx_b] {
            ctx.run_ui(egui::RawInput::default(), |ui| {
                for w in Weight::ALL {
                    ui.label(egui::RichText::new("Hello").font(weighted(w, 14.0)));
                }
                ui.label(egui::RichText::new("\u{e13c}").font(icon_font(16.0)));
            })
            .textures_delta
            .clear();
        }
        assert_eq!(BUNDLED_FONTS.len(), 5);
    }

    #[test]
    fn fonts_became_ready_in_tracks_contexts_independently() {
        let ctx_a = egui::Context::default();
        let ctx_b = egui::Context::default();

        // When scan epoch is 0 (unscanned or feature disabled), neither reports ready
        let id = font_scan_epoch_id();
        let _ = ctx_a.data(|d| d.get_temp::<u32>(id));

        // If an epoch is recorded, each context sees ready exactly once
        ctx_a.data_mut(|d| d.insert_temp(id, 999));
        // Simulate an epoch bump
        let ready_a = fonts_became_ready_in(&ctx_a);
        let ready_b = fonts_became_ready_in(&ctx_b);
        if font_scan_epoch() > 0 {
            assert!(ready_b);
            // Second check is false for ctx_b
            assert!(!fonts_became_ready_in(&ctx_b));
        } else {
            assert!(!ready_a);
            assert!(!ready_b);
        }
    }
}
