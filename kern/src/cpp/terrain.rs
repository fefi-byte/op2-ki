//! Erweiterung (nicht Teil der C++-KI): Gelaendeanalyse. Einmal je Karte aus den Zelltypen: Befahrbarkeit, Wege von der
//! Feindbasis zur eigenen Basis, Engstellen (schmale Querschnitte aller Wege) und die Paesse darin.
//! Extension: terrain analysis -- passability, routes from the enemy, chokepoints across all routes.

/// Befahrbar fuer Kettenfahrzeuge (wie zelleBefahrbar der C++-KI: bebaubar, Truemmer, Roehren).
pub fn passable(c: i32) -> bool { matches!(c, 0 | 2 | 3 | 4 | 5 | 7 | 21 | 22 | 26..=31) }

/// Ein Pass: zusammenhaengendes Stueck eines Querschnitts.
#[derive(Clone, Debug, Default)]
pub struct Pass {
    /// Kacheln des Querschnitts (Editor-Koordinaten).
    pub tiles: Vec<(i32, i32)>,
    pub middle: (i32, i32),
    /// Richtung zum Feind (Einheitsvektor), aus dem Abstandsfeld.
    pub to_enemy: (f64, f64),
}

/// Eine Engstelle: Querschnitt in Abstand `abstand` (Wegkacheln) von der eigenen Basis, durch den alle Wege des
/// Feindes muessen. `breite` = Kacheln des Querschnitts (alle Paesse zusammen).
#[derive(Clone, Debug, Default)]
pub struct Chokepoint { pub distance: i32, pub width: i32, pub passes: Vec<Pass> }

#[derive(Clone, Debug, Default)]
pub struct Terrain {
    pub b: i32,
    pub h: i32,
    pub free: Vec<bool>,
    /// Wegabstand (8 Nachbarn) von der eigenen bzw. der Feindbasis; -1 = nicht erreichbar.
    pub d_own: Vec<i32>,
    pub d_enemy: Vec<i32>,
    /// Kuerzester Weg Feind -> eigene Basis in Kacheln.
    pub path: i32,
    /// Breite des Querschnitts je Abstand von der eigenen Basis (nur Kacheln auf "brauchbaren" Wegen).
    pub width: Vec<i32>,
    pub chokepoints: Vec<Chokepoint>,
}

const N8: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

fn bfs(free: &[bool], b: i32, h: i32, start: &[(i32, i32)]) -> Vec<i32> {
    let mut d = vec![-1; (b * h).max(0) as usize];
    let mut q: Vec<u32> = Vec::new();
    for &(x, y) in start {
        if x < 0 || y < 0 || x >= b || y >= h { continue; }
        let i = (y * b + x) as usize;
        if d[i] < 0 { d[i] = 0; q.push(i as u32); }
    }
    bfs_run(free, b, h, &mut d, q, None);
    d
}

/// Breitensuche (8 Nachbarn, keine Ecken schneiden) ab den Kacheln in `q` (d dort gesetzt). Flache Warteschlange und
/// Innenkacheln ohne Randpruefung (op2-ki#47: auf 1024x512 zwei Suchen ~11 ms); die Abstaende sind dieselben wie vorher.
/// `stop`: am Ziel-Index abbrechen (path_length).
fn bfs_run(free: &[bool], b: i32, h: i32, d: &mut [i32], mut q: Vec<u32>, stop: Option<usize>) {
    let bs = b as isize;
    let off: [(isize, isize, isize); 8] = N8.map(|(dx, dy)| (dy as isize * bs + dx as isize, dx as isize, dy as isize * bs));
    let mut head = 0;
    while head < q.len() {
        let i = q[head] as usize; head += 1;
        if stop == Some(i) { return; }
        let dv = d[i] + 1;
        let (x, y) = ((i as i32) % b, (i as i32) / b);
        if x > 0 && y > 0 && x < b - 1 && y < h - 1 {
            for &(o, ox, oy) in off.iter() {
                let j = (i as isize + o) as usize;
                if d[j] >= 0 || !free[j] { continue; }
                // diagonal nur, wenn nicht beide Nachbarn gesperrt sind (keine Ecken schneiden)
                if ox != 0 && oy != 0 && !free[(i as isize + ox) as usize] && !free[(i as isize + oy) as usize] { continue; }
                d[j] = dv; q.push(j as u32);
            }
        } else {
            for (dx, dy) in N8 {
                let ny = y + dy;
                // Weltkarte: Nachbar ueber die Naht x=0|b-1 (op2-ki#50)
                let Some(nx) = super::helpers::grid_x(x + dx, b) else { continue };
                if ny < 0 || ny >= h { continue; }
                let j = (ny * b + nx) as usize;
                if d[j] >= 0 || !free[j] { continue; }
                if dx != 0 && dy != 0 && !free[(y * b + nx) as usize] && !free[(ny * b + x) as usize] { continue; }
                d[j] = dv; q.push(j as u32);
            }
        }
    }
}

