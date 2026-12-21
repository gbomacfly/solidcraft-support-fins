//! Stützfinnen berechnen: senkrechte Wände unter Überhängen, oben mit Zinken, unten mit Fuß.
//!
//! Die Finnen stehen in senkrechten Ebenen, entweder entlang X (Ebenen bei festem Y) oder entlang
//! Y. In jeder Ebene wird die Strecke in kleinen Schritten abgetastet: senkrechte Strahlen durch das
//! Netz zeigen, wo darüber eine Unterseite liegt, die Stütze braucht, und wo darunter Druckbett oder
//! Material ist. Benachbarte Säulen ergeben die Umrisse der Finnen.

use crate::mesh::Mesh;

/// Richtung, in der eine Wand verläuft.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Axis {
    X,
    Y,
}

impl Axis {
    pub fn other(self) -> Axis {
        match self {
            Axis::X => Axis::Y,
            Axis::Y => Axis::X,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Axis::X => "x",
            Axis::Y => "y",
        }
    }
    /// Weltpunkt (x, y) aus Lauf `u` entlang der Wand und Lage `e` der Wand.
    pub fn xy(self, u: f64, e: f64) -> (f64, f64) {
        match self {
            Axis::X => (u, e),
            Axis::Y => (e, u),
        }
    }
    fn u_range(self, m: &Mesh) -> (f64, f64) {
        match self {
            Axis::X => (m.min[0], m.max[0]),
            Axis::Y => (m.min[1], m.max[1]),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direction {
    Auto,
    X,
    Y,
    Cross,
}

#[derive(Clone, Debug)]
pub struct Params {
    pub direction: Direction,
    /// Überhangwinkel in Grad, von der Senkrechten gemessen: flachere Unterseiten bekommen Stützen.
    pub angle: f64,
    /// Abstand der Finnen.
    pub spacing: f64,
    /// Wandstärke der Finnen.
    pub thickness: f64,
    /// Abstand der Zinkenspitzen zur gestützten Fläche (Z).
    pub gap_top: f64,
    /// Abstand zum Teil, wo eine Finne auf dem Teil steht (Z).
    pub gap_bottom: f64,
    /// seitlicher Abstand zu Wänden des Teils.
    pub gap_side: f64,
    /// Höhe der Zinken (0 = Finne berührt mit der ganzen Oberkante).
    pub tine_height: f64,
    /// Teilung der Zinken.
    pub tine_pitch: f64,
    /// Breite der Zinkenspitze.
    pub tine_tip: f64,
    pub pads: bool,
    pub pad_width: f64,
    pub pad_height: f64,
    pub braces: bool,
    pub brace_spacing: f64,
    pub brace_min_height: f64,
    /// Anteil der Finnenhöhe, den eine Querstrebe von unten her einnimmt.
    pub brace_fraction: f64,
    /// Abtastschritt entlang der Finne.
    pub step: f64,
    /// kürzere Finnen fallen weg.
    pub min_length: f64,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            direction: Direction::Auto,
            angle: 45.0,
            spacing: 5.0,
            thickness: 0.8,
            gap_top: 0.0,
            gap_bottom: 0.2,
            gap_side: 0.4,
            tine_height: 1.2,
            tine_pitch: 2.0,
            tine_tip: 0.4,
            pads: true,
            pad_width: 4.0,
            pad_height: 0.4,
            braces: true,
            brace_spacing: 15.0,
            brace_min_height: 8.0,
            brace_fraction: 0.5,
            step: 0.25,
            min_length: 1.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Fin,
    Pad,
    Brace,
}

/// Ein geschlossener Umriss in der Ebene einer Wand: (Lauf u, Höhe z), dazu ein Punkt sicher innen.
#[derive(Clone, Debug)]
pub struct Poly {
    pub pts: Vec<[f64; 2]>,
    pub inside: [f64; 2],
}

/// Umrisse gleicher Stärke in einer Wand.
#[derive(Clone, Debug)]
pub struct Group {
    pub kind: Kind,
    pub thickness: f64,
    pub polys: Vec<Poly>,
}

/// Eine senkrechte Ebene mit Umrissen: entlang `along`, an der Stelle `at` quer dazu.
#[derive(Clone, Debug)]
pub struct Wall {
    pub along: Axis,
    pub at: f64,
    pub groups: Vec<Group>,
}

#[derive(Clone, Debug, Default)]
pub struct Supports {
    pub walls: Vec<Wall>,
    pub fins: usize,
    pub pads: usize,
    pub braces: usize,
    pub tines: usize,
    pub overhang_area: f64,
    pub bed: f64,
    pub axes: Vec<Axis>,
    pub notes: Vec<String>,
}

/// Höhenunterschied, ab dem eine Nachbarsäule als Stufe gilt (dort gilt der seitliche Abstand).
const JUMP: f64 = 1.0;
/// Mindesthöhe einer Finne über ihrem Fuß, ohne Zinken.
const MIN_BODY: f64 = 0.6;
/// Mindestüberdeckung zweier Nachbarsäulen, damit sie zu einer Finne gehören.
const MIN_OVERLAP: f64 = 0.8;

#[derive(Clone, Copy, Debug)]
struct Col {
    /// Unterkante: Druckbett oder Oberseite des Teils darunter.
    bot: f64,
    on_bed: bool,
    /// Oberkante: die gestützte Unterseite.
    top: f64,
}

/// Eine Säule der fertigen Finne.
#[derive(Clone, Copy, Debug)]
struct Sample {
    u: f64,
    /// Fuß der Finne (Druckbett, Oberkante des Bettfußes oder Teil + Abstand).
    base: f64,
    on_bed: bool,
    /// Höhe der Zinkenspitzen (gestützte Fläche − Abstand).
    contact: f64,
}

pub fn is_overhang(m: &Mesh, tri: usize, p: &Params) -> bool {
    -m.n[tri][2] >= (p.angle.clamp(0.0, 89.0)).to_radians().sin()
}

/// Lage der Wände quer zur Laufrichtung: Überhang-Bereiche zusammenfassen und gleichmäßig füllen.
fn plane_positions(m: &Mesh, axis: Axis, p: &Params) -> (Vec<f64>, f64) {
    let bed = m.bed();
    let mut spans: Vec<(f64, f64)> = Vec::new();
    let mut area = 0.0;
    for ti in 0..m.t.len() {
        if !is_overhang(m, ti, p) {
            continue;
        }
        let pts = m.tri_points(ti);
        let zc = (pts[0][2] + pts[1][2] + pts[2][2]) / 3.0;
        if zc <= bed + p.gap_top.max(0.05) {
            continue; // liegt auf dem Bett
        }
        let a = m.area_xy(ti);
        if a < 1e-9 {
            continue;
        }
        area += a;
        let k = if axis == Axis::X { 1 } else { 0 };
        let lo = pts.iter().map(|q| q[k]).fold(f64::MAX, f64::min);
        let hi = pts.iter().map(|q| q[k]).fold(f64::MIN, f64::max);
        spans.push((lo, hi));
    }
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut clusters: Vec<(f64, f64)> = Vec::new();
    for (lo, hi) in spans {
        match clusters.last_mut() {
            Some(c) if lo <= c.1 + p.spacing * 0.5 => c.1 = c.1.max(hi),
            _ => clusters.push((lo, hi)),
        }
    }
    let mut out = Vec::new();
    for (a, b) in clusters {
        let w = b - a;
        let margin = (p.spacing / 2.0).min(w / 2.0);
        let inner = w - 2.0 * margin;
        let n = if inner <= 1e-9 {
            1
        } else {
            (inner / p.spacing).ceil() as usize + 1
        };
        for i in 0..n {
            let e = if n == 1 {
                (a + b) / 2.0
            } else {
                a + margin + inner * i as f64 / (n - 1) as f64
            };
            out.push(e);
        }
    }
    (out, area)
}

/// Freie Säulen unter Überhängen an der Stelle (u, e0) einer Wand.
fn columns_at(m: &Mesh, axis: Axis, u: f64, e0: f64, p: &Params) -> Vec<Col> {
    let bed = m.bed();
    let half = p.thickness / 2.0;
    let (x, y) = axis.xy(u, e0);
    let mut out = Vec::new();
    for g in m.gaps(x, y) {
        let Some((zt, tri)) = g.hi else { continue };
        if !is_overhang(m, tri, p) || zt <= bed + 0.05 {
            continue;
        }
        let mut top = zt;
        let mut bot = g.lo;
        let mut ok = true;
        // Kanten der Finne (±Stärke/2) genau, Abstandslinien (±Stärke/2 + Seitenabstand) für Wände
        for (de, outer) in [
            (-half, false),
            (half, false),
            (-half - p.gap_side, true),
            (half + p.gap_side, true),
        ] {
            let (x, y) = axis.xy(u, e0 + de);
            let Some(sg) = m.gap_below(x, y, zt - 1e-6) else {
                ok = false;
                break;
            };
            if let Some((h, _)) = sg.hi
                && (!outer || h < top - JUMP)
            {
                top = top.min(if outer { h - p.gap_top } else { h });
            }
            if let Some(l) = sg.lo {
                bot = Some(bot.map_or(l, |b: f64| b.max(l)));
            }
        }
        if !ok {
            continue;
        }
        let on_bed = bot.is_none();
        let bot = bot.unwrap_or(bed);
        if top - bot > MIN_BODY + p.gap_top + if on_bed { 0.0 } else { p.gap_bottom } {
            out.push(Col { bot, on_bed, top });
        }
    }
    out
}

fn overlap(a: (f64, f64), b: (f64, f64)) -> f64 {
    a.1.min(b.1) - a.0.max(b.0)
}

/// Finnen einer Wand bei `e0`: Läufe zusammenhängender Säulen.
fn runs_in_plane(m: &Mesh, axis: Axis, e0: f64, p: &Params) -> Vec<Vec<Sample>> {
    let bed = m.bed();
    let (u0, u1) = axis.u_range(m);
    let s = p.step;
    let jitter = 0.0137 * s;
    let n = ((u1 - u0) / s).floor() as usize + 1;
    let us: Vec<f64> = (0..n).map(|i| u0 + jitter + i as f64 * s).collect();
    let cols: Vec<Vec<Col>> = us.iter().map(|&u| columns_at(m, axis, u, e0, p)).collect();

    // Seitenabstand entlang der Wand: Nachbarn bis `k` Schritte weiter müssen auch frei sein
    let k = (p.gap_side / s).ceil().max(1.0) as isize;
    let mut done: Vec<Vec<Sample>> = vec![Vec::new(); n];
    for i in 0..n {
        'col: for c in &cols[i] {
            let mut top = c.top;
            let mut bot = c.bot;
            let mut on_bed = c.on_bed;
            for d in -k..=k {
                let j = i as isize + d;
                if d == 0 || j < 0 || j >= n as isize {
                    continue;
                }
                let best = cols[j as usize]
                    .iter()
                    .filter(|o| overlap((o.bot, o.top), (c.bot, c.top)) > MIN_OVERLAP)
                    .max_by(|a, b| {
                        overlap((a.bot, a.top), (c.bot, c.top))
                            .total_cmp(&overlap((b.bot, b.top), (c.bot, c.top)))
                    });
                let Some(o) = best else { continue 'col };
                if o.top < top - JUMP {
                    top = o.top - p.gap_top;
                }
                if o.bot > bot + JUMP {
                    bot = o.bot;
                    on_bed = false;
                }
            }
            let base = if on_bed { bed } else { bot + p.gap_bottom };
            let contact = top - p.gap_top;
            if contact - base >= MIN_BODY {
                done[i].push(Sample {
                    u: us[i],
                    base,
                    on_bed,
                    contact,
                });
            }
        }
    }

    // Säulen zu Läufen verketten
    let mut runs: Vec<Vec<Sample>> = Vec::new();
    let mut active: Vec<usize> = Vec::new();
    for (i, smp) in done.iter().enumerate() {
        let mut next_active = Vec::new();
        let mut used = vec![false; active.len()];
        for c in smp {
            let mut best: Option<(usize, f64)> = None;
            for (ai, &r) in active.iter().enumerate() {
                if used[ai] {
                    continue;
                }
                let last = runs[r].last().unwrap();
                let ov = overlap((last.base, last.contact), (c.base, c.contact));
                if ov >= MIN_OVERLAP && best.is_none_or(|b| ov > b.1) {
                    best = Some((ai, ov));
                }
            }
            match best {
                Some((ai, _)) => {
                    used[ai] = true;
                    runs[active[ai]].push(*c);
                    next_active.push(active[ai]);
                }
                None => {
                    runs.push(vec![*c]);
                    next_active.push(runs.len() - 1);
                }
            }
        }
        let _ = i;
        active = next_active;
    }
    runs.retain(|r| r.last().unwrap().u - r[0].u >= p.min_length.max(p.thickness));
    runs
}

/// Douglas-Peucker für eine Linie in u-Richtung; behält Anfang und Ende.
fn simplify(pts: &[[f64; 2]], tol: f64) -> Vec<[f64; 2]> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut keep = vec![false; pts.len()];
    keep[0] = true;
    keep[pts.len() - 1] = true;
    let mut stack = vec![(0usize, pts.len() - 1)];
    while let Some((a, b)) = stack.pop() {
        let (pa, pb) = (pts[a], pts[b]);
        let (dx, dy) = (pb[0] - pa[0], pb[1] - pa[1]);
        let len = (dx * dx + dy * dy).sqrt().max(1e-12);
        let mut far = (0.0, 0);
        for (i, q) in pts.iter().enumerate().take(b).skip(a + 1) {
            let d = ((q[0] - pa[0]) * dy - (q[1] - pa[1]) * dx).abs() / len;
            if d > far.0 {
                far = (d, i);
            }
        }
        if far.0 > tol {
            keep[far.1] = true;
            stack.push((a, far.1));
            stack.push((far.1, b));
        }
    }
    pts.iter()
        .zip(keep)
        .filter(|(_, k)| *k)
        .map(|(q, _)| *q)
        .collect()
}

fn lerp_at(us: &[f64], vs: &[f64], u: f64) -> f64 {
    if u <= us[0] {
        return vs[0];
    }
    if u >= *us.last().unwrap() {
        return *vs.last().unwrap();
    }
    let i = us.partition_point(|&x| x <= u).max(1);
    let (a, b) = (us[i - 1], us[i]);
    let t = if b > a { (u - a) / (b - a) } else { 0.0 };
    vs[i - 1] + (vs[i] - vs[i - 1]) * t
}

/// Umriss einer Finne mit Zinken an der Oberkante. Gibt den Umriss und die Zahl der Zinken.
fn fin_outline(run: &[Sample], p: &Params) -> (Poly, usize) {
    let us: Vec<f64> = run.iter().map(|s| s.u).collect();
    let contact: Vec<f64> = run.iter().map(|s| s.contact).collect();
    let body: Vec<f64> = run
        .iter()
        .map(|s| {
            s.contact
                .min((s.contact - p.tine_height).max(s.base + MIN_BODY))
        })
        .collect();
    let (ua, ub) = (us[0], *us.last().unwrap());
    let len = ub - ua;

    let mut key: Vec<f64> = us.clone();
    let mut tines: Vec<f64> = Vec::new();
    let tip = p.tine_tip.max(0.05);
    if p.tine_height > 0.0 && len > tip {
        let pitch = p.tine_pitch.max(tip + 0.1);
        let count = ((len - tip) / pitch).floor() as usize + 1;
        let start = ua + (len - (count - 1) as f64 * pitch) / 2.0;
        for i in 0..count {
            tines.push(start + i as f64 * pitch);
        }
    }
    let half_base = (tip / 2.0 + p.tine_height * 0.6)
        .min(p.tine_pitch.max(tip + 0.1) / 2.0 - 0.02)
        .max(tip / 2.0);
    for &c in &tines {
        for d in [-half_base, -tip / 2.0, tip / 2.0, half_base] {
            let u = c + d;
            if u > ua && u < ub {
                key.push(u);
            }
        }
    }
    key.sort_by(f64::total_cmp);
    key.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    let top_at = |u: f64| -> f64 {
        let cu = lerp_at(&us, &contact, u);
        if p.tine_height <= 0.0 || tines.is_empty() {
            return cu;
        }
        let mut f = lerp_at(&us, &body, u);
        for &c in &tines {
            let d = (u - c).abs();
            if d <= tip / 2.0 + 1e-9 {
                f = f.max(cu);
            } else if d < half_base {
                let edge = lerp_at(&us, &contact, c + (u - c).signum() * tip / 2.0);
                let foot = lerp_at(&us, &body, c + (u - c).signum() * half_base);
                let t = (d - tip / 2.0) / (half_base - tip / 2.0);
                f = f.max(edge + (foot - edge) * t);
            }
        }
        f.min(cu)
    };
    let tol = 0.02;
    let top: Vec<[f64; 2]> = key.iter().map(|&u| [u, top_at(u)]).collect();
    let bottom: Vec<[f64; 2]> = run.iter().map(|s| [s.u, s.base]).collect();
    let mut pts = simplify(&bottom, tol);
    let mut t = simplify(&top, tol);
    t.reverse();
    pts.extend(t);
    // Innenpunkt: an der höchsten Stelle der Finne, aber sicher weg von ihren Enden
    let (i, _) = run
        .iter()
        .enumerate()
        .map(|(i, s)| (i, body[i] - s.base))
        .fold((0, f64::MIN), |a, b| if b.1 > a.1 { b } else { a });
    let margin = (len / 4.0).min(0.5);
    let u = run[i].u.clamp(ua + margin, ub - margin);
    let base: Vec<f64> = run.iter().map(|s| s.base).collect();
    let inside = [u, (lerp_at(&us, &base, u) + lerp_at(&us, &body, u)) / 2.0];
    (Poly { pts, inside }, tines.len())
}

fn rect(u0: f64, u1: f64, z0: f64, z1: f64) -> Poly {
    Poly {
        pts: vec![[u0, z0], [u1, z0], [u1, z1], [u0, z1]],
        inside: [(u0 + u1) / 2.0, (z0 + z1) / 2.0],
    }
}

/// Ist der Streifen am Bett frei, um einen Fuß der Breite `w` bei `u` zu tragen?
fn pad_clear(m: &Mesh, axis: Axis, e0: f64, u: f64, w: f64, p: &Params) -> bool {
    let bed = m.bed();
    let reach = bed + p.pad_height + p.gap_bottom;
    let half = w / 2.0 + p.gap_side;
    let mut e = -half;
    loop {
        let (x, y) = axis.xy(u, e0 + e);
        let g = m.gaps(x, y);
        let first = g.first().and_then(|g| g.hi).map_or(f64::MAX, |h| h.0);
        if first < reach {
            return false;
        }
        if e >= half {
            return true;
        }
        e = (e + p.step.max(0.2)).min(half);
    }
}

/// Bettfüße einer Finne: Abschnitte, die auf dem Bett stehen. Setzt dort den Fuß der Finne hoch.
fn pads_for(m: &Mesh, axis: Axis, e0: f64, run: &mut [Sample], p: &Params) -> Vec<(f64, Poly)> {
    let bed = m.bed();
    let mut out = Vec::new();
    let mut i = 0;
    while i < run.len() {
        if !run[i].on_bed {
            i += 1;
            continue;
        }
        let mut j = i;
        while j + 1 < run.len() && run[j + 1].on_bed {
            j += 1;
        }
        let (ua, ub) = (run[i].u, run[j].u);
        for w in [p.pad_width, (p.pad_width + p.thickness) / 2.0] {
            if w <= p.thickness + 0.2 {
                break;
            }
            let mut ok = true;
            let mut u = ua;
            while u <= ub + 1e-9 {
                if !pad_clear(m, axis, e0, u, w, p) {
                    ok = false;
                    break;
                }
                u += p.step.max(0.2);
            }
            if !ok {
                continue;
            }
            // über die Enden hinaus, soweit frei
            let ext_max = (w / 2.0).min(2.0);
            let mut lo = ua;
            while lo > ua - ext_max && pad_clear(m, axis, e0, lo - p.step, w, p) {
                lo -= p.step;
            }
            let mut hi = ub;
            while hi < ub + ext_max && pad_clear(m, axis, e0, hi + p.step, w, p) {
                hi += p.step;
            }
            out.push((w, rect(lo, hi, bed, bed + p.pad_height)));
            for s in &mut run[i..=j] {
                s.base = bed + p.pad_height;
            }
            break;
        }
        i = j + 1;
    }
    out
}

/// Füße gleicher Breite, die sich in einer Wand überlappen oder berühren, zu einem zusammenfassen.
fn merge_pads(mut polys: Vec<Poly>) -> Vec<Poly> {
    let span = |p: &Poly| (p.pts[0][0], p.pts[1][0], p.pts[0][1], p.pts[2][1]);
    polys.sort_by(|a, b| span(a).0.total_cmp(&span(b).0));
    let mut out: Vec<Poly> = Vec::new();
    for p in polys {
        let (lo, hi, z0, z1) = span(&p);
        if let Some(last) = out.last_mut() {
            let (llo, lhi, _, _) = span(last);
            if lo <= lhi + 1e-9 {
                *last = rect(llo, hi.max(lhi), z0, z1);
                continue;
            }
        }
        out.push(rect(lo, hi, z0, z1));
    }
    out
}

struct PlaneRuns {
    e: f64,
    runs: Vec<Vec<Sample>>,
}

/// Querstreben zwischen benachbarten Finnen derselben Richtung.
fn braces_for(m: &Mesh, axis: Axis, planes: &[PlaneRuns], p: &Params) -> Vec<Wall> {
    let (u0, u1) = axis.u_range(m);
    let mut walls = Vec::new();
    let s = p.step;
    let mut uk = u0 + p.brace_spacing / 2.0;
    while uk < u1 {
        let mut polys = Vec::new();
        for w in planes.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            if b.e - a.e > p.spacing * 1.6 + p.thickness {
                continue;
            }
            let pick = |pr: &PlaneRuns| -> Option<Sample> {
                pr.runs
                    .iter()
                    .filter(|r| {
                        r[0].u + p.thickness <= uk && r.last().unwrap().u - p.thickness >= uk
                    })
                    .filter_map(|r| {
                        r.iter()
                            .min_by(|x, y| (x.u - uk).abs().total_cmp(&(y.u - uk).abs()))
                            .copied()
                    })
                    .max_by(|x, y| (x.contact - x.base).total_cmp(&(y.contact - y.base)))
            };
            let (Some(sa), Some(sb)) = (pick(a), pick(b)) else {
                continue;
            };
            if sa.contact - sa.base < p.brace_min_height
                || sb.contact - sb.base < p.brace_min_height
            {
                continue;
            }
            let mut lo = sa.base.max(sb.base);
            let mut hi = (sa.contact - p.tine_height).min(sb.contact - p.tine_height) - 0.5;
            // der Raum zwischen den Finnen muss frei sein
            let half = p.thickness / 2.0 + p.gap_side;
            let mut e = a.e;
            let mut free = true;
            while e <= b.e + 1e-9 && free {
                for du in [-half, 0.0, half] {
                    let (x, y) = axis.xy(uk + du, e);
                    match m.gap_below(x, y, hi) {
                        Some(g) => {
                            if let Some(l) = g.lo
                                && l + p.gap_bottom > lo
                            {
                                lo = l + p.gap_bottom;
                            }
                            if let Some((h, _)) = g.hi {
                                hi = hi.min(h - p.gap_top - 0.5);
                            }
                        }
                        None => free = false,
                    }
                }
                e += s.max(0.5);
            }
            // nur bis zur gewählten Höhe: unten steif, oben bleibt der Weg zum Herausbrechen frei
            hi = hi.min(lo + (hi - lo) * p.brace_fraction);
            if free && hi - lo >= 2.0 {
                polys.push(rect(a.e, b.e, lo, hi));
            }
        }
        if !polys.is_empty() {
            walls.push(Wall {
                along: axis.other(),
                at: uk,
                groups: vec![Group {
                    kind: Kind::Brace,
                    thickness: p.thickness,
                    polys,
                }],
            });
        }
        uk += p.brace_spacing;
    }
    walls
}

fn supports_along(m: &Mesh, axis: Axis, p: &Params, out: &mut Supports, braces: bool) {
    let (positions, _) = plane_positions(m, axis, p);
    let mut planes = Vec::new();
    for e in positions {
        let mut runs = runs_in_plane(m, axis, e, p);
        if runs.is_empty() {
            continue;
        }
        let mut fins = Vec::new();
        let mut pads: Vec<(f64, Vec<Poly>)> = Vec::new();
        for r in &mut runs {
            if p.pads {
                for (w, poly) in pads_for(m, axis, e, r, p) {
                    match pads.iter_mut().find(|g| (g.0 - w).abs() < 1e-9) {
                        Some(g) => g.1.push(poly),
                        None => pads.push((w, vec![poly])),
                    }
                }
            }
            let (poly, tines) = fin_outline(r, p);
            out.tines += tines;
            fins.push(poly);
        }
        out.fins += fins.len();
        let mut groups = vec![Group {
            kind: Kind::Fin,
            thickness: p.thickness,
            polys: fins,
        }];
        for (w, polys) in pads {
            let polys = merge_pads(polys);
            out.pads += polys.len();
            groups.push(Group {
                kind: Kind::Pad,
                thickness: w,
                polys,
            });
        }
        out.walls.push(Wall {
            along: axis,
            at: e,
            groups,
        });
        planes.push(PlaneRuns { e, runs });
    }
    if braces && p.braces {
        let b = braces_for(m, axis, &planes, p);
        out.braces += b
            .iter()
            .map(|w| w.groups.iter().map(|g| g.polys.len()).sum::<usize>())
            .sum::<usize>();
        out.walls.extend(b);
    }
}

/// Stützen für das ganze Teil.
pub fn compute(m: &Mesh, p: &Params) -> Supports {
    let mut out = Supports {
        bed: m.bed(),
        ..Default::default()
    };
    let axes = match p.direction {
        Direction::X => vec![Axis::X],
        Direction::Y => vec![Axis::Y],
        Direction::Cross => vec![Axis::X, Axis::Y],
        Direction::Auto => {
            // weniger Wände sind schneller gedruckt und leichter zu entfernen
            let (px, area) = plane_positions(m, Axis::X, p);
            let (py, _) = plane_positions(m, Axis::Y, p);
            out.overhang_area = area;
            vec![if py.len() < px.len() {
                Axis::Y
            } else {
                Axis::X
            }]
        }
    };
    if out.overhang_area == 0.0 {
        out.overhang_area = plane_positions(m, axes[0], p).1;
    }
    let cross = axes.len() > 1;
    for &a in &axes {
        supports_along(m, a, p, &mut out, !cross);
    }
    out.axes = axes;
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::tests::{cuboid, union};

    /// Brücke: zwei Pfeiler, Platte darüber.
    fn bridge() -> Mesh {
        union(&[
            cuboid([0.0, 0.0, 0.0], [10.0, 20.0, 30.0]),
            cuboid([50.0, 0.0, 0.0], [60.0, 20.0, 30.0]),
            cuboid([0.0, 0.0, 30.0], [80.0, 20.0, 34.0]),
        ])
    }

    fn inside(poly: &[[f64; 2]], q: [f64; 2]) -> bool {
        let mut c = false;
        let n = poly.len();
        for i in 0..n {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            if (a[1] > q[1]) != (b[1] > q[1])
                && q[0] < (b[0] - a[0]) * (q[1] - a[1]) / (b[1] - a[1]) + a[0]
            {
                c = !c;
            }
        }
        c
    }

    #[test]
    fn bridge_gets_fins_under_the_deck_only() {
        let m = bridge();
        let p = Params {
            direction: Direction::X,
            braces: false,
            gap_top: 0.2,
            ..Default::default()
        };
        let s = compute(&m, &p);
        assert!(s.fins >= 4, "fins {}", s.fins);
        // Überhang: die ganze Unterseite der Platte (80 × 20); im Testnetz überlappen sich die
        // Quader, deshalb zählt sie auch über den Pfeilern mit
        assert!(
            (s.overhang_area - 1600.0).abs() < 1.0,
            "{}",
            s.overhang_area
        );
        for w in &s.walls {
            assert_eq!(w.along, Axis::X);
            assert!(w.at > 0.0 && w.at < 20.0);
            for g in &w.groups {
                for poly in &g.polys {
                    assert!(inside(&poly.pts, poly.inside));
                    for q in &poly.pts {
                        // nie im Pfeiler oder in der Platte
                        assert!(q[1] <= 30.0 - p.gap_top + 1e-6, "{q:?}");
                        assert!(
                            !(q[0] > 0.0 && q[0] < 10.0 + p.gap_side - 1e-6 && q[1] > 0.5),
                            "{q:?}"
                        );
                        assert!(
                            !(q[0] > 50.0 - p.gap_side + 1e-6
                                && q[0] < 60.0 + p.gap_side - 1e-6
                                && q[1] > 0.5),
                            "{q:?}"
                        );
                    }
                }
            }
        }
        // zwei Finnen je Ebene: zwischen den Pfeilern und rechts
        let fins_per_wall: Vec<usize> = s.walls.iter().map(|w| w.groups[0].polys.len()).collect();
        assert!(fins_per_wall.iter().all(|&n| n == 2), "{fins_per_wall:?}");
        // Zinken reichen bis 0,2 unter die Platte
        let top = s.walls[0].groups[0].polys[0]
            .pts
            .iter()
            .map(|q| q[1])
            .fold(f64::MIN, f64::max);
        assert!((top - 29.8).abs() < 1e-6, "{top}");
        assert!(s.tines > 20);
        assert!(s.pads > 0);
        // Füße einer Wand überlappen sich nicht
        for w in &s.walls {
            for g in w.groups.iter().filter(|g| g.kind == Kind::Pad) {
                for pair in g.polys.windows(2) {
                    assert!(pair[0].pts[1][0] < pair[1].pts[0][0]);
                }
            }
        }
    }

    #[test]
    fn fin_on_the_part_keeps_its_distance() {
        // Tisch auf einer Grundplatte: die Finnen stehen auf der Grundplatte
        let m = union(&[
            cuboid([0.0, 0.0, 0.0], [40.0, 20.0, 5.0]),
            cuboid([0.0, 0.0, 5.0], [5.0, 20.0, 25.0]),
            cuboid([0.0, 0.0, 25.0], [40.0, 20.0, 28.0]),
        ]);
        let p = Params {
            direction: Direction::X,
            braces: false,
            gap_top: 0.2,
            ..Default::default()
        };
        let s = compute(&m, &p);
        assert!(s.fins > 0);
        assert_eq!(s.pads, 0);
        for w in &s.walls {
            for q in &w.groups[0].polys[0].pts {
                assert!(q[1] >= 5.2 - 1e-6 && q[1] <= 24.8 + 1e-6, "{q:?}");
            }
        }
    }

    #[test]
    fn braces_connect_tall_fins() {
        let m = bridge();
        let p = Params {
            direction: Direction::X,
            ..Default::default()
        };
        let s = compute(&m, &p);
        assert!(s.braces > 0);
        for w in s.walls.iter().filter(|w| w.along == Axis::Y) {
            assert!(w.at > 10.0 && w.at < 50.0 || w.at > 60.0);
        }
    }

    #[test]
    fn auto_picks_fewer_walls() {
        // lange, schmale Brücke entlang X: Finnen entlang X brauchen wenige Ebenen
        let m = union(&[
            cuboid([0.0, 0.0, 0.0], [5.0, 8.0, 20.0]),
            cuboid([95.0, 0.0, 0.0], [100.0, 8.0, 20.0]),
            cuboid([0.0, 0.0, 20.0], [100.0, 8.0, 22.0]),
        ]);
        let s = compute(&m, &Params::default());
        assert_eq!(s.axes, vec![Axis::X]);
    }

    #[test]
    fn no_overhang_no_fins() {
        let m = union(&[cuboid([0.0; 3], [10.0, 10.0, 10.0])]);
        let s = compute(&m, &Params::default());
        assert_eq!(s.fins, 0);
        assert!(s.walls.is_empty());
    }

    #[test]
    fn tine_shape() {
        let run: Vec<Sample> = (0..41)
            .map(|i| Sample {
                u: i as f64 * 0.25,
                base: 0.0,
                on_bed: true,
                contact: 10.0,
            })
            .collect();
        let p = Params::default();
        let (poly, n) = fin_outline(&run, &p);
        assert_eq!(n, 5);
        let tops: Vec<&[f64; 2]> = poly
            .pts
            .iter()
            .filter(|q| (q[1] - 10.0).abs() < 1e-9)
            .collect();
        assert_eq!(tops.len(), 10); // zwei Ecken je Zinkenspitze
        let valley = poly
            .pts
            .iter()
            .filter(|q| (q[1] - 8.8).abs() < 1e-9)
            .count();
        assert!(valley >= 8);
        // ohne Zinken: volle Oberkante
        let (poly, n) = fin_outline(
            &run,
            &Params {
                tine_height: 0.0,
                ..p
            },
        );
        assert_eq!(n, 0);
        assert_eq!(poly.pts.len(), 4);
        // der Innenpunkt liegt nie auf dem Rand, auch wenn die Finne am Ende am höchsten ist
        let ramp: Vec<Sample> = (0..9)
            .map(|i| Sample {
                u: i as f64 * 0.25,
                base: 0.0,
                on_bed: true,
                contact: 5.0 + i as f64,
            })
            .collect();
        let (poly, _) = fin_outline(
            &ramp,
            &Params {
                tine_height: 0.0,
                ..Params::default()
            },
        );
        assert!(
            poly.inside[0] > 0.1 && poly.inside[0] < 1.9,
            "{:?}",
            poly.inside
        );
    }
}
