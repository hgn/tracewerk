Native desktop design for Baseline 3 starts in [baseline-3/README.md](baseline-3/README.md). Its presentation rules and semantic bindings take precedence over the earlier sketches below.

# Tracewerk

Native Requirements-Traceability für Linux, Windows und macOS - gebaut mit Rust auf GPUI (dem GPU-beschleunigten UI-Framework von Zed) und GPUI Kit, vormals gpui-component. Anforderungen aus Dokumenten, ReqIF, Code und Tests einlesen, verlinken, Abdeckung und Impact analysieren. Gestaltet ruhig, dicht und tastaturgetrieben: ein Fenster mit drei Zonen statt vieler Dialoge.

## Gestaltungsprinzipien

1. **Daten sind die Oberfläche.** Chrome ist neutral (`bg-0` … `bg-3`, `line`), Farbe kommt nur aus zwei Quellen: dem einen Akzent (`accent`) für Auswahl und Fokus und den vier Abdeckungszuständen. Kein dekoratives Blau, keine Verläufe.
2. **Linien statt Schatten.** Panels trennen sich durch 1-px-Hairlines (`line`). `shadow-popup` gibt es nur für schwebende Ebenen (Palette, Kontextmenü, Tooltip).
3. **Ein Fenster, drei Zonen.** Links *wo* (Explorer), Mitte *was* (Graph, Matrix, Dokument), rechts *Details* (Inspector). Nichts öffnet ein modales Fenster, außer einer destruktiven Bestätigung.
4. **Tastatur zuerst.** Jede Aktion ist über die Command Palette (`Ctrl/⌘ K`) erreichbar. Maus ist Komfort, kein Pflichtweg.
5. **Zustand nie nur über Farbe.** Jeder Abdeckungszustand hat Glyph + Farbe + Text: ● covered · ◐ partial · ○ uncovered · △ suspect.
6. **Dicht, aber lesbar.** Zeilenhöhe `row-height` (28 px), Grundschrift `body` 13 px. Für Analysen mit tausenden Anforderungen, nicht für Landingpages.

