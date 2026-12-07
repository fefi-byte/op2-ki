//! Rust (Nutzer 2026-11-18): Angriffsrouten durchs Gelaende statt eines festen Versatzes. Bis zu drei Wege zum Ziel, die
//! durch verschiedene Zugaenge fuehren: erst der kuerzeste, dann wird der Streifen um jeden gefundenen Weg verteuert und neu
//! gesucht (Paesse im Felsriegel, Einfahrten der Basis). Je Route: Wegpunkte, Laenge, Gefahr durch Feindarmee und Tuerme
//! entlang des Wegs, schmalste Stelle.
use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::terrain::passable;
use super::helpers::*;
use super::world::World;
use super::state::State;

const N8: [(i32, i32, i32); 8] = [(1, 0, 10), (-1, 0, 10), (0, 1, 10), (0, -1, 10), (1, 1, 14), (1, -1, 14), (-1, 1, 14), (-1, -1, 14)];
/// Abstand der Wegpunkte (Kacheln) und wie weit vor dem Ziel der letzte liegt
const WP_STEP: usize = 8;
const WP_BEFORE_TARGET: usize = 8;
pub const MAX_ROUTES: usize = 3;
pub const MAX_WP: usize = 16;

#[derive(Clone, Debug)]
pub struct Route { pub path: Vec<(i32, i32)>, pub points: Vec<(i32, i32)>, pub length: f32 }

/// Merkmale einer Route fuer das Truppnetz
#[derive(Clone, Copy, Debug, Default)]
pub struct RoutesInfo { pub length: f32, pub detour: f32, pub danger_army: f32, pub danger_tower: f32, pub min_enemy: f32, pub width: f32, pub count: f32 }

pub struct Raster { pub free: Vec<bool>, pub b: i32, pub h: i32 }

thread_local! {
    static RASTER: RefCell<Option<(i32, i32, i32, std::rc::Rc<Raster>)>> = const { RefCell::new(None) };   // Spieler, Tick, Breite, Raster
    static CACHE: RefCell<Vec<((i32, i32, i32, i32, i32), std::rc::Rc<Vec<Route>>)>> = const { RefCell::new(Vec::new()) };
}
pub fn reset() { RASTER.with(|r| *r.borrow_mut() = None); CACHE.with(|c| c.borrow_mut().clear()); }

/// Befahrbarkeit der Karte (Zelltypen), alle 2000 Ticks neu
pub fn raster(world: &mut dyn World, z: &State) -> std::rc::Rc<Raster> {
    let _prof = super::helpers::profile::scope("ki::raster/routen");   // op2-ki#47
    let t = world.Tick();
    if let Some(r) = RASTER.with(|r| r.borrow().as_ref().filter(|e| e.0 == z.player && t - e.1 < 2000 && t >= e.1 && e.2 == z.width).map(|e| e.3.clone())) { return r; }
    let (b, h) = (grid_size(z).0.max(1), grid_size(z).1.max(1));
    let mut free = vec![false; (b * h) as usize];
    for y in 0..h { for x in 0..b { let l = engine(world, z, x, y); free[(y * b + x) as usize] = passable(world.GetCellType(l)); } }
    let r = std::rc::Rc::new(Raster { free, b, h });
    RASTER.with(|x| *x.borrow_mut() = Some((z.player, t, z.width, r.clone())));
    r
}

/// Wiederverwendete Puffer je Thread (op2-ki#54): Abstand, Freimaske, Warteschlange
#[derive(Default)]
struct Scratch { d: Vec<u32>, free: Vec<bool>, q: BinaryHeap<Reverse<u64>> }
thread_local! { static SCRATCH: RefCell<Scratch> = RefCell::new(Scratch::default()); }

