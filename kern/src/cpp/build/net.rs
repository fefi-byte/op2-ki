//! Roehrennetz: Wegsuche, Netzkacheln, Abstand zum Netz, Anschluss unverbundener Gebaeude (anschluss).
use super::*;
use super::super::*;
use super::{BUILDING, TECH_SPACEFLIGHT, B_TARGET};

// ---------------------------------------------------------------------------------------------------
// Anschluss / connection: Gebaeude ohne Verbindung zur Kommandozentrale per Roehre anschliessen.

/// Roehrenkacheln je Runde fuer einen Turmanschluss (siehe anschliessen)
const TOWER_PIECE: i32 = 4;

/// C++: bool angeschlossen(UnitEx u)  (op2_ki.hpp:3058)
pub fn connected(world: &mut dyn World, u: Id) -> bool { world.HasPower(u) }

// Belegte Kacheln: Grundflaechen aller eigenen Gebaeude und geplanten Plaetze
/// C++: bool belegt(const Rechteck* hin, int nh, int x, int y)  (op2_ki.hpp:3061)
pub fn occupied(world: &mut dyn World, there: &[Rectangle], n_obstacles: i32, x: i32, y: i32) -> bool {
    for i in 0..n_obstacles as usize {
        if x >= there[i].x0 && x < there[i].x0 + there[i].w && y >= there[i].y0 && y < there[i].y0 + there[i].h { return true; }
    }
    false
}

// Kachel direkt an einer Seite der Grundflaeche (ohne Ecken). Tile directly beside a side (no corners).
/// C++: bool anGrundflaeche(const Rechteck& r, int x, int y)  (op2_ki.hpp:3068)
pub fn at_footprint(world: &mut dyn World, r: &Rectangle, x: i32, y: i32) -> bool {
    let inside_x = x >= r.x0 && x < r.x0 + r.w;
    let inside_y = y >= r.y0 && y < r.y0 + r.h;
    (inside_x && (y == r.y0 - 1 || y == r.y0 + r.h)) || (inside_y && (x == r.x0 - 1 || x == r.x0 + r.w))
}

#[derive(Default)]
struct PathBuf {
    stamp: Vec<u32>, before: Vec<i32>, qx: Vec<i16>, qy: Vec<i16>, gen: u32,
    /// Kachelmasken je Aufruf (gelten, wo der Eintrag == gen): Hindernis (belegt/Mauer/Dock), Zielkachel, free() schon
    /// bestimmt (frei_ja/frei_nein) -- statt je Nachbar alle Hindernisse und je Kachel alle Ziele zu durchlaufen (op2-ki#53)
    blocked: Vec<u32>, target: Vec<u32>, known: Vec<u32>, free_v: Vec<bool>,
}

thread_local! {
    /// Puffer der Wegsuche (path_search), je Thread wiederverwendet (op2-ki#47)
    static PATH_BUF: std::cell::RefCell<PathBuf> = std::cell::RefCell::new(PathBuf::default());
    /// PAR roehreAnNetz (Missionsmodus): Netzkacheln, deren Roehren auch als Ziel gelten (gesetzt nur waehrend anschluss)
    static NET_TARGET: std::cell::RefCell<Option<std::rc::Rc<Vec<bool>>>> = const { std::cell::RefCell::new(None) };
    /// dazu die aufgezeichneten, noch nicht gebauten Roehren (auch aus derselben Runde): sonst lief der zweite Turm-Anschluss
    /// parallel neben dem ersten her (cm03 West/Ost, Nutzer 2026-11-22)
    static OPEN_TARGET: std::cell::RefCell<Vec<(i16, i16)>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Dock-Kacheln eigener Gebaeude: dort keine Roehre (Missionsmodus; im Original blieben solche Roehren unbebaut liegen)
    static DOCKS: std::cell::RefCell<Vec<(i32, i32)>> = const { std::cell::RefCell::new(Vec::new()) };
}
pub fn reset_net() {
    NET_TARGET.with(|n| *n.borrow_mut() = None);
    OPEN_TARGET.with(|o| o.borrow_mut().clear());
    DOCKS.with(|d| d.borrow_mut().clear());
}

/// Dock-Kacheln aller eigenen Gebaeude mit Dock (Fabriken, Schmelzen, Lager, Garage, Raumhafen)
pub fn dock_tiles(world: &mut dyn World, z: &State) -> Vec<(i32, i32)> {
    let mut v = Vec::new();
    for typ in [mapStructureFactory, mapVehicleFactory, mapArachnidFactory, mapConsumerFactory, mapCommonOreSmelter, mapRareOreSmelter,
                mapCommonStorage, mapRareStorage, mapGarage, mapSpaceport] {
        for u in world.PlayerBuildingEnum(z.player, typ) { let d = world.GetDockLocation(u); if d.x != 0 || d.y != 0 { v.push((ed_x(world, z, d), ed_y(world, z, d))); } }
    }
    v
}
/// Ist (x, y) gerade als Dock gesperrt (nur waehrend anschluss im Missionsmodus gesetzt)?
pub fn dock_locked(x: i32, y: i32) -> bool { DOCKS.with(|d| d.borrow().iter().any(|&(dx, dy)| dx == x && dy == y)) }

thread_local! {
}

