# Changelog

## 0.1.4

- Kontaktabstand oben jetzt standardmäßig 0: Die Zinkenspitzen berühren die Fläche wie bei PrintFins.
  Das Feld erklärt, dass ein Luftspalt genau eine Schichthöhe sein sollte.
  Top contact gap now defaults to 0: the tine tips touch the face, as in PrintFins. The field explains
  that an air gap should be exactly one layer height.

## 0.1.3

- Feld „Körper“ zum Anklicken: Beim Erzeugen den Körper im Ansichtsfenster wählen (ein vorher
  ausgewählter Körper ist schon eingetragen), beim Entfernen das Teil oder seine Stützen.
  "Body" is picked in the viewport: click the body when creating (a body selected beforehand is
  filled in), and the part or its supports when removing.

## 0.1.2

- Wieder ein Release mit beiden Paketen: So bekommen beide Updates. Erstinstallation aus der Zip.
  One release with both packages again, so both get updates. First install from the zip.

## 0.1.1

- Ein Plugin-Zip je Release: `v<version>` Deutsch, `v<version>-en` Englisch. Das englische Release ist
  keine Vorabversion mehr, weil SolidCraft Vorabversionen nicht installiert.
  One plugin zip per release: `v<version>` German, `v<version>-en` English. The English release is no
  longer a pre-release, because SolidCraft does not install pre-releases.

## 0.1.0

Erste Version / first release.

- Stützfinnen unter jedem Überhang: senkrechte Finnen entlang X, Y oder über Kreuz, mit Zinken an der
  Oberkante, Bettfuß und Querstreben; Abstände oben, unten und seitlich einstellbar.
  Support fins under every overhang: vertical fins along X, Y or crosswise, with tines on top, bed pads
  and braces; top, bottom and side gaps adjustable.
- Ein Körper `<Teil> Stützen` in einem Zeitleisten-Ordner; ein neuer Lauf ersetzt ihn, „Stützfinnen
  entfernen“ löscht ihn. One body `<part> Supports` in a timeline folder; running again replaces it,
  "Remove support fins" deletes it.
- Teil und Stützen in einer Komponente, damit 3MF und Slicer sie als ein Objekt mit zwei Teilen laden;
  optional direkt an Bambu Studio, OrcaSlicer oder PrusaSlicer senden. Part and supports in one
  component, so 3MF and slicers load them as one object with two parts; optionally sent straight to
  Bambu Studio, OrcaSlicer or PrusaSlicer.
- Deutsches und englisches Paket. German and English package.