## Shell-Layout

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ Titelleiste 40px:  ◆ Projekt ▸ Baseline    [ ⌘K  Suchen oder Befehl … ]  ⟳ ●│
├────┬───────────────┬─────────────────────────────────────────┬───────────────┤
│Rail│ Explorer 280  │  Tabs: Trace-Graph · Matrix · Dokument   │ Inspector 360 │
│ 48 │ Quellen-Baum  │  Toolbar: Filter-Chips, Ebenen, Zoom     │ ID, Text,     │
│    │ mit Abdeckung │                                         │ Attribute,    │
│    │ je Knoten     │  Arbeitsfläche (bg-0)                    │ Up/Downstream │
│    │               │                                         │ Historie      │
├────┴───────────────┴─────────────────────────────────────────┴───────────────┤
│ Statusleiste 24px:  1 284 Anf. · 92,4 % abgedeckt · 17 suspect · Analyse 2,1 s│
└──────────────────────────────────────────────────────────────────────────────┘
```

- **Titelleiste** ist selbst gezeichnet (keine OS-Dekoration unter Linux/Windows; unter macOS bleiben die nativen Ampel-Buttons, Inhalt rückt 72 px ein). Sie ist Drag-Fläche, trägt Breadcrumb, den Palette-Trigger mittig und rechts Sync-/Analysezustand.
- **Rail** (`rail-width`): nur Icons, 16 px, 1,5 px Strich. Bereiche: Explorer, Abdeckung, Impact, Reviews, Einstellungen. Aktiver Bereich: `bg-3` + 2 px `accent` links.
- **Explorer** (`explorer-width`, 220-420 resizable): Quellen gruppiert nach Ebene (System → Software → Test/Code). Jeder Knoten zeigt rechts eine Mini-Abdeckungsleiste.
- **Arbeitsfläche** auf `bg-0`. Drei Ansichten als Tabs:
  - *Trace-Graph* - Spalten pro Ebene, Knoten als Karten, Links als Bezier-Kurven. Ausgewählter Pfad in `accent`, Rest in `line-strong`. Suspect-Links gestrichelt in `suspect`.
  - *Matrix* - Upstream-Zeilen × Downstream-Spalten, Zellen 20 px, Zustand als gefüllte Zelle im `*-soft`-Grund mit Glyph.
  - *Dokument* - Quelltext des Dokuments mit inline markierten Anforderungen.
- **Inspector** (`inspector-width`): Sektionen mit `label`-Überschriften (UPSTREAM, DOWNSTREAM, ATTRIBUTE, HISTORIE). Ein Klick auf einen Link navigiert, die Auswahl wandert mit.
- **Statusleiste** (`statusbar-height`): `caption` in `ink-muted`, Zahlen tabellarisch.

## Farbe

Dark ist das Primär-Theme (lange Analysesitzungen), Light ist vollwertig. Beide teilen dieselben Token-Namen.

| Rolle | Token | Regel |
|---|---|---|
| Fläche | `bg-0` Canvas · `bg-1` Panel · `bg-2` Hover · `bg-3` gedrückt/aktiv | Höher = näher am Nutzer. Nie mehr als zwei Stufen nebeneinander. |
| Linie | `line`, `line-strong` | `line` trennt Flächen, `line-strong` umrandet Bedienelemente (≥ 3:1). |
| Text | `ink`, `ink-muted`, `ink-faint` | `ink-faint` nur für Platzhalter und Deaktiviertes. |
| Akzent | `accent`, `accent-soft`, `accent-ink`, `focus` | Genau eine Primäraktion pro Ansicht. Auswahl = `accent-soft`-Grund, Text bleibt `ink`. |
| Abdeckung | `covered`, `partial`, `uncovered`, `suspect` (+ `-soft`) | Nur für Traceability-Zustände. Nie für Buttons oder Deko. |

Für GPUI Kit liegen alle Farben fertig als Theme-Set in `tracewerk-theme.json` (Tracewerk Dark / Tracewerk Light); die Abdeckungsfarben kommen als eigene Palette dazu, siehe „Umsetzung in GPUI / GPUI Kit“.

Abdeckungsfarben unterscheiden sich zusätzlich über Helligkeit und Glyph, damit sie auch bei Rot-Grün-Schwäche und im Graustufen-Screenshot lesbar bleiben.

## Typografie

Inter für die Oberfläche, JetBrains Mono für alles, was eine Kennung ist (Anforderungs-IDs, Pfade, Hashes). Beide OFL-lizenziert; die TTF-Dateien in die Binary einbetten und beim Start über `cx.text_system().add_fonts(..)` registrieren - keine Systemschrift-Abhängigkeit, identisches Rendering auf allen drei Plattformen. Im Theme setzen: `font.family` = Inter, `mono_font.family` = JetBrains Mono.

- `title` 15/20 Semibold - Inspector-Kopf, Dialogtitel
- `body` 13/18 - Standard, Anforderungstext
- `caption` 12/16 - Attribute, Status, Tooltips
- `label` 11/14 Semibold, Versalien, +0,06 em - Sektionsköpfe
- `id` 12/18 Mono Medium - `SYS-BRK-0142`
- `display` 22/28 - nur KPI im Abdeckungs-Dashboard

Zahlen in Tabellen und Statusleiste rechtsbündig.

## Abstände, Radien, Maße

4-px-Raster: `space-1` 4 · `space-2` 8 · `space-3` 12 · `space-4` 16 · `space-6` 24 · `space-8` 32. Radien: `radius-sm` 4 (Badges, Zellen), `radius-md` 6 (Buttons, Inputs, Knoten), `radius-lg` 10 (Popups). Alle Bedienelemente haben `row-height` 28 px Höhe.

## Ikonografie

Linien-Icons, 16 × 16, 1,5 px Strich, runde Enden, Farbe `ink-muted`, aktiv `ink` oder `accent`. GPUI Kit liefert mit `Icon`/`IconName` bereits Lucide-Namen (ISC); die SVGs über die `AssetSource` der App ausliefern. Eigene Icons (z. B. ReqIF, Matrix) als SVG im selben Stil ablegen und mit `icon_named!` als Enum erzeugen. Keine gefüllten oder farbigen Icons.

## Interaktion

- **Auswahl ist global.** Ein Knoten, ausgewählt im Graph, ist auch in Explorer, Matrix und Inspector ausgewählt.
- **Hover hebt den Pfad.** Hover auf einen Knoten zeigt dessen komplette Up-/Downstream-Kette in `accent`, alles andere auf 35 % Deckkraft.
- **Command Palette** (`Ctrl/⌘ K`): Fuzzy-Suche über Anforderungs-IDs, Text und Befehle in einer Liste; Befehle mit `>` präfixen.
- **Shortcuts:** `J/K` nächste/vorige Anforderung · `G` Graph · `M` Matrix · `D` Dokument · `I` Inspector ein/aus · `S` Suspect als geprüft markieren · `F5` Analyse neu.
- **Animation** nur für Zustandswechsel, 120-160 ms, ease-out (GPUI `with_animation` mit `ease_out_quint`). Nichts federt, nichts pulsiert - außer der laufenden Analyse in der Statusleiste.
- **Leere Zustände** erklären die nächste Aktion in einem Satz plus einem Button („Quelle hinzufügen“).

## Sprache

Knapp und fachlich. Verben auf Buttons („Analyse starten“, „Als geprüft markieren“), keine Ausrufezeichen, keine Füllwörter. IDs immer in Mono. Zahlen mit Einheit und Tausendertrennung der Locale.