// Kuerzester Weg (Breitensuche) vom Rand von `von` zum Rand eines Ziel-Rechtecks. Liefert die Laenge,
// die Kacheln stehen in wx/wy (vom Start zum Ziel). 0 = kein Weg.
/// C++: int wegSuchen(const Zustand& z, const Rechteck& von, const Rechteck* ziele, int nz, const Rechteck* hin, int nh, short* wx, short* wy, bool ohneRoehre  (op2_ki.hpp:3075)
pub fn path_search(world: &mut dyn World, z: &State, from: &Rectangle, targets: &[Rectangle], n_targets: i32, there: &[Rectangle], n_obstacles: i32, wx: &mut [i16], wy: &mut [i16], without_tubes: bool) -> i32 {
    // static int vor[256*256]; static short qx[], qy[] -> Puffer in Kartengroesse (vorher fest 256x256, op2-ki#48). Die Puffer
    // bleiben je Thread liegen und werden nicht je Aufruf neu angelegt: auf 1024x512 waren das 4 MB je Suche, der
    // Bebauungsplan sucht bis zu 16 Wege je Gebaeude (op2-ki#47). `before` gilt nur, wo `stamp` == `gen` (sonst -2).
    let (grid_w, grid_h) = grid_size(z);
    let n = (grid_w * grid_h).max(0) as usize;
    PATH_BUF.with(|b| {
    let mut b = b.borrow_mut();
    let b = &mut *b;
    if b.stamp.len() < n {
        b.stamp = vec![0; n]; b.before = vec![0; n]; b.qx = vec![0; n]; b.qy = vec![0; n];
        b.blocked = vec![0; n]; b.target = vec![0; n]; b.known = vec![0; n]; b.free_v = vec![false; n]; b.gen = 0;
    }
    b.gen = b.gen.wrapping_add(1);
    if b.gen == 0 {
        for v in [&mut b.stamp, &mut b.blocked, &mut b.target, &mut b.known] { v.iter_mut().for_each(|v| *v = 0); }
        b.gen = 1;
    }
    let gen = b.gen;
    let (stamp, before_v, qx, qy) = (&mut b.stamp, &mut b.before, &mut b.qx, &mut b.qy);
    let (blocked, target, known, free_v) = (&mut b.blocked, &mut b.target, &mut b.known, &mut b.free_v);
    // Masken fuellen (nur Kacheln im Raster: andere fragt die Suche nie ab). Gleiches Ergebnis wie occupied()/planned_in()/
    // dock_locked() und at_footprint() je Ziel, aber einmal je Aufruf statt je Kachel.
    let mut mark = |m: &mut Vec<u32>, x: i32, y: i32| { if x >= 0 && y >= 0 && x < grid_w && y < grid_h { m[(y * grid_w + x) as usize] = gen; } };
    for r in there.iter().take(n_obstacles.max(0) as usize) {
        for y in r.y0.max(0)..(r.y0 + r.h).min(grid_h) { for x in r.x0.max(0)..(r.x0 + r.w).min(grid_w) { mark(blocked, x, y); } }
    }
    for (x, y) in super::super::wall::planned_tiles(z) { mark(blocked, x, y); }
    DOCKS.with(|d| for &(x, y) in d.borrow().iter() { mark(blocked, x, y); });
    for r in targets.iter().take(n_targets.max(0) as usize) {
        for x in r.x0..r.x0 + r.w { mark(target, x, r.y0 - 1); mark(target, x, r.y0 + r.h); }
        for y in r.y0..r.y0 + r.h { mark(target, r.x0 - 1, y); mark(target, r.x0 + r.w, y); }
    }
    let get = |stamp: &Vec<u32>, before_v: &Vec<i32>, i: usize| -> i32 { if stamp[i] == gen { before_v[i] } else { -2 } };
    let (mut head, mut end) = (0usize, 0usize);
    // free() je Kachel einmal bestimmen (Nachbarn fragen dieselbe Kachel bis zu viermal)
    let mut free = |world: &mut dyn World, x: i32, y: i32| -> bool {
        if !on_map(world, z, x, y, 1) { return false; }
        let i = (y * grid_w + x) as usize;
        if i < known.len() && known[i] == gen { return free_v[i]; }
        let c = cell(world, z, x, y);
        let f = !(without_tubes && cell_tube(world, c)) && (cell_buildable(world, c) || cell_tube(world, c))
            && !(i < blocked.len() && blocked[i] == gen);
        if i < known.len() { known[i] = gen; free_v[i] = f; }
        f
    };
    for y in (from.y0 - 1)..=(from.y0 + from.h) {
        for x in (from.x0 - 1)..=(from.x0 + from.w) {
            if at_footprint(world, from, x, y) && free(world, x, y) && get(stamp, before_v, (y * grid_w + x) as usize) == -2 {
                let i = (y * grid_w + x) as usize; stamp[i] = gen; before_v[i] = -1; qx[end] = x as i16; qy[end] = y as i16; end += 1;
            }
        }
    }
    const DX: [i32; 4] = [1, -1, 0, 0];
    const DY: [i32; 4] = [0, 0, 1, -1];
    let net_target = NET_TARGET.with(|n| n.borrow().clone());
    while head < end {
        let x = qx[head] as i32;
        let y = qy[head] as i32;
        head += 1;
        // PAR roehreAnNetz: eine Roehre im Netz ist schon das Ziel -- der Weg endet an der naechsten vorhandenen Roehre statt
        // daneben einen eigenen Strang zum Gebaeude zu ziehen (doppelte Roehren, Nutzer 2026-11-22)
        if let Some(nz2) = &net_target {
            let i = (y * grid_w + x) as usize;
            let open = OPEN_TARGET.with(|o| o.borrow().iter().any(|&(ox, oy)| ox as i32 == x && oy as i32 == y));
            if !without_tubes && (open || (i < nz2.len() && nz2[i] && { let c = cell(world, z, x, y); cell_tube(world, c) })) {
                let (mut n, mut cx, mut cy) = (0i32, x, y);
                while n < MAX_PATH {
                    wx[n as usize] = cx as i16; wy[n as usize] = cy as i16; n += 1;
                    let v = get(stamp, before_v, (cy * grid_w + cx) as usize);
                    if v < 0 { break; }
                    cx = v % grid_w; cy = v / grid_w;
                }
                return n as i32;
            }
        }
        if target[(y * grid_w + x) as usize] == gen {
            let (mut n, mut cx, mut cy) = (0i32, x, y);
            while n < MAX_PATH {
                wx[n as usize] = cx as i16; wy[n as usize] = cy as i16; n += 1;
                let v = get(stamp, before_v, (cy * grid_w + cx) as usize);
                if v < 0 { break; }
                cx = v % grid_w; cy = v / grid_w;
            }
            return n as i32;
        }
        for d in 0..4 {
            let nx = x + DX[d];
            let ny = y + DY[d];
            if nx < 0 || ny < 0 || nx >= grid_w || ny >= grid_h || get(stamp, before_v, (ny * grid_w + nx) as usize) != -2 || !free(world, nx, ny) { continue; }
            let j = (ny * grid_w + nx) as usize; stamp[j] = gen; before_v[j] = y * grid_w + x;
            qx[end] = nx as i16; qy[end] = ny as i16; end += 1;
        }
    }
    0
    })
}

