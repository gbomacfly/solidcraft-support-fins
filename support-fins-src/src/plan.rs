//! Formularwerte → Parameter, berechnete Stützen → SolidCraft-Befehle.

use crate::fins::{Axis, Direction, Kind, Params, Supports, Wall};
use crate::i18n::num;
use serde_json::{Value, json};

pub type Fail = (String, String);

fn fail(field: &str, msg: String) -> Fail {
    (field.to_string(), msg)
}

fn number(v: &Value, key: &str, default: f64, min: f64, max: f64) -> Result<f64, Fail> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(x) => {
            let n = x
                .as_f64()
                .or_else(|| {
                    x.as_str()
                        .and_then(|s| s.trim().replace(',', ".").parse().ok())
                })
                .ok_or_else(|| {
                    fail(
                        key,
                        t!("keine Zahl".to_string(), "not a number".to_string()),
                    )
                })?;
            if !n.is_finite() || n < min || n > max {
                return Err(fail(
                    key,
                    t!(
                        format!("muss zwischen {} und {} liegen", num(min), num(max)),
                        format!("must be between {} and {}", num(min), num(max))
                    ),
                ));
            }
            Ok(n)
        }
    }
}

/// Eine Zahl aus den Formularwerten, ohne Prüfung (für Felder, die nur weitergereicht werden).
pub fn number_or(v: &Value, key: &str, default: f64) -> f64 {
    v.get(key)
        .and_then(Value::as_f64)
        .filter(|n| n.is_finite() && *n > 0.0)
        .unwrap_or(default)
}

fn flag(v: &Value, key: &str, default: bool) -> bool {
    v.get(key).and_then(Value::as_bool).unwrap_or(default)
}

pub fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
}

/// Die Felder des Formulars (deutsche Schlüssel in beiden Paketen).
pub fn params_from_json(v: &Value) -> Result<Params, Fail> {
    let d = Params::default();
    let direction = match text(v, "richtung") {
        "" | "auto" => Direction::Auto,
        "x" => Direction::X,
        "y" => Direction::Y,
        "kreuz" | "cross" => Direction::Cross,
        other => {
            return Err(fail(
                "richtung",
                t!(
                    format!("unbekannte Richtung `{other}`"),
                    format!("unknown direction `{other}`")
                ),
            ));
        }
    };
    let p = Params {
        direction,
        angle: number(v, "ueberhangwinkel", d.angle, 10.0, 85.0)?,
        spacing: number(v, "abstand", d.spacing, 1.0, 100.0)?,
        thickness: number(v, "wandstaerke", d.thickness, 0.2, 10.0)?,
        gap_top: number(v, "kontaktabstand", d.gap_top, 0.0, 3.0)?,
        gap_bottom: number(v, "bodenabstand", d.gap_bottom, 0.0, 3.0)?,
        gap_side: number(v, "seitenabstand", d.gap_side, 0.0, 5.0)?,
        tine_height: number(v, "zinkenhoehe", d.tine_height, 0.0, 10.0)?,
        tine_pitch: number(v, "zinkenteilung", d.tine_pitch, 0.5, 50.0)?,
        tine_tip: number(v, "zinkenspitze", d.tine_tip, 0.1, 5.0)?,
        pads: flag(v, "bettfuss", d.pads),
        pad_width: number(v, "fussbreite", d.pad_width, 0.5, 30.0)?,
        pad_height: number(v, "fusshoehe", d.pad_height, 0.1, 5.0)?,
        braces: flag(v, "querstreben", d.braces),
        brace_spacing: number(v, "strebenabstand", d.brace_spacing, 3.0, 500.0)?,
        brace_min_height: number(v, "strebenhoehe", d.brace_min_height, 1.0, 500.0)?,
        brace_fraction: number(v, "strebenanteil", d.brace_fraction * 100.0, 10.0, 100.0)? / 100.0,
        step: number(v, "aufloesung", d.step, 0.05, 2.0)?,
        min_length: number(v, "mindestlaenge", d.min_length, 0.0, 100.0)?,
    };
    if p.tine_tip >= p.tine_pitch {
        return Err(fail(
            "zinkenspitze",
            t!(
                "muss schmaler sein als die Zinkenteilung".to_string(),
                "must be narrower than the tine pitch".to_string()
            ),
        ));
    }
    Ok(p)
}

