"""Writes plugin.json for both packages: support-fins (German) and support-fins-en (English).

SolidCraft has no translation fields for plugin manifests and does not tell plugins the app
language, so each language is its own package. Usage: python3 gen_manifest.py [de|en|all]
"""
import json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
VERSION = "0.1.4"
REPO = "gbomacfly/solidcraft-support-fins"
HELP = f"https://github.com/{REPO}/blob/main/"

LANG = "de"


def T(de, en):
    return en if LANG == "en" else de


def readme(anchor_de, anchor_en):
    return HELP + T(f"README.de.md#{anchor_de}", f"README.md#{anchor_en}")


def mm(title, default, minimum, maximum, desc=None, section=None, when=None, unit="mm"):
    d = {"type": "number", "title": title, "default": default, "minimum": minimum, "maximum": maximum, "unit": unit,
         "description": desc, "x-solidcraft-section": section, "x-solidcraft-visible-when": when}
    return {k: v for k, v in d.items() if v is not None}


def flag(title, default, desc, section=None):
    d = {"type": "boolean", "title": title, "default": default, "description": desc, "x-solidcraft-section": section}
    return {k: v for k, v in d.items() if v is not None}


def koerper(desc):
    # im Ansichtsfenster anklicken; Skripte dürfen auch den Namen als Text schicken
    return {"type": "array", "title": T("Körper", "Body"), "maxItems": 1, "description": desc,
            "x-solidcraft-selection": {"version": 1, "accept": ["body"]}}