#[derive(Default)]
struct ManyBuf { gen: u32, dist_s: Vec<u32>, dist: Vec<i32>, known: Vec<u32>, free_v: Vec<bool>, blocked: Vec<u32>, target: Vec<u32>, seen: Vec<u32>, before: Vec<i32> }
thread_local! { static MANY_BUF: std::cell::RefCell<ManyBuf> = std::cell::RefCell::new(ManyBuf::default()); }

/// Roehrenwege fuer mehrere Startrechtecke zu denselben Zielen und Hindernissen (Bebauungsplan roehreGenau, op2-ki#53).
/// Liefert je Start die Kacheln des Weges (Ziel zuerst, wie wx/wy von path_search), leer = kein Weg -- dieselben Wege wie
/// path_search je Start (ohne Roehren-Sperre), aber billiger: eine Rueckwaerts-Breitensuche von den Zielen gibt jeder Kachel
/// ihren Abstand D zum Ziel (in Kacheln, Zielkachel 1); die Vorwaertssuche je Start betritt dann nur Kacheln auf kuerzesten
/// Wegen (D faellt je Schritt um 1). Warum derselbe Weg: Kuerzeste Weglaenge L = min D der Startkacheln; jede Kachel hat
/// Ebene d + D >= L. Liegt v auf einem kuerzesten Weg (d + D = L), dann auch jeder Nachbar u der Ebene d-1 (D(u) <= D(v)+1),
/// also findet die volle Breitensuche v zuerst von einer Kachel auf einem kuerzesten Weg, und die Reihenfolge dieser Kacheln
/// je Ebene bleibt beim Weglassen der anderen gleich (gleiche Nachbarreihenfolge) -- gleiche Vorgaenger, gleiche Zielkachel.
/// Waehrend anschluss (roehreAnNetz, Netzkacheln als Ziel) einzeln ueber path_search.
pub fn path_search_many(world: &mut dyn World, z: &State, froms: &[Rectangle], targets: &[Rectangle], there: &[Rectangle], n_obstacles: i32) -> Vec<Vec<(i16, i16)>> {
    if NET_TARGET.with(|n| n.borrow().is_some()) {
        let mut wx = [0i16; MAX_PATH as usize];
        let mut wy = [0i16; MAX_PATH as usize];
        return froms.iter().map(|r| {
            let n = path_search(world, z, r, targets, targets.len() as i32, there, n_obstacles, &mut wx, &mut wy, false);
            (0..n.max(0) as usize).map(|i| (wx[i], wy[i])).collect()
        }).collect();
    }
    let (grid_w, grid_h) = grid_size(z);
    let n = (grid_w * grid_h).max(0) as usize;
    MANY_BUF.with(|b| {
    let mut b = b.borrow_mut();
    let b = &mut *b;
    if b.dist.len() < n {
        *b = ManyBuf { gen: 0, dist_s: vec![0; n], dist: vec![0; n], known: vec![0; n], free_v: vec![false; n], blocked: vec![0; n],
                       target: vec![0; n], seen: vec![0; n], before: vec![0; n] };
    }
    // je Aufruf ein gen fuer dist/known/blocked/target, je Start ein eigenes fuer seen
    let need = 1 + froms.len() as u32;
    if b.gen.checked_add(need + 1).is_none() {
        for v in [&mut b.dist_s, &mut b.known, &mut b.blocked, &mut b.target, &mut b.seen] { v.iter_mut().for_each(|v| *v = 0); }
        b.gen = 0;
    }
    b.gen += 1;
    let gen = b.gen;
    let ManyBuf { dist_s, dist, known, free_v, blocked, target, seen, before, .. } = b;
    let mut mark = |m: &mut Vec<u32>, x: i32, y: i32| { if x >= 0 && y >= 0 && x < grid_w && y < grid_h { m[(y * grid_w + x) as usize] = gen; } };
    for r in there.iter().take(n_obstacles.max(0) as usize) {
        for y in r.y0.max(0)..(r.y0 + r.h).min(grid_h) { for x in r.x0.max(0)..(r.x0 + r.w).min(grid_w) { mark(blocked, x, y); } }
    }
    for (x, y) in super::super::wall::planned_tiles(z) { mark(blocked, x, y); }
    DOCKS.with(|d| for &(x, y) in d.borrow().iter() { mark(blocked, x, y); });
    for r in targets.iter() {
        for x in r.x0..r.x0 + r.w { mark(target, x, r.y0 - 1); mark(target, x, r.y0 + r.h); }
        for y in r.y0..r.y0 + r.h { mark(target, r.x0 - 1, y); mark(target, r.x0 + r.w, y); }
    }
    // wie free() in path_search (ohne Roehren-Sperre), je Kachel einmal bestimmt
    let mut free = |world: &mut dyn World, x: i32, y: i32| -> bool {
        if !on_map(world, z, x, y, 1) || x >= grid_w || y >= grid_h { return false; }
        let i = (y * grid_w + x) as usize;
        if known[i] == gen { return free_v[i]; }
        let c = cell(world, z, x, y);
        let f = (cell_buildable(world, c) || cell_tube(world, c)) && blocked[i] != gen;
        known[i] = gen; free_v[i] = f;
        f
    };
    const DX: [i32; 4] = [1, -1, 0, 0];
    const DY: [i32; 4] = [0, 0, 1, -1];
    // Startkacheln je Start in der Reihenfolge von path_search (zeilenweise um die Grundflaeche, nur freie, ohne Doppelte)
    let starts: Vec<Vec<(i32, i32)>> = froms.iter().map(|from| {
        let mut v: Vec<(i32, i32)> = Vec::new();
        for y in (from.y0 - 1)..=(from.y0 + from.h) { for x in (from.x0 - 1)..=(from.x0 + from.w) {
            if at_footprint(world, from, x, y) && free(world, x, y) && !v.contains(&(x, y)) { v.push((x, y)); }
        } }
        v
    }).collect();
    // Rueckwaerts-Breitensuche von allen freien Zielkacheln, bis jeder Start erreicht ist (dann die Ebene zu Ende) oder nichts mehr geht
    let mut q: Vec<(i32, i32)> = Vec::new();
    for r in targets.iter() {
        let mut seed = |x: i32, y: i32, q: &mut Vec<(i32, i32)>, world: &mut dyn World| {
            if x < 0 || y < 0 || x >= grid_w || y >= grid_h || !free(world, x, y) { return; }
            let i = (y * grid_w + x) as usize;
            if dist_s[i] == gen { return; }
            dist_s[i] = gen; dist[i] = 1; q.push((x, y));
        };
        for x in r.x0..r.x0 + r.w { seed(x, r.y0 - 1, &mut q, world); seed(x, r.y0 + r.h, &mut q, world); }
        for y in r.y0..r.y0 + r.h { seed(r.x0 - 1, y, &mut q, world); seed(r.x0 + r.w, y, &mut q, world); }
    }
    let d_of = |dist_s: &Vec<u32>, dist: &Vec<i32>, x: i32, y: i32| -> i32 { let i = (y * grid_w + x) as usize; if dist_s[i] == gen { dist[i] } else { 0 } };
    let mut open: Vec<usize> = (0..froms.len()).filter(|&k| !starts[k].is_empty()).collect();
    // Beim Wechsel auf Ebene du sind alle Kacheln mit D <= du vergeben: sind dann alle Starts erreicht, kennt jeder Start
    // seine Laenge L <= du, und alle Kacheln seiner kuerzesten Wege haben ihr D.
    let mut level = 0;
    let mut head = 0usize;
    while head < q.len() {
        let (x, y) = q[head];
        let du = dist[(y * grid_w + x) as usize];
        if du != level {
            level = du;
            open.retain(|&k| !starts[k].iter().any(|&(sx, sy)| d_of(dist_s, dist, sx, sy) > 0));
            if open.is_empty() { break; }
        }
        head += 1;
        for d in 0..4 {
            let (nx, ny) = (x + DX[d], y + DY[d]);
            if nx < 0 || ny < 0 || nx >= grid_w || ny >= grid_h { continue; }
            let j = (ny * grid_w + nx) as usize;
            if dist_s[j] == gen || !free(world, nx, ny) { continue; }
            dist_s[j] = gen; dist[j] = du + 1; q.push((nx, ny));
        }
    }
    // je Start: Vorwaertssuche nur ueber kuerzeste Wege
    let mut out: Vec<Vec<(i16, i16)>> = Vec::with_capacity(froms.len());
    let mut fq: Vec<(i32, i32)> = Vec::new();
    for (k, st) in starts.iter().enumerate() {
        let sg = gen + 1 + k as u32;
        let l = st.iter().map(|&(x, y)| d_of(dist_s, dist, x, y)).filter(|&d| d > 0).min();
        let Some(l) = l else { out.push(Vec::new()); continue; };
        fq.clear();
        for &(x, y) in st.iter() {
            if d_of(dist_s, dist, x, y) != l { continue; }
            let i = (y * grid_w + x) as usize; seen[i] = sg; before[i] = -1; fq.push((x, y));
        }
        let mut path: Vec<(i16, i16)> = Vec::new();
        let mut h = 0usize;
        while h < fq.len() {
            let (x, y) = fq[h]; h += 1;
            let du = d_of(dist_s, dist, x, y);
            if target[(y * grid_w + x) as usize] == gen {
                let (mut cx, mut cy) = (x, y);
                while (path.len() as i32) < MAX_PATH {
                    path.push((cx as i16, cy as i16));
                    let v = before[(cy * grid_w + cx) as usize];
                    if v < 0 { break; }
                    cx = v % grid_w; cy = v / grid_w;
                }
                break;
            }
            for d in 0..4 {
                let (nx, ny) = (x + DX[d], y + DY[d]);
                if nx < 0 || ny < 0 || nx >= grid_w || ny >= grid_h { continue; }
                let j = (ny * grid_w + nx) as usize;
                if seen[j] == sg || d_of(dist_s, dist, nx, ny) != du - 1 { continue; }
                seen[j] = sg; before[j] = y * grid_w + x; fq.push((nx, ny));
            }
        }
        out.push(path);
    }
    b.gen += need;
    out
    })
}