/// Kuerzester Weg ueber das Raster (8 Nachbarn, Kosten 10/14 x (1 + Strafe der Zielkachel)), gleiche Wege wie das
/// fruehere Dijkstra (op2-ki#47, Referenz `dijkstra_ref` in den Tests).
///
/// op2-ki#54, schneller bei gleichem Ergebnis:
/// - Puffer je Thread statt zwei neuer Kartenpuffer je Aufruf; Befahrbarkeit samt "Umfeld von Start/Ziel frei" einmal
///   je Aufruf als Kachelmaske (vorher je Nachbar neu mit Umlauf- und Abstandsrechnung).
/// - A* mit Oktil-Abstand (10/14, auf Weltkarten ueber die Naht) statt Dijkstra: zulaessig und konsistent, weil jede
///   Kante mindestens 10 bzw. 14 kostet. Gesucht wird, bis kein Eintrag mit f <= C* (Ziel-Abstand) mehr wartet; dann
///   hat jede Kachel mit g* + h <= C* -- also jede Kachel auf irgendeinem kuerzesten Weg -- ihren genauen Abstand.
/// - Der Weg wird danach rueckwaerts gebaut: je Wegkachel c unter allen Vorgaengern p mit d[p] + Kante(p, c) = d[c] der
///   mit kleinstem (d[p], p). Genau den haette Dijkstra gewaehlt: es entnimmt Kacheln nach (Abstand, Kachel) und setzt
///   den Vorgaenger nur bei echt kleinerem Abstand, also bleibt der erste optimale Vorgaenger in dieser Reihenfolge.
///   Vorgaenger mit zu grossem (noch nicht endgueltigem) d erfuellen die Gleichung nie, solche mit genauem d sind die
///   optimalen -- darum ist die Wahl unabhaengig von der Suchreihenfolge.
fn dijkstra(r: &Raster, penalty: &[u16], start: (i32, i32), target: (i32, i32)) -> Option<Vec<(i32, i32)>> {
    let _prof = super::helpers::profile::scope("ki::raster/dijkstra");   // op2-ki#47
    let (b, h) = (r.b, r.h);
    // Weltkarte: x laeuft um (op2-ki#50)
    let ok = |x: i32, y: i32| grid_x(x, b).is_some() && y >= 0 && y < h;
    if !ok(start.0, start.1) || !ok(target.0, target.1) { return None; }
    let ww = wrap_width();
    let wrap = ww > 0 && ww == b;   // wie grid_x: Raster laeuft in x um
    SCRATCH.with(|s| {
        let s = &mut *s.borrow_mut();
        let n = (b * h) as usize;
        // Start und Ziel koennen auf Gebaeuden liegen: ihr Umfeld zaehlt als frei (Spalten wie vorher per wrap_dx)
        s.free.clear(); s.free.extend_from_slice(&r.free);
        for (p, rr) in [(start, 2), (target, 3)] {
            for y in (p.1 - rr).max(0)..=(p.1 + rr).min(h - 1) {
                for x in 0..b { if wrap_dx(x - p.0).abs() <= rr { s.free[(y * b + x) as usize] = true; } }
            }
        }
        let free = &s.free;
        let d = &mut s.d; d.clear(); d.resize(n, u32::MAX);
        let q = &mut s.q; q.clear();
        let si = (start.1 * b + start.0) as usize;
        let target_idx = (target.1 * b + target.0) as usize;
        let (tx, ty) = ((target_idx as i32) % b, (target_idx as i32) / b);
        let heur = |i: usize| -> u32 {
            let (x, y) = ((i as i32) % b, (i as i32) / b);
            let mut dx = (x - tx).abs(); if wrap { dx = dx.min(b - dx); }
            let dy = (y - ty).abs();
            (10 * dx.max(dy) + 4 * dx.min(dy)) as u32
        };
        // Zug von Kachel (x, y) um (dx, dy) erlaubt? xs = [x-1, x, x+1] auf dem Raster
        let fr = |xs: &[Option<i32>; 3], dx: i32, yy: i32| yy >= 0 && yy < h && xs[(dx + 1) as usize].is_some_and(|xx| free[(yy * b + xx) as usize]);
        let step_ok = |xs: &[Option<i32>; 3], y: i32, dx: i32, dy: i32| fr(xs, dx, y + dy) && !(dx != 0 && dy != 0 && !fr(xs, dx, y) && !fr(xs, 0, y + dy));
        d[si] = 0; q.push(Reverse(((heur(si) as u64) << 32) | si as u64));
        let mut cstar: Option<u32> = None;
        while let Some(Reverse(k)) = q.pop() {
            let (f, i) = ((k >> 32) as u32, (k & 0xffff_ffff) as usize);
            if cstar.is_some_and(|c| f > c) { break; }
            let g = f - heur(i);
            if g > d[i] { continue; }
            if i == target_idx { cstar = Some(g); continue; }
            let (x, y) = ((i as i32) % b, (i as i32) / b);
            let xs = [grid_x(x - 1, b), Some(x), grid_x(x + 1, b)];
            for (dx, dy, c) in N8 {
                if !step_ok(&xs, y, dx, dy) { continue; }
                let j = ((y + dy) * b + xs[(dx + 1) as usize].unwrap()) as usize;
                let nd = g + c as u32 * (1 + penalty[j] as u32);
                if nd < d[j] { d[j] = nd; q.push(Reverse((((nd + heur(j)) as u64) << 32) | j as u64)); }
            }
        }
        cstar?;
        let mut w = vec![target]; let mut c = target_idx;
        while c != si {
            let (cx, cy) = ((c as i32) % b, (c as i32) / b);
            let mut best: Option<(u32, usize)> = None;
            for (dx, dy, k) in N8 {
                let (Some(px), py) = (grid_x(cx - dx, b), cy - dy) else { continue };
                if py < 0 || py >= h { continue; }
                let p = (py * b + px) as usize;
                if d[p] == u32::MAX { continue; }
                let xs = [grid_x(px - 1, b), Some(px), grid_x(px + 1, b)];
                if !step_ok(&xs, py, dx, dy) { continue; }
                if d[p] + k as u32 * (1 + penalty[c] as u32) != d[c] { continue; }
                if best.is_none_or(|bp| (d[p], p) < bp) { best = Some((d[p], p)); }
            }
            c = best?.1;
            w.push(((c as i32) % b, (c as i32) / b));
            if w.len() > 8192 { return None; }
        }
        w.reverse();
        Some(w)
    })
}

