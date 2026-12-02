# Especificación de Diseño: `rusty-ui`

**Fecha:** 2026-12-02  
**Repositorio destino:** `/home/josiw/Escritorio/rusty-ui` (nuevo repositorio independiente; `/home/josiw/Escritorio/ytm-rs` permanece intacto)  
**Tamaño del trabajo:** Proyecto completo (librería de escritorio modular + shaders GPU + sistema de temas + 3 ejecutables de ejemplo)  
**Investigación base:** [ytm_rs_ui_investigation.md](file:///home/josiw/.gemini/antigravity-cli/brain/97261f2b-ead7-407f-bb12-a3b437bef469/ytm_rs_ui_investigation.md)  
**Estado:** Revisado por `builder-check` (sin ambigüedades pendientes) — pendiente de aprobación para generar el plan de implementación (`superpowers:writing-plans`).

---

## 1. Intención y Propósito (Intent & Why)

`ytm-rs` posee una capa de interfaz gráfica en Rust + `egui` inusualmente pulida para aplicaciones nativas: desenfoque *frosted glass* en tiempo real, esquinas *squircle* con antialiasing por malla, tipografía multi-peso alineada ópticamente, animaciones ágiles con curva elástica opcional, accesibilidad completa vía `AccessKit`, soporte RTL, 30 variantes estilísticas dirigidas por datos sin ramificaciones por nombre de tema y controles compuestos complejos (barra de reproducción adaptable, barra lateral colapsable a *rail*, listas virtualizadas con *drag & drop*, paleta de comandos `Ctrl+K`).

Sin embargo, hoy todo ese código vive acoplado dentro del binario de `ytm-rs` mediante `ui::App`, modelos de YouTube Music (`Track`, `Card`, `Target`, `Action`), la macro de traducción `tr!` y variables globales estáticas (`AtomicBool`, `AtomicUsize`, `AtomicU32`).

**Objetivo:** Extraer, desacoplar y estructurar todos los componentes visuales, temas, animaciones, efectos y patrones de shell de `ytm-rs` en un crate independiente llamado **`rusty-ui`** (`/home/josiw/Escritorio/rusty-ui`) para construir aplicaciones de escritorio en Rust con la misma calidad estética y experiencia de usuario, sin conocer ni arrastrar nada de la lógica interna de YouTube Music.

---

## 2. Objetivos, No-Objetivos y Anti-Objetivos

### 2.1 Objetivos (Goals)
1. **Fidelidad visual y de interacción 1:1 con `ytm-rs`:** Conservar colores exactos, curvas de animación (`SPEED = 0.65`, `ease_out`, `ease_in_out`, `ease_back`), radios, sombras, *squircles*, *frosted glass*, centrado óptico de iconos, truncamiento con tooltips automáticos y soporte completo de temas claros y oscuros.
2. **Independencia total de dominio:** Cero tipos, servicios o constantes de YouTube Music (`App`, `Track`, `Card`, `Target`, `Action`, `Backend`, `SongRating`, `tr!`).
3. **Estado de tema seguro en `egui::Context`:** Sustituir todos los `static Atomic*` de `src/theme.rs` y `src/preset.rs` por un `ThemeState` almacenado en `egui::Context`, soportando múltiples ventanas, scopes locales (`ui.with_theme(...)` / `ui.with_dark_mode(...)`) y tests unitarios concurrentes.
4. **API pública dual (Funciones + Builders):** Ofrecer funciones concisas de una línea para el uso común y structs `Builder` encadenables para personalizar colores, tamaños, radios, espaciados, iconos y gestos por instancia.
5. **Stack de escritorio llave en mano:** Estandarizar sobre Rust `edition = "2024"`, `egui = "0.37.0"` y `eframe = "0.37"` con backend OpenGL (`glow`) por defecto (habilitando *frosted glass* Dual-Kawase, fondo animado `Kawarp`, barra de título personalizada con *notch* y Mica/Acrylic en Windows 11), manteniendo `wgpu` opcional y un modo puro `egui` (`default-features = false`).
6. **Showcase y ejemplos ejecutables reales:**
   - `examples/showcase.rs`: estudio interactivo de todos los componentes, variantes, estados, modo claro/oscuro y editor de presets/colores/velocidad en vivo.
   - `examples/player_bar.rs`: demostración dedicada de la barra de reproducción de `ytm-rs` (acoplada vs píldora flotante, vinilo asomando/girando, bucle A-B, marquesina, volumen plegable, escalado responsivo).
   - `examples/desktop_shell.rs`: aplicación de referencia completa con `Titlebar` sin bordes, `CollapsibleSidebar` redimensionable, carruseles `ShelfCarousel`, lista virtualizada con reordenamiento *drag & drop*, `CommandPalette` (`Ctrl+K`) y `Toast` con `Undo`.

### 2.2 No-Objetivos (Non-Goals)
- Reproducción o decodificación de audio/vídeo (`rodio`, `symphonia`, `openh264`), controles multimedia del SO (`souvlaki`, `global-hotkey`), icono de bandeja (`tray-icon`), webviews (`wry`) o red (`reqwest`, `tokio`).
- Renderizador de letras de karaoke sincronizadas palabra por palabra (`src/ui/karaoke.rs`, `LyricStyle`).
- Motor de internacionalización empotrado (`fluent-templates`): la librería recibe cadenas `&str` del consumidor y provee structs `Labels` con valores por defecto en inglés (fácilmente sobrescribibles en español o cualquier idioma).
- Redistribuir carátulas comerciales (`assets/themes/covers/*.jpg` de `ytm-rs` quedan excluidas; las tarjetas de tema usan vistas previas procedurales).

### 2.3 Anti-Objetivos (Anti-Goals — criterios de fallo aunque compile)
- **Ramificar por ID de tema:** Ningún componente puede hacer `if preset.id == "..."`; toda diferencia visual debe expresarse mediante campos en `Preset` (auditado con un test automático equivalente a `nothing_branches_on_a_theme`).
- **Estado mutable global de proceso:** Ningún color, modo claro/oscuro ni velocidad de animación puede residir en `static` mutables/atómicos globales que contaminen tests paralelos o ventanas secundarias.
- **Depender de `[patch.crates-io]`:** `rusty-ui` debe compilar limpiamente como dependencia `path` o `git` usando `egui = "0.37.0"` y `eframe = "0.37"` oficiales de crates.io sin requerir `vendor/epaint` ni `vendor/winit`.
- **Exponer únicamente funciones posicionales de 7–9 parámetros:** Ningún componente público debe obligar a pasar booleanos u `Option` anónimos sin nombre semántico.

---

## 3. Restricciones Técnicas y Legales

### 3.1 Licencia y Obligaciones Legales
- **Licencia obligatoria del crate:** `GPL-3.0-only`. Dado que `rusty-ui` extrae y adapta código sustancial de `ytm-rs` (`GPL-3.0-only`), constituye una obra derivada bajo la Sección 0 y Sección 5 de GNU GPLv3 y **no puede licenciarse bajo MIT/Apache-2.0**.
- **Archivos legales requeridos en `/home/josiw/Escritorio/rusty-ui`:**
  - `LICENSE`: texto íntegro sin cambios de GNU GPL v3.
  - `NOTICE.md`: atribución expresa a `ytm-rs` (`https://github.com/grapedjuice/ytm-rs`) y sus autores, aviso de modificación (Sección 5a de GPLv3), aviso MIT © 2026 Better Lyrics por el algoritmo/shader `Kawarp`, y referencias a las licencias de fuentes e iconos.
  - `assets/fonts/LICENSE-*.txt`: copias intactas de las licencias **SIL Open Font License 1.1** (`Inter`, `DM Sans`, `Figtree`, `Google Sans Flex`, `Instrument Sans`) e **ISC + MIT** (`lucide.ttf`).
  - Cabecera breve de atribución y fecha de modificación en los módulos derivados de `ytm-rs` para cumplir estrictamente la Sección 5a de GPL-3.0.

### 3.2 Presets Incluidos vs Compatibilidad Externa
- **Presets incluidos de serie (`assets/presets/*.json`):** Solo presets con autoría limpia y sin activos de terceros dudosos:
  1. `rusty-ui.json` (basado en `ytm-rs.json`: fondo `kawarp`, sidebar `glass`, radio medio; acepta `"ytm-rs"` como alias de retrocompatibilidad).
  2. `classic.json` (basado en `classic.json` de `ytm-rs`: estética sobria oscura estilo YouTube Music clásico).
  3. `fluent.json` (basado en `fluent.json` de `ytm-rs`: estilo Windows 11 WinUI 3, esquinas suaves, controles sutiles).
  4. Cinco presets originales creados para demostrar todas las capacidades paramétricas del motor sin copiar repositorios comunitarios sin licencia explícita:
     - `liquid-glass.json` (píldora flotante, `frost` intenso en top bar/menús/diálogos/barra, `squircle: true`).
     - `vinyl-studio.json` (disco de vinilo giratorio asomando en la barra, sombras cálidas, cifras tabulares).
     - `material-tonal.json` (chips `tonal`, `accent_controls: true`, `controls.spring: true`, `morph_loader: true`).
     - `minimal-ink.json` (fondo sólido, chips `outline`, separadores finos, alto contraste en claro y oscuro).
     - `spotlight-stage.json` (gradiente de acento, `bar_layout: song_middle`, `progress_at: above_transport`).
- **Compatibilidad 100 % con JSON de `ytm-rs`:** `Preset::from_json_str(&str)` aceptará cualquier archivo `.json` de `ytm-rs` (usando `#[serde(default)]` e ignorando de forma segura el bloque `lyrics` mediante `serde::de::IgnoredAny` mientras mantiene `deny_unknown_fields` en los structs de UI para detectar errores de escritura).

### 3.3 Compatibilidad de Plataforma y Compilación
- **MSRV / Edición:** Rust `edition = "2024"` (compatible con el toolchain actual del entorno, >= 1.85 / 1.95).
- **Sin dependencias C problemáticas en el build por defecto en Linux:** A diferencia de `ytm-rs` (que enlaza `openssl` vendored, `gtk`, `webkit2gtk`, `alsa` y `dbus`), `rusty-ui` **no incluirá `openssl`, `gtk`, `alsa` ni `dbus` por defecto**. En Linux, el modo claro/oscuro del sistema se lee directamente de `eframe`/`winit` (`ctx.system_theme()`), dejando el listener de `org.freedesktop.portal.Settings` vía `dbus` tras una feature opcional `linux-portal` para no exigir `libdbus-1-dev` al compilar.

---

## 4. Enfoques Considerados y Decisión Tomada

1. **Opción 1 — Crate único modular con estado en `egui::Context` y API dual (Elegida):** Un único crate en `/home/josiw/Escritorio/rusty-ui` con módulos claros (`theme/`, `effects/`, `utils/`, `components/`, `desktop.rs`), `ThemeState` en `egui::Context`, helpers rápidos + `Builder`s y stack `eframe`/`glow` activo por defecto detrás de Cargo features. Elegida porque preserva toda la integración interna de efectos (`frost` en tarjetas, menús, diálogos, toasts y barra) sin indirecciones artificiales y ofrece una sola dependencia limpia.
2. **Opción 2 — Workspace Multi-Crate (`theme`, `effects`, `widgets`, `shell`):** Descartada porque en `ytm-rs` los widgets atómicos (`card`, `menu_popup`) consumen directamente el shader `frost`, lo que forzaría traits puente innecesarios y 5 manifiestos `Cargo.toml`.
3. **Opción 3 — Extracción procedural directa con `Atomic*` globales:** Descartada porque mantiene listas largas de parámetros posicionales, impide personalizar widgets puntuales sin mutar el tema global y rompe aislamiento entre ventanas y tests paralelos.

---

## 5. Arquitectura Detallada de `rusty-ui`

### 5.1 Estructura Exacta del Repositorio

```text
/home/josiw/Escritorio/rusty-ui/
├── Cargo.toml
├── build.rs                         # Embebe assets/presets/*.json en OUT_DIR y valida nombres
├── LICENSE                          # GPL-3.0-only
├── NOTICE.md                        # Atribuciones legales completas
├── README.md                        # Guía de integración, features, ejemplos y licencia
├── assets/
│   ├── fonts/                       # Inter (5 pesos), DMSans, Figtree, GoogleSansFlex, InstrumentSans, lucide.ttf + LICENSE-*.txt
│   └── presets/                     # 8 presets JSON limpios embebidos de serie
├── docs/
│   └── superpowers/
│       ├── specs/
│       │   └── 2026-12-02-rusty-ui-design.md
│       └── plans/
│           └── 2026-12-02-rusty-ui-implementation.md
├── src/
│   ├── lib.rs                       # Re-exports, prelude, traits ThemeContextExt y ThemeUiExt
│   ├── theme/
│   │   ├── mod.rs                   # ThemeState, ThemeRef, Appearance, AccentSource, install(), with_theme()
│   │   ├── colors.rs                # Tokens semánticos, glass/glass_panel/panel, premultiplied lerp, WCAG contrast/on_fill/deepen, FileTheme
│   │   ├── typography.rs            # Weight (6 pesos), fuentes embebidas, escáner opcional skrifa + alineación de métricas CJK
│   │   ├── animations.rs            # SPEED (0.65), anim/anim_bool/anim_bool_soft/anim_bool_linear, curvas ease_out/in_out/back, ANIM_OFF, módulo arrive
│   │   └── presets.rs               # Preset y todos sus sub-structs declarativos + carga JSON + registro extensible en runtime
│   ├── effects/
│   │   ├── mod.rs
│   │   ├── gradients.rs             # vgradient, hgradient, multi_hgradient, picture_wash (rampa 2x2), overlay_light, squircle, fill_rounded, paint_squircle_image
│   │   ├── shadows.rs               # soft_shadow, soft_shadow_placed, disc_shadow
│   │   ├── blur.rs                  # Frost, install_glass/destroy_glass/glass_ready/frost/frost_bright (Dual-Kawase 6 niveles en glow + no-op seguro sin glow)
│   │   └── backdrop.rs              # KawarpBackground (GLSL glow + WGSL wgpu opcional), Art (paleta + box blur 64x64), Windows 11 Mica/Acrylic
│   ├── utils/
│   │   ├── mod.rs
│   │   ├── icons.rs                 # Constantes icon::*, Icon enum/newtype (Glyph | Svg), icon_at (mesh_bounds + centroide Play), icon_turned, rasterizador SVG (vector.rs), heart, dislike
│   │   ├── text.rs                  # bidi (visual, job_based, rtl_base), galley/galley_wrapped, is_elided, faded_text_at, time_galley/digits_at, fold/has_words (NFD)
│   │   └── input.rs                 # pointer_on, named (AccessKit), focus_ring, HoldGesture, SmoothWheel (Glide), Autoscroll, SeekWheel, TouchSwipe
│   ├── components/
│   │   ├── mod.rs
│   │   ├── buttons.rs               # IconButton, Pill, MoreButton, PlayPauseButton, HoldPill
│   │   ├── cards.rs                 # MediaCard, SurfaceCard, SettingsSection (con SettingsFilter), SettingRow, GalleryCard, SelectableTile, StripeTile, ProgressCard, HeroHeader, BannerHeader, FeaturedCard, Skeleton, MorphLoader
│   │   ├── inputs.rs                # TextField, SearchInput, InlineFilterBox, Toggle, SwitchRow, Checkbox, SegmentedControl, Slider, VolumeSlider, Stepper, Select, ColorPicker, EqualizerBands
│   │   ├── badges.rs                # Chip, CutoutBadge, Keycap, ShortcutKeys, StatusBadge, PlayingEqualizer, Avatar, SpinningDisc
│   │   ├── tooltips.rs              # ElidedText, LinkedText, FloatingHint, TimeToggle, SeekTooltip, MiniMarkdown
│   │   ├── menus.rs                 # menu_popup, right_click_menu, context_popup, menu_body, menu_divider, menu_action, menu_choice, menu_icon_strip
│   │   ├── dialogs.rs               # ModalDialog, ConfirmDialog, CommandPalette (con fuzzy_score), ShortcutRecorderModal, Toast, FloatingActionBar
│   │   ├── navigation.rs            # CollapsibleSidebar, NavItemWidget, EdgeResizeHandle, TopBar (con sugerencias desplegables), ShelfHeader, ShelfCarousel (h_scroll), SplitModalSheet
│   │   ├── lists.rs                 # visible_rows, visible_rows_gap, MediaRow, RowDrag<T> (reordenamiento virtualizado + drop targets), ListSelection
│   │   └── player_bar.rs            # PlaybackBar, PlaybackState, TrackMeta, RepeatMode, AbRange, PlaybackBarOutput
│   └── desktop.rs                   # Runner eframe `DesktopApp` / `run_desktop`, Titlebar sin marco + notch curvo + bordes resize, FramePacer
└── examples/
    ├── showcase.rs                  # Galería completa de componentes + editor de tema/preset/acento/velocidad en vivo
    ├── player_bar.rs                # Ejemplo puntual de la barra de reproducción de ytm-rs con conmutador de presets y modos
    └── desktop_shell.rs             # Ejemplo de aplicación completa de escritorio lista para reutilizar como plantilla
```

### 5.2 Matriz de Feature Flags (`Cargo.toml`)

```toml
[features]
default = ["desktop", "glow", "art-palette", "system-fonts", "os-backdrop"]

# Soporte de carga de imágenes (PNG/JPEG/WebP en egui::Image)
images = ["dep:egui_extras"]

# Extracción de acento cromático y textura 64x64 desenfocada desde portadas/imágenes
art-palette = ["images", "dep:image"]

# Shaders OpenGL: desenfoque real Dual-Kawase (`frost`) y fondo animado `Kawarp`
glow = ["dep:eframe"]

# Shader `Kawarp` sobre WebGPU/Vulkan/Metal (`frost` usa automáticamente el fallback translúcido sólido)
wgpu = ["dep:eframe", "dep:wgpu", "eframe/wgpu_no_default_features"]

# Escaneo asíncrono de fuentes del sistema y alineación de línea base para fallbacks CJK
system-fonts = ["dep:skrifa", "dep:memmap2"]

# Ventana nativa eframe, barra de título personalizada con notch, portapapeles, AccessKit, X11/Wayland
desktop = [
    "glow",
    "images",
    "eframe/glow",
    "eframe/default_fonts",
    "eframe/links",
    "eframe/clipboard",
    "eframe/accesskit",
    "eframe/persistence",
    "eframe/wayland",
    "eframe/x11",
]

# Integración opcional con el SO (Mica/Acrylic y acento DWM en Windows 11, semáforos en macOS)
os-backdrop = ["dep:windows", "dep:objc2", "dep:objc2-app-kit", "dep:objc2-foundation"]

# Opcional en Linux: escucha en vivo de org.freedesktop.portal.Settings vía libdbus
linux-portal = ["dep:dbus"]
```

> **Invariante de compilación:** Tanto `cargo check --no-default-features` (modo puro `egui`) como `cargo check --all-targets` (`default`) y `cargo clippy --locked --all-targets -- -D warnings` deben compilar sin un solo warning.

---

## 6. Diseño de los Subsistemas Clave y Contratos Públicos

### 6.1 Estado de Tema en `egui::Context` (`src/theme/`)

En lugar de estáticos globales, `rusty-ui` guarda un `Arc<ThemeState>` en `ctx.data_mut` bajo una clave interna única, más una pila opcional `Vec<ThemeOverride>` en memoria temporal para scopes anidados:

```rust
pub struct ThemeState {
    pub appearance: Appearance,          // System | Light | Dark
    pub light: bool,                     // Modo efectivo resuelto en este frame/scope
    pub preset: Arc<Preset>,             // Preset declarativo activo
    pub accent: Color32,                 // Color de acento efectivo actual
    pub accent_source: AccentSource,     // Preset | System | File | Custom(Color32)
    pub file_theme: Option<FileTheme>,   // Sobrescritura opcional desde theme.conf
    pub anim_speed: f32,                 // 1.0..=4.0 o ANIM_OFF (1000.0)
    pub glass_enabled: bool,             // Activa/desactiva el desenfoque real frost
    pub font_choice: String,             // Vacío = fuente del preset; o nombre de fuente
    pub custom_presets: Vec<Arc<Preset>>,// Presets adicionales registrados por la app
}
```

- **Inicialización:** `rusty_ui::install(ctx: &egui::Context)` instala fuentes embebidas (`Inter` + 4 familias + `Lucide`), configura `egui::Style` / `Visuals` e inserta `ThemeState::default()`. Si se usa `rusty_ui::desktop::run(...)`, esto ocurre automáticamente junto con `effects::blur::install_glass(gl)`.
- **Acceso rápido en cualquier widget:**
  - `ui.theme() -> Theme` (handle barato `Clone` con acceso directo a `tokens` calculados: `bg()`, `surface_fill()`, `menu_fill()`, `menu_fill_solid()`, `text()`, `text_dim()`, `text_faint()`, `on_text()`, `on_fill(c)`, `glass(a)`, `glass_panel(a)`, `panel(a)`, `accent()`, `preset()`).
  - **Scopes locales (`Now Playing` o tarjetas oscuras sobre página clara):**
    `ui.with_dark_mode(|ui| { ... })` y `ui.with_accent(custom_color, |ui| { ... })` empujan un override temporal durante el closure y restauran `egui::Visuals` al salir.
- ** Estado GPU (`GlassGl` en `effects/blur.rs`):** En lugar de un `OnceLock<Mutex<Option<GlassGl>>>` global único por proceso, el estado OpenGL del pipeline Dual-Kawase se guarda por contexto (en `egui_glow::CallbackFn` / recursos asociados al `egui::Context` o mapa indexado por `Context`), con limpieza segura en `on_exit`.

### 6.2 Convención de API Pública de Componentes (Dual API + Overrides)

Todos los componentes siguen tres reglas uniformes:
1. **Atajo funcional + Builder:**
   - Función rápida para el caso habitual:
     `pub fn pill(ui: &mut Ui, label: &str, primary: bool) -> Response`
     `pub fn icon_button(ui: &mut Ui, icon: impl Into<Icon>, name: &str) -> Response`
     `pub fn toggle(ui: &mut Ui, on: &mut bool, a11y_name: &str) -> Response`
   - Builder completo para personalización fina:
     ```rust
     Pill::new("Desplegar")
         .icon(icon::SPARKLES)
         .primary(true)
         .accent(Color32::from_rgb(56, 189, 248))
         .height(42.0)
         .radius(12.0)
         .padding_x(22.0)
         .hold_to_confirm(Duration::from_millis(600), "Mantén pulsado para confirmar")
         .show(ui)
     ```
2. **Precedencia de estilos clara:** `Override explícito en el Builder` > `FileTheme (theme.conf)` > `Preset activo en ThemeState` > `Defaults base`.
3. **Accesibilidad obligatoria:** Todo widget pintado a mano registra `WidgetInfo` (`Role::Button`, `Role::CheckBox`, `Role::Slider`, `Role::ListBoxOption`) mediante `utils::input::named(...)`, dibuja `focus_ring` cuando tiene foco de teclado y usa `pointer_on` cuando puede quedar bajo capas flotantes finas.

### 6.3 Desacoplamiento de Componentes Compuestos

Para eliminar por completo `App`, `Track`, `Card` y `Vec<Action>` manteniendo el 100 % de las prestaciones visuales:

1. **`MediaCard<'a>` (`components/cards.rs`):**
   - Recibe `title: &'a str`, `subtitle: &'a str`, `image: Option<ImageSource<'a>>` (o closure pintor custom para previews procedurales), `.round(bool)`, `.links(&[TextLink<'a>])`, `.active(Option<bool>)` (`Some(true)` = reproduciendo/activo muestra pausa; `Some(false)` = cargado en pausa), `.download_progress(Option<f32>)`, `.context_menu(|ui| ...)`.
   - Devuelve `CardResponse { pub response: Response, pub clicked: bool, pub play_clicked: bool, pub link_clicked: Option<usize> }`.

2. **`MediaRow<'a>` + `VirtualList` + `RowDrag<T>` (`components/lists.rs`):**
   - `visible_rows` y `visible_rows_gap` reciben el número de elementos, la altura de fila y `FnMut(&mut Ui, usize)`.
   - `MediaRow` recibe `MediaRowProps<'a>` (índice o imagen, título, `badge: Option<char>`, subtítulo con `links: &[TextLink<'a>]`, columnas secundarias opcionales como álbum/conteo, duración o texto derecho, estado `current`, `playing`, `liked: Option<RatingState>`, `selected: Option<bool>`, `removable_on_hover: bool`, `.context_menu(|ui| ...)`).
   - Devuelve `MediaRowResponse` con banderas claras para clic principal, toggle de rating, enlace clicado, columna clicada y botón quitar.
   - `RowDrag<T: Clone>` parametriza el motor de `row_drag.rs` sobre cualquier payload `T` y recibe un closure `paint_ghost: impl FnOnce(&mut Ui, &T)` para el fantasma flotante de `320×56`.

3. **`CommandPalette<Id, Group>` (`components/dialogs.rs`):**
   - El consumidor mantiene una instancia `CommandPalette<MyCmd, MyGroup>` en su estado.
   - Llama `palette.intercept_shortcut(ctx, blocked)` al inicio del frame y `palette.show(ctx, &items)` que devuelve `Option<MyCmd>`, conservando el ranking difuso `fuzzy_score`, historial MRU y `AccessKit` `active_descendant`.

4. **`CollapsibleSidebar` y `TopBar` (`components/navigation.rs`):**
   - `CollapsibleSidebar` recibe `&mut SidebarState` (`collapsed: bool`, `width: Option<f32>`) y closures/items para la cabecera/logo, ítems de navegación primarios (`NavEntry` con icono, etiqueta, seleccionado, badge opcional), sección central desplazable (con soporte de drop targets de `RowDrag<T>`) y pie fijo, más `EdgeResizeHandle` opcional.
   - `TopBar` compone historial atrás/adelante, botón refrescar vectorial, `SearchInput` centrable o alineado con dropdown animado de sugerencias (`attached` o flotante con `frost`) y ranura derecha/avatar que se integra automáticamente en el *notch* de `Titlebar` cuando está activo.

5. **`PlaybackBar<'a>` (`components/player_bar.rs`):**
   - Desacopla las ~740 líneas de `shell.rs:player_bar` en un componente limpio de primer nivel alimentado por:
     - `state: &mut PlaybackState` (`playing: bool`, `buffering: bool`, `position: f32`, `duration: f32`, `volume: f32`, `muted_restore: Option<f32>`, `shuffle: bool`, `repeat: RepeatMode`, `rating: Option<TrackRating>`, `ab_loop: Option<AbRange>`, `show_remaining: bool`, `expanded: bool`, `seek_wheel: SeekWheel`).
     - `track: Option<TrackMeta<'a>>` (`title`, `explicit_badge: Option<char>`, `artists: &[TextLink<'a>]`, `album: Option<TextLink<'a>>`, `cover: Option<ImageSource<'a>>`).
     - `backdrop_art: Option<&KawarpBackground>` (para `bar_cover_alpha` cuando el preset tiñe la barra con la portada desenfocada).
     - Closures opcionales para menú contextual de pista y botones adicionales a la derecha (cola, letras, dispositivos, mini-player).
   - Devuelve `PlaybackBarOutput` con todos los eventos disparados en ese frame (`toggle_play`, `prev`, `next`, `seek_to: Option<f32>`, `volume_changed: Option<f32>`, `toggle_shuffle`, `cycle_repeat`, `rating_action`, `ab_loop_changed`, `open_link`, `toggle_expanded`).
   - Conserva **todos** los detalles de `ytm-rs`: modo `Docked` y `Floating` (píldora con `frost` y sombra), barra de progreso `Top` / `Bottom` / `AboveTransport`, labio invisible de captura `SEEK_LIP` (`6px`), perilla circular o píldora con punto interior, gradiente multi-parada, bucle A-B con menú contextual en clic derecho, disco de vinilo deslizándose y girando tras la carátula (`disc_secs`) o carátula como disco (`thumb_disc_secs`), marquesina suave al pasar el ratón con desvanecimiento lateral y plegado progresivo en ventanas estrechas (`tight` -> volumen en popup -> ocultación de tiempo).

---

## 7. Especificación de Ejemplos y Aplicación Showcase

1. **`examples/showcase.rs` (`cargo run --example showcase`):**
   - Usa `rusty_ui::desktop::run` con barra de título propia y sidebar colapsable real de `rusty-ui`.
   - **Panel de control global siempre accesible:** selector de los 8 presets integrados + botón para cargar un `.json` externo, conmutador `System / Dark / Light`, selector de color de acento (`ColorPicker` + extracción automática desde imágenes procedurales generadas en memoria con `Art::from_color_image`), toggle de `frost` glass, control de velocidad de animación (`1x..4x` + `Off`) y botón `Ctrl+K` para abrir `CommandPalette`.
   - **Páginas del catálogo:**
     - *Overview & Themes:* tarjetas `GalleryCard` de presets, fondos `Kawarp` interactivos, muestras de `Tokens` y contraste WCAG.
     - *Buttons & Badges:* todas las variantes de `Pill`, `IconButton` (con giro), `HoldPill` (mantener pulsado), `PlayPauseButton` (morph + buffering), `Chip` (los 5 estilos + segmentado), `CutoutBadge`, `Keycap`, `Avatar`, `PlayingEqualizer`.
     - *Inputs & Audio Controls:* `TextField` (1 línea y multilínea), `SearchInput` (3 variantes), `Toggle`, `SwitchRow`, `Checkbox`, `SegmentedControl`, `Slider` (normal y bipolar con reset doble clic), `VolumeSlider`, `Stepper`, `Select` desplegable, `ColorPicker` y el ecualizador gráfico de 10 bandas `EqualizerBands`.
     - *Cards, Carousels & Skeletons:* `ShelfCarousel` (`h_scroll` arrastrable con ratón/táctil y flechas paginadas), `MediaCard` cuadradas y redondas, `FeaturedCard`, `StripeTile`, `ProgressCard`, `HeroHeader`, `Skeleton` y `MorphLoader`.
     - *Lists & Drag-and-Drop:* lista virtualizada de 5.000 filas con `InlineFilterBox` (insensible a acentos), selección múltiple `Shift`/`Ctrl` + `FloatingActionBar` y reordenamiento en vivo con `RowDrag`.
     - *Overlays, Menus & Modals:* `menu_popup` / `right_click_menu`, `ConfirmDialog` (normal y destructivo), `SplitModalSheet` (ajustes adaptables <860px con búsqueda filtrada en vivo), `CommandPalette`, `ShortcutRecorderModal`, `MiniMarkdown` y `Toast` con acción `Undo`.
2. **`examples/player_bar.rs` (`cargo run --example player_bar`):**
   - Ventana enfocada específicamente en el componente `PlaybackBar` sobre un lienzo con fondo `Kawarp` reactivo a una onda simulada.
   - Controles superiores para alternar en un clic entre presets (`rusty-ui` acoplada, `liquid-glass` píldora flotante esmerilada, `vinyl-studio` vinilo giratorio, `spotlight-stage` progreso sobre transporte), simular estado `playing` / `buffering`, probar el bucle A-B (clic derecho en la barra de progreso), ver la marquesina en títulos largos y redimensionar para observar el colapso responsivo.
3. **`examples/desktop_shell.rs` (`cargo run --example desktop_shell`):**
   - Plantilla limpia (~250 líneas) de una aplicación de escritorio genérica (gestor de proyectos/colecciones) usando `Titlebar`, `CollapsibleSidebar` con *drag-to-folder*, `TopBar` con buscador, `ShelfCarousel` y `Toast`, demostrando que `rusty-ui` sirve para cualquier app de escritorio más allá de reproductores de música.

---

## 8. Qué Queda a Criterio del Implementador (Left to the Builder)

- Subdivisión interna en submódulos privados cuando un archivo de `src/components/` supere ~700 líneas (p. ej. `components/inputs/slider.rs`), siempre que `components/<modulo>.rs` re-exporte la superficie pública definida arriba.
- Generación procedural en memoria de las imágenes de muestra (gradientes geométricos/ondas matemáticas `ColorImage`) para los ejemplos `showcase`, `player_bar` y `desktop_shell`, evitando incluir binarios PNG/JPG pesados en el repo.
- Nombres exactos de los métodos secundarios en structs `Labels` (manteniendo valores `Default` en inglés americano coherentes con la guía de estilo original).
- Estrategia de pruebas unitarias por módulo: portar y adaptar todos los tests existentes de `ytm-rs` (contraste/colores, `FileTheme`, `bidi` RTL, truncamiento `is_elided`, cifras tabulares `time_galley`, squircle finito, `pointer_on` multicapa, paginación y gestos táctiles/ratón de `h_scroll`, `fuzzy_score`, `HoldGesture`, `SeekWheel`, `Glide`, `Preset` sin ramificaciones por ID) asegurando que corran en paralelo sin estado global compartido.