// Rust-Erweiterung: Roehrennetz wie der HiveManager (Flutfuellung 0x42EE90 ueber Roehren und eigene Gebaeudeflaechen,
// 4er-Nachbarschaft). Strom verteilt die Engine ohne Anschluss, Arbeiter und Wissenschaftler nur im Netz einer
// Kommandozentrale -- HasPower allein zeigt den Anschluss darum nicht.
/// Kacheln im Netz einer eigenen Kommandozentrale (Index y*B+x, B = Kartenbreite, grid_size).
pub fn net_tiles(world: &mut dyn World, z: &State) -> Vec<bool> {
    net_bases(world, z).into_iter().map(|k| k >= 0).collect()
}

/// Netz je Basis (op2-ki#10): fuer jede Kachel die Basis (Index in z.basen), an deren Kommandozentrale sie ueber Roehren und
/// Gebaeudeflaechen haengt, -1 = kein Netz. Die Kommandozentrale gehoert der naechsten Basis (zwecke::naechsteBasis); haengen
/// zwei Kommandozentralen an einem Netz, bekommt jede Kachel die naechste ueber das Netz (Breitensuche von allen zugleich).
/// Startbasis oben (aktiveBasis 0), wie bei der Arbeiter-Rangliste.
pub fn net_bases(world: &mut dyn World, z: &State) -> Vec<i8> {
    let (grid_w, grid_h) = grid_size(z);
    let n = (grid_w * grid_h).max(0) as usize;
    let mut building = vec![false; n];
    let mut net = vec![-1i8; n];
    let mut q: Vec<(i32, i32)> = Vec::new();
    for &typ in BUILDING.iter() {
        for u in world.PlayerBuildingEnum(z.player, typ) {
            if !world.IsLive(u) { continue; }
            let lo = world.Location(u);
            let (ex, ey) = (ed_x(world, z, lo), ed_y(world, z, lo));
            let r = rectangle_around(world, typ, ex, ey);
            let k = if typ == mapCommandCenter { super::super::purposes::next_base(z, ex, ey) as i8 } else { -1 };
            for y in r.y0..r.y0 + r.h { for x in r.x0..r.x0 + r.w {
                if x < 0 || y < 0 || x >= grid_w || y >= grid_h { continue; }
                let i = (y * grid_w + x) as usize;
                building[i] = true;
                if typ == mapCommandCenter && net[i] < 0 { net[i] = k; q.push((x, y)); }
            } }
        }
    }
    let mut j = 0;
    while j < q.len() {
        let (x, y) = q[j]; j += 1;
        let k = net[(y * grid_w + x) as usize];
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= grid_w || ny >= grid_h { continue; }
            let i = (ny * grid_w + nx) as usize;
            if net[i] >= 0 { continue; }
            if !building[i] { let c = cell(world, z, nx, ny); if !cell_tube(world, c) { continue; } }
            net[i] = k; q.push((nx, ny));
        }
    }
    net
}

