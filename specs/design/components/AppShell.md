# AppShell

Das Hauptfenster: Titelleiste, Rail, Explorer, Arbeitsfläche mit Tabs, Inspector und Statusleiste.

- Maße aus den `size`-Tokens: Titelleiste 40, Rail 48, Explorer 280, Inspector 360, Statusleiste 24 px. Explorer und Inspector sind resizable und per `Ctrl B` / `I` ausblendbar.
- Panels `bg-1`, Arbeitsfläche `bg-0` mit 24-px-Punktraster in `line` (nur im Graph).
- Trace-Graph: Spalten je Ebene, Knoten 208 × 56 px, `radius-md`. Ausgewählter Knoten `accent-soft` + `focus`-Ring, Pfad-Knoten mit `accent`-Rand, alle anderen ohne Rand auf 32 % Deckkraft. Links: Ruhe `line-strong`, Pfad 2 px `accent`, Suspect 2 px gestrichelt `suspect`.
- Inspector zeigt immer die globale Auswahl; Suspect-Hinweis als gestrichelter Kasten mit der Ursache (Revision, Zeit) und genau einer Primäraktion.
- Statusleiste: KPIs links, technischer Zustand rechts.
- GPUI: `Root` → eigene Titelleiste auf Basis von GPUI-Kit-`TitleBar` → `DockArea` mit Explorer links, Inspector rechts und Arbeitsfläche als Center-Panel → Statusleiste. Details im Abschnitt „Umsetzung in GPUI / GPUI Kit“.