/// Das fruehere Dijkstra (main c98c6b5) unveraendert, als Referenz fuer `dijkstra` (op2-ki#54)
#[cfg(test)]
pub fn dijkstra_ref(r: &Raster, penalty: &[u16], start: (i32, i32), target: (i32, i32)) -> Option<Vec<(i32, i32)>> {
    let (b, h) = (r.b, r.h);
    // Weltkarte: x laeuft um (op2-ki#50); ok/free nehmen schon zurueckgeholte x
    let ok = |x: i32, y: i32| grid_x(x, b).is_some() && y >= 0 && y < h;
    // Start und Ziel koennen auf Gebaeuden liegen: ihr Umfeld zaehlt als frei
    let near = |x: i32, y: i32, p: (i32, i32), rr: i32| wrap_dx(x - p.0).abs() <= rr && (y - p.1).abs() <= rr;
    let free = |x: i32, y: i32| ok(x, y) && { let x = grid_x(x, b).unwrap(); r.free[(y * b + x) as usize] || near(x, y, start, 2) || near(x, y, target, 3) };
    let n = (b * h) as usize;
    let mut d = vec![u32::MAX; n]; let mut from = vec![u32::MAX; n];
    let mut q = BinaryHeap::new();
    if !ok(start.0, start.1) || !ok(target.0, target.1) { return None; }
    let si = (start.1 * b + start.0) as usize; d[si] = 0; q.push(Reverse((0u32, si as u32)));
    let target_idx = (target.1 * b + target.0) as usize;
    while let Some(Reverse((dv, i))) = q.pop() {
        let i = i as usize; if dv > d[i] { continue; }
        if i == target_idx { break; }
        let (x, y) = ((i as i32) % b, (i as i32) / b);
        for (dx, dy, c) in N8 {
            let ny = y + dy;
            if !free(x + dx, ny) { continue; }
            if dx != 0 && dy != 0 && !free(x + dx, y) && !free(x, y + dy) { continue; }
            let nx = grid_x(x + dx, b).unwrap();
            let j = (ny * b + nx) as usize;
            let nd = dv + c as u32 * (1 + penalty[j] as u32);
            if nd < d[j] { d[j] = nd; from[j] = i as u32; q.push(Reverse((nd, j as u32))); }
        }
    }
    if d[target_idx] == u32::MAX { return None; }
    let mut w = vec![target]; let mut c = target_idx;
    while c != si { c = from[c] as usize; w.push(((c as i32) % b, (c as i32) / b)); if w.len() > 8192 { return None; } }
    w.reverse();
    Some(w)
}

fn length(w: &[(i32, i32)]) -> f32 { w.windows(2).map(|p| if p[0].0 != p[1].0 && p[0].1 != p[1].1 { 1.414 } else { 1.0 }).sum() }