/// Basis, an deren Netz eine Gebaeudeflaeche haengt (netzBasen), None = kein Netz
pub fn net_base_from(z: &State, net: &[i8], r: &Rectangle) -> Option<usize> {
    let (grid_w, grid_h) = grid_size(z);
    for y in r.y0..r.y0 + r.h { for x in r.x0..r.x0 + r.w {
        if x >= 0 && y >= 0 && x < grid_w && y < grid_h { let k = net[(y * grid_w + x) as usize]; if k >= 0 { return Some(k as usize); } }
    } }
    None
}

/// Roehrenkacheln von jeder Kachel bis ans Netz (0 = liegt am Netz an oder ist Roehre im Netz, -1 = nicht erreichbar).
/// Breitensuche ueber Kacheln, auf denen eine Roehre liegen kann (bebaubar oder Roehre, nicht unter Gebaeude/Plan),
/// Start an den Seiten der Gebaeude im Netz und auf den Roehren im Netz.
pub fn net_distance(world: &mut dyn World, z: &State, there: &[Rectangle], n_obstacles: i32) -> Vec<i32> {
    net_distance_in(world, z, there, n_obstacles, None)
}

/// netzAbstand, mit `fenster` nur in diesem Ausschnitt gerechnet (Bebauungsplan, op2-ki#47); ausserhalb -1. Das Ergebnis
/// bleibt in Kartengroesse (Index y * Breite + x).
pub fn net_distance_in(world: &mut dyn World, z: &State, there: &[Rectangle], n_obstacles: i32, win: Option<super::super::preplan::Window>) -> Vec<i32> {
    let net = net_tiles(world, z);
    let (grid_w, grid_h) = grid_size(z);
    let mut d = vec![-1i32; (grid_w * grid_h).max(0) as usize];
    let mut q: Vec<(i32, i32)> = Vec::new();
    let (wx0, wy0, wx1, wy1) = match win { Some(f) => (f.x0, f.y0, f.x0 + f.w, f.y0 + f.h), None => (0, 0, grid_w, grid_h) };
    let free = |world: &mut dyn World, x: i32, y: i32| -> bool {
        if x < wx0 || y < wy0 || x >= wx1 || y >= wy1 { return false; }
        if !on_map(world, z, x, y, 1) { return false; }
        let c = cell(world, z, x, y);
        (cell_buildable(world, c) || cell_tube(world, c)) && !occupied(world, there, n_obstacles, x, y)
    };
    for y in wy0..wy1 { for x in wx0..wx1 {
        let i = (y * grid_w + x) as usize;
        if !net[i] { continue; }
        let c = cell(world, z, x, y);
        if cell_tube(world, c) { if d[i] < 0 { d[i] = 0; q.push((x, y)); } continue; }
        // Gebaeudekachel im Netz: freie Nachbarn sind Anschlusskacheln (eine Roehre dort haengt am Netz)
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= grid_w || ny >= grid_h { continue; }
            let j = (ny * grid_w + nx) as usize;
            if net[j] || d[j] >= 0 || !free(world, nx, ny) { continue; }
            d[j] = 1; q.push((nx, ny));
        }
    }}
    let mut k = 0;
    while k < q.len() {
        let (x, y) = q[k]; k += 1;
        let i = (y * grid_w + x) as usize;
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= grid_w || ny >= grid_h { continue; }
            let j = (ny * grid_w + nx) as usize;
            if d[j] >= 0 || !free(world, nx, ny) { continue; }
            let c = cell(world, z, nx, ny);
            d[j] = d[i] + if cell_tube(world, c) { 0 } else { 1 };
            q.push((nx, ny));
        }
    }
    d
}

/// Liegt eine Gebaeudeflaeche im Netz (siehe netzKacheln)?
pub fn in_net(z: &State, net: &[bool], r: &Rectangle) -> bool {
    let (grid_w, grid_h) = grid_size(z);
    for y in r.y0..r.y0 + r.h { for x in r.x0..r.x0 + r.w {
        if x >= 0 && y >= 0 && x < grid_w && y < grid_h && net[(y * grid_w + x) as usize] { return true; }
    } }
    false
}

