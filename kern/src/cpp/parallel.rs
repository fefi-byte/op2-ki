//! Erweiterung (nicht Teil der C++-KI, Nutzeridee 2026-11-17): parallele Angriffswege. Die Angriffstruppe teilt sich
//! auf zwei Aufmarschpunkte, deren Wege zum Ziel moeglichst wenig gemeinsam haben, und schlaegt von beiden Seiten
//! gleichzeitig los -- statt alle durch denselben Gang (mp2_08: Querschnitt 18-46 Kacheln, aber viele schmale Gaenge).
//! Extension: two staging points with disjoint routes to the target; both halves attack at the same time.
use super::terrain::passable;
use super::*;
use std::collections::VecDeque;

const N8: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

fn bfs(free: &[bool], b: i32, h: i32, start: (i32, i32)) -> Vec<i32> {
    let mut d = vec![-1; (b * h) as usize];
    let mut q = VecDeque::new();
    // Start kann auf Gebaeuden liegen: die Umgebung oeffnen
    for dy in -2..=2 { for dx in -2..=2 {
        let y = start.1 + dy;
        let Some(x) = grid_x(start.0 + dx, b) else { continue };
        if y < 0 || y >= h { continue; }
        let i = (y * b + x) as usize;
        if d[i] < 0 { d[i] = dx.abs().max(dy.abs()); q.push_back((x, y)); }
    } }
    while let Some((x, y)) = q.pop_front() {
        let dv = d[(y * b + x) as usize];
        for (dx, dy) in N8 {
            let ny = y + dy;
            let Some(nx) = grid_x(x + dx, b) else { continue };   // Weltkarte: ueber die Naht (op2-ki#50)
            if ny < 0 || ny >= h { continue; }
            let j = (ny * b + nx) as usize;
            if d[j] >= 0 || !free[j] { continue; }
            if dx != 0 && dy != 0 && !free[(y * b + nx) as usize] && !free[(ny * b + x) as usize] { continue; }
            d[j] = dv + 1;
            q.push_back((nx, ny));
        }
    }
    d
}

/// Weg von `p` zum Ziel entlang des Abstandsfelds `d` (Gefaelle), als Kachelliste.
fn path(d: &[i32], b: i32, h: i32, p: (i32, i32)) -> Vec<(i32, i32)> {
    let mut out = vec![p];
    let mut c = p;
    loop {
        let dc = d[(c.1 * b + c.0) as usize];
        if dc <= 0 { break; }
        let mut best = c; let mut bd = dc;
        for (dx, dy) in N8 {
            let ny = c.1 + dy;
            let Some(nx) = grid_x(c.0 + dx, b) else { continue };   // Weltkarte: ueber die Naht (op2-ki#50)
            if ny < 0 || ny >= h { continue; }
            let v = d[(ny * b + nx) as usize];
            if v >= 0 && v < bd { bd = v; best = (nx, ny); }
        }
        if best == c { break; }
        c = best; out.push(c);
        if out.len() > 4096 { break; }
    }
    out
}

/// Gangbreite eines Wegs: Freiraum je Kachel = Schachbrettabstand zum naechsten Hindernis (Rand zaehlt als Hindernis);
/// je Wegkachel der groesste Freiraum im 5x5-Umfeld (kuerzeste Wege laufen an Kanten entlang, die Gangmitte liegt daneben),
/// Breite = 2 x Freiraum - 1. Ergebnis ist das untere Viertel ueber den Weg (einzelne Hindernisse zaehlen nicht);
/// die ersten 2 und die letzten `schluss` Kacheln (Aufmarsch, Zielbasis) bleiben aussen vor.
fn narrowest_width(free: &[bool], b: i32, h: i32, w: &[(i32, i32)], end: usize) -> i32 {
    let mut c = vec![-1i32; (b * h) as usize];
    let mut q = VecDeque::new();
    for y in 0..h { for x in 0..b {
        let i = (y * b + x) as usize;
        if !free[i] { c[i] = 0; q.push_back((x, y)); }
        else if (wrap_width() != b && (x == 0 || x == b - 1)) || y == 0 || y == h - 1 { c[i] = 1; q.push_back((x, y)); }
    } }
    while let Some((x, y)) = q.pop_front() {
        let cv = c[(y * b + x) as usize];
        for (dx, dy) in N8 {
            let ny = y + dy;
            let Some(nx) = grid_x(x + dx, b) else { continue };   // Weltkarte: ueber die Naht (op2-ki#50)
            if ny < 0 || ny >= h { continue; }
            let j = (ny * b + nx) as usize;
            if c[j] < 0 { c[j] = cv + 1; q.push_back((nx, ny)); }
        }
    }
    if w.len() < end + 5 { return i32::MAX; }
    let mut widths: Vec<i32> = (2..w.len() - end).map(|i| {
        let mut m = 0;
        for dy in -2..=2 { for dx in -2..=2 {
            let y = w[i].1 + dy;
            if let Some(x) = grid_x(w[i].0 + dx, b) { if y >= 0 && y < h { m = m.max(c[(y * b + x) as usize]); } }
        } }
        2 * m - 1
    }).collect();
    widths.sort();
    widths[widths.len() / 4]
}