/// Bis zu MAX_ROUTEN verschiedene Wege von `start` nach `ziel` (Kacheln). Weitere Wege hoechstens 1,8 x so lang wie der
/// kuerzeste und hoechstens 60 % ihrer Kacheln im Streifen (2 Kacheln) um einen frueheren Weg.
pub fn routes_raster(r: &Raster, start: (i32, i32), target: (i32, i32)) -> Vec<Route> {
    let n = (r.b * r.h) as usize;
    let mut penalty = vec![0u16; n];
    let mut near = vec![false; n];
    let mut out: Vec<Route> = Vec::new();
    for _attempt in 0..MAX_ROUTES + 2 {
        if out.len() >= MAX_ROUTES { break; }
        let Some(w) = dijkstra(r, &penalty, start, target) else { break };
        let l = length(&w);
        // kurze Wege (< 14 Kacheln, z. B. dicht benachbarte Basen bei 8 Spielern): leere Mitte statt Bereichsfehler
        let from = 4.min(w.len());
        let middle = &w[from..w.len().saturating_sub(10).max(from)];
        if let Some(k) = out.first() {
            if l > 1.8 * k.length { break; }
            let shared = middle.iter().filter(|&&(x, y)| near[(y * r.b + x) as usize]).count();
            if !middle.is_empty() && shared * 10 > middle.len() * 6 {
                // derselbe Zugang: Strafe erhoehen und weitersuchen
                for &(x, y) in middle { band(r, &mut penalty, &mut near, x, y, false); }
                continue;
            }
        }
        for &(x, y) in middle { band(r, &mut penalty, &mut near, x, y, true); }
        let mut points: Vec<(i32, i32)> = Vec::new();
        let end = w.len().saturating_sub(WP_BEFORE_TARGET);
        let mut i = WP_STEP;
        while i < end && points.len() < MAX_WP { points.push(w[i]); i += WP_STEP; }
        if end > 0 && points.len() < MAX_WP && points.last() != Some(&w[end - 1]) { points.push(w[end - 1]); }
        out.push(Route { path: w, points, length: l });
    }
    out
}

fn band(r: &Raster, penalty: &mut [u16], near: &mut [bool], x: i32, y: i32, mark: bool) {
    for dy in -3..=3 { for dx in -3..=3 {
        let ny = y + dy;
        let Some(nx) = grid_x(x + dx, r.b) else { continue };
        if ny < 0 || ny >= r.h { continue; }
        let j = (ny * r.b + nx) as usize;
        penalty[j] = penalty[j].saturating_add(if dx.abs() <= 1 && dy.abs() <= 1 { 6 } else { 3 }).min(60);
        if mark && dx.abs() <= 2 && dy.abs() <= 2 { near[j] = true; }
    } }
}

/// Routen mit Zwischenspeicher (Start auf 4 Kacheln gerundet, je 1000 Ticks neu)
pub fn routes(world: &mut dyn World, z: &State, start: (i32, i32), target: (i32, i32)) -> std::rc::Rc<Vec<Route>> {
    let key = (z.player, start.0 / 4, start.1 / 4, target.0 * 1024 + target.1, world.Tick() / 1000);
    if let Some(v) = CACHE.with(|c| c.borrow().iter().find(|e| e.0 == key).map(|e| e.1.clone())) { return v; }
    let r = raster(world, z);
    let v = std::rc::Rc::new(routes_raster(&r, start, target));
    CACHE.with(|c| { let mut c = c.borrow_mut(); c.retain(|e| e.0 .4 == key.4); if c.len() > 64 { c.clear(); } c.push((key, v.clone())); });
    v
}

/// Merkmale einer Route: Feindarmee nach kleinstem Abstand zum Weg (voll bis 5, nichts ab 20 Kacheln), Tuerme in
/// 7 Kacheln des Wegs; beides ohne die letzten 8 Wegkacheln (die zaehlen als Abwehr am Ziel). Je eigenem Wert.
pub fn rate(r: &Raster, rs: &[Route], k: usize, enemy: &[(i32, i32, i32)], towers: &[(i32, i32, i32)], own: f64) -> RoutesInfo {
    let _prof = super::helpers::profile::scope("ki::raster/routenWert");   // op2-ki#54
    let route = &rs[k];
    let short = rs[0].length.max(1.0);
    let part = &route.path[..route.path.len().saturating_sub(8)];
    let dmin = |p: (i32, i32)| -> f64 {
        let mut m = i32::MAX;
        for q in part.iter().step_by(2) { let d = wrap_dx(q.0 - p.0).pow(2) + (q.1 - p.1).pow(2); if d < m { m = d; } }
        if m == i32::MAX { 1e3 } else { (m as f64).sqrt() }
    };
    let mut danger_sum = 0.0; let mut min_enemy_d = 1e3f64;
    for &(x, y, w) in enemy { let d = dmin((x, y)); min_enemy_d = min_enemy_d.min(d); danger_sum += w as f64 * (1.0 - (d - 5.0) / 15.0).clamp(0.0, 1.0); }
    let mut gt = 0.0;
    for &(x, y, w) in towers { if dmin((x, y)) <= 7.0 { gt += w as f64; } }
    RoutesInfo {
        length: route.length, detour: route.length / short - 1.0,
        danger_army: (danger_sum / own.max(1.0)).min(4.0) as f32, danger_tower: (gt / own.max(1.0)).min(4.0) as f32,
        min_enemy: (min_enemy_d / 50.0).min(1.5) as f32, width: (width(r, &route.path) as f32 / 10.0).min(3.0), count: rs.len() as f32 / 3.0,
    }
}

