//! Sprache der Ausgabe. SolidCraft gibt Plugins die App-Sprache nicht weiter; deshalb wird jedes
//! Paket in einer Sprache gebaut: Deutsch (Standard) oder Englisch (Cargo-Feature `en`).

/// Englische Texte (Paket `support-fins-en`)?
pub const EN: bool = cfg!(feature = "en");

/// `t!(deutsch, englisch)`: der Text in der Sprache dieses Pakets.
#[macro_export]
macro_rules! t {
    ($de:expr, $en:expr) => {
        if $crate::i18n::EN { $en } else { $de }
    };
}

/// Zahl mit höchstens zwei Nachkommastellen, im Deutschen mit Komma.
pub fn num(v: f64) -> String {
    let mut s = format!("{v:.2}");
    while s.contains('.') && (s.ends_with('0') || s.ends_with('.')) {
        s.pop();
    }
    if EN { s } else { s.replace('.', ",") }
}

/// Schlüssel der Rückmeldung auf Englisch umbenennen (rekursiv).
pub fn reply_keys(v: serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    if !EN {
        return v;
    }
    const MAP: &[(&str, &str)] = &[
        ("koerper", "body"),
        ("stuetzen", "supports"),
        ("richtung", "direction"),
        ("finnen", "fins"),
        ("waende", "walls"),
        ("fuesse", "pads"),
        ("streben", "braces"),
        ("zinken", "tines"),
        ("ueberhang_mm2", "overhang_mm2"),
        ("bett_z_mm", "bed_z_mm"),
        ("befehle", "commands"),
        ("hinweis", "note"),
        ("hinweise", "notes"),
        ("ersetzt", "replaced"),
        ("slicer", "slicer"),
        ("netz", "mesh"),
        ("dreiecke", "triangles"),
        ("toleranz_mm", "tolerance_mm"),
        ("entfernt", "removed"),
        ("vorschau_gekuerzt", "preview_shortened"),
        ("druck_komponente", "print_component"),
        ("formular", "form"),
    ];
    match v {
        Value::Object(m) => Value::Object(
            m.into_iter()
                .map(|(k, v)| {
                    let k = MAP
                        .iter()
                        .find(|(de, _)| *de == k)
                        .map(|(_, en)| en.to_string())
                        .unwrap_or(k);
                    (k, reply_keys(v))
                })
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.into_iter().map(reply_keys).collect()),
        other => other,
    }
}
