# Umsetzung in GPUI / GPUI Kit

Tracewerk baut auf GPUI (Zeds GPU-beschleunigtem UI-Framework: Metal unter macOS, Vulkan/Blade unter Linux, DirectX unter Windows) und GPUI Kit auf. GPUI Kit ist der neue Name von gpui-component (Crate `gpui-kit`, Import `gpui_kit::component::…`, aktuell v0.13). Die API ändert sich noch häufig: Versionen in `Cargo.toml` festpinnen und die Codebeispiele unten als Skizze gegen den gepinnten Stand prüfen.

## Was GPUI Kit übernimmt, was selbst gebaut wird

| Tracewerk-Teil | Baustein |
|---|---|
| Fenster, Overlays, Dialoge | `Root` (Pflicht als oberste View), Dialog/Notification über `Root` |
| Titelleiste | `TitleBar` (Drag-Fläche, native Ampel-Buttons unter macOS, eigene Fensterbuttons unter Linux/Windows), Inhalt selbst |
| Rail | eigenes `v_flex` mit `Button::new(..).ghost().icon(..)` |
| Explorer, Inspector, Arbeitsfläche | `DockArea` mit linkem/rechtem Dock und Center-Panel - resizable, ein-/ausblendbar, Layout speicherbar |
| Explorer-Baum | `Tree` + `TreeState` mit eigener Zeile (siehe TreeRow) |
| Tabs der Arbeitsfläche | `TabBar` / `Tab` |
| Filter, Buttons, Segmente | `Button`, `ButtonGroup`, `Input`, `Kbd`, `Tooltip` |
| Listen im Inspector, Command Palette | `List` + `ListDelegate` (virtualisiert) |
| Anforderungstabellen | `Table` + `TableDelegate` (zeilenvirtualisiert) |
| Trace-Graph | **eigen**: `Element` bzw. `canvas` mit `PathBuilder` (Bezier-Links) und `paint_quad` (Knoten) |
| Coverage-Matrix | **eigen**: zellvirtualisiertes `Element` (siehe CoverageMatrix) |
| Coverage-Badges, Mini-Leisten | **eigen**: kleine `RenderOnce`-Elemente |
| Statusleiste | eigenes `h_flex` am unteren Rand, 24 px |

## Theme: Tokens → GPUI-Kit-Theme

Die Tokens liegen fertig übersetzt in **`tracewerk-theme.json`** (in diesem Design-System unter Files): ein Theme-Set mit `Tracewerk Dark` und `Tracewerk Light` im Format der GPUI-Kit-Themes (`colors` mit gepunkteten Schlüsseln, dazu `font.family`, `font.size`, `mono_font.*`, `radius`, `radius.lg`, `shadow`). Schlüssel, die eure Version nicht kennt, werden ignoriert - trotzdem einmal gegen das Theme-Schema des gepinnten Stands prüfen.

| Token | Theme-Schlüssel |
|---|---|
| `bg-0` | `background` |
| `bg-1` | `sidebar.background`, `title_bar.background`, `tab_bar.background`, `popover.background`, `list.background`, `table.background` |
| `bg-2` | `muted.background`, `secondary.background`, `list.hover.background`, `table.hover.background` |
| `bg-3` | `secondary.hover.background`, `sidebar.accent.background` |
| `line` | `border`, `title_bar.border`, `sidebar.border`, `table.row.border`, `window.border` |
| `line-strong` | `input.border`, Scrollbar-Thumb |
| `ink` / `ink-muted` | `foreground` / `muted.foreground`, `tab.foreground`, `table.head.foreground` |
| `accent` / `accent-ink` | `primary.background` / `primary.foreground`, `link.foreground`, `caret`, `info.*` |
| `accent-soft` | `selection.background`, `list.active.background`, `table.active.background` |
| `focus` | `ring`, `list.active.border`, `table.active.border` |
| `covered` / `partial` / `uncovered` | `success.*` / `warning.*` / `danger.*` |
| `suspect` und alle `*-soft` | **nicht im Theme** → eigene `Coverage`-Palette (unten) |

