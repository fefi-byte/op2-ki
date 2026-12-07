//! Erweiterung der Rust-Fassung (nicht in der C++-KI), zuschaltbar mit PAR.vorplan (nur mit kampfModell): Bebauungsplan.
//! Bisher sucht die KI den Platz erst, wenn sie ein Gebaeude bauen will -- kleine Gebaeude belegen dann die Flaechen, die
//! spaeter Fahrzeugfabrik oder Grosslabor fehlen (mp2_08: Eden an der Kartenecke ohne Fabrikplatz). Der Plan rechnet den
//! Bedarf fuer den Horizont voraus (Bevoelkerung -> Wohnraum, Nahrung; Strom der geplanten Gebaeude; Fabriken, Labore,
//! Dienste), legt die Plaetze vorab fest (grosse zuerst, nah, kurze Roehre, dicht gepackt, alle Gebaeude bleiben
//! erreichbar) und haelt sie fuer ihren Typ frei. platzWaehlen nimmt zuerst einen Platz aus dem Plan.
//! Building plan: forecast demand over the horizon, reserve plots up front (large first), keep them for their type.
use std::cell::RefCell;

use super::*;

fn ix(t: i32) -> usize { t as usize }
fn snp(s: String, n: usize) -> String { s.chars().take(n).collect() }

/// Ein reservierter Platz (Editor-Kacheln, Grundflaeche oben links).
#[derive(Clone, Copy, Debug, Default)]
pub struct PlanSite { pub typ: i32, pub x0: i32, pub y0: i32, pub w: i32, pub h: i32 }

#[derive(Clone, Debug, Default)]
pub struct Plan { pub sites: Vec<PlanSite>, pub next: i32, pub notified: i32 }