/// C++: void anschluss(Zustand& z, const Lage& l)  (op2_ki.hpp:3115)
/// Unverbundene Gebaeude und geplante Plaetze samt Hindernissen und Netzzielen (fuer die Wegsuche der Roehren)
pub(super) struct Lose { there: [Rectangle; 160], n_obstacles: i32, targets: [Rectangle; 64], n_targets: usize, lose: [Id; 8], lose_r: [Rectangle; 8], nl: usize, net: Option<Vec<bool>> }

/// C++: void anschluss(Zustand& z, const Lage& l). Roehren zu unverbundenen Gebaeuden. Rust 2026-11-18 aufgeteilt (Verhalten gleich).
pub fn connection(world: &mut dyn World, z: &mut State, l: &Situation) {
    let t = world.Tick();
    if t < z.next_connection || z.build_at == 0 { return; }
    z.next_connection = t + 200;
    let open = tubes_check(world, z, t);
    // einmal je Thread lesen (wie OP2KI_PROFIL/OP2KI_KAMERA), nicht je Schritt -- Bufke, GitHub fefi-byte/op2-ki#2
    thread_local! { static AT: bool = std::env::var("OP2KI_ROEHRE_DIAG").is_ok(); }
    if open != 0 && AT.with(|a| *a) && t % 4000 < 200 {
        let v: Vec<String> = (0..z.count_tubes.max(0) as usize).filter(|&i| z.tubes[i].state == 1).map(|i| { let r = z.tubes[i];
            let lo = engine(world, z, r.x1 as i32, r.y1 as i32); let n = world.LocationEnumerator(lo).len();
            format!("{},{} seit {} Einheiten {}", r.x1, r.y1, t - r.since, n) }).collect();
        notify(world, z, "diagnose", mapTube, z.bx, z.by, &format!("offene Roehren: {}", v.join("; ")));
    }
    if open != 0 {
        if rare(world, z, 19, 3000) {
            notify(world, z, "warte", mapEarthworker, z.bx, z.by, &format!("{} Roehrenkacheln aufgezeichnet, noch nicht gebaut (Erz {})", open, l.ore));
        }
        return;
    }
    let lo = lose_capture(world, z, l);
    // PAR bauReihe: nichts offen, nichts anzuschliessen -- Luft fuer die wartenden Mauern
    if lo.nl == 0 { super::super::wall::release(world, z); }
    if lo.nl == 0 || lo.n_targets == 0 { return; }
    let at_net = par(z.player).tube_at_net > 0.0;
    if at_net {
        let tiles = match &lo.net { Some(v) => v.clone(), None => net_tiles(world, z) }; NET_TARGET.with(|n| *n.borrow_mut() = Some(std::rc::Rc::new(tiles)));
        let d = dock_tiles(world, z); DOCKS.with(|x| *x.borrow_mut() = d);
    }
    for j in connection_row(world, z, &lo) {
        if at_net {
            let v: Vec<(i16, i16)> = (0..z.count_tubes.max(0) as usize).filter(|&i| z.tubes[i].state == 1).map(|i| (z.tubes[i].x1, z.tubes[i].y1)).collect();
            OPEN_TARGET.with(|o| *o.borrow_mut() = v);
        }
        connect(world, z, l, t, &lo, j);
    }
    if at_net { NET_TARGET.with(|n| *n.borrow_mut() = None); OPEN_TARGET.with(|o| o.borrow_mut().clear()); DOCKS.with(|x| x.borrow_mut().clear()); }
    // Erledigte Eintraege vorn entfernen, damit die Liste nicht voll laeuft
    let mut k = 0usize;
    for i in 0..z.count_tubes as usize { if z.tubes[i].state != 2 { z.tubes[k] = z.tubes[i]; k += 1; } }
    z.count_tubes = k as i32;
}

/// Laufende Roehrenauftraege: fertig, sobald die Kachel eine Roehre ist. Gebaut wird nur ueber die BuildingGroup (RecordTube):
/// der fruehere Rueckfall -- DoBuildWall mit einem 1x1-Rechteck direkt an den Earthworker -- pfluegte im Original die ganze
/// Spalte bis zum Kartenrand, und dort hing die Wegsuche des Spiels ~143 s (Harness on4_03 Seed 1, Nutzer 2026-11-20: entfernt)
pub(super) fn tubes_check(world: &mut dyn World, z: &mut State, t: i32) -> i32 {
    // Missionsmodus: im Original blieben ganze Gruppen aufgezeichneter Roehren ueber 100 000 Ticks liegen (die Earthworker standen
    // daneben); weil anschluss auf offene Roehren wartet, blieben dahinter alle neuen Gebaeude ohne Personal (cm03, Bau-Stillstand
    // ab ~200 000). Nach 12 000 Ticks freigeben: anschluss plant sie neu und zeichnet sie erneut auf.
    if super::super::mode::behavior_of(z).tubes_care {
        let mut path = 0;
        for i in 0..z.count_tubes.max(0) as usize {
            if z.tubes[i].state == 1 && t - z.tubes[i].since > 12000 {
                let c = cell(world, z, z.tubes[i].x1 as i32, z.tubes[i].y1 as i32);
                if !cell_tube(world, c) { z.tubes[i].state = 2; path += 1; }
            }
        }
        if path > 0 { notify(world, z, "warte", mapEarthworker, z.bx, z.by, &format!("{} Roehrenkacheln seit ueber 12000 Ticks offen -- neu geplant", path)); }
    }
    let mut open = 0;
    for i in 0..z.count_tubes as usize {
        let mut r = z.tubes[i];
        'b: {
            if r.state != 1 { break 'b; }
            let c = cell(world, z, r.x1 as i32, r.y1 as i32);
            if cell_tube(world, c) {
                r.state = 2;
                notify(world, z, "fertig", mapEarthworker, r.x1 as i32, r.y1 as i32,
                      &format!("Roehre gebaut (BuildingGroup, nach {} Ticks)", t - r.since));
                break 'b;
            }
            open += 1;
        }
        z.tubes[i] = r;
    }
    open
}