/// Freiraum an einer Kachel: Schachbrettabstand zum naechsten Hindernis (hoechstens 8); Gangbreite = 2 x Freiraum - 1
pub fn clearance(r: &Raster, x: i32, y: i32) -> i32 {
    let free = |x: i32, y: i32| y >= 0 && y < r.h && grid_x(x, r.b).is_some_and(|x| r.free[(y * r.b + x) as usize]);
    for d in 1..8 { for o in -d..=d { if !free(x + o, y - d) || !free(x + o, y + d) || !free(x - d, y + o) || !free(x + d, y + o) { return d; } } }
    8
}

/// Schmalste Stelle eines Wegs (unteres Viertel der Gangbreite je Wegkachel, ohne Anfang und die letzten 8 Kacheln)
fn width(r: &Raster, w: &[(i32, i32)]) -> i32 {
    let free = |x: i32, y: i32| y >= 0 && y < r.h && grid_x(x, r.b).is_some_and(|x| r.free[(y * r.b + x) as usize]);
    let space = |x: i32, y: i32| -> i32 { for d in 1..8 { for o in -d..=d { if !free(x + o, y - d) || !free(x + o, y + d) || !free(x - d, y + o) || !free(x + d, y + o) { return d; } } } 8 };
    let part = &w[2.min(w.len())..w.len().saturating_sub(8)];
    if part.is_empty() { return 16; }
    let mut v: Vec<i32> = part.iter().step_by(2).map(|&(x, y)| {
        let mut m = 0; for dy in -2..=2 { for dx in -2..=2 { if free(x + dx, y + dy) { m = m.max(space(x + dx, y + dy)); } } } 2 * m - 1
    }).collect();
    v.sort();
    v[v.len() / 4]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// op2-ki#54: A* mit kanonischer Vorgaengerwahl liefert genau die Wege des frueheren Dijkstra -- zufaellige Raster
    /// mit Hindernissen, Strafen (wie `band`) und Start/Ziel auch auf Hindernissen, mit und ohne Umlauf in x.
    #[test]
    fn astar_gleich_dijkstra() {
        let mut seed = 12345u64;
        let mut rnd = move |m: u64| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed % m) as i32 };
        let mut n = 0;
        for runde in 0..400 {
            let welt = runde % 3 == 0;
            let (b, h) = if welt { (512, 24 + rnd(40)) } else { (16 + rnd(80), 16 + rnd(80)) };
            super::super::helpers::set_wrap(if welt { b } else { 0 });
            let dichte = 5 + rnd(40) as u64;
            let free: Vec<bool> = (0..b * h).map(|_| rnd(100) as u64 >= dichte).collect();
            let r = Raster { free, b, h };
            let mut pen = vec![0u16; (b * h) as usize];
            if rnd(2) == 1 { for _ in 0..rnd(60) { let (x, y) = (rnd(b as u64), rnd(h as u64)); pen[(y * b + x) as usize] = rnd(61) as u16; } }
            if rnd(3) == 0 { for v in pen.iter_mut() { *v = (rnd(3) * 3) as u16; } }
            for _ in 0..5 {
                let s = (rnd(b as u64), rnd(h as u64)); let t = (rnd(b as u64), rnd(h as u64));
                let a = dijkstra(&r, &pen, s, t); let e = dijkstra_ref(&r, &pen, s, t);
                assert_eq!(a, e, "runde {runde} b {b} h {h} {s:?} -> {t:?}");
                if e.is_some() { n += 1; }
            }
        }
        super::super::helpers::set_wrap(0);
        assert!(n > 500, "zu wenige gefundene Wege: {n}");
    }
}
