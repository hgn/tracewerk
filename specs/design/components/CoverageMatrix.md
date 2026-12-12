# CoverageMatrix

Dichte Upstream-×-Downstream-Matrix: jede Zelle zeigt, ob und wie zwei Anforderungen verlinkt sind.

- Zellen 28 × 28 px, Marker 20 px mit `radius-sm` im `*-soft`-Grund plus Glyph (● ◐ △). Leere Zelle = kein Link.
- Zeilen ohne jeden Link werden in `uncovered` mit ○ markiert - das ist die wichtigste Information der Ansicht.
- Ausgewählte Zeile: `accent-soft`. Spalte unter dem Cursor: halbe `accent-soft`-Stärke, Kopf in `accent`.
- Spaltenköpfe vertikal in `id-sm`, Zeilenköpfe sticky links.
- Letzte Spalte: Anzahl Links, rechtsbündig, Mono.
- GPUI: kein `Table` (der virtualisiert nur Zeilen, nicht hunderte Spalten), sondern ein eigenes `Element`/`canvas`, das aus Scroll-Offset und Bounds nur die sichtbaren Zellen als Quads (`window.paint_quad`) zeichnet; Zeilen- und Spaltenköpfe als eigene, synchron gescrollte Elemente. Hit-Testing per Zellraster-Rechnung statt pro Zelle ein Div.
- Doppelklick auf Zelle: Link öffnen. Leertaste auf leerer Zelle: Link anlegen (mit Bestätigung im Inspector).