/// Zweiter Aufmarschpunkt fuer einen Angriff auf `ziel` (Editor-Kacheln), wenn der erste `auf1` ist: etwa gleich weit
/// vom Ziel (gleichzeitige Ankunft), von daheim hoechstens PAR parallelUmweg mal so weit wie `auf1`, ausser Reichweite
/// feindlicher Tuerme, und mit einem Weg zum Ziel, der den ersten Weg (1 Kachel Rand) bis kurz vor dem Ziel moeglichst
/// meidet. None, wenn kein Punkt mindestens PAR parallelAbstand Kacheln vom ersten weg liegt.
/// Geteilt wird nur, wenn die Truppe (`n` Fahrzeuge) nicht durch den ersten Weg passt: n > schmalste Breite x
/// PAR parallelTiefe (Reihen, die gleichzeitig in Reichweite kommen; 0 = immer teilen). `breite` liefert die Messung.
pub fn second_deployment(world: &mut dyn World, z: &State, target: (i32, i32), on1: (i32, i32), n: i32, width: &mut i32) -> Option<(i32, i32)> {
    let _prof = super::helpers::profile::scope("ki::raster/zweitaufstellung");   // op2-ki#47
    let p = par(z.player);
    let (b, h) = (z.width, z.height);
    if b <= 0 || h <= 0 { return None; }
    let inside = |x: i32, y: i32| x >= 0 && y >= 0 && x < b && y < h;
    if !inside(target.0, target.1) || !inside(on1.0, on1.1) { return None; }
    let mut free = vec![false; (b * h) as usize];
    for y in 0..h { for x in 0..b { let l = engine(world, z, x, y); free[(y * b + x) as usize] = passable(world.GetCellType(l)); } }
    let d_target = bfs(&free, b, h, target);
    let d_home = bfs(&free, b, h, (z.bx, z.by));
    let ix = |x: i32, y: i32| (y * b + x) as usize;
    let d_tgt1 = d_target[ix(on1.0, on1.1)];
    let dh1 = d_home[ix(on1.0, on1.1)];
    if d_tgt1 <= 0 || dh1 < 0 { return None; }
    // erster Weg mit 1 Kachel Rand; die letzten Kacheln vor dem Ziel zaehlen nicht (dort treffen sich alle Wege)
    let w1 = path(&d_target, b, h, on1);
    let mut occupied = vec![false; (b * h) as usize];
    for &(x, y) in &w1 { for dy in -1..=1 { for dx in -1..=1 { if inside(x + dx, y + dy) { occupied[ix(x + dx, y + dy)] = true; } } } }
    let end = 5;
    *width = narrowest_width(&free, b, h, &w1, 8);
    if p.parallel_depth > 0.0 && n as f64 <= *width as f64 * p.parallel_depth { return None; }
    // feindliche Tuerme (Reichweite + Rand wie beim ersten Aufmarsch)
    let mut towers = Vec::new();
    for q in 0..world.NoPlayers() {
        if q == z.player || world.IsAlliedTo(z.player, q) { continue; }
        for g in world.PlayerBuildingEnum(q, mapGuardPost) { if world.IsLive(g) { let l = world.Location(g); towers.push((ed_x(world, z, l), ed_y(world, z, l))); } }
    }
    let detour = p.parallel_detour.max(1.0);
    let mut best: Option<(f64, (i32, i32))> = None;
    for y in 2..h - 2 { for x in 2..b - 2 {
        let i = ix(x, y);
        let (d_tgt, dh) = (d_target[i], d_home[i]);
        if !free[i] || d_tgt < 0 || dh < 0 { continue; }
        if d_tgt < d_tgt1 - 2 || d_tgt > d_tgt1 + 4 { continue; }
        if dh as f64 > dh1 as f64 * detour + 4.0 { continue; }
        if towers.iter().any(|&(tx, ty)| wrap_dx(tx - x).pow(2) + (ty - y).pow(2) <= 9 * 9) { continue; }
        let sep = ((wrap_dx(x - on1.0).pow(2) + (y - on1.1).pow(2)) as f64).sqrt();
        if sep < p.parallel_distance { continue; }
        let w2 = path(&d_target, b, h, (x, y));
        let n = w2.len().saturating_sub(end).max(1);
        let common = w2[..n].iter().filter(|&&(a, c)| occupied[ix(a, c)]).count() as f64 / n as f64;
        if common > 0.35 { continue; }
        // getrennt und kurz: Trennung zaehlt, gemeinsame Strecke und Umweg kosten
        let value = sep * (1.0 - common) - 0.3 * (dh - dh1).max(0) as f64;
        if best.is_none_or(|bb| value > bb.0) { best = Some((value, (x, y))); }
    } }
    best.map(|bb| bb.1)
}

/// Angriffstruppe gleichmaessig auf beide Angriffsgruppen verteilen (angriff2 muss bestehen).
pub fn split(world: &mut dyn World, z: &mut State) -> (i32, i32) {
    let all: Vec<Id> = attack_enum(world, z).into_iter().filter(|&v| world.IsLive(v)).collect();
    let target_count2 = all.len() as i32 / 2;
    let mut n2 = world.GroupEnumerator(z.attack2).into_iter().filter(|&v| world.IsLive(v)).count() as i32;
    for v in world.GroupEnumerator(z.attack) {
        if n2 >= target_count2 { break; }
        if !world.IsLive(v) { continue; }
        world.RemoveUnit(z.attack, v); world.TakeUnit(z.attack2, v); n2 += 1;
    }
    (all.len() as i32 - n2, n2)
}