/// Was der Lauf vom Entwurf weiß.
#[derive(Clone, Debug, Default)]
pub struct Ctx {
    /// Name des gestützten Körpers.
    pub part: String,
    /// Namen von Körpern, Skizzen und Features im Entwurf.
    pub taken: Vec<String>,
    /// Live-Vorschau: ohne Befehlsgruppe `file`, also ohne `sketch.insert_dxf`.
    pub preview: bool,
    /// Wie viele Befehle der Plan höchstens absetzen darf.
    pub budget: usize,
}

#[derive(Debug, Default)]
pub struct Plan {
    /// Skizzen und Extrusionen. Jede Extrusion legt je getrenntem Umriss einen Körper an; danach
    /// vereint `solid.combine` alle neuen Körper zu einem und `body.rename` benennt ihn (`body`).
    pub commands: Vec<(String, Value)>,
    /// Name des fertigen Stützen-Körpers.
    pub body: String,
    pub reply: Value,
}

fn r4(v: f64) -> f64 {
    let r = (v * 10000.0).round() / 10000.0;
    if r == 0.0 { 0.0 } else { r }
}

pub fn unique_name(base: &str, taken: &[String]) -> String {
    if !taken.iter().any(|t| t == base) {
        return base.to_string();
    }
    (2..)
        .map(|i| format!("{base} {i}"))
        .find(|n| !taken.iter().any(|t| t == n))
        .unwrap()
}

/// Die Umrisse einer Wand als DXF (geschlossene LWPOLYLINE, Skizzenkoordinaten in mm).
pub fn wall_dxf(w: &Wall) -> String {
    use std::fmt::Write;
    let mut s = String::from("0\nSECTION\n2\nENTITIES\n");
    for g in &w.groups {
        for p in &g.polys {
            let _ = write!(s, "0\nLWPOLYLINE\n8\n0\n90\n{}\n70\n1\n", p.pts.len());
            for q in &p.pts {
                let _ = write!(s, "10\n{}\n20\n{}\n", r4(q[0]), r4(q[1]));
            }
        }
    }
    s.push_str("0\nENDSEC\n0\nEOF\n");
    s
}

/// Ebene einer Wand für `sketch.create`: Skizzen-x läuft entlang der Wand, Skizzen-y nach oben.
pub fn wall_plane(w: &Wall) -> Value {
    match w.along {
        Axis::X => {
            json!({"origin": [0.0, r4(w.at), 0.0], "x_dir": [1.0, 0.0, 0.0], "y_dir": [0.0, 0.0, 1.0]})
        }
        Axis::Y => {
            json!({"origin": [r4(w.at), 0.0, 0.0], "x_dir": [0.0, 1.0, 0.0], "y_dir": [0.0, 0.0, 1.0]})
        }
    }
}

fn wall_cost(w: &Wall, dxf: bool) -> usize {
    let polys: usize = w.groups.iter().map(|g| g.polys.len()).sum();
    2 + if dxf { 1 } else { polys } + w.groups.iter().filter(|g| !g.polys.is_empty()).count()
}