thread_local! {
    /// je Spieler und Basis (Basis = z.aktiveBasis)
    pub static PLAN: RefCell<[[Plan; MAX_BASES]; 8]> = RefCell::new(Default::default());
    /// Platzsuche ohne Reservierungen (Rueckfall, wenn sonst kein Platz frei ist)
    static PAUSE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
pub fn paused() -> bool { PAUSE.with(|a| a.get()) }
pub fn pause(an: bool) { PAUSE.with(|a| a.set(an)); }
pub fn reset_preplan() { PLAN.with(|p| *p.borrow_mut() = Default::default()); PAUSE.with(|a| a.set(false)); }

pub fn an(z: &State) -> bool { par(z.player).preplan >= 0.5 }

/// Die reservierten Plaetze eines Spielers (fuer hindernisse()).
pub fn reserved(z: &State) -> Vec<PlanSite> {
    if !an(z) || paused() { return Vec::new(); }
    PLAN.with(|p| p.borrow()[(z.player & 7) as usize][base_num(z)].sites.clone())
}

/// Bedarf im Horizont: (Typ, Anzahl zusaetzlich). Grosse Gebaeude zuerst (sie sind am schwersten unterzubringen).
fn demand(world: &mut dyn World, z: &State, l: &Situation) -> Vec<(i32, i32)> {
    let sp = z.player;
    let p = par(sp);
    let has = |l: &Situation, t: i32| l.bld[ix(t)] + l.in_build[ix(t)];
    let mut b: Vec<(i32, i32)> = Vec::new();
    // Fabriken und Labore: was die Partie sicher braucht
    let vf = has(l, mapVehicleFactory);
    if vf < 2 { b.push((mapVehicleFactory, 2 - vf)); }
    if has(l, mapAdvancedLab) < 1 { b.push((mapAdvancedLab, 1)); }
    let common_smelters = has(l, mapCommonOreSmelter);
    let common_mines = l.bld[ix(mapCommonOreMine)];
    let smelters = ((common_mines.max(1) as f64) * p.smelters_per_mine).ceil() as i32;
    if common_smelters < smelters.min(3) { b.push((mapCommonOreSmelter, smelters.min(3) - common_smelters)); }
    if has(l, mapStandardLab) < 1 { b.push((mapStandardLab, 1)); }
    if vf > 0 && has(l, mapGarage) < 1 { b.push((mapGarage, 1)); }
    // Bevoelkerung im Horizont -> Wohnraum und Nahrung
    let people = l.people.max(1);
    let target = (people as f64 * (1.0 + p.preplan_growth)).ceil() as i32;
    let living_type = super::planning::living_typ(world, z, l);
    let cap = world.GetProductionCapacity(living_type, sp).max(1);
    let living = l.living_space + l.in_build[ix(mapResidence)] * world.GetProductionCapacity(mapResidence, sp);
    if target > living { b.push((living_type, (target - living + cap - 1) / cap)); }
    let agri = has(l, mapAgridome);
    let agri_target = if l.bld[ix(mapAgridome)] > 0 { ((l.bld[ix(mapAgridome)] as f64) * target as f64 / people as f64).ceil() as i32 } else { 1 };
    let agri_target = if l.food_net < 0 { agri_target.max(agri + 1) } else { agri_target };
    if agri_target > agri { b.push((mapAgridome, agri_target - agri)); }
    // Dienste der Kolonie (je eines)
    for t in [mapNursery, mapUniversity, mapMedicalCenter, mapDIRT] {
        if has(l, t) < 1 && world.GetOreCost(t, sp) > 0 { b.push((t, 1)); }
    }
    // Strom fuer alles Geplante
    let mut power = 0;
    for &(t, n) in b.iter() { power += world.GetPowerRequired(t, sp).max(0) * n; }
    let tk = world.GetProductionCapacity(mapTokamak, sp).max(1);
    let missing = power - l.power_free;
    if missing > 0 { b.push((mapTokamak, (missing + tk - 1) / tk)); }
    // Groesste Grundflaeche zuerst
    b.sort_by_key(|&(t, _)| { let g = footprint(world, t); -(g.w * g.h) });
    b
}

/// Erreichbarkeit: von der Basismitte ueber befahrbare Kacheln ausserhalb aller Grundflaechen -- erreicht die Suche eine
/// Seitenkachel jedes Gebaeudes und Platzes? (Docks von Fabrik und Schmelze, Zufahrt fuer ConVecs.)
/// `gelaende`: befahrbare Kacheln auf der Karte (`gelaendeBefahrbar`), einmal je Plan gerechnet -- die Suche fragt je Kachel
/// nur noch dieses Raster und ein Raster der Grundflaechen statt jedes Mal die Welt und alle Rechtecke (gleiches Ergebnis;
/// auf 512x512 mit grosser Basis 150 ms -> wenige ms je Plan, op2-ki#34).
fn all_reachable(world: &mut dyn World, z: &State, terrain: &[bool], win: Window, there: &[Rectangle], n_obstacles: i32, start_at: usize) -> bool {
    // Nur im Fenster um die Basis (op2-ki#47): Raster in Fenstergroesse, Index (y - win.y0) * win.w + (x - win.x0)
    let n = (win.w * win.h).max(0) as usize;
    let mut to = vec![false; n];
    // Grundflaechen als Raster (wie bau::belegt: jede Kachel in einem der ersten nh Rechtecke)
    let mut occupied = vec![false; n];
    for r in there.iter().take(n_obstacles.max(0) as usize) {
        for y in r.y0.max(win.y0)..(r.y0 + r.h).min(win.y0 + win.h) { for x in r.x0.max(win.x0)..(r.x0 + r.w).min(win.x0 + win.w) { occupied[win.ix(x, y)] = true; } }
    }
    let free = |_: &mut dyn World, x: i32, y: i32| -> bool {
        if !win.inside(x, y) { return false; }
        let i = win.ix(x, y);
        terrain[i] && !occupied[i]
    };
    // Start: freie Kacheln rings um die Kommandozentrale (die Mitte selbst ist Gebaeude)
    let mut q: Vec<(i32, i32)> = Vec::new();
    for dy in -4..=4 { for dx in -4..=4 {
        let (x, y) = (z.bx + dx, z.by + dy);
        if free(world, x, y) && !to[win.ix(x, y)] { to[win.ix(x, y)] = true; q.push((x, y)); }
    } }
    let mut k = 0;
    while k < q.len() {
        let (x, y) = q[k]; k += 1;
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (nx, ny) = (x + dx, y + dy);
            if !win.inside(nx, ny) { continue; }
            let i = win.ix(nx, ny);
            if to[i] || !free(world, nx, ny) { continue; }
            to[i] = true; q.push((nx, ny));
        }
    }
    for j in start_at..n_obstacles as usize {
        let r = &there[j];
        if r.w * r.h <= 1 { continue; } // Tuerme, Lager-Stellplaetze u.ae.
        let mut ok = false;
        for y in (r.y0 - 1)..=(r.y0 + r.h) { for x in (r.x0 - 1)..=(r.x0 + r.w) {
            if !ok && win.inside(x, y) && super::build::at_footprint(world, r, x, y) && to[win.ix(x, y)] { ok = true; }
        } }
        if !ok { return false; }
    }
    true
}

