# CommandPalette

Globale Suche und Befehlseingabe in einem Feld, geöffnet mit `Ctrl/⌘ K`.

- 640 px breit, oben bei 18 % Fensterhöhe, `bg-1`, `radius-lg`, `shadow-popup` - die einzige Stelle neben Menüs mit Schatten.
- Eingabe 15 px, Ergebnisse 32 px Zeilen, gruppiert: Anforderungen, Dateien, Befehle. Präfix `>` schränkt auf Befehle ein, `#` auf IDs.
- Treffer in `accent` und Semibold hervorgehoben; Zustand der Anforderung als Glyph rechts.
- Fuß: Tastaturhinweise in `caption`, `ink-muted`.
- GPUI: als Overlay über `Root` (GPUI-Kit-Dialog ohne Kopf/Fuß) mit `Input` oben und `List` + eigenem `ListDelegate` darunter; Fuzzy-Matching mit `nucleo` in `cx.background_spawn`, Ergebnisse pro Tastendruck ≤ 8 ms. Öffnen über eine `actions!`-Aktion mit `KeyBinding::new("secondary-k", ..)`; Fokus bleibt im Eingabefeld, `↑↓` bewegen die Auswahl.
