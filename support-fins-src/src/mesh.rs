//! Das Dreiecksnetz des Bauteils und senkrechte Strahlen hindurch.
//!
//! Alles in mm und in den Koordinaten der Komponente (so liefert `model.mesh` das Netz). Z zeigt
//! nach oben, das Druckbett liegt am tiefsten Punkt des Teils.

use serde_json::Value;

pub type V3 = [f64; 3];

/// Ein Treffer eines senkrechten Strahls (von unten nach oben) mit der Oberfläche.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub z: f64,
    /// true: der Strahl tritt hier ins Material ein (Fläche zeigt nach unten).
    pub enter: bool,
    pub tri: usize,
}

/// Ein freier Abschnitt eines senkrechten Strahls, zwischen zwei Oberflächen.
#[derive(Clone, Copy, Debug)]
pub struct Gap {
    /// Unterkante: Oberseite des Materials darunter, `None` = nichts darunter (Druckbett).
    pub lo: Option<f64>,
    /// Oberkante: die Unterseite, an der der Strahl wieder ins Material geht, mit ihrem Dreieck;
    /// `None` = nichts darüber.
    pub hi: Option<(f64, usize)>,
}

pub struct Mesh {
    pub p: Vec<V3>,
    pub t: Vec<[usize; 3]>,
    /// Einheitsnormale je Dreieck, nach außen.
    pub n: Vec<V3>,
    pub min: V3,
    pub max: V3,
    cell: f64,
    nx: usize,
    ny: usize,
    cells: Vec<Vec<u32>>,
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl Mesh {
    /// Aus der Antwort von `model.mesh`: `{positions: [[x,y,z]…], triangles: [[i,j,k]…]}`.
    pub fn from_json(v: &Value) -> Result<Mesh, String> {
        let pos = v
            .get("positions")
            .and_then(Value::as_array)
            .ok_or("model.mesh: positions fehlt / missing")?;
        let tri = v
            .get("triangles")
            .and_then(Value::as_array)
            .ok_or("model.mesh: triangles fehlt / missing")?;
        let mut p = Vec::with_capacity(pos.len());
        for q in pos {
            let a = q.as_array().ok_or("model.mesh: Punkt / point")?;
            let c = |i: usize| a.get(i).and_then(Value::as_f64).unwrap_or(0.0);
            p.push([c(0), c(1), c(2)]);
        }
        let mut t = Vec::with_capacity(tri.len());
        for q in tri {
            let a = q.as_array().ok_or("model.mesh: Dreieck / triangle")?;
            let c = |i: usize| a.get(i).and_then(Value::as_u64).unwrap_or(0) as usize;
            let (i, j, k) = (c(0), c(1), c(2));
            if i < p.len() && j < p.len() && k < p.len() {
                t.push([i, j, k]);
            }
        }
        Ok(Mesh::new(p, t))
    }

    /// Binäre oder ASCII-STL (für das Werkzeug `plan` und die Tests).
    pub fn from_stl(data: &[u8]) -> Result<Mesh, String> {
        let mut p: Vec<V3> = Vec::new();
        let mut t = Vec::new();
        let mut index = std::collections::HashMap::new();
        let mut add = |v: V3, p: &mut Vec<V3>| -> usize {
            let key = (v[0].to_bits(), v[1].to_bits(), v[2].to_bits());
            *index.entry(key).or_insert_with(|| {
                p.push(v);
                p.len() - 1
            })
        };
        let ascii = data.starts_with(b"solid") && data.windows(6).any(|w| w == b"vertex");
        if ascii {
            let text = String::from_utf8_lossy(data);
            let mut tri = Vec::new();
            for line in text.lines() {
                let mut it = line.split_whitespace();
                if it.next() == Some("vertex") {
                    let c: Vec<f64> = it.filter_map(|s| s.parse().ok()).collect();
                    if c.len() == 3 {
                        tri.push(add([c[0], c[1], c[2]], &mut p));
                        if tri.len() == 3 {
                            t.push([tri[0], tri[1], tri[2]]);
                            tri.clear();
                        }
                    }
                }
            }
        } else {
            if data.len() < 84 {
                return Err("STL zu kurz / too short".into());
            }
            let n = u32::from_le_bytes([data[80], data[81], data[82], data[83]]) as usize;
            for i in 0..n {
                let o = 84 + i * 50;
                if o + 50 > data.len() {
                    break;
                }
                let f = |k: usize| {
                    f32::from_le_bytes([
                        data[o + k],
                        data[o + k + 1],
                        data[o + k + 2],
                        data[o + k + 3],
                    ]) as f64
                };
                let mut ids = [0; 3];
                for (j, id) in ids.iter_mut().enumerate() {
                    let b = 12 + j * 12;
                    *id = add([f(b), f(b + 4), f(b + 8)], &mut p);
                }
                t.push(ids);
            }
        }
        if t.is_empty() {
            return Err("STL ohne Dreiecke / no triangles".into());
        }
        Ok(Mesh::new(p, t))
    }

    pub fn new(p: Vec<V3>, mut t: Vec<[usize; 3]>) -> Mesh {
        // Umlaufsinn: Normalen sollen nach außen zeigen (positives Volumen)
        let vol: f64 = t
            .iter()
            .map(|&[a, b, c]| dot(p[a], cross(p[b], p[c])))
            .sum();
        if vol < 0.0 {
            for tr in &mut t {
                tr.swap(1, 2);
            }
        }
        let n = t
            .iter()
            .map(|&[a, b, c]| {
                let v = cross(sub(p[b], p[a]), sub(p[c], p[a]));
                let l = dot(v, v).sqrt();
                if l > 0.0 {
                    [v[0] / l, v[1] / l, v[2] / l]
                } else {
                    [0.0; 3]
                }
            })
            .collect();
        let mut min = [f64::MAX; 3];
        let mut max = [f64::MIN; 3];
        for q in &p {
            for k in 0..3 {
                min[k] = min[k].min(q[k]);
                max[k] = max[k].max(q[k]);
            }
        }
        if p.is_empty() {
            min = [0.0; 3];
            max = [0.0; 3];
        }
        let w = (max[0] - min[0]).max(1e-6);
        let h = (max[1] - min[1]).max(1e-6);
        // etwa 4 Dreiecke je Zelle, Zellen nicht kleiner als 0,25 mm, höchstens 512 × 512
        let area = w * h;
        let cell = (area / (t.len().max(1) as f64 / 2.0))
            .sqrt()
            .clamp(0.25, 1e6)
            .max(w.max(h) / 512.0);
        let nx = ((w / cell).ceil() as usize).max(1);
        let ny = ((h / cell).ceil() as usize).max(1);
        let mut m = Mesh {
            p,
            t,
            n,
            min,
            max,
            cell,
            nx,
            ny,
            cells: vec![Vec::new(); nx * ny],
        };
        for i in 0..m.t.len() {
            if m.n[i][2].abs() < 1e-9 {
                continue; // senkrecht: ein senkrechter Strahl trifft sie nie
            }
            let [a, b, c] = m.t[i];
            let (pa, pb, pc) = (m.p[a], m.p[b], m.p[c]);
            let x0 = pa[0].min(pb[0]).min(pc[0]);
            let x1 = pa[0].max(pb[0]).max(pc[0]);
            let y0 = pa[1].min(pb[1]).min(pc[1]);
            let y1 = pa[1].max(pb[1]).max(pc[1]);
            let (i0, j0) = m.cell_of(x0, y0);
            let (i1, j1) = m.cell_of(x1, y1);
            for j in j0..=j1 {
                for ii in i0..=i1 {
                    m.cells[j * m.nx + ii].push(i as u32);
                }
            }
        }
        m
    }

    fn cell_of(&self, x: f64, y: f64) -> (usize, usize) {
        let i = ((x - self.min[0]) / self.cell)
            .floor()
            .clamp(0.0, (self.nx - 1) as f64) as usize;
        let j = ((y - self.min[1]) / self.cell)
            .floor()
            .clamp(0.0, (self.ny - 1) as f64) as usize;
        (i, j)
    }

    /// Z des Druckbetts: der tiefste Punkt des Teils.
    pub fn bed(&self) -> f64 {
        self.min[2]
    }

    /// Alle Treffer eines senkrechten Strahls durch (x, y), nach Z sortiert.
    pub fn hits(&self, x: f64, y: f64) -> Vec<Hit> {
        let mut out: Vec<Hit> = Vec::new();
        if x < self.min[0] || x > self.max[0] || y < self.min[1] || y > self.max[1] {
            return out;
        }
        let (i, j) = self.cell_of(x, y);
        for &ti in &self.cells[j * self.nx + i] {
            let ti = ti as usize;
            let [a, b, c] = self.t[ti];
            let (pa, pb, pc) = (self.p[a], self.p[b], self.p[c]);
            // Kantenfunktionen in XY
            let d = (pb[0] - pa[0]) * (pc[1] - pa[1]) - (pc[0] - pa[0]) * (pb[1] - pa[1]);
            if d.abs() < 1e-14 {
                continue;
            }
            let w1 = ((x - pa[0]) * (pc[1] - pa[1]) - (pc[0] - pa[0]) * (y - pa[1])) / d;
            let w2 = ((pb[0] - pa[0]) * (y - pa[1]) - (x - pa[0]) * (pb[1] - pa[1])) / d;
            let w0 = 1.0 - w1 - w2;
            const E: f64 = -1e-12;
            if w0 < E || w1 < E || w2 < E {
                continue;
            }
            let z = w0 * pa[2] + w1 * pb[2] + w2 * pc[2];
            out.push(Hit {
                z,
                enter: self.n[ti][2] < 0.0,
                tri: ti,
            });
        }
        out.sort_by(|a, b| a.z.total_cmp(&b.z));
        // doppelte Treffer auf gemeinsamen Kanten entfernen
        out.dedup_by(|b, a| (b.z - a.z).abs() < 1e-7 && b.enter == a.enter);
        out
    }

    /// Die freien Abschnitte des senkrechten Strahls durch (x, y), von unten nach oben.
    pub fn gaps(&self, x: f64, y: f64) -> Vec<Gap> {
        let mut out = Vec::new();
        let mut lo: Option<f64> = None;
        let mut outside = true;
        for h in self.hits(x, y) {
            if h.enter {
                if outside {
                    out.push(Gap {
                        lo,
                        hi: Some((h.z, h.tri)),
                    });
                    outside = false;
                }
            } else {
                lo = Some(h.z);
                outside = true;
            }
        }
        if outside {
            out.push(Gap { lo, hi: None });
        }
        out
    }

    /// Der freie Abschnitt, der knapp unter `z` liegt (der mit der höchsten Unterkante unter `z`).
    pub fn gap_below(&self, x: f64, y: f64, z: f64) -> Option<Gap> {
        self.gaps(x, y)
            .into_iter()
            .rfind(|g| g.lo.is_none_or(|l| l < z))
    }

    /// Fläche eines Dreiecks in der XY-Projektion.
    pub fn area_xy(&self, ti: usize) -> f64 {
        let [a, b, c] = self.t[ti];
        let (pa, pb, pc) = (self.p[a], self.p[b], self.p[c]);
        0.5 * ((pb[0] - pa[0]) * (pc[1] - pa[1]) - (pc[0] - pa[0]) * (pb[1] - pa[1])).abs()
    }

    pub fn tri_points(&self, ti: usize) -> [V3; 3] {
        let [a, b, c] = self.t[ti];
        [self.p[a], self.p[b], self.p[c]]
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Quader als Netz (für Tests).
    pub fn cuboid(min: V3, max: V3) -> (Vec<V3>, Vec<[usize; 3]>) {
        let p = vec![
            [min[0], min[1], min[2]],
            [max[0], min[1], min[2]],
            [max[0], max[1], min[2]],
            [min[0], max[1], min[2]],
            [min[0], min[1], max[2]],
            [max[0], min[1], max[2]],
            [max[0], max[1], max[2]],
            [min[0], max[1], max[2]],
        ];
        let t = vec![
            [0, 2, 1],
            [0, 3, 2],
            [4, 5, 6],
            [4, 6, 7],
            [0, 1, 5],
            [0, 5, 4],
            [1, 2, 6],
            [1, 6, 5],
            [2, 3, 7],
            [2, 7, 6],
            [3, 0, 4],
            [3, 4, 7],
        ];
        (p, t)
    }

    pub fn union(parts: &[(Vec<V3>, Vec<[usize; 3]>)]) -> Mesh {
        let mut p = Vec::new();
        let mut t = Vec::new();
        for (pp, tt) in parts {
            let o = p.len();
            p.extend_from_slice(pp);
            t.extend(tt.iter().map(|&[a, b, c]| [a + o, b + o, c + o]));
        }
        Mesh::new(p, t)
    }

    #[test]
    fn gaps_through_a_table() {
        // Tisch: Platte 0..40 × 0..20 auf Höhe 20..24, ein Bein 0..5
        let m = union(&[
            cuboid([0.0, 0.0, 20.0], [40.0, 20.0, 24.0]),
            cuboid([0.0, 0.0, 0.0], [5.0, 20.0, 20.0]),
        ]);
        let g = m.gaps(20.123, 10.0);
        assert_eq!(g.len(), 2);
        assert!(g[0].lo.is_none());
        assert!((g[0].hi.unwrap().0 - 20.0).abs() < 1e-9);
        assert!((g[1].lo.unwrap() - 24.0).abs() < 1e-9);
        assert!(g[1].hi.is_none());
        assert_eq!(m.bed(), 0.0);
        // unter dem Bein: erst das Bein
        let g = m.gaps(2.0, 10.0);
        assert!((g[0].hi.unwrap().0 - 0.0).abs() < 1e-9);
    }

    #[test]
    fn flipped_winding_is_repaired() {
        let (p, t) = cuboid([0.0; 3], [10.0; 3]);
        let t: Vec<[usize; 3]> = t.into_iter().map(|[a, b, c]| [a, c, b]).collect();
        let m = Mesh::new(p, t);
        let g = m.gaps(5.1, 5.2);
        assert!(g[0].lo.is_none() && (g[0].hi.unwrap().0).abs() < 1e-9);
        assert!((g[1].lo.unwrap() - 10.0).abs() < 1e-9);
    }
}
