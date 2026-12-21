# Stützfinnen – Stützen im Modell für SolidCraft

**Deutsch** · [English](README.md)

![Brücke mit Zylinder, Kugel auf Stiel und Bogen, jeweils mit Stützfinnen](docs/vorschau.png)

Ein SolidCraft-Plugin, das 3D-Druck-Stützen direkt ins Modell baut, nach dem Vorbild von
[PrintFins](https://printfins.com/): Unter jedem Überhang entstehen dünne senkrechte **Finnen**, oben
mit **Zinken**, die die Fläche nur punktweise tragen, unten mit einem flachen **Bettfuß**. Hohe Finnen
werden mit **Querstreben** verbunden. Alles zusammen ist ein eigener Körper `<Teil> Stützen`, der mit in
jede STL- oder 3MF-Datei geht. Der Slicer muss keine Stützen mehr erzeugen, und die Stützen sehen bei
jedem Druck gleich aus.

Eigene Umsetzung in Rust, kein Code von PrintFins übernommen.

## Installieren

| Paket | Sprache | Datei im Release |
|---|---|---|
| `support-fins` | Deutsch | `support-fins.zip` |
| `support-fins-en` | Englisch | `support-fins-en.zip` |

SolidCraft gibt Plugins die Sprache der Oberfläche nicht weiter, deshalb gibt es je Sprache ein Paket.

In SolidCraft (ab 0.61) **Einstellungen › Plugins** öffnen und von GitHub installieren:

- Deutsch: `gbomacfly/solidcraft-support-fins`
- Englisch: `gbomacfly/solidcraft-support-fins@v0.1.1-en` (die aktuelle Version mit `-en`)

SolidCraft installiert nur aus einem Release mit genau einer Plugin-Zip. Deshalb hat jede Version zwei
Releases: `v0.1.1` mit dem deutschen Paket (das neueste Release; SolidCraft bietet es als Update an) und
`v0.1.1-en` mit dem englischen (nicht als neuestes markiert). Das englische Paket meldet keine Updates von selbst;
für eine neue Version mit dem neuen `-en`-Tag erneut installieren. Oder die Zip-Datei aus den
[Releases](https://github.com/gbomacfly/solidcraft-support-fins/releases) laden und mit
**Install plugin…** wählen.

## Bedienung

1. Das Teil so hinlegen, wie es gedruckt wird: Z zeigt nach oben, das Druckbett liegt am tiefsten Punkt
   des Teils.
2. Im Model-Tab **Stützfinnen** drücken. Die Vorschau zeigt die Stützen schon beim Eintippen.
3. **Erzeugen**. Es entsteht der Körper `<Teil> Stützen`; seine Skizzen und Extrusionen liegen in einem
   Zeitleisten-Ordner gleichen Namens.
4. Exportieren (3MF/STL) oder **An Slicer senden**, im Slicer die Stützen-Erzeugung **ausschalten**.

Ein neuer Lauf für denselben Körper ersetzt dessen alte Stützen. **Stützfinnen entfernen** (Plugins-Menü)
löscht sie wieder. Jeder Lauf ist ein Rückgängig-Schritt.

Für Skripte und MCP: `support-fins.stuetzen` und `support-fins.entfernen` (englisches Paket:
`support-fins-en.…`); die Feldnamen sind in beiden Paketen dieselben, z. B.
`{"abstand": 4, "richtung": "kreuz"}`.

### Teil und Stützen als ein Objekt

Liegt das Teil direkt im Entwurf (nicht in einer Komponente), legt das Plugin Teil und Stützen in eine
neue Komponente `<Teil> Druck` (Feld **Teil und Stützen zusammenfassen**, Standard an). 3MF-Export mit
„ein Objekt je Komponente“ und **An Slicer senden** liefern sie dann als **ein Objekt mit zwei Teilen**:
Im Slicer bleiben sie beim Verschieben und Anordnen zusammen, und den Stützen lässt sich ein eigenes
Filament zuweisen. Liegt das Teil schon in einer Komponente, entstehen die Stützen dort.

## Wie es funktioniert

Das Plugin liest das Dreiecksnetz des Körpers (`model.mesh`) und sucht alle Unterseiten, die flacher
liegen als der **Überhangwinkel** erlaubt. Quer zu diesen Bereichen setzt es senkrechte Ebenen im Abstand
von höchstens dem **Finnenabstand** und tastet jede Ebene in kleinen Schritten mit senkrechten Strahlen
ab: oben die gestützte Fläche, unten Druckbett oder Teil. Benachbarte freie Säulen ergeben den Umriss
einer Finne. Dabei hält es Abstand:

- **oben** den **Kontaktabstand** zur gestützten Fläche (eine Schichthöhe, damit die Stütze abbricht),
- **unten** den **Abstand zum Teil**, wo eine Finne auf dem Teil steht statt auf dem Bett,
- **seitlich** den **Seitenabstand** zu Wänden, auch an Stufen der Unterseite.

Die Finnen sind Skizzen mit Extrusion, also echte Volumenkörper. Die Tests prüfen an Testteilen, dass
sie das Teil nirgends berühren.

## Felder

| Feld | Standard | Bedeutung |
|---|---|---|
| **Körper** | leer | Welcher Körper Stützen bekommt; leer = der einzige im Entwurf |
| **Richtung der Finnen** | Auto | entlang X, entlang Y, Kreuz (beide) oder Auto (die Richtung mit weniger Finnen) |
| **Überhangwinkel** | 45° | von der Senkrechten gemessen, wie im Slicer |
| **Finnenabstand** | 5 mm | größter Abstand zwischen zwei Finnen |
| **Wandstärke** | 0,8 mm | am besten ein Vielfaches der Linienbreite |
| **Kontaktabstand oben** | 0,2 mm | Luft zwischen Zinkenspitzen und Fläche; 0 = berühren |
| **Zinkenhöhe** | 1,2 mm | 0 = glatte Oberkante |
| **Zinkenteilung** | 2 mm | Abstand von Zinke zu Zinke |
| **Breite der Zinkenspitze** | 0,4 mm | etwa eine Linienbreite |
| **Bettfuß**, **Fußbreite**, **Fußhöhe** | an, 4 mm, 0,4 mm | wo das Teil im Weg ist, wird der Fuß schmaler oder entfällt |
| **Querstreben**, **Strebenabstand**, **Ab Finnenhöhe**, **Strebenhöhe** | an, 15 mm, 8 mm, 50 % | verbinden hohe Nachbarfinnen von unten her; nicht bei Kreuz |
| **Seitenabstand** | 0,4 mm | Luft zu senkrechten Wänden |
| **Abstand zum Teil unten** | 0,2 mm | wo eine Finne auf dem Teil steht |
| **Abtastschritt** | 0,25 mm | kleiner = genauer, langsamer |
| **Mindestlänge** | 1 mm | kürzere Finnen entfallen |
| **Netzgenauigkeit** | 0,05 mm | Sehnenabstand fürs Netz; sehr große Teile werden von selbst gröber vernetzt |
| **Teil und Stützen zusammenfassen** | an | siehe oben |
| **An Slicer senden** | nicht senden | danach Bambu Studio, OrcaSlicer oder PrusaSlicer öffnen |

## Grenzen

- Das Netz eines Körpers darf für `model.mesh` höchstens 16 384 Dreiecke haben; ist der Körper feiner,
  vernetzt das Plugin gröber (bis zum 27-fachen der Netzgenauigkeit). Die Rückmeldung nennt die genutzte
  Toleranz.
- Ein Lauf darf höchstens 256 SolidCraft-Befehle absetzen. Je Finnenebene sind es vier bis fünf. Bei sehr
  großen Teilen meldet das Plugin das und schlägt einen größeren Finnenabstand vor. Die Live-Vorschau
  zeichnet ohne die Befehlsgruppe `file` und zeigt bei sehr vielen Finnen nur einen Teil.
- Die Finnen stehen in senkrechten Ebenen entlang X oder Y; schräg verlaufende Wände kennt das Plugin
  (noch) nicht.

## Rechte

`support-fins` braucht die Befehlsgruppe **file**: `sketch.insert_dxf` (die Umrisse kommen als DXF-Text in
die Skizzen, es liest und schreibt keine Dateien) und `file.send_to_slicer` (nur mit **An Slicer
senden**). Im Entwurf merkt es sich in seinen Plugin-Daten, welche Features zu welchen Stützen gehören.

## Bauen

Voraussetzungen: Rust (das Wasm-Ziel installiert `rustup` aus `support-fins-src/rust-toolchain.toml`),
`cargo install wasm-tools`, Python 3 und `solidcraft-cli` (liegt SolidCraft bei).

```sh
./build.sh                                   # beide Pakete nach dist/
for p in support-fins support-fins-en; do
  solidcraft-cli plugin check $p && solidcraft-cli plugin test $p --require-cases
done
(cd support-fins-src && cargo test --release)
```

Ohne SolidCraft-Oberfläche planen:

```sh
cd support-fins-src
cargo run --release --bin plan -- teil.stl '{"abstand": 4}'   # oder die Antwort von model.mesh als .json
solidcraft-cli run script.json --in teil.sc --save mit-stuetzen.sc
```

Die CI baut und testet jeden Push. Ein Release (die CI legt `v<version>` und `v<version>-en` an): Version in `gen_manifest.py` und
`support-fins-src/Cargo.toml` erhöhen, `CHANGELOG.md` ergänzen, dann `git tag v<version> && git push --tags`.

## Aufbau

| Pfad | Inhalt |
|---|---|
| `support-fins/` | deutsches Paket: `plugin.json` (aus `gen_manifest.py`), Icon, Testfälle mit Testentwürfen |
| `support-fins-en/` | englisches Paket: `plugin.json` und Testfälle |
| `support-fins-src/src/mesh.rs` | Netz, Umlaufsinn, Raster für senkrechte Strahlen, freie Abschnitte |
| `support-fins-src/src/fins.rs` | Überhänge, Lage der Ebenen, Säulen, Finnen mit Zinken, Bettfüße, Querstreben |
| `support-fins-src/src/plan.rs` | Formularwerte, Befehle (Skizze, DXF/Linien, Extrusion), Befehlsbudget |
| `support-fins-src/src/lib.rs` | die Wasm-Komponente: Körper wählen, alte Stützen ersetzen, Ordner, Komponente, Slicer |

## Lizenz

MIT oder Apache-2.0, nach Wahl.
