Native desktop design for Baseline 3 starts in [baseline-3/README.md](baseline-3/README.md). Its presentation rules and semantic bindings take precedence over the earlier sketches below.

# Tracewerk - Design-Paket für die Implementierung

Native Requirements-Traceability-App in Rust auf GPUI + GPUI Kit (vormals gpui-component; Crate `gpui-kit`, Import `gpui_kit::component::…`). Dieses Paket ist die verbindliche Design-Vorgabe.

## Lesereihenfolge

1. `README.md` - Prinzipien, Fensterlayout, Farb-, Schrift- und Interaktionsregeln.
2. `gpui-implementation.md` - Abbildung auf GPUI / GPUI Kit, Code-Skizzen (Start, Theme, eigene Palette, Fensteraufbau, Trace-Graph, Tastatur).
3. `components/*.md` - Regeln je Baustein (AppShell, TreeRow, CoverageMatrix, CoverageBadge, Controls, CommandPalette).
4. `mockups/AppShell.png` - Zielbild des Hauptfensters, Dark und Light.

## Dateien

| Datei | Zweck |
|---|---|
| `tracewerk-theme.json` | Fertiges GPUI-Kit-Theme-Set (Tracewerk Dark / Light). Nach `themes/` kopieren und laden. |
| `tokens.json` | Quelle aller Werte (Farben je Theme, Typo, Abstände, Radien, Shell-Maße). Bei Abweichungen gilt diese Datei. |
| `tokens.css` | Dieselben Tokens als CSS-Variablen - nur für die HTML-Mockups. |
| `mockups/*.html` | Klickbare Referenz-Mockups (im Browser öffnen, zeigen Dark und Light). Nicht portieren, nur als Sollbild verwenden. |

## Regeln für die Umsetzung

- Farben ausschließlich aus dem Theme (`cx.theme()`) bzw. der eigenen `Coverage`-Palette beziehen; keine Hex-Werte im UI-Code.
- Abdeckungszustände immer mit Glyph + Farbe + Text darstellen (● covered · ◐ partial · ○ uncovered · △ suspect); Glyphen als SVG/Canvas zeichnen, nicht als Text.
- Alle Bedienelemente und Listenzeilen 28 px hoch; Panelgrenzen 1 px `border`, keine Schatten außer bei Popovern.
- Trace-Graph und Coverage-Matrix als eigene GPUI-Elemente bauen, nicht aus GPUI-Kit-Bausteinen zusammensetzen.
- Jede Aktion als GPUI-Action mit Keybinding anlegen und in der Command Palette auflisten.
- GPUI und GPUI Kit in `Cargo.toml` auf eine Version pinnen; Codebeispiele in `gpui-implementation.md` sind Skizzen und gegen diese Version zu prüfen (v. a. Theme-Schlüssel und Theme-Laden).
- Schriften Inter (Regular, SemiBold) und JetBrains Mono (Medium) als TTF unter `assets/fonts/` einbetten (OFL, separat herunterladen).
