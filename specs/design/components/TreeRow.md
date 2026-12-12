# TreeRow

Eine Zeile im Explorer-Baum: Quelle, Kapitel oder Anforderung, mit optionaler Abdeckungsleiste.

- Höhe exakt `row-height` (28 px), 6 px Seitenabstand zum Panel, Einrückung 16 px pro Ebene (Kapitel ab 30 px).
- Zustände: Ruhe (transparent) · Hover `bg-2` · Auswahl `accent-soft` · Tastaturfokus 2 px `focus` innen. Fokus und Auswahl können zusammen auftreten.
- Rechts: Leiste 44 × 4 px (covered → partial/suspect → uncovered) und Prozent in `id-sm`. Bei Code-/Testquellen statt Prozent die Anzahl gefundener Tags.
- Kapitelnummern und IDs in Mono `ink-muted`.
- Ladezustand: ganze Zeile `ink-faint`, Text „wird geparst …“; kein Spinner pro Zeile.
- GPUI: GPUI-Kit-`Tree` mit `TreeState` und eigenem Render-Callback pro Zeile (Höhe 28 px, Leiste rechts als eigenes Element), oder bei sehr großen Quellen `uniform_list` über eine flach gerechnete Sichtbarkeitsliste. Hover/Auswahl über `list.hover.background` / `list.active.background`; `→`/`←` klappen auf/zu als Aktionen im Key-Context `Explorer`.