/// Unverbundene fertige Gebaeude (hoechstens 8) und, im neuen Modell, geplante Plaetze ohne Anschluss
pub(super) fn lose_capture(world: &mut dyn World, z: &mut State, l: &Situation) -> Lose {
    let mut there = [Rectangle::default(); 160];
    let n_obstacles = obstacles(world, z, &mut there, 160);
    let mut targets = [Rectangle::default(); 64];
    let mut n_targets = 0usize;
    let mut lose = [0 as Id; 8];
    let mut lose_r = [Rectangle::default(); 8];
    let mut nl = 0usize;
    // Anschluss aus dem Roehrennetz statt aus HasPower (ein Gebaeude ohne Roehre hat trotzdem Strom).
    let net = Some(net_tiles(world, z));
    let mut towers: Vec<(Id, Rectangle)> = Vec::new();
    for &typ in BUILDING.iter() {
        for u in world.PlayerBuildingEnum(z.player, typ) {
            let lo = world.Location(u);
            let (ex, ey) = (ed_x(world, z, lo), ed_y(world, z, lo));
            let r = rectangle_around(world, typ, ex, ey);
            // Rust (PAR turmRoehre): Wachtuerme haben keinen Stutzen, brauchen aber die Roehre zur Kommandozentrale (ohne sie
            // weniger Schaden, siehe turmNetz) -- jeder unverbundene fertige Turm wird wie ein loses Gebaeude angeschlossen.
            if typ == mapGuardPost {
                if world.GetCurAction(u) != moDone || world.IsBusy(u) || tower_connected(world, u) { continue; }
                // Bau-Reihenfolge: Tuerme erst, wenn kein Gebaeude mit Personal mehr auf seinen Anschluss wartet (unten)
                if towers.len() < 8 { towers.push((u, r)); }
                continue;
            }
            let connected = match &net { Some(n) => in_net(z, n, &r), None => connected(world, u) };
            if typ == mapCommandCenter || (has_trim(world, typ) && connected) { if n_targets < 64 { targets[n_targets] = r; n_targets += 1; } continue; }
            if !has_trim(world, typ) || nl >= 8 { continue; }
            // Nur fertige, ruhige Gebaeude: im Bau stehen sie auf Aktion 6, beschaeftigt und ohne Strom -- KEIN fehlender Anschluss.
            // Rust 2026-11-30 (op2-ki#1): mit dem Roehrennetz ist der Anschluss auch im Bau sichtbar; ein Gebaeude im Bau ohne
            // Netz wird schon jetzt angeschlossen, sonst wartet es nach dem Aufbau ohne Personal (ml2_01: AdvancedLab 5000 Ticks).
            if (world.GetCurAction(u) != moDone || world.IsBusy(u)) && (net.is_none() || par(z.player).tower_piece_off >= 0.5) { continue; }
            lose[nl] = u; lose_r[nl] = r; nl += 1;
        }
    }
    // Neues Modell: auch geplante Plaetze ohne Anschluss (platzFern) -- die Roehre wird gleich mit dem Platz aufgezeichnet,
    // nicht erst, wenn das Gebaeude fertig ist (sonst steht es nach dem Aufbau noch tausende Ticks ohne Personal).
    if let Some(n) = &net {
        for i in 0..z.count_sites as usize {
            if nl >= 8 { break; }
            let q = z.sites[i];
            if q.state != P_TRIP && q.state != P_BUILDS { continue; }
            let typ = q.typ as i32;
            if !has_trim(world, typ) || typ == mapCommandCenter { continue; }
            let g = footprint(world, typ);
            let r = Rectangle { x0: q.x0 as i32, y0: q.y0 as i32, w: g.w, h: g.h, trim: true };
            if in_net(z, n, &r) { continue; }
            // liegt schon ein Netzgebaeude daneben (Stutzen an Stutzen), schliesst es sich beim Bau selbst an
            let mut neighbor = false;
            for y in (r.y0 - 1)..=(r.y0 + r.h) { for x in (r.x0 - 1)..=(r.x0 + r.w) {
                if at_footprint(world, &r, x, y) && x >= 0 && y >= 0 && x < grid_size(z).0 && y < grid_size(z).1
                    && n[(y * grid_size(z).0 + x) as usize] { neighbor = true; }
            } }
            if neighbor { continue; }
            lose[nl] = 0; lose_r[nl] = r; nl += 1;
        }
    }
    if nl == 0 && par(z.player).tower_piece_off >= 0.5 {
        for (u, r) in towers { if nl >= 8 { break; } lose[nl] = u; lose_r[nl] = r; nl += 1; }
    } else if nl == 0 {
        // Rust 2026-11-30 (op2-ki#1): je Runde nur der Turm mit dem kuerzesten Weg (ein Stueck, siehe TURM_STUECK), damit ein
        // neues Gebaeude hoechstens ein Stueck lang wartet
        let mut best: Option<(i32, Id, Rectangle)> = None;
        for (u, r) in towers {
            let mut wx = [0i16; MAX_PATH as usize];
            let mut wy = [0i16; MAX_PATH as usize];
            let n = path_search(world, z, &r, &targets, n_targets as i32, &there, n_obstacles, &mut wx, &mut wy, false);
            let n = if n > 0 { n } else { i32::MAX };
            if best.as_ref().is_none_or(|b| n < b.0) { best = Some((n, u, r)); }
        }
        if let Some((_, u, r)) = best { lose[nl] = u; lose_r[nl] = r; nl += 1; }
    }
    Lose { there, n_obstacles, targets, n_targets, lose, lose_r, nl, net }
}

