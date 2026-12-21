//! Stützfinnen: Stützen für den 3D-Druck, die schon im Modell stecken.
//!
//! Das Plugin liest das Netz eines Körpers (`model.mesh`), sucht die Unterseiten, die Stütze
//! brauchen, und baut darunter dünne senkrechte Finnen mit Zinken an der Oberkante und Füßen auf
//! dem Bett als echten Körper `<Teil> Stützen`. Der wandert beim 3MF-Export und bei
//! „An Slicer senden“ mit; der Slicer muss keine Stützen mehr erzeugen.

#[macro_use]
pub mod i18n;
pub mod fins;
pub mod mesh;
pub mod plan;

/// Höchstzahl der Host-Aufrufe je Lauf (Manifest `limits.host_calls`).
pub const HOST_CALLS: usize = 256;

#[cfg(any(target_arch = "wasm32", feature = "component-check"))]
mod component {
    wit_bindgen::generate!({ path: "wit", world: "command-plugin" });

    use crate::plan::{params_from_json, text};
    use craft::plugin::commands;
    use craft::plugin::control;
    use craft::plugin::types::{CommandFailure, FieldFailure, PluginError};
    use exports::craft::plugin::entry::Guest;
    use serde_json::{Value, json};
    use std::cell::Cell;

    thread_local! {
        static CALLS: Cell<usize> = const { Cell::new(0) };
    }

    fn run(cmd: &str, args: Value) -> Result<Value, PluginError> {
        CALLS.with(|c| c.set(c.get() + 1));
        let r = commands::run(cmd, &args.to_string())?;
        Ok(serde_json::from_str(&r).unwrap_or(Value::Null))
    }

    fn calls() -> usize {
        CALLS.with(|c| c.get())
    }

    fn invalid(field: &str, reason: impl ToString) -> PluginError {
        PluginError::InvalidInput(FieldFailure {
            field: field.into(),
            reason: reason.to_string(),
        })
    }

    fn reason(e: &PluginError) -> String {
        match e {
            PluginError::CommandFailed(CommandFailure { command, reason }) => {
                format!("{command}: {reason}")
            }
            PluginError::InvalidInput(FieldFailure { field, reason }) => {
                format!("{field}: {reason}")
            }
            PluginError::PermissionDenied(s)
            | PluginError::LimitExceeded(s)
            | PluginError::Trap(s)
            | PluginError::Unsupported(s) => s.clone(),
            PluginError::InvalidManifest(FieldFailure { field, reason }) => {
                format!("{field}: {reason}")
            }
            PluginError::Cancelled => "cancelled".into(),
        }
    }

    /// Der Körper aus dem Feld „Körper“: im Dialog angeklickt (`[{"type": "body", "name": …}]`),
    /// aus Skripten auch als Name.
    fn picked_body(v: &Value) -> String {
        match v.get("koerper") {
            Some(Value::String(s)) => s.trim().to_string(),
            Some(Value::Array(a)) => a
                .first()
                .and_then(|it| {
                    it.get("name")
                        .and_then(Value::as_str)
                        .or_else(|| it.as_str())
                })
                .unwrap_or("")
                .trim()
                .to_string(),
            _ => String::new(),
        }
    }

    struct Plugin;