/// Nur die Weglaenge (8 Nachbarn) von `own` nach `enemy`, wie `Terrain::new(..).path` (gleiche Befahrbarkeit, gleiche offenen
/// 7x7-Felder um beide Basismitten), aber mit einer Breitensuche, die am Ziel abbricht, statt zwei vollen Suchen und den
/// Querschnitten (op2-ki#47: Fruehe Wehr rechnete das je Feindbasis auf der ganzen Karte, 1024x512 bis 67 ms). -1 = kein Weg.
pub fn path_length(free: &[bool], b: i32, h: i32, own: (i32, i32), enemy: (i32, i32)) -> i32 {
    let inside = |x: i32, y: i32| x >= 0 && y >= 0 && x < b && y < h;
    if !inside(enemy.0, enemy.1) { return -1; }
    let mut free2 = free.to_vec();
    for p in [own, enemy] { for dy in -3..=3 { for dx in -3..=3 { let (x, y) = (p.0 + dx, p.1 + dy); if inside(x, y) { free2[(y * b + x) as usize] = true; } } } }
    let target = (enemy.1 * b + enemy.0) as usize;
    let mut d = vec![-1; (b * h) as usize];
    let mut q: Vec<u32> = Vec::new();
    if inside(own.0, own.1) { let i = (own.1 * b + own.0) as usize; d[i] = 0; q.push(i as u32); }
    bfs_run(&free2, b, h, &mut d, q, Some(target));
    d[target]
}

impl Terrain {
    /// `zellen` zeilenweise (Editor-Koordinaten), `eigen`/`feind` = Basismitten.
    /// `umweg`: Kacheln, die ein Weg laenger sein darf als der kuerzeste, um noch zu zaehlen (z. B. 40 % des Wegs).
    /// `rmin`/`rmax`: in diesem Wegabstand von der eigenen Basis wird nach Engstellen gesucht; `max_breite`: schmaler = Engstelle.
    pub fn new(cells: &[i32], b: i32, h: i32, own: (i32, i32), enemy: (i32, i32), detour: f64, rmin: i32, rmax: i32, max_width: i32) -> Terrain {
        // Basismitte kann auf Gebaeuden liegen: Start auf den freien Nachbarn
        let around = |p: (i32, i32)| -> Vec<(i32, i32)> { let mut v = Vec::new(); for dy in -3..=3 { for dx in -3..=3 { v.push((p.0 + dx, p.1 + dy)); } } v };
        Self::new_sources(cells, b, h, &[own], &[enemy], &around(own).into_iter().chain(around(enemy)).collect::<Vec<_>>(), detour, rmin, rmax, max_width)
    }

    /// Wie `neu`, aber mit Kachelmengen statt Basismitten (Rust, PAR zugang): `eigen` = Kolonie-Raum (eigene Gebaeude, Minen,
    /// Lastwagenwege), `feind` = feindliche Gebaeude; `offen` = Kacheln, die als befahrbar gelten (Gebaeudeflaechen der Quellen).
    /// Die Engstellen liegen dann vor dem ganzen Kolonie-Raum -- auch vor den Aussenposten.
    pub fn new_sources(cells: &[i32], b: i32, h: i32, own: &[(i32, i32)], enemy: &[(i32, i32)], open: &[(i32, i32)], detour: f64, rmin: i32, rmax: i32, max_width: i32) -> Terrain {
        let free: Vec<bool> = cells.iter().map(|&c| passable(c)).collect();
        let mut free2 = free.clone();
        for &(x, y) in open.iter().chain(own.iter()).chain(enemy.iter()) { if x >= 0 && y >= 0 && x < b && y < h { free2[(y * b + x) as usize] = true; } }
        let d_own = bfs(&free2, b, h, own);
        let d_enemy = bfs(&free2, b, h, enemy);
        let path = enemy.iter().filter(|&&(x, y)| x >= 0 && y >= 0 && x < b && y < h).map(|&(x, y)| d_own[(y * b + x) as usize]).filter(|&d| d >= 0).min().unwrap_or(-1);
        let mut g = Terrain { b, h, free: free2, d_own, d_enemy, path, width: Vec::new(), chokepoints: Vec::new() };
        if path <= 0 { return g; }
        let limit = path + (path as f64 * detour).ceil() as i32;
        // Querschnitte: Kacheln auf brauchbaren Wegen (d_eigen + d_feind <= grenze), nach Abstand von der eigenen Basis
        let mut layers: Vec<Vec<(i32, i32)>> = vec![Vec::new(); path as usize + 1];
        for y in 0..h { for x in 0..b {
            let i = (y * b + x) as usize;
            let (dist_own, dist_enemy) = (g.d_own[i], g.d_enemy[i]);
            if dist_own < 0 || dist_enemy < 0 || dist_own + dist_enemy > limit || dist_own > path { continue; }
            layers[dist_own as usize].push((x, y));
        } }
        g.width = layers.iter().map(|s| s.len() as i32).collect();
        // Engstellen: lokale Minima der Breite im Suchbereich, schmaler als max_breite
        let lo = rmin.max(1) as usize; let hi = (rmax as usize).min(path as usize - 1);
        let mut k = lo;
        while k <= hi {
            let w = g.width[k];
            let min_neighbor = (k.saturating_sub(3)..=(k + 3).min(path as usize)).all(|j| g.width[j] >= w);
            if w > 0 && w <= max_width && min_neighbor {
                let passes = Self::passes(&g, &layers[k]);
                g.chokepoints.push(Chokepoint { distance: k as i32, width: w, passes });
                k += 4;   // naechste Engstelle erst ein Stueck weiter
            } else { k += 1; }
        }
        g
    }