/// Befahrbare Kacheln im Suchfeld von alleErreichbar (Fenster um die Basis, Zeilen zu win.w): auf der Karte (Rand 1) und
/// befahrbar. Aendert sich waehrend eines Plans nicht (der Plan gibt keine Befehle).
fn terrain_passable(world: &mut dyn World, z: &State, win: Window) -> Vec<bool> {
    let mut g = vec![false; (win.w * win.h).max(0) as usize];
    for y in win.y0..win.y0 + win.h { for x in win.x0..win.x0 + win.w {
        if !on_map(world, z, x, y, 1) { continue; }
        let c = cell(world, z, x, y);
        g[win.ix(x, y)] = cell_passable(world, c);
    } }
    g
}

/// Rechenfenster des Bebauungsplans (op2-ki#47): Erreichbarkeit, Roehrenabstand und Gelaende nur in einem Quadrat um die
/// Basismitte statt auf der ganzen Karte. Die Plaetze liegen hoechstens vorplanRadius von der Mitte; das Fenster laesst
/// FENSTER_RAND Kacheln mehr fuer Umwege der Zufahrten und Roehren. Auf 1024x512 rechnete jede Pruefung die ganze Karte
/// (Spitzen bis 150 ms je KI), auf 128x128 aendert sich fast nichts.
#[derive(Clone, Copy, Debug)]
pub struct Window { pub x0: i32, pub y0: i32, pub w: i32, pub h: i32 }
impl Window {
    pub fn around(z: &State, half: i32) -> Window {
        let (grid_w, grid_h) = grid_size(z);
        let (x0, y0) = ((z.bx - half).max(0), (z.by - half).max(0));
        let (x1, y1) = ((z.bx + half + 1).min(grid_w), (z.by + half + 1).min(grid_h));
        Window { x0, y0, w: (x1 - x0).max(0), h: (y1 - y0).max(0) }
    }
    #[inline] pub fn inside(&self, x: i32, y: i32) -> bool { x >= self.x0 && y >= self.y0 && x < self.x0 + self.w && y < self.y0 + self.h }
    #[inline] fn ix(&self, x: i32, y: i32) -> usize { ((y - self.y0) * self.w + (x - self.x0)) as usize }
}
pub const WINDOW_MARGIN: i32 = 32;

