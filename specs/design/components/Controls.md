# Controls

Die Grundbedienelemente: Button, Texteingabe, Filter-Chip, Segment-Umschalter - alle 28 px hoch (Chips 24 px).

- **Primär-Button** (`accent`-Fläche, `accent-ink`-Text): höchstens einer pro Ansicht/Panel.
- **Sekundär**: transparent, 1 px `line-strong`; Hover `bg-2` + Rand `accent`; gedrückt `bg-3`.
- **Ghost**: ohne Rand, `ink-muted` - für Abbrechen und Toolbar-Aktionen.
- **Fokus**: 2 px `focus`-Ring mit 2 px Abstand, nur bei Tastaturnavigation.
- **Eingabe**: Grund `bg-0`, Rand `line-strong`, fokussiert `accent`; Platzhalter `ink-faint`.
- **Filter-Chip**: aktiv mit `accent-soft` und ✕ zum Entfernen; Zustands-Chips tragen ihr Glyph.
- **Segment**: für 2-4 gegenseitig ausschließende Ansichtsmodi; aktive Option `bg-3`.
- GPUI Kit: `Button::new(id).primary()` / `.outline()` / `.ghost()` mit `.small()` (28 px), `Input` mit `InputState`, Filter-Chip als `Button` mit `.selected(true)` oder eigenes Element, Segment über `ButtonGroup` mit `.outline()` und genau einem selektierten Kind. Farben kommen aus dem Tracewerk-Theme (`primary.*`, `input.border`, `ring`).