## Start, Schriften, Theme laden

```rust
use gpui::*;
use gpui_kit::component::{ActiveTheme as _, Root, Theme, ThemeMode, ThemeRegistry, TitleBar};
use std::borrow::Cow;

fn main() {
    application().with_assets(Assets).run(|cx: &mut App| {
        gpui_kit::init(cx);

        cx.text_system().add_fonts(vec![
            Cow::Borrowed(include_bytes!("../assets/fonts/Inter-Regular.ttf").as_slice()),
            Cow::Borrowed(include_bytes!("../assets/fonts/Inter-SemiBold.ttf").as_slice()),
            Cow::Borrowed(include_bytes!("../assets/fonts/JetBrainsMono-Medium.ttf").as_slice()),
        ]).expect("fonts");

        theme::install(cx);          // Tracewerk-Theme registrieren und anwenden
        coverage::init(cx);          // eigene Zustandsfarben als Global
        keymap::bind(cx);            // Ctrl/⌘ K, J/K, G/M/D, I, S, F5

        let opts = WindowOptions {
            titlebar: Some(TitleBar::title_bar_options()),
            window_min_size: Some(size(px(1024.), px(640.))),
            ..Default::default()
        };
        cx.open_window(opts, |window, cx| {
            let app = cx.new(|cx| Workspace::new(window, cx));
            cx.new(|cx| Root::new(app, window, cx))
        }).unwrap();
    });
}
```

Theme in der Entwicklung per Datei-Watch (Live-Reload beim Feintuning), im Release aus der eingebetteten JSON:

```rust
pub fn install(cx: &mut App) {
    #[cfg(debug_assertions)]
    if let Err(err) = ThemeRegistry::watch_dir("./themes".into(), cx, |cx| apply(cx)) {
        log::error!("theme watch: {err}");
    }
    #[cfg(not(debug_assertions))]
    ThemeRegistry::global_mut(cx).load_themes_from_str(include_str!("../themes/tracewerk-theme.json"));
    apply(cx);
}

fn apply(cx: &mut App) {
    let dark = cx.window_appearance().is_dark(); // oder Nutzereinstellung
    let name = if dark { "Tracewerk Dark" } else { "Tracewerk Light" };
    if let Some(cfg) = ThemeRegistry::global(cx).themes().get(name).cloned() {
        Theme::global_mut(cx).apply_config(&cfg);
    }
    cx.refresh_windows();
}
```

Die Methode zum Laden aus einem String heißt je nach Version anders; notfalls die JSON beim Build nach `themes/` kopieren und auch im Release `watch_dir` auf ein Ressourcenverzeichnis zeigen lassen.

## Eigene Zustandsfarben

```rust
pub struct Coverage { pub covered: Hsla, pub covered_soft: Hsla, pub partial: Hsla, pub partial_soft: Hsla,
                      pub uncovered: Hsla, pub uncovered_soft: Hsla, pub suspect: Hsla, pub suspect_soft: Hsla }
impl Global for Coverage {}

impl Coverage {
    pub fn dark() -> Self { Self {
        covered: rgb(0x3fd6a4).into(), covered_soft: rgb(0x0c3a37).into(),
        partial: rgb(0xf2b84b).into(), partial_soft: rgb(0x3a2f14).into(),
        uncovered: rgb(0xff7d6e).into(), uncovered_soft: rgb(0x3d1c22).into(),
        suspect: rgb(0xb9a2ff).into(), suspect_soft: rgb(0x2a2350).into() } }
    pub fn light() -> Self { Self {
        covered: rgb(0x0a7a55).into(), covered_soft: rgb(0xdcf3e9).into(),
        partial: rgb(0x8f5a00).into(), partial_soft: rgb(0xfbefd6).into(),
        uncovered: rgb(0xb8321f).into(), uncovered_soft: rgb(0xfbe3df).into(),
        suspect: rgb(0x5e45c4).into(), suspect_soft: rgb(0xece6fd).into() } }
}

pub trait ActiveCoverage { fn coverage(&self) -> &Coverage; }
impl ActiveCoverage for App { fn coverage(&self) -> &Coverage { self.global::<Coverage>() } }
// bei jedem Theme-Wechsel: cx.set_global(if cx.theme().mode.is_dark() { Coverage::dark() } else { Coverage::light() });
```