/// Dichte: belegte Kacheln im Ring zwei Kacheln um die Grundflaeche (hinter der freien Randkachel) -- je mehr, desto
/// weniger Restflaeche bleibt ungenutzt.
fn density(world: &mut dyn World, there: &[Rectangle], n_obstacles: i32, x0: i32, y0: i32, w: i32, h: i32) -> i32 {
    let mut n = 0;
    for y in (y0 - 2)..=(y0 + h + 1) { for x in (x0 - 2)..=(x0 + w + 1) {
        let ring = x == x0 - 2 || x == x0 + w + 1 || y == y0 - 2 || y == y0 + h + 1;
        if ring && super::build::occupied(world, there, n_obstacles, x, y) { n += 1; }
    } }
    n
}

/// Plan neu aufstellen (alle 2000 Ticks; der Plan ist billig, nichts ist gebaut).
/// Bebauungsplan (alle 2000 Ticks): fuer jeden Bedarf den besten Platz, der alle Zufahrten offen laesst (kurze Roehre,
/// nah an der Mitte, dicht, Explosionsabstand). Rust 2026-11-18 aufgeteilt (Verhalten gleich).
pub fn plan(world: &mut dyn World, z: &mut State, l: &Situation) {
    if !an(z) { return; }
    let sp = (z.player & 7) as usize;
    let b = base_num(z);
    let t = world.Tick();
    if t < PLAN.with(|p| p.borrow()[sp][b].next) { return; }
    PLAN.with(|p| { let mut p = p.borrow_mut(); p[sp][b].next = t + 2000; p[sp][b].sites.clear(); });
    let pp = par(z.player);
    let r = pp.preplan_radius as i32;
    let tile = pp.tube_tile;
    let density_w = pp.preplan_dense;
    let mut there = [Rectangle::default(); 160];
    hint(world, z, "ki::vorplan/hindernisse");
    let mut n_obstacles = obstacles(world, z, &mut there, 150);    // ohne Plan (gerade geleert)
    let win = Window::around(z, r + WINDOW_MARGIN);
    // Kacheln im Fenster nur einmal je Plan ueber die Bruecke lesen (op2-ki#57, Idee bufke PR #6)
    let _cells = cell_cache_begin(z, win.x0, win.y0, win.w, win.h);
    hint(world, z, "ki::vorplan/netzAbstand");
    let dist = super::build::net_distance_in(world, z, &there, n_obstacles, Some(win));
    // Ist schon heute ein Gebaeude zugebaut, pruefen die neuen Plaetze nur sich und die anderen neuen.
    hint(world, z, "ki::vorplan/erreichbar");
    let terrain = terrain_passable(world, z, win);
    let start_at = if all_reachable(world, z, &terrain, win, &there, n_obstacles, 0) { 0 } else { n_obstacles as usize };
    let bb = grid_size(z).0;
    hint(world, z, "ki::vorplan/ziele");
    let targets = net_targets(world, z);
    let mut new: Vec<PlanSite> = Vec::new();
    let mut missing: Vec<i32> = Vec::new();
    let mut checks = 0;   // Erreichbarkeits-Pruefungen dieses Plans (Obergrenze PLAN_CHECKS)
    for (typ, count) in demand(world, z, l) {
        let g = footprint(world, typ);
        for _ in 0..count {
            if n_obstacles as usize >= there.len() { break; }
            // Obergrenze (op2-ki#47): passt fast nichts mehr (z. B. Basis ohne Kommandozentrale), pruefte der Plan je Bedarf
            // 12 Kandidaten -- im Original bis 48 ms. Der Rest gilt fuer diesen Plan als "kein Platz".
            if checks >= PLAN_CHECKS { missing.push(typ); break; }
            // Kandidaten nach Wertung, der beste, der alle Zufahrten offen laesst
            hint(world, z, "ki::vorplan/kandidaten");
            let mut cand = candidates(world, z, typ, g, r, bb, &dist, &there, n_obstacles, &new);
            hint(world, z, "ki::vorplan/roehreGenau");
            if has_trim(world, typ) && typ != mapCommandCenter && !targets.is_empty() { cand = tube_exact(world, z, typ, g, cand, &targets, &there, n_obstacles); }
            hint(world, z, "ki::vorplan/erreichbar");
            let mut set = false;
            for &(_, x0, y0) in cand.iter().take(12) {
                if checks >= PLAN_CHECKS { break; }
                checks += 1;
                there[n_obstacles as usize] = Rectangle { x0, y0, w: g.w, h: g.h, trim: false };
                if all_reachable(world, z, &terrain, win, &there, n_obstacles + 1, start_at) {
                    n_obstacles += 1;
                    new.push(PlanSite { typ, x0, y0, w: g.w, h: g.h });
                    set = true;
                    break;
                }
            }
            if !set { missing.push(typ); break; }
        }
    }
    hint(world, z, "ki::vorplan/melden");
    plan_notify(world, z, sp, t, &new, &missing);
    PLAN.with(|p| p.borrow_mut()[sp][b].sites = new);
}