    /// Querschnitt in zusammenhaengende Paesse zerlegen (8 Nachbarn), je Pass Mitte und Richtung zum Feind.
    fn passes(g: &Terrain, layer: &[(i32, i32)]) -> Vec<Pass> {
        let mut rest: Vec<(i32, i32)> = layer.to_vec();
        let mut out = Vec::new();
        while let Some(s) = rest.pop() {
            let mut part = vec![s];
            let mut i = 0;
            while i < part.len() {
                let (x, y) = part[i];
                let mut j = 0;
                while j < rest.len() {
                    let (a, b2) = rest[j];
                    if super::helpers::wrap_dx(a - x).abs() <= 1 && (b2 - y).abs() <= 1 { part.push(rest.swap_remove(j)); } else { j += 1; }
                }
                i += 1;
            }
            let n = part.len() as f64;
            // Mitte relativ zur ersten Kachel (Weltkarte: ein Pass kann ueber die Naht reichen, op2-ki#50)
            let x0 = part[0].0;
            let mx = if super::helpers::wrap_width() > 0 { super::helpers::wrap_x((x0 as f64 + part.iter().map(|p| super::helpers::wrap_dx(p.0 - x0)).sum::<i32>() as f64 / n).round() as i32) }
                     else { (part.iter().map(|p| p.0).sum::<i32>() as f64 / n).round() as i32 };
            let middle = (mx, (part.iter().map(|p| p.1).sum::<i32>() as f64 / n).round() as i32);
            // Richtung zum Feind: Gefaelle von d_feind um die Mitte
            let d = |x: i32, y: i32| -> Option<i32> { let Some(x) = super::helpers::grid_x(x, g.b) else { return None }; if y < 0 || y >= g.h { None } else { let v = g.d_enemy[(y * g.b + x) as usize]; if v < 0 { None } else { Some(v) } } };
            let (mut ux, mut uy) = (0.0, 0.0);
            if let Some(d0) = d(middle.0, middle.1) {
                for (dx, dy) in N8 { if let Some(dv) = d(middle.0 + dx * 3, middle.1 + dy * 3) { let w = (d0 - dv) as f64; ux += w * dx as f64; uy += w * dy as f64; } }
            }
            let l = (ux * ux + uy * uy).sqrt().max(1e-9);
            out.push(Pass { tiles: part, middle, to_enemy: (ux / l, uy / l) });
        }
        out.sort_by_key(|p| std::cmp::Reverse(p.tiles.len()));
        out
    }

    /// Bild der Karte als Text: . frei, # gesperrt, Ziffer = Engstelle (Index), E/F Basen.
    pub fn picture(&self, own: (i32, i32), enemy: (i32, i32)) -> String {
        let mut z: Vec<Vec<char>> = (0..self.h).map(|y| (0..self.b).map(|x| if self.free[(y * self.b + x) as usize] { '.' } else { '#' }).collect()).collect();
        for (k, e) in self.chokepoints.iter().enumerate() {
            for p in &e.passes { for &(x, y) in &p.tiles { z[y as usize][x as usize] = char::from_digit((k % 10) as u32, 10).unwrap(); } }
        }
        z[own.1 as usize][own.0 as usize] = 'E';
        z[enemy.1 as usize][enemy.0 as usize] = 'F';
        z.iter().map(|r| r.iter().collect::<String>()).collect::<Vec<_>>().join("\n")
    }
}