def build_props():
    S_FIN = T("Finnen", "Fins")
    S_TOP = T("Kontakt & Zinken", "Contact & tines")
    S_PAD = T("Bettfuß", "Bed pads")
    S_BRACE = T("Querstreben", "Braces")
    S_MORE = T("Feinheiten", "Fine tuning")
    S_OUT = T("Danach", "Afterwards")
    PADS = {"field": "bettfuss", "eq": True}
    BRACES = {"field": "querstreben", "eq": True}
    TINES = {"not": {"field": "zinkenhoehe", "eq": 0}}
    return {
        "koerper": koerper(T("Den Körper anklicken, der Stützen bekommt. Leer = der einzige Körper im Entwurf (frühere Stützen zählen nicht).",
                             "Click the body that gets supports. Empty = the only body in the design (earlier supports do not count).")),
        "richtung": {"type": "string", "title": T("Richtung der Finnen", "Fin direction"), "default": "auto", "x-solidcraft-section": S_FIN,
                     "description": T("Auto nimmt die Richtung, die weniger Finnen braucht. Kreuz stellt Finnen in beide Richtungen (steifer, mehr Material).",
                                      "Auto takes the direction that needs fewer fins. Cross puts fins in both directions (stiffer, more material)."),
                     "oneOf": [{"const": "auto", "title": "Auto"},
                               {"const": "x", "title": T("entlang X", "along X")},
                               {"const": "y", "title": T("entlang Y", "along Y")},
                               {"const": "kreuz", "title": T("Kreuz (X und Y)", "Cross (X and Y)")}]},
        "ueberhangwinkel": mm(T("Überhangwinkel", "Overhang angle"), 45, 10, 85,
                              T("Von der Senkrechten gemessen. Unterseiten, die flacher als 90° minus dieser Winkel liegen, bekommen Stützen (Slicer-Standard: 45°).",
                                "Measured from vertical. Downward faces flatter than 90° minus this angle get supports (slicer default: 45°)."),
                              S_FIN, unit="°"),
        "abstand": mm(T("Finnenabstand", "Fin spacing"), 5, 1, 100,
                      T("Größter Abstand zwischen zwei Finnen unter einem Überhang", "Largest gap between two fins under an overhang"), S_FIN),
        "wandstaerke": mm(T("Wandstärke", "Wall thickness"), 0.8, 0.2, 10,
                          T("Am besten ein Vielfaches der Linienbreite (0,4-mm-Düse: 0,8 = zwei Linien)",
                            "Best a multiple of the line width (0.4 mm nozzle: 0.8 = two lines)"), S_FIN),
        "kontaktabstand": mm(T("Kontaktabstand oben", "Top contact gap"), 0, 0, 3,
                             T("0 = die Zinken berühren die Fläche (wie PrintFins; hält fester, bricht noch ab). Mit Luft genau eine "
                               "Schichthöhe eintragen, z. B. 0,2 bei 0,2-mm-Schichten oder 0,12 bei 0,12 mm; mehr lässt den Überhang durchhängen.",
                               "0 = the tines touch the face (as in PrintFins; holds firmer, still breaks off). For an air gap enter exactly "
                               "one layer height, e.g. 0.2 for 0.2 mm layers or 0.12 for 0.12 mm; more lets the overhang sag."), S_TOP),
        "zinkenhoehe": mm(T("Zinkenhöhe", "Tine height"), 1.2, 0, 10,
                          T("Die Oberkante der Finne ist ein Kamm aus Zinken, die die Fläche nur punktweise tragen. 0 = glatte Oberkante.",
                            "The top of each fin is a comb of tines that carry the face only at points. 0 = straight top edge."), S_TOP),
        "zinkenteilung": mm(T("Zinkenteilung", "Tine pitch"), 2, 0.5, 50, T("Abstand von Zinke zu Zinke", "Distance from tine to tine"), S_TOP, TINES),
        "zinkenspitze": mm(T("Breite der Zinkenspitze", "Tine tip width"), 0.4, 0.1, 5,
                           T("Wie breit jede Zinke die Fläche trägt; etwa eine Linienbreite", "How wide each tine carries the face; about one line width"), S_TOP, TINES),
        "bettfuss": flag(T("Bettfuß", "Bed pads"), True,
                         T("Finnen, die auf dem Druckbett stehen, bekommen einen breiten, flachen Fuß für besseren Halt.",
                           "Fins that stand on the bed get a wide, flat pad for better adhesion."), S_PAD),
        "fussbreite": mm(T("Fußbreite", "Pad width"), 4, 0.5, 30, T("Breite quer zur Finne; wo das Teil im Weg ist, wird er schmaler oder entfällt",
                                                                   "Width across the fin; narrower or left out where the part is in the way"), S_PAD, PADS),
        "fusshoehe": mm(T("Fußhöhe", "Pad height"), 0.4, 0.1, 5, T("Am besten zwei Schichten", "Best two layers"), S_PAD, PADS),
        "querstreben": flag(T("Querstreben", "Braces"), True,
                            T("Verbinden hohe, benachbarte Finnen, damit sie beim Drucken nicht schwingen. Nicht bei Richtung Kreuz.",
                              "Join tall neighbouring fins so they do not sway while printing. Not with direction Cross."), S_BRACE),
        "strebenabstand": mm(T("Strebenabstand", "Brace spacing"), 15, 3, 500, T("Abstand der Streben entlang der Finnen", "Distance between braces along the fins"), S_BRACE, BRACES),
        "strebenhoehe": mm(T("Ab Finnenhöhe", "From fin height"), 8, 1, 500, T("Nur Finnen ab dieser Höhe bekommen Streben", "Only fins at least this tall get braces"), S_BRACE, BRACES),
        "strebenanteil": mm(T("Strebenhöhe", "Brace height"), 50, 10, 100,
                            T("Wie weit die Strebe von unten an der Finne hochreicht, in Prozent", "How far up the fin a brace reaches, in percent"), S_BRACE, BRACES, unit="%"),
        "seitenabstand": mm(T("Seitenabstand", "Side clearance"), 0.4, 0, 5,
                            T("Luft zwischen Finnen und senkrechten Wänden des Teils", "Air between fins and vertical walls of the part"), S_MORE),
        "bodenabstand": mm(T("Abstand zum Teil unten", "Bottom gap to the part"), 0.2, 0, 3,
                           T("Wo eine Finne auf dem Teil steht statt auf dem Bett", "Where a fin stands on the part instead of the bed"), S_MORE),
        "aufloesung": mm(T("Abtastschritt", "Sampling step"), 0.25, 0.05, 2,
                         T("Wie fein die Unterseite abgetastet wird; kleiner = genauer, langsamer", "How finely the underside is sampled; smaller = more exact, slower"), S_MORE),
        "mindestlaenge": mm(T("Mindestlänge", "Minimum length"), 1, 0, 100, T("Kürzere Finnen entfallen", "Shorter fins are left out"), S_MORE),
        "netz_toleranz": mm(T("Netzgenauigkeit", "Mesh tolerance"), 0.05, 0.005, 2,
                            T("Sehnenabstand beim Vernetzen des Körpers; bei sehr großen Teilen wird automatisch gröber vernetzt",
                              "Chord tolerance for meshing the body; very large parts are meshed more coarsely by themselves"), S_MORE),
        "zusammenfassen": flag(T("Teil und Stützen zusammenfassen", "Group part and supports"), True,
                               T("Liegt das Teil direkt im Entwurf, kommen Teil und Stützen in eine Komponente „<Teil> Druck“. "
                                 "3MF-Export und Slicer laden sie dann als ein Objekt mit zwei Teilen, die zusammenbleiben.",
                                 "If the part sits at the top of the design, part and supports go into one component \"<part> Print\". "
                                 "3MF export and slicers then load them as one object with two parts that stay together."), S_OUT),
        "zusammenfassen": flag(T("Teil und Stützen zusammenfassen", "Group part and supports"), True,
                               T("Liegt das Teil direkt im Entwurf, kommen Teil und Stützen in eine Komponente „<Teil> Druck“. "
                                 "3MF-Export und Slicer laden sie dann als ein Objekt mit zwei Teilen, die zusammenbleiben.",
                                 "If the part sits at the top of the design, part and supports go into one component \"<part> Print\". "
                                 "3MF export and slicers then load them as one object with two parts that stay together."), S_OUT),
        "slicer": {"type": "string", "title": T("An Slicer senden", "Send to slicer"), "default": "", "x-solidcraft-section": S_OUT,
                   "description": T("Teil und Stützen danach als ein Objekt mit zwei Teilen im Slicer öffnen",
                                    "Afterwards open part and supports in the slicer as one object with two parts"),
                   "oneOf": [{"const": "", "title": T("nicht senden", "don't send")},
                             {"const": "Bambu Studio", "title": "Bambu Studio"},
                             {"const": "OrcaSlicer", "title": "OrcaSlicer"},
                             {"const": "PrusaSlicer", "title": "PrusaSlicer"}]},
    }