/// Hoechstens so viele Erreichbarkeits-Pruefungen je Plan (op2-ki#47): gemessen 4-16 in 1800 Plaenen (6 KIs, 128x128 und
/// 256x256, 200 000 Ticks); nur ein Plan, in dem fast nichts mehr passt, erreicht die Grenze.
const PLAN_CHECKS: i32 = 40;

/// Ziele der Roehre: Netzgebaeude (wie anschluss())
fn net_targets(world: &mut dyn World, z: &mut State) -> Vec<Rectangle> {
    let net = super::build::net_tiles(world, z);
    let mut targets: Vec<Rectangle> = Vec::new();
    for &ty in BUILDING.iter() {
        if !has_trim(world, ty) { continue; }
        for u in world.PlayerBuildingEnum(z.player, ty) {
            let lo = world.Location(u);
            let (ex, ey) = (ed_x(world, z, lo), ed_y(world, z, lo));
            let r = rectangle_around(world, ty, ex, ey);
            if ty == mapCommandCenter || super::build::in_net(z, &net, &r) { if targets.len() < 64 { targets.push(r); } }
        }
    }
    targets
}

/// Freie Plaetze im Radius r nach Wertung: Abstand zur Mitte + geschaetzte Roehre - Dichte + Explosionsabstand
#[allow(clippy::too_many_arguments)]
fn candidates(world: &mut dyn World, z: &mut State, typ: i32, g: Size, r: i32, bb: i32, dist: &[i32], there: &[Rectangle], n_obstacles: i32, new: &[PlanSite]) -> Vec<(i32, i32, i32)> {
    let pp = par(z.player);
    let (tile, density_w) = (pp.tube_tile, pp.preplan_dense);
    let mut cand: Vec<(i32, i32, i32)> = Vec::new();
    let expl_rr = explosions_rectangles(world, z, typ);   // einmal statt je Ort (op2-ki#34)
    for dy in -r..=r { for dx in -r..=r {
        let d2 = dx * dx + dy * dy;
        if d2 > r * r { continue; }
        let (x0, y0) = (z.bx + dx - g.w / 2, z.by + dy - g.h / 2);
        let mut cause: &'static str = "";
        // Objekte (InRectEnumerator, auf grossen Karten teuer) erst unten fuer die besten
        if !site_free_without_objects(world, z, x0, y0, g.w, g.h, there, n_obstacles, &mut cause) { continue; }
        // Roehre: kuerzester Anschluss ueber eine Seitenkachel (am Stutzen eines Netzgebaeudes: 1)
        let mut tube = 0;
        if has_trim(world, typ) && typ != mapCommandCenter {
            let rr = Rectangle { x0, y0, w: g.w, h: g.h, trim: true };
            let mut m = i32::MAX;
            for y in (y0 - 1)..=(y0 + g.h) { for x in (x0 - 1)..=(x0 + g.w) {
                if x < 0 || y < 0 || x >= bb || (y * bb + x) as usize >= dist.len() { continue; }
                if !super::build::at_footprint(world, &rr, x, y) { continue; }
                let v = dist[(y * bb + x) as usize];
                if v >= 0 && v < m { m = v; }
            } }
            if m == i32::MAX { continue; }
            tube = m;
        }
        let mut w = d2 + (tube as f64 * tile) as i32 - (density(world, there, n_obstacles, x0, y0, g.w, g.h) as f64 * density_w) as i32;
        w += explosions_penalty_off(&expl_rr, x0, y0, g.w, g.h);
        // geplante Tokamaks / Grosslabore untereinander: auch 3 Felder Luft
        let expl = |t: i32| t == mapTokamak || t == mapAdvancedLab;
        for q in new.iter() {
            if !expl(typ) && !expl(q.typ) { continue; }
            let lx = (q.x0 - (x0 + g.w)).max(x0 - (q.x0 + q.w)).max(0);
            let ly = (q.y0 - (y0 + g.h)).max(y0 - (q.y0 + q.h)).max(0);
            let lu = lx.max(ly);
            if lu < 3 { w += (3 - lu) * 300; }
        }
        cand.push((w, x0, y0));
    } }
    cand.sort_unstable();
    // Verwendet werden nur die ersten KANDIDATEN_GENUTZT (roehreGenau die besten 16, sonst die besten 12): die Objektpruefung
    // von platzFrei der Reihe nach, bis so viele bestanden haben -- dieselben Plaetze in derselben Reihenfolge wie mit der
    // vollen Pruefung aller Kandidaten (die Wertung haengt nicht von ihr ab), aber ohne Hunderte Enumerator-Aufrufe (op2-ki#34)
    let mut cause: &'static str = "";
    let mut free: Vec<(i32, i32, i32)> = Vec::new();
    for k in cand {
        if free.len() >= CANDIDATES_USED { break; }
        if objects_free(world, z, k.1, k.2, g.w, g.h, &mut cause) { free.push(k); }
    }
    free
}