    impl Guest for Plugin {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            CALLS.with(|c| c.set(0));
            let v: Value = serde_json::from_str(&params).map_err(|e| invalid("params", e))?;
            let reply = match entry.as_str() {
                "stuetzen" => build(&v)?,
                "entfernen" => remove(&v)?,
                other => {
                    return Err(invalid(
                        "entry",
                        t!(
                            format!("unbekannter Eintrag `{other}`"),
                            format!("unknown entry `{other}`")
                        ),
                    ));
                }
            };
            Ok(crate::i18n::reply_keys(reply).to_string())
        }
    }

    /// Was der Entwurf an Namen und Körpern hat.
    struct Doc {
        taken: Vec<String>,
        bodies: Vec<String>,
        /// Ids aller Features und Skizzen in der Zeitleiste, in ihrer Reihenfolge.
        features: Vec<i64>,
        /// Ids der Zeitleisten-Ordner.
        folders: Vec<i64>,
    }

    fn inspect() -> Result<Doc, PluginError> {
        let doc = run(
            "document.inspect",
            json!({"timeline": "summary", "bodies": "names", "measure": false, "sketch_counts": false}),
        )?;
        let name = |it: &Value| {
            it.get("name")
                .and_then(Value::as_str)
                .or_else(|| it.as_str())
                .map(str::to_string)
        };
        let mut taken = Vec::new();
        let mut bodies = Vec::new();
        for key in ["timeline", "bodies", "sketches"] {
            for it in doc.get(key).and_then(Value::as_array).into_iter().flatten() {
                if let Some(n) = name(it) {
                    if key == "bodies" {
                        bodies.push(n.clone());
                    }
                    taken.push(n);
                }
            }
        }
        let ids = |key: &str| -> Vec<i64> {
            doc.get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|it| it.get("id").and_then(Value::as_i64))
                .collect()
        };
        Ok(Doc {
            taken,
            bodies,
            features: ids("timeline"),
            folders: ids("timeline_folders"),
        })
    }

    /// Gespeicherte Stützen: Teil → {koerper, features, ordner}.
    fn stored() -> Result<serde_json::Map<String, Value>, PluginError> {
        let s = run("storage.get", json!({}))?;
        Ok(s.pointer("/document/stuetzen")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default())
    }

    /// Die Features alter Stützen löschen: ihren Ordner und was außerhalb davon noch da ist.
    /// Nur, was es im Entwurf noch gibt: ein fehlgeschlagener Befehl bräche den ganzen Lauf ab.
    fn delete_old(entry: &Value, doc: &Doc) -> Result<bool, PluginError> {
        let mut any = false;
        let folder = entry
            .get("ordner")
            .and_then(Value::as_i64)
            .filter(|g| doc.folders.contains(g));
        let inside: Vec<i64> = entry
            .get("im_ordner")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_i64)
            .collect();
        if let Some(g) = folder {
            run("timeline.delete", json!({"groups": [g]}))?;
            any = true;
        }
        let rest: Vec<i64> = entry
            .get("features")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_i64)
            .filter(|id| doc.features.contains(id) && !(folder.is_some() && inside.contains(id)))
            .collect();
        if !rest.is_empty() {
            run("timeline.delete", json!({"features": rest}))?;
            any = true;
        }
        Ok(any)
    }

    fn is_support_name(n: &str) -> bool {
        n.ends_with(" Stützen")
            || n.ends_with(" Supports")
            || n.contains(" Stützen ")
            || n.contains(" Supports ")
    }

    fn build(v: &Value) -> Result<Value, PluginError> {
        let p = params_from_json(v).map_err(|(f, m)| invalid(&f, m))?;
        let preview = run("plugin.preview", json!({}))?
            .get("preview")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let mut doc = inspect()?;
        let saved = stored()?;
        let support_bodies: Vec<String> = saved
            .values()
            .filter_map(|e| e.get("koerper").and_then(Value::as_str).map(str::to_string))
            .collect();

        // welcher Körper?
        let wanted = picked_body(v);
        let wanted = wanted.as_str();
        let part = if !wanted.is_empty() {
            if !doc.bodies.iter().any(|b| b == wanted) {
                return Err(invalid(
                    "koerper",
                    t!(
                        format!(
                            "Den Körper `{wanted}` gibt es nicht. Vorhanden: {}",
                            doc.bodies.join(", ")
                        ),
                        format!(
                            "There is no body `{wanted}`. Bodies: {}",
                            doc.bodies.join(", ")
                        )
                    ),
                ));
            }
            wanted.to_string()
        } else {
            let cands: Vec<&String> = doc
                .bodies
                .iter()
                .filter(|b| !support_bodies.contains(b) && !is_support_name(b))
                .collect();
            match cands.as_slice() {
                [one] => (*one).clone(),
                [] => {
                    return Err(invalid(
                        "koerper",
                        t!(
                            "Der Entwurf hat keinen Körper, der Stützen bekommen kann.",
                            "The design has no body to support."
                        ),
                    ));
                }
                many => {
                    let list: Vec<&str> = many.iter().map(|s| s.as_str()).collect();
                    return Err(invalid(
                        "koerper",
                        t!(
                            format!(
                                "Mehrere Körper: bitte unter Körper einen angeben ({}).",
                                list.join(", ")
                            ),
                            format!("Several bodies: name one under Body ({}).", list.join(", "))
                        ),
                    ));
                }
            }
        };

        // Netz lesen; zu fein für die Grenze von model.mesh → gröber versuchen
        control::progress(0.02, t!("Netz lesen", "Reading the mesh"));
        let mut tol = crate::plan::number_or(v, "netz_toleranz", 0.05);
        let mut mesh_json = None;
        for attempt in 0..4 {
            match run("model.mesh", json!({"body": part, "tolerance": tol})) {
                Ok(m) => {
                    mesh_json = Some(m);
                    break;
                }
                Err(e) if attempt < 3 && !matches!(e, PluginError::PermissionDenied(_)) => {
                    tol *= 3.0
                }
                Err(e) => return Err(e),
            }
        }
        let mesh_json = mesh_json.unwrap_or(Value::Null);
        // Komponente des Teils: dort entstehen die Stützen, in deren Koordinaten liegt das Netz
        let comp = mesh_json
            .get("component")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let mesh = crate::mesh::Mesh::from_json(&mesh_json).map_err(|m| invalid("koerper", m))?;
        if mesh.t.is_empty() {
            return Err(invalid(
                "koerper",
                t!(
                    format!("`{part}` hat kein Netz."),
                    format!("`{part}` has no mesh.")
                ),
            ));
        }
        control::progress(0.08, t!("Überhänge suchen", "Finding overhangs"));
        let sup = crate::fins::compute(&mesh, &p);

        // alte Stützen dieses Körpers ersetzen
        let replaced = match saved.get(&part) {
            Some(old) => {
                let gone = delete_old(old, &doc)?;
                if gone {
                    doc = inspect()?;
                }
                gone
            }
            None => false,
        };
        let mut reply_extra =
            json!({"ersetzt": replaced, "netz": {"dreiecke": mesh.t.len(), "toleranz_mm": tol}});

        if sup.walls.is_empty() {
            if !preview && saved.contains_key(&part) {
                run(
                    "storage.patch",
                    json!({"patch": {"stuetzen": {part.clone(): Value::Null}}}),
                )?;
            }
            let mut r = json!({
                "koerper": part, "finnen": 0,
                "ueberhang_mm2": (sup.overhang_area * 10.0).round() / 10.0,
                "hinweis": t!(
                    format!("Keine Unterseite flacher als {}° braucht Stützen.", crate::i18n::num(90.0 - p.angle)),
                    format!("No downward face flatter than {}° needs support.", crate::i18n::num(90.0 - p.angle))
                ),
            });
            merge(&mut r, reply_extra);
            return Ok(r);
        }

        let slicer = text(v, "slicer").to_string();
        let group = comp == 0
            && v.get("zusammenfassen")
                .and_then(Value::as_bool)
                .unwrap_or(true);
        // Komponente aktivieren, Ordner, Speicher, Slicer, Druck-Komponente + Puffer
        let reserve = 4 + usize::from(!slicer.is_empty()) + 2 * usize::from(group);
        run("component.activate", json!({"component": comp}))?;
        let ctx = crate::plan::Ctx {
            part: part.clone(),
            taken: doc.taken.clone(),
            preview,
            budget: crate::HOST_CALLS.saturating_sub(calls() + reserve),
        };
        let plan = crate::plan::plan(&sup, &ctx)
            .map_err(|(f, m)| PluginError::LimitExceeded(format!("{f}: {m}")))?;

        let total = plan.commands.len();
        let mut features: Vec<Value> = Vec::new();
        let mut made: Vec<String> = Vec::new();
        for (i, (cmd, args)) in plan.commands.iter().enumerate() {
            if control::cancelled() {
                return Err(PluginError::Cancelled);
            }
            control::progress(
                0.1 + 0.85 * i as f32 / total.max(1) as f32,
                &t!(
                    format!("Stützen bauen: {} von {total}", i + 1),
                    format!("Building supports: {} of {total}", i + 1)
                ),
            );
            let r = run(cmd, args.clone())?;
            for key in ["sketch", "feature"] {
                if let Some(id) = r.get(key).filter(|x| x.is_i64() || x.is_u64()) {
                    features.push(id.clone());
                }
            }
            if let Some(b) = r.get("created_bodies").and_then(Value::as_array) {
                made.extend(b.iter().filter_map(Value::as_str).map(str::to_string));
            }
        }
        let Some(first) = made.first().cloned() else {
            return Err(invalid(
                "abstand",
                t!("Es entstand kein Stützkörper.", "No support body was made."),
            ));
        };
        if made.len() > 1 {
            let r = run(
                "solid.combine",
                json!({"target": first, "tools": &made[1..], "operation": "join", "touching": "one_body", "name": plan.body}),
            )?;
            if let Some(id) = r.get("feature") {
                features.push(id.clone());
            }
        }
        let r = run("body.rename", json!({"body": first, "name": plan.body}))?;
        if let Some(id) = r.get("feature").filter(|x| x.is_i64() || x.is_u64()) {
            features.push(id.clone());
        }
        // alles, was dieser Lauf in die Zeitleiste gesetzt hat, in einen Ordner: es steht am Ende,
        // also lückenlos hintereinander (das verlangt timeline.group)
        let after = inspect()?;
        let first_new = features.iter().filter_map(Value::as_i64).min();
        let inside: Vec<i64> =
            match first_new.and_then(|f| after.features.iter().position(|&id| id == f)) {
                Some(pos) => after.features[pos..].to_vec(),
                None => Vec::new(),
            };
        let folder = if inside.is_empty() {
            None
        } else {
            run(
                "timeline.group",
                json!({"features": inside, "name": plan.body}),
            )?
            .get("group")
            .and_then(Value::as_i64)
        };
        let mut features: Vec<i64> = inside.clone();

        // Teil und Stützen in eine Komponente: 3MF und Slicer laden sie dann als ein Objekt mit zwei Teilen
        if group {
            let name =
                crate::plan::unique_name(&format!("{part} {}", t!("Druck", "Print")), &after.taken);
            let c = run(
                "component.create",
                json!({"name": name, "parent": 0, "activate": false}),
            )?;
            if let Some(cid) = c.get("component").and_then(Value::as_i64) {
                let m = run(
                    "component.move_bodies",
                    json!({"bodies": [part, plan.body], "component": cid}),
                )?;
                // die Übertragung der Stützen gehört zu ihnen (die zweite), die des Teils bleibt
                if let Some(f) = m
                    .get("features")
                    .and_then(Value::as_array)
                    .and_then(|f| f.get(1))
                    .and_then(Value::as_i64)
                {
                    features.push(f);
                }
                reply_extra["druck_komponente"] = json!(name);
            }
        }

        if !preview {
            run(
                "storage.patch",
                json!({"patch": {"stuetzen": {part.clone(): {"koerper": plan.body, "features": features, "im_ordner": inside, "ordner": folder}}}}),
            )?;
            if !slicer.is_empty() {
                match run(
                    "file.send_to_slicer",
                    json!({"slicer": slicer, "bodies": [part, plan.body], "wait": "return"}),
                ) {
                    Ok(_) => reply_extra["slicer"] = json!(slicer),
                    Err(e) => {
                        reply_extra["hinweis"] = json!(t!(
                            format!(
                                "Stützen gebaut, aber der Slicer ließ sich nicht öffnen: {}",
                                reason(&e)
                            ),
                            format!(
                                "Supports built, but the slicer could not be opened: {}",
                                reason(&e)
                            )
                        ))
                    }
                }
            }
        }
        let mut reply = plan.reply;
        merge(&mut reply, reply_extra);
        control::progress(1.0, t!("fertig", "done"));
        Ok(reply)
    }

    fn merge(a: &mut Value, b: Value) {
        if let (Some(a), Value::Object(b)) = (a.as_object_mut(), b) {
            for (k, v) in b {
                a.insert(k, v);
            }
        }
    }

    /// Stützen eines Körpers (oder aller) wieder entfernen.
    fn remove(v: &Value) -> Result<Value, PluginError> {
        let saved = stored()?;
        let wanted = picked_body(v);
        let wanted = wanted.as_str();
        // angeklickt werden kann das Teil oder sein Stützen-Körper
        let owner = saved
            .iter()
            .find(|(part, e)| {
                part.as_str() == wanted || e.get("koerper").and_then(Value::as_str) == Some(wanted)
            })
            .map(|(part, _)| part.clone());
        let parts: Vec<String> = if wanted.is_empty() {
            saved.keys().cloned().collect()
        } else if let Some(part) = owner {
            vec![part]
        } else {
            return Err(invalid(
                "koerper",
                t!(
                    format!(
                        "`{wanted}` hat keine Stützen von diesem Plugin. Mit Stützen: {}",
                        saved.keys().cloned().collect::<Vec<_>>().join(", ")
                    ),
                    format!(
                        "`{wanted}` has no supports from this plugin. With supports: {}",
                        saved.keys().cloned().collect::<Vec<_>>().join(", ")
                    )
                ),
            ));
        };
        if parts.is_empty() {
            return Ok(
                json!({"entfernt": [], "hinweis": t!("Keine Stützen von diesem Plugin im Entwurf.", "No supports from this plugin in the design.")}),
            );
        }
        let mut patch = serde_json::Map::new();
        for part in &parts {
            let doc = inspect()?;
            delete_old(&saved[part], &doc)?;
            patch.insert(part.clone(), Value::Null);
        }
        run("storage.patch", json!({"patch": {"stuetzen": patch}}))?;
        Ok(json!({"entfernt": parts}))
    }

    export!(Plugin);
}