## Fensteraufbau

```rust
impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex().size_full().bg(cx.theme().background).text_color(cx.theme().foreground)
            .child(self.title_bar.clone())                       // TitleBar, 40 px
            .child(h_flex().flex_1().min_h_0()
                .child(self.rail(cx))                            // 48 px, border_r_1
                .child(self.dock_area.clone()))                  // Explorer | Center | Inspector
            .child(self.status_bar(cx))                          // 24 px, border_t_1
            .children(Root::render_dialog_layer(window, cx))
            .children(Root::render_notification_layer(window, cx))
    }
}
```

- **Dock:** Explorer als linkes Dock (Startbreite 280, min. 220), Inspector rechts (360, min. 300), Center mit den Tabs Trace-Graph · Matrix · Dokument · Impact. Dock-Layout beim Beenden serialisieren.
- **Titelleiste:** unter macOS 72 px Einzug für die Ampel-Buttons; Command-Palette-Trigger mittig als `Button` mit `Kbd`.
- **Panelgrenzen:** 1 px `border` (`line`), keine Schatten; Schatten nur bei Popover, Palette, Kontextmenü (`shadow: true` im Theme betrifft nur diese).
- **Größen:** Bedienelemente mit `.small()` → 28 px; Zeilen in `Tree`, `List`, `Table` auf 28 px setzen.

## Trace-Graph

- Eigenes `Element`: in `prepaint` sichtbare Knoten/Links aus Layout + Pan/Zoom bestimmen, in `paint` Knoten als `paint_quad` (Fill `bg-1`, Rand `line` bzw. `accent`, Radius 6) und Text über `window.text_system().shape_line(..)`.
- Links mit `PathBuilder::stroke(px(1.25))` und `cubic_bezier_to(..)`, Pfad 2 px `accent`, Suspect 2 px `suspect` gestrichelt (falls eure GPUI-Version keine Dash-Option hat: Kurve in Segmente zerlegen).
- Layout (Spalten pro Ebene, Barycenter-Sortierung, Kantenkreuzungen minimieren) in `cx.background_spawn`, Ergebnis per `cx.notify()` übernehmen - nie im Render-Pfad.
- Hover über `on_mouse_move` + Hit-Test im Element; Pfad-Hervorhebung als Zustand im Modell, nicht im Element.

## Tastatur

Alle Aktionen als `actions!(tracewerk, [OpenPalette, NextReq, PrevReq, ShowGraph, ShowMatrix, ShowDoc, ToggleInspector, MarkVerified, Reanalyze])`, gebunden mit `cx.bind_keys([KeyBinding::new("secondary-k", OpenPalette, None), KeyBinding::new("j", NextReq, Some("Workspace")), …])`. `secondary` ist ⌘ unter macOS und Ctrl sonst. Die Command Palette listet genau diese Aktionen - eine Quelle für Menü, Palette und Shortcuts.

## Performance

- GPUI rendert nur bei `cx.notify()`; Analysefortschritt gedrosselt melden (≤ 10 Hz).
- Parser (DOCX, ReqIF, Code-Tags) und Traceability-Analyse in Hintergrund-Tasks; Ergebnisse als unveränderliche Snapshots (`Arc`) ins Modell.
- Lange Listen nur über die virtualisierten Bausteine (`List`, `Table`, `uniform_list`, eigenes Matrix-Element).
