//! Stützen ohne SolidCraft-Oberfläche planen:
//!
//! ```sh
//! cargo run --release --bin plan -- teil.stl '{"abstand": 4}' [--part Teil] [--preview]
//! cargo run --release --bin plan -- mesh.json            # Antwort von model.mesh
//! ```
//!
//! Schreibt `script.json` (für `solidcraft-cli run script.json --in design.sc`) und gibt die
//! Rückmeldung aus, wie das Plugin sie gäbe.

use serde_json::{Value, json};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = args.first() else {
        eprintln!("usage: plan <teil.stl|mesh.json> ['{{params}}'] [--part NAME] [--preview]");
        std::process::exit(2);
    };
    let params: Value = args
        .get(1)
        .filter(|a| a.starts_with('{'))
        .map(|a| serde_json::from_str(a).expect("params: JSON"))
        .unwrap_or(json!({}));
    let part = args
        .iter()
        .position(|a| a == "--part")
        .and_then(|i| args.get(i + 1))
        .cloned()
        .unwrap_or_else(|| "Teil".into());
    let preview = args.iter().any(|a| a == "--preview");
    let data = std::fs::read(path).expect("read input");
    let mesh = if path.ends_with(".json") {
        let v: Value = serde_json::from_slice(&data).expect("mesh JSON");
        // auch eine `solidcraft-cli run --results`-Antwort: das erste Ergebnis mit positions
        let v = find_mesh(&v).expect("no positions/triangles in JSON");
        support_fins::mesh::Mesh::from_json(v).expect("mesh")
    } else {
        support_fins::mesh::Mesh::from_stl(&data).expect("stl")
    };
    let p =
        support_fins::plan::params_from_json(&params).unwrap_or_else(|(f, m)| panic!("{f}: {m}"));
    let t0 = std::time::Instant::now();
    let sup = support_fins::fins::compute(&mesh, &p);
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    let ctx = support_fins::plan::Ctx {
        part,
        taken: vec![],
        preview,
        budget: 245,
    };
    match support_fins::plan::plan(&sup, &ctx) {
        Ok(plan) => {
            let cmds: Vec<Value> = plan
                .commands
                .iter()
                .map(|(c, a)| json!({"command": c, "params": a}))
                .collect();
            std::fs::write(
                "script.json",
                serde_json::to_string(&json!({"commands": cmds})).unwrap(),
            )
            .unwrap();
            println!("{}", serde_json::to_string_pretty(&plan.reply).unwrap());
            eprintln!(
                "{} Dreiecke, {:.0} ms, script.json: {} Befehle",
                mesh.t.len(),
                ms,
                plan.commands.len()
            );
        }
        Err((f, m)) => {
            eprintln!("{f}: {m}");
            std::process::exit(1);
        }
    }
}

fn find_mesh(v: &Value) -> Option<&Value> {
    if v.get("positions").is_some() && v.get("triangles").is_some() {
        return Some(v);
    }
    match v {
        Value::Array(a) => a.iter().find_map(find_mesh),
        Value::Object(m) => m.values().find_map(find_mesh),
        _ => None,
    }
}
