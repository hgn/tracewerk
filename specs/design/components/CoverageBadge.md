# CoverageBadge

Zeigt den Traceability-Zustand einer Anforderung als Badge, Glyph oder gestapelte Leiste.

| Zustand | Glyph | Token | Bedeutung |
|---|---|---|---|
| Covered | ● | `covered` / `covered-soft` | Alle geforderten Downstream-Links vorhanden und verifiziert |
| Partial | ◐ | `partial` / `partial-soft` | Mindestens ein Link fehlt oder ist nicht verifiziert |
| Uncovered | ○ | `uncovered` / `uncovered-soft` | Kein Downstream-Link |
| Suspect | △ | `suspect` / `suspect-soft` | Quelle hat sich nach Verifikation des Links geändert |

- Glyph immer mit Farbe; Badge zusätzlich mit Wort. Nie Farbe allein.
- Badge: 20 px hoch, `radius-sm`, `label`-Gewicht ohne Versalien.
- Leiste: Reihenfolge immer covered → partial → suspect → uncovered; 4 px im Explorer, 6 px in Dashboards.
- GPUI: eigenes `RenderOnce`-Element (`h_flex().h(px(20.)).px_1p5().rounded(px(4.)).bg(c.partial_soft).text_color(c.partial)`); Farben aus der eigenen `Coverage`-Palette (Global, wechselt mit dem Theme-Modus), nicht aus `ThemeColor`. GPUI-Kit-`Tag` passt optisch nur für Covered/Partial/Uncovered (success/warning/danger) - für Suspect deshalb durchgängig das eigene Element. Die Glyphen nicht als Text setzen (Inter hat sie nicht vollständig), sondern als kleine SVG-Icons oder per `canvas` zeichnen.