/// So viele Kandidaten nutzt planen() hoechstens (roehreGenau: 16, die Platzwahl danach: 12)
const CANDIDATES_USED: usize = 16;

/// Echte Roehre (Wegsuche wie anschluss(), neue Kacheln) fuer die besten 16 Kandidaten statt der Schaetzung
#[allow(clippy::too_many_arguments)]
fn tube_exact(world: &mut dyn World, z: &mut State, typ: i32, g: Size, mut cand: Vec<(i32, i32, i32)>, targets: &[Rectangle], there: &[Rectangle], n_obstacles: i32) -> Vec<(i32, i32, i32)> {
    let pp = par(z.player);
    let (tile, density_w) = (pp.tube_tile, pp.preplan_dense);
    let mut exact: Vec<(i32, i32, i32)> = Vec::new();
    let expl_rr = explosions_rectangles(world, z, typ);
    // alle Wege auf einmal (gleiche Ziele und Hindernisse; dieselben Wege wie path_search je Kandidat, op2-ki#53)
    let froms: Vec<Rectangle> = cand.iter().take(16).map(|&(_, x0, y0)| Rectangle { x0, y0, w: g.w, h: g.h, trim: true }).collect();
    let paths = super::build::path_search_many(world, z, &froms, targets, there, n_obstacles);
    for (&(w, x0, y0), path) in cand.iter().take(16).zip(paths.iter()) {
        if path.is_empty() { continue; }
        let mut new_k = 0;
        for &(px, py) in path.iter() { let c = cell(world, z, px as i32, py as i32); if !cell_tube(world, c) { new_k += 1; } }
        let _ = w;   // Wertung neu: Abstand, Dichte, Explosionsabstand, echte Roehre (die Luecke am Stutzen zaehlt nicht)
        let d2 = wrap_dx(x0 + g.w / 2 - z.bx).pow(2) + (y0 + g.h / 2 - z.by).pow(2);
        let wg = d2 - (density(world, there, n_obstacles, x0, y0, g.w, g.h) as f64 * density_w) as i32
            + explosions_penalty_off(&expl_rr, x0, y0, g.w, g.h) + (new_k.max(1) as f64 * tile) as i32 - tile as i32;
        exact.push((wg, x0, y0));
    }
    if !exact.is_empty() { exact.sort_unstable(); cand = exact; }
    cand
}