def build():
    icon = "icons/support-fins.svg"
    entries = [
        {
            "name": "stuetzen",
            "effect": "edit",
            "model_group": False,
            "input_schema": {
                "type": "object",
                "title": T("Stützfinnen", "Support fins"),
                "description": T(
                    "Baut Stützen direkt ins Modell: dünne senkrechte Finnen unter jedem Überhang, oben mit Zinken, die die Fläche nur "
                    "punktweise tragen, unten mit Bettfuß. Sie sind ein eigener Körper „<Teil> Stützen“ und gehen mit in jede "
                    "STL/3MF-Datei; im Slicer die Stützen-Erzeugung ausschalten. Das Teil muss so liegen, wie es gedruckt wird "
                    "(Z nach oben, das Bett am tiefsten Punkt). Ein neuer Lauf ersetzt die Stützen dieses Körpers.",
                    "Builds supports right into the model: thin vertical fins under every overhang, with tines on top that carry the "
                    "face only at points and pads on the bed. They are a body of their own, \"<part> Supports\", and go into every "
                    "STL/3MF file; turn support generation off in the slicer. The part must sit as it will be printed (Z up, the bed "
                    "at its lowest point). Running again replaces this body's supports."),
                "x-solidcraft-icon": icon,
                "x-solidcraft-help": readme("bedienung", "usage"),
                "x-solidcraft-field-order": "declared",
                "x-solidcraft-sections": "collapsible",
                "x-solidcraft-submit-label": T("Erzeugen", "Create"),
                "properties": build_props(),
            },
            "slots": [{"kind": "ribbon", "name": "Model", "label": T("Stützfinnen", "Support fins")}],
        },
        {
            "name": "entfernen",
            "effect": "edit",
            "model_group": False,
            "input_schema": {
                "type": "object",
                "title": T("Stützfinnen entfernen", "Remove support fins"),
                "description": T("Löscht die Stützen, die dieses Plugin gebaut hat, samt ihren Skizzen.",
                                 "Deletes the supports this plugin built, with their sketches."),
                "x-solidcraft-icon": icon,
                "x-solidcraft-preview": False,
                "x-solidcraft-submit-label": T("Entfernen", "Remove"),
                "properties": {"koerper": koerper(T("Teil oder Stützen anklicken, um nur diese Stützen zu entfernen. Leer = alle.", "Click a part or its supports to remove only those. Empty = all of them."))},
            },
        },
    ]
    return {
        "id": T("support-fins", "support-fins-en"),
        "name": T("Stützfinnen", "Support Fins"),
        "version": VERSION,
        "description": T(
            "Stützen für den 3D-Druck direkt im Modell, nach dem Vorbild von PrintFins: Finnen mit Zinken und Bettfuß unter jedem "
            "Überhang, als eigener Körper, der mit in die Druckdatei geht.",
            "Supports for 3D printing right in the model, after PrintFins: fins with tines and bed pads under every overhang, as a "
            "body of their own that goes into the print file."),
        "min_host_version": "0.61.0",
        "updates": {"github": REPO},
        "capabilities": ["commands@0.2", "storage@0.1"],
        "runtime": {
            "module": "support-fins.wasm",
            "data_format": 1,
            "commands": [
                "document.inspect", "plugin.preview", "storage.get", "storage.patch", "model.mesh",
                "timeline.delete", "timeline.group", "component.activate", "component.create", "component.move_bodies", "sketch.create", "sketch.insert_dxf", "sketch.line",
                "sketch.finish", "solid.extrude", "solid.combine", "body.rename", "file.send_to_slicer",
            ],
            "permissions": {"command_groups": ["file"]},
            "limits": {"fuel": 50000000000, "memory_mib": 128, "deadline_ms": 30000, "host_calls": 256},
            "entries": entries,
        },
    }


def write(lang):
    global LANG
    LANG = lang
    pkg = "support-fins" if lang == "de" else "support-fins-en"
    path = os.path.join(HERE, pkg, "plugin.json")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as f:
        json.dump(build(), f, ensure_ascii=False, indent=1)
        f.write("\n")
    print("wrote", path)


if __name__ == "__main__":
    which = sys.argv[1] if len(sys.argv) > 1 else "all"
    for lang in (["de", "en"] if which == "all" else [which]):
        write(lang)