/// Alle unverbundenen in einer Runde; neues Modell: kuerzeste Anschluesse zuerst (die BuildingGroup legt die Kacheln in
/// Aufzeichnungsreihenfolge, ein langer Weg haelt sonst alle kurzen auf)
pub(super) fn connection_row(world: &mut dyn World, z: &mut State, lo: &Lose) -> Vec<usize> {
    let Lose { there, n_obstacles, targets, n_targets, lose_r, nl, net, .. } = lo;
    let (n_obstacles, n_targets, nl) = (*n_obstacles, *n_targets, *nl);
    let mut row: Vec<usize> = (0..nl).collect();
    if net.is_some() {
        let mut length = [0i32; 8];
        for j in 0..nl {
            let mut wx = [0i16; MAX_PATH as usize];
            let mut wy = [0i16; MAX_PATH as usize];
            let n = path_search(world, z, &lose_r[j], targets, n_targets as i32, there, n_obstacles, &mut wx, &mut wy, false);
            length[j] = if n > 0 { n } else { i32::MAX };
        }
        row.sort_by_key(|&j| length[j]);
    }
    row
}

/// Einen Anschluss suchen und die Roehrenkacheln aufzeichnen
pub(super) fn connect(world: &mut dyn World, z: &mut State, l: &Situation, t: i32, lo: &Lose, j: usize) {
    let Lose { there, n_obstacles, targets, n_targets, lose, lose_r, .. } = lo;
    let (n_obstacles, n_targets) = (*n_obstacles, *n_targets);
    let mut wx = [0i16; MAX_PATH as usize];
    let mut wy = [0i16; MAX_PATH as usize];
    let mut n = path_search(world, z, &lose_r[j], targets, n_targets as i32, there, n_obstacles, &mut wx, &mut wy, false);
    // Liegt der Weg schon ganz auf Roehrenkacheln und das Gebaeude hat trotzdem keinen Strom, einen
    // zweiten Weg ueber freie Kacheln suchen (Rueckfall, falls eine Roehre selbst nicht am Netz haengt).
    let mut all_tube = n > 0;
    let mut i = 0;
    while i < n && all_tube {
        let c = cell(world, z, wx[i as usize] as i32, wy[i as usize] as i32);
        if !cell_tube(world, c) { all_tube = false; }
        i += 1;
    }
    if all_tube && par(z.player).tube_at_net > 0.0 {
        // PAR roehreAnNetz: liegt der Weg schon ganz auf Roehren, keinen zweiten Strang daneben ziehen (das ergab die doppelten
        // Roehren, vor allem zu Tuermen, deren Anschlusspruefung anders zaehlt als das Netz)
        return;
    }
    if all_tube {
        let n2 = path_search(world, z, &lose_r[j], targets, n_targets as i32, there, n_obstacles, &mut wx, &mut wy, true);
        if n2 > 0 { n = n2; } else { n = 0; }
    }
    let typ = if lose[j] != 0 { world.GetType(lose[j]) } else { mapTube };
    // geplanter Platz am Stutzen eines Netzgebaeudes: die eine Luecke fuellt der Stutzen beim Bau selbst
    if lose[j] == 0 && n <= 1 { return; }
    if n == 0 {
        if rare(world, z, 20, 3000) { notify(world, z, "fehler", typ, lose_r[j].x0, lose_r[j].y0, "nicht angeschlossen, kein freier Weg fuer eine Roehre"); }
        return;
    }
    let mut new = 0;
    // Turmroehren stueckweise (Rust 2026-11-30, Issue op2-ki#1): die BuildingGroup baut Roehren in Aufzeichnungsreihenfolge, und
    // anschluss plant erst neu, wenn alle offenen Kacheln stehen. Ein langer Strang zu einem fernen Turm (ml2_01: zwei
    // vorgegebene Wachtuerme, 86 Kacheln ab Tick 3) hielt so ueber 15 000 Ticks jedes neue Gebaeude ohne Anschluss -- das
    // AdvancedLab blieb ohne Personal, Lynx wurde nie erforscht. Ein Turm bringt angeschlossen nur etwas mehr Schaden, ein
    // Gebaeude ohne Anschluss gar nichts: deshalb je Runde nur ein kurzes Stueck vom Netz aus; danach kommen wartende
    // Gebaeude zuerst (loseErfassen nimmt Tuerme nur, wenn keines wartet), dann das naechste Stueck.
    let tower = lose[j] != 0 && typ == mapGuardPost && par(z.player).tower_piece_off < 0.5;
    let mut capped = false;
    for i in 0..n as usize {
        if tower && new >= TOWER_PIECE { capped = true; break; }
        let c = cell(world, z, wx[i] as i32, wy[i] as i32);
        if cell_tube(world, c) { continue; }
        let mut already = false;
        for k in 0..z.count_tubes as usize {
            if z.tubes[k].state == 1 && z.tubes[k].x1 == wx[i] && z.tubes[k].y1 == wy[i] { already = true; }
        }
        if already { continue; }
        let place = engine(world, z, wx[i] as i32, wy[i] as i32);
        world.RecordTube(z.build, place);
        if (z.count_tubes as usize) < MAX_TUBES {
            let idx = z.count_tubes as usize;
            z.count_tubes += 1;
            let r = &mut z.tubes[idx];
            r.x1 = wx[i]; r.x2 = wx[i]; r.y1 = wy[i]; r.y2 = wy[i]; r.state = 1; r.attempts = 0; r.since = t;
        }
        new += 1;
    }
    let nn = (n - 1) as usize;
    if new == 0 {
        // Weg liegt schon ganz auf Roehren und das Gebaeude hat trotzdem keinen Strom -- die Roehre haengt selbst nicht am Netz.
        if rare(world, z, 21, 4000) {
            notify(world, z, "warte", typ, lose_r[j].x0, lose_r[j].y0,
                  &format!("ohne Strom, obwohl der Weg {},{} -> {},{} schon Roehre ist", wx[0], wy[0], wx[nn], wy[nn]));
        }
        return;
    }
    notify(world, z, "roehre", typ, lose_r[j].x0, lose_r[j].y0,
          &format!("nicht angeschlossen (kein Strom bei {} frei) -- {} Roehrenkacheln aufgezeichnet{}, Weg {},{} -> {},{}",
                   l.power_free, new, if capped { " (Turm: erstes Stueck)" } else { "" }, wx[0], wy[0], wx[nn], wy[nn]));
}