/// Die Befehle, die die Stützen als Körper bauen.
pub fn plan(sup: &Supports, ctx: &Ctx) -> Result<Plan, Fail> {
    let dxf = !ctx.preview;
    let mut walls: Vec<&Wall> = sup.walls.iter().collect();
    let base = format!("{} {}", ctx.part, t!("Stützen", "Supports"));
    let final_name = unique_name(&base, &ctx.taken);
    let fixed = 2; // solid.combine + body.rename, vom Plugin angehängt
    let mut cost: usize = walls.iter().map(|w| wall_cost(w, dxf)).sum::<usize>() + fixed;
    let mut shortened = false;
    if cost > ctx.budget {
        if ctx.preview {
            // Vorschau: erst ohne Streben, dann nur so viele Wände wie gehen
            walls.retain(|w| w.groups.iter().all(|g| g.kind != Kind::Brace));
            let mut c = fixed;
            let mut keep = 0;
            for w in &walls {
                let wc = wall_cost(w, false);
                if c + wc > ctx.budget {
                    break;
                }
                c += wc;
                keep += 1;
            }
            walls.truncate(keep);
            cost = c;
            shortened = true;
        } else {
            return Err(fail(
                "abstand",
                t!(
                    format!(
                        "Die Stützen brauchen {cost} Befehle, erlaubt sind {}. Größeren Finnenabstand, weniger Querstreben oder eine feste Richtung wählen.",
                        ctx.budget
                    ),
                    format!(
                        "The supports need {cost} commands; {} are allowed. Choose a wider fin spacing, fewer braces or one fixed direction.",
                        ctx.budget
                    )
                ),
            ));
        }
    }

    let mut commands: Vec<(String, Value)> = Vec::with_capacity(cost);
    let mut taken = ctx.taken.clone();
    taken.push(final_name.clone());
    for (i, w) in walls.iter().enumerate() {
        let sketch = unique_name(
            &format!("{base} {} {}", w.along.key().to_uppercase(), i + 1),
            &taken,
        );
        taken.push(sketch.clone());
        commands.push((
            "sketch.create".into(),
            json!({"plane": wall_plane(w), "frame": "component", "name": sketch}),
        ));
        if dxf {
            commands.push((
                "sketch.insert_dxf".into(),
                json!({"text": wall_dxf(w), "at": [0.0, 0.0]}),
            ));
        } else {
            for g in &w.groups {
                for p in &g.polys {
                    let pts: Vec<[f64; 2]> = p.pts.iter().map(|q| [r4(q[0]), r4(q[1])]).collect();
                    commands.push((
                        "sketch.line".into(),
                        json!({"points": pts, "closed": true, "infer": false}),
                    ));
                }
            }
        }
        commands.push(("sketch.finish".into(), json!({})));
        for g in w.groups.iter().filter(|g| !g.polys.is_empty()) {
            let body = unique_name(
                &format!(
                    "{sketch} {}",
                    match g.kind {
                        Kind::Fin => t!("Finnen", "fins"),
                        Kind::Pad => t!("Fuß", "pad"),
                        Kind::Brace => t!("Streben", "braces"),
                    }
                ),
                &taken,
            );
            taken.push(body.clone());
            let picks: Vec<Value> = g
                .polys
                .iter()
                .map(|p| json!({"point": [r4(p.inside[0]), r4(p.inside[1])]}))
                .collect();
            commands.push((
                "solid.extrude".into(),
                json!({"sketch": sketch, "profiles": picks, "exact_regions": true, "direction": "symmetric", "distance": r4(g.thickness),
                       "operation": "new", "body_name": body, "touching": "one_body", "name": body}),
            ));
        }
    }
    let richtung = if sup.axes.len() > 1 {
        t!("kreuz", "cross").to_string()
    } else {
        sup.axes.first().map_or("x", |a| a.key()).to_string()
    };
    let mut reply = json!({
        "koerper": ctx.part,
        "stuetzen": final_name,
        "richtung": richtung,
        "finnen": sup.fins,
        "fuesse": sup.pads,
        "streben": sup.braces,
        "zinken": sup.tines,
        "waende": walls.len(),
        "ueberhang_mm2": (sup.overhang_area * 10.0).round() / 10.0,
        "bett_z_mm": r4(sup.bed),
        "befehle": commands.len() + fixed,
    });
    if shortened {
        reply["vorschau_gekuerzt"] = json!(true);
        reply["hinweis"] = json!(t!(
            "Die Vorschau zeigt nur einen Teil der Stützen; Erzeugen baut alle.",
            "The preview shows only part of the supports; Create builds all of them."
        ));
    }
    Ok(Plan {
        commands,
        body: final_name,
        reply,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fins::{Group, Poly};

    fn wall(along: Axis, n: usize) -> Wall {
        let polys = (0..n)
            .map(|i| Poly {
                pts: vec![
                    [i as f64 * 10.0, 0.0],
                    [i as f64 * 10.0 + 5.0, 0.0],
                    [i as f64 * 10.0 + 5.0, 5.0],
                ],
                inside: [i as f64 * 10.0 + 3.0, 1.0],
            })
            .collect();
        Wall {
            along,
            at: 3.5,
            groups: vec![Group {
                kind: Kind::Fin,
                thickness: 0.8,
                polys,
            }],
        }
    }

    #[test]
    fn plan_builds_sketch_extrude_and_one_body() {
        let sup = Supports {
            walls: vec![wall(Axis::X, 2), wall(Axis::Y, 1)],
            fins: 3,
            axes: vec![Axis::X],
            ..Default::default()
        };
        let ctx = Ctx {
            part: "Teil".into(),
            taken: vec!["Teil".into()],
            preview: false,
            budget: 245,
        };
        let p = plan(&sup, &ctx).unwrap();
        let ids: Vec<&str> = p.commands.iter().map(|c| c.0.as_str()).collect();
        assert_eq!(
            ids,
            [
                "sketch.create",
                "sketch.insert_dxf",
                "sketch.finish",
                "solid.extrude",
                "sketch.create",
                "sketch.insert_dxf",
                "sketch.finish",
                "solid.extrude"
            ]
        );
        assert_eq!(p.body, t!("Teil Stützen", "Teil Supports"));
        assert_eq!(p.commands[0].1["plane"]["origin"], json!([0.0, 3.5, 0.0]));
        assert_eq!(p.commands[4].1["plane"]["x_dir"], json!([0.0, 1.0, 0.0]));
        assert!(
            p.commands[1].1["text"]
                .as_str()
                .unwrap()
                .matches("LWPOLYLINE")
                .count()
                == 2
        );
        // Vorschau: Linien statt DXF
        let p = plan(
            &sup,
            &Ctx {
                preview: true,
                ..ctx.clone()
            },
        )
        .unwrap();
        assert_eq!(
            p.commands.iter().filter(|c| c.0 == "sketch.line").count(),
            3
        );
        // zu viele Befehle
        let err = plan(
            &sup,
            &Ctx {
                budget: 5,
                ..ctx.clone()
            },
        )
        .unwrap_err();
        assert_eq!(err.0, "abstand");
        let p = plan(
            &sup,
            &Ctx {
                budget: 9,
                preview: true,
                ..ctx
            },
        )
        .unwrap();
        assert_eq!(p.reply["vorschau_gekuerzt"], json!(true));
    }

    #[test]
    fn names_stay_unique() {
        assert_eq!(unique_name("A", &["A".into(), "A 2".into()]), "A 3");
        assert_eq!(unique_name("B", &["A".into()]), "B");
    }

    #[test]
    fn params_are_checked() {
        let p = params_from_json(&json!({"abstand": "6,5", "richtung": "kreuz"})).unwrap();
        assert_eq!(p.spacing, 6.5);
        assert_eq!(p.direction, Direction::Cross);
        assert_eq!(
            params_from_json(&json!({"wandstaerke": 0})).unwrap_err().0,
            "wandstaerke"
        );
        assert_eq!(
            params_from_json(&json!({"zinkenspitze": 3, "zinkenteilung": 2}))
                .unwrap_err()
                .0,
            "zinkenspitze"
        );
    }
}