/// Plan in die Spur (alle 10000 Ticks oder wenn ein Platz fehlt)
fn plan_notify(world: &mut dyn World, z: &mut State, sp: usize, t: i32, new: &[PlanSite], missing: &[i32]) {
    let b = base_num(z);
    let notified = PLAN.with(|p| p.borrow()[sp][b].notified);
    if notified == 0 || t - notified >= 10000 || !missing.is_empty() && rare(world, z, 27, 4000) {
        let mut txt = String::new();
        for q in new.iter() { txt.push_str(&format!("{} {},{}; ", name(world, q.typ), q.x0, q.y0)); }
        let mut f = String::new();
        for &ft in missing.iter() { f.push_str(&format!("{} ", name(world, ft))); }
        notify(world, z, "plan", mapNone, z.bx, z.by, &snp(format!("Bebauungsplan: {} Plaetze reserviert ({}){}", new.len(), txt,
              if f.is_empty() { String::new() } else { format!(" -- kein Platz fuer: {}", f) }), 400));
        PLAN.with(|p| p.borrow_mut()[sp][b].notified = t);
    }
}

/// Platz aus dem Plan fuer typ: zuerst einer fuer diesen Typ, sonst einer gleicher Grundflaeche. Prueft ihn wie jeden
/// Platz (ohne sich selbst als Hindernis) und gibt ihn frei. Liefert (x0, y0).
pub fn off_plan(world: &mut dyn World, z: &State, typ: i32) -> Option<(i32, i32)> {
    if !an(z) { return None; }
    let sp = (z.player & 7) as usize;
    let b = base_num(z);
    let g = footprint(world, typ);
    let list = PLAN.with(|p| p.borrow()[sp][b].sites.clone());
    let mut choice: Vec<(i32, usize)> = Vec::new();
    for (i, q) in list.iter().enumerate() {
        if q.w != g.w || q.h != g.h { continue; }
        // grosse Plaetze (Fabrik, Schmelze, Grosslabor) nur fuer ihren Typ -- kleine teilen sich gleiche Grundflaechen
        if q.typ != typ && q.w * q.h > 6 { continue; }
        let d = wrap_dx(q.x0 + q.w / 2 - z.bx).pow(2) + (q.y0 + q.h / 2 - z.by).pow(2);
        choice.push((if q.typ == typ { 0 } else { 1 << 20 } + d, i));
    }
    choice.sort_unstable();
    let mut there = [Rectangle::default(); 160];
    for &(_, i) in choice.iter() {
        let q = list[i];
        // Hindernisse ohne diesen Platz
        let n_obstacles = obstacles(world, z, &mut there, 160);
        let mut k = 0usize;
        for j in 0..n_obstacles as usize {
            let r = there[j];
            if r.x0 == q.x0 && r.y0 == q.y0 && r.w == q.w && r.h == q.h { continue; }
            there[k] = r; k += 1;
        }
        let mut cause: &'static str = "";
        if !site_free(world, z, q.x0, q.y0, g.w, g.h, &there, k as i32, &mut cause) { continue; }
        PLAN.with(|p| { p.borrow_mut()[sp][b].sites.remove(i); });
        return Some((q.x0, q.y0));
    }
    None
}

/// Plan beim naechsten Schritt neu aufstellen (ein Gebaeude hat sich ausserhalb des Plans einen Platz genommen).
pub fn new_plan(z: &State) { PLAN.with(|p| p.borrow_mut()[(z.player & 7) as usize][base_num(z)].next = 0); }
