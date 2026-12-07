//! Mauern (Rust): aufgezeichnete, noch nicht gebaute Mauerkacheln merken und Mauerlinien (PAR mauerLinie).
//! Die BuildingGroup baut eine aufgezeichnete Mauer erst spaeter; ohne Merkliste plante die KI dort einen Wachturm, und
//! der Bau raeumte die Mauer wieder ab (Nutzer 2026-11-19). Mit mauerLinie stehen die Tuerme einer Front in einer Reihe
//! (waagerecht oder senkrecht, nach der Hauptachse der Feindrichtung), dazwischen und daneben eine durchgehende Mauer,
//! und je Abschnitt bleibt neben einem Turm ein Tor von torBreite Kacheln fuer die eigenen Fahrzeuge offen.
//! Walls: remember recorded walls; with mauerLinie towers stand in an axis-aligned row joined by straight walls with a gate.
use std::cell::RefCell;

use super::*;

thread_local! {
    /// je Spieler: aufgezeichnete Mauerkacheln (x, y, Tick)
    static PLANNED: RefCell<[Vec<(i32, i32, i32)>; 8]> = RefCell::new(Default::default());
    /// je Spieler: Tore als Kachelrechteck (x0, y0, w, h)
    static GATES: RefCell<[Vec<(i32, i32, i32, i32)>; 8]> = RefCell::new(Default::default());
    /// Richtung, mit der der zuletzt gewaehlte Turmplatz bestimmt wurde (Spieler, x, y, ux, uy): die Mauer folgt der Reihe
    static DIRECTION: RefCell<Option<(i32, i32, i32, f64, f64)>> = const { RefCell::new(None) };
}

/// Turmplatz merkt sich die (gerundete) Richtung, nach der seine Reihe liegt.
pub fn remember_direction(z: &State, x: i32, y: i32, ux: f64, uy: f64) { DIRECTION.with(|r| *r.borrow_mut() = Some((z.player, x, y, ux, uy))); }
/// Richtung der Reihe fuer den Turm bei x,y, falls sein Platz sie gemerkt hat.
pub fn direction_for(z: &State, x: i32, y: i32) -> Option<(f64, f64)> {
    DIRECTION.with(|r| r.borrow().filter(|e| e.0 == z.player && e.1 == x && e.2 == y).map(|e| (e.3, e.4)))
}
pub fn reset_wall() {
    PLANNED.with(|g| *g.borrow_mut() = Default::default());
    GATES.with(|t| *t.borrow_mut() = Default::default());
    DIRECTION.with(|r| *r.borrow_mut() = None);
    reset_access();
}

fn sp(z: &State) -> usize { (z.player.max(0) as usize).min(7) }

/// Liegt eine aufgezeichnete Mauerkachel im Rechteck?
pub fn planned_in(z: &State, x0: i32, y0: i32, w: i32, h: i32) -> bool {
    PLANNED.with(|g| g.borrow()[sp(z)].iter().any(|&(x, y, _)| x >= x0 && x < x0 + w && y >= y0 && y < y0 + h))
}

/// Alle aufgezeichneten Mauerkacheln des Spielers (fuer die Hindernismaske der Wegsuche, op2-ki#53)
pub fn planned_tiles(z: &State) -> Vec<(i32, i32)> {
    PLANNED.with(|g| g.borrow()[sp(z)].iter().map(|&(x, y, _)| (x, y)).collect())
}

/// Liegt eine Torkachel im Rechteck?
pub fn gate_in(z: &State, x0: i32, y0: i32, w: i32, h: i32) -> bool {
    GATES.with(|t| t.borrow()[sp(z)].iter().any(|&(tx, ty, tw, th)| x0 < tx + tw && tx < x0 + w && y0 < ty + th && ty < y0 + h))
}

/// Mauer aufzeichnen und merken. Nach 30000 Ticks vergessen, wenn dort nie eine Mauer stand oder sie zerstoert ist
/// (Kachel wieder bebaubar).
pub fn record(world: &mut dyn World, z: &mut State, x: i32, y: i32) {
    let t = world.Tick();
    let old: Vec<(i32, i32, i32)> = PLANNED.with(|g| g.borrow()[sp(z)].clone());
    let keep: Vec<(i32, i32, i32)> = old.into_iter().filter(|&(ax, ay, at)| {
        t - at < 30000 || { let c = cell(world, z, ax, ay); !cell_buildable(world, c) }
    }).collect();
    PLANNED.with(|g| g.borrow_mut()[sp(z)] = keep);
    if planned_in(z, x, y, 1, 1) { return; }
    let l = engine(world, z, x, y);
    world.RecordWall(super::second_base::group_at(z, x, y), l, mapWall);
    PLANNED.with(|g| g.borrow_mut()[sp(z)].push((x, y, t)));
}

/// Feindrichtung auf die Hauptachse runden (mauerLinie): (+-1, 0) oder (0, +-1).
pub fn axis(ux: f64, uy: f64) -> (f64, f64) {
    if ux.abs() >= uy.abs() { (if ux < 0.0 { -1.0 } else { 1.0 }, 0.0) } else { (0.0, if uy < 0.0 { -1.0 } else { 1.0 }) }
}

/// Wachturm (gebaut oder geplant) auf der Kachel?
fn tower_on(world: &mut dyn World, z: &State, x: i32, y: i32) -> bool {
    // Tuerme aller Basen (die Zugaenge stehen in einer Liste je Spieler)
    let all = super::base_world::without_sight(|| world.PlayerBuildingEnum(z.player, mapGuardPost));
    for b in all {
        let l = world.Location(b);
        if ed_x(world, z, l) == x && ed_y(world, z, l) == y { return true; }
    }
    (0..z.count_sites as usize).any(|i| { let q = z.sites[i]; q.typ as i32 == mapGuardPost && q.state != P_FREE && q.x0 as i32 == x && q.y0 as i32 == y })
}

/// Kachel fuer eine Linienmauer frei: bebaubar, kein Gebaeude/Plan darauf (direkt daneben ist erlaubt), kein
/// Roehrenstutzen, keine Bake, kein Tor.
fn line_free(world: &mut dyn World, z: &State, there: &[Rectangle], n_obstacles: i32, x: i32, y: i32) -> bool {
    if !on_map(world, z, x, y, 2) { return false; }
    let c = cell(world, z, x, y);
    if !cell_buildable(world, c) { return false; }
    for i in 0..n_obstacles as usize {
        let r = &there[i];
        if x >= r.x0 && x < r.x0 + r.w && y >= r.y0 && y < r.y0 + r.h { return false; }
        if r.trim && ((x == r.x0 + r.w && y == r.y0 + r.h / 2) || (x == r.x0 + r.w / 2 && y == r.y0 + r.h)) { return false; }
    }
    for i in 0..z.kb_n as usize {
        if overlaps(world, x, y, 1, 1, z.kb_x[i] as i32 - 2, z.kb_y[i] as i32 - 1, 4, 3) { return false; }
    }
    !gate_in(z, x, y, 1, 1)
}

/// Mauerlinie durch einen Wachturm quer zur (gerundeten) Feindrichtung: auf beiden Seiten bis zum naechsten Turm, einem
/// Hindernis oder mauerLaenge Kacheln. Steht im Umkreis torAbstand noch kein Tor, bleibt auf der Seite zur Basis ein Tor
/// von torBreite Kacheln direkt am Turm offen (der Turm schuetzt es). Liefert die Zahl der Mauerkacheln.
pub fn line(world: &mut dyn World, z: &mut State, tx: i32, ty: i32, ax: f64, ay: f64) -> i32 {
    let p = par(z.player);
    let mut there = [Rectangle::default(); 160];
    let n_obstacles = obstacles(world, z, &mut there, 160);
    let (lx, ly) = (-ay as i32, ax as i32);   // entlang der Linie
    let ta = p.gate_distance as i32;
    // schon ein Tor auf dieser Linie (gleiche Spalte bzw. Zeile) im Umkreis torAbstand?
    let gate_present = GATES.with(|t| t.borrow()[sp(z)].iter().any(|&(x, y, w, h)| {
        if lx == 0 { tx >= x && tx < x + w && (y - ty).abs() <= ta } else { ty >= y && ty < y + h && wrap_dx(x - tx).abs() <= ta }
    }));
    let to_base = wrap_dx(z.bx - tx) * lx + (z.by - ty) * ly;
    let gate_side = if to_base >= 0 { 1 } else { -1 };
    let tb = (p.gate_width as i32).max(1);
    // Torseite: zur Basis, sonst die andere; die Torkacheln muessen befahrbar und frei von Tuermen sein
    let gate_ok = |world: &mut dyn World, z: &State, s: i32| (1..=tb).all(|j| {
        let (x, y) = (tx + lx * j * s, ty + ly * j * s);
        let c = cell(world, z, x, y);
        cell_passable(world, c) && !tower_on(world, z, x, y)
    });
    let gate_on = if gate_present { 0 } else if gate_ok(world, z, gate_side) { gate_side } else if gate_ok(world, z, -gate_side) { -gate_side } else { 0 };
    let (mut n, mut gate) = (0, false);
    let mut tiles = String::new();
    for s in [gate_side, -gate_side] {
        let mut k = 1;
        if s == gate_on {
            let (x1, y1) = (tx + lx * s, ty + ly * s);
            let (x2, y2) = (tx + lx * tb * s, ty + ly * tb * s);
            GATES.with(|t| t.borrow_mut()[sp(z)].push((x1.min(x2), y1.min(y2), (x2 - x1).abs() + 1, (y2 - y1).abs() + 1)));
            gate = true; k = tb + 1;
        }
        while k <= p.wall_length as i32 {
            let (x, y) = (tx + lx * k * s, ty + ly * k * s);
            if tower_on(world, z, x, y) || !line_free(world, z, &there, n_obstacles, x, y) { break; }
            reserve(world, z, x, y);
            tiles.push_str(&format!(" {},{}", x, y));
            n += 1; k += 1;
        }
    }
    notify(world, z, "kampf", mapWall, tx, ty, &format!("Mauerlinie {} am Wachturm: {} Kacheln{} --{}",
          if lx == 0 { "senkrecht" } else { "waagerecht" }, n, if gate { format!(", Tor {} breit ab {},{}", tb, tx + lx * gate_on, ty + ly * gate_on) } else { String::new() }, tiles));
    n
}

// ---------------------------------------------------------------------------------------------------
// Bau-Reihenfolge (PAR bauReihe, Nutzer 2026-11-19): erst Gebaeude mit Personal anschliessen, dann Tuerme, zuletzt Mauern.
// Mauern werden dann nicht sofort aufgezeichnet, sondern warten, bis keine Roehre offen ist und nichts mehr anzuschliessen
// ist -- und gehen in Schueben von mauerSchub Kacheln an die BuildingGroup (der Earthworker baut sonst erst alle Mauern,
// bevor die naechste Roehre drankommt).

thread_local! {
    /// je Spieler: Mauerkacheln, die auf Luft warten (schon in GEPLANT, also fuer andere Bauten gesperrt)
    static WAIT: RefCell<[Vec<(i32, i32)>; 8]> = RefCell::new(Default::default());
}

/// Mauer vormerken (bauReihe) oder gleich aufzeichnen.
pub fn reserve(world: &mut dyn World, z: &mut State, x: i32, y: i32) {
    // Missionsmodus (Nutzer 2026-11-22): zwischen Mauer und Turm immer eine Kachel Abstand
    if super::mode::behavior_of(z).walls_at_accesses && tower_beside(world, z, x, y) { return; }
    if planned_in(z, x, y, 1, 1) { return; }
    let t = world.Tick();
    PLANNED.with(|g| g.borrow_mut()[sp(z)].push((x, y, t)));
    WAIT.with(|w| w.borrow_mut()[sp(z)].push((x, y)));
}

/// Luft: wartende Mauern schubweise an die BuildingGroup geben. Aufruf aus anschluss, wenn keine Roehre offen ist und
/// nichts anzuschliessen ist.
pub fn release(world: &mut dyn World, z: &mut State) {
    let n = (par(z.player).wall_push as usize).max(1);
    let push: Vec<(i32, i32)> = WAIT.with(|w| { let v = &mut w.borrow_mut()[sp(z)]; let k = n.min(v.len()); v.drain(..k).collect() });
    if push.is_empty() { return; }
    let t = world.Tick();
    for &(x, y) in &push {
        let l = engine(world, z, x, y);
        world.RecordWall(super::second_base::group_at(z, x, y), l, mapWall);
        // Merkzeit erneuern (vergessen wird ab der Aufzeichnung gerechnet)
        PLANNED.with(|g| for e in g.borrow_mut()[sp(z)].iter_mut() { if e.0 == x && e.1 == y { e.2 = t; } });
    }
    let rest = WAIT.with(|w| w.borrow()[sp(z)].len());
    notify(world, z, "bau", mapWall, push[0].0, push[0].1, &format!("Luft: {} Mauerkacheln an die BuildingGroup (noch {} wartend)", push.len(), rest));
}

// ---------------------------------------------------------------------------------------------------
// Zugangsmauern (PAR zugangMauer, Nutzer 2026-11-19): Zugaenge aus dem Gelaende statt Mauerstuecke an jedem Turm. Ein Ring
// im Wegabstand zmAbstand um den ganzen Kolonie-Raum (8er-Nachbarschaft: jeder Weg nach draussen kreuzt ihn) zerfaellt
// zwischen Felsen in zusammenhaengende Stuecke -- die Zugaenge. Nur Stuecke, durch die ein brauchbarer Feindweg fuehrt.
// Schmal (bis zmKlein Kacheln): offen lassen, eine Mauer machte ihn zu eng oder ganz zu. Breiter bis zmMax: Mauer ueber die
// ganze Breite, ein Tor von torBreite Kacheln, wo der Feindweg durchgeht (die absichtliche Engstelle), dahinter zwei Tuerme
// seitlich vom Tor (die Ausfahrt bleibt frei). Breiter als zmMax: offenes Feld, keine Mauer.

#[derive(Clone, Debug, Default)]
pub struct Access { pub place: (i32, i32), pub wall: Vec<(i32, i32)>, pub gate: Vec<(i32, i32)>, pub towers: Vec<(i32, i32)>, pub width: i32, pub wall_on: bool,
    /// Raumhafen-Festung der Mission (festungEintragen): ihre Tuerme kommen vor allen Zugaengen (Befehl der Mission zuerst)
    pub fortress: bool }

thread_local! {
    static ACCESSES: RefCell<[Vec<Access>; 8]> = RefCell::new(Default::default());
    static Z_PLAN: RefCell<[i32; 8]> = const { RefCell::new([-1_000_000; 8]) };
}
pub fn reset_access() {
    ACCESSES.with(|g| *g.borrow_mut() = Default::default());
    AREAS.with(|g| *g.borrow_mut() = Default::default());
    G_PLAN.with(|g| *g.borrow_mut() = [-1_000_000; 8]);
    Z_PLAN.with(|g| *g.borrow_mut() = [-1_000_000; 8]);
    WAIT.with(|w| *w.borrow_mut() = Default::default());
}

/// Steht der Turm (Kachel) an einem Zugang? Dann bekommt er keine eigenen Mauerstuecke.
pub fn is_access_tower(z: &State, x: i32, y: i32) -> bool {
    ACCESSES.with(|g| g.borrow()[sp(z)].iter().any(|a| a.towers.contains(&(x, y))))
}

/// Zugaenge planen (alle 20000 Ticks, sobald der Feind bekannt ist); neue Zugaenge nur, wo noch keiner liegt.
fn access_plan(world: &mut dyn World, z: &mut State) {
    let _prof = super::helpers::profile::scope("ki::raster/mauer-zugang");   // op2-ki#47
    let p = par(z.player);
    let t = world.Tick();
    if z.enemy_bld == 0 || t - Z_PLAN.with(|g| g.borrow()[sp(z)]) < 20000 { return; }
    Z_PLAN.with(|g| g.borrow_mut()[sp(z)] = t);
    let (mut own, enemy_k) = super::expansion::colony_space(world, z);
    if own.is_empty() || enemy_k.is_empty() { return; }
    // geplante und reservierte Bauplaetze gehoeren dazu: die Basis waechst sonst ueber die Mauer hinaus
    for i in 0..z.count_sites as usize {
        let q = z.sites[i];
        if q.state == P_FREE { continue; }
        let foot = footprint(world, q.typ as i32);
        for y in q.y0 as i32..q.y0 as i32 + foot.h { for x in q.x0 as i32..q.x0 as i32 + foot.w { own.push((x, y)); } }
    }
    for q in super::preplan::reserved(z) { for y in q.y0..q.y0 + q.h { for x in q.x0..q.x0 + q.w { own.push((x, y)); } } }
    let (b, h) = (z.width, z.height);
    let mut cells = vec![0i32; (b * h) as usize];
    for y in 0..h { for x in 0..b { let l = engine(world, z, x, y); cells[(y * b + x) as usize] = world.GetCellType(l); } }
    let g = super::terrain::Terrain::new_sources(&cells, b, h, &own, &enemy_k, &[], 0.4, 1, 1, 0);
    if g.path <= 0 { return; }
    let limit = g.path + (g.path as f64 * 0.4).ceil() as i32;
    let r = (p.zm_distance as i32).max(2);
    let mut ring: Vec<(i32, i32)> = Vec::new();
    for y in 2..h - 2 { for x in 2..b - 2 { if g.d_own[(y * b + x) as usize] == r { ring.push((x, y)); } } }
    ring_build_on(world, z, &g, ring, r, limit, true);
}

/// Zugaenge eines Rings (Kacheln im Wegabstand r) befestigen: zusammenhaengende Stuecke zwischen Felsen. nurFeindweg: nur
/// Stuecke, durch die ein brauchbarer Feindweg fuehrt (zugangMauer); sonst alle (gebietAuto), das Tor dann auf dem Feindweg
/// oder in der Mitte des Zugangs.
fn ring_build_on(world: &mut dyn World, z: &mut State, g: &super::terrain::Terrain, mut ring: Vec<(i32, i32)>, r: i32, limit: i32, only_enemy_path: bool) {
    let p = par(z.player);
    let t = world.Tick();
    let (b, h) = (z.width, z.height);
    let mut there = [Rectangle::default(); 160];
    let n_obstacles = obstacles(world, z, &mut there, 160);
    let (small, large) = (p.zm_small as usize, p.zm_max as usize);
    let tb = (p.gate_width as usize).max(1);
    while let Some(s) = ring.pop() {
        // zusammenhaengendes Stueck (8 Nachbarn)
        let mut part = vec![s];
        let mut i = 0;
        while i < part.len() {
            let (x, y) = part[i];
            let mut j = 0;
            while j < ring.len() { let (a, c) = ring[j]; if wrap_dx(a - x).abs() <= 1 && (c - y).abs() <= 1 { part.push(ring.swap_remove(j)); } else { j += 1; } }
            i += 1;
        }
        let enemy_path: Vec<(i32, i32)> = part.iter().copied().filter(|&(x, y)| { let i = (y * b + x) as usize; g.d_enemy[i] >= 0 && g.d_own[i] + g.d_enemy[i] <= limit }).collect();
        if only_enemy_path && enemy_path.is_empty() { continue; }
        let has_enemy_path = !enemy_path.is_empty();
        let usable = if enemy_path.is_empty() { part.clone() } else { enemy_path };
        let already = ACCESSES.with(|zz| zz.borrow()[sp(z)].iter().any(|a| a.wall.iter().chain(a.gate.iter()).any(|m| part.iter().any(|k| wrap_dx(k.0 - m.0).abs() <= 3 && (k.1 - m.1).abs() <= 3))));
        if already { continue; }
        let middle = { let n = usable.len() as i32; (usable.iter().map(|k| k.0).sum::<i32>() / n, usable.iter().map(|k| k.1).sum::<i32>() / n) };
        if part.len() <= small {
            notify(world, z, "kampf", mapWall, middle.0, middle.1, &format!("Zugang {},{} nur {} Kacheln breit -- bleibt ohne Mauer offen", middle.0, middle.1, part.len()));
            continue;
        }
        // gebietAuto: offenes Feld (breiter als drei volle Zugaenge) bleibt ohne Mauer -- dort waere eine Schildmauer ein
        // Stueck ins Leere; die Patrouille deckt es. Bis dahin eine durchgehende Mauer von Fels zu Fels mit mehreren Toren.
        if !only_enemy_path && part.len() > 3 * large {
            notify(world, z, "kampf", mapWall, middle.0, middle.1, &format!("Zugang {},{} {} Kacheln breit -- offenes Feld, keine Mauer", middle.0, middle.1, part.len()));
            continue;
        }
        if part.len() > large && only_enemy_path {
            // breiter Zugang: Schildmauer von zmSchild Kacheln quer zur Feindrichtung, wo die Feindwege durchgehen, und je ein
            // Turm hinter ihren Enden (sie schiessen an der Mauer vorbei)
            let c = *usable.iter().min_by_key(|k| wrap_dx(k.0 - middle.0).pow(2) + (k.1 - middle.1).pow(2)).unwrap();
            let df = |x: i32, y: i32| { if x < 0 || y < 0 || x >= b || y >= h { i32::MAX } else { let v = g.d_enemy[(y * b + x) as usize]; if v < 0 { i32::MAX } else { v } } };
            let (fx, fy) = { let (mut ux, mut uy) = (0.0f64, 0.0f64);
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] { let d = df(c.0 + dx * 3, c.1 + dy * 3); if d != i32::MAX { let w = (df(c.0, c.1).min(100000) - d) as f64; ux += w * dx as f64; uy += w * dy as f64; } }
                axis(ux, uy) };
            let (lx, ly) = (-fy as i32, fx as i32);
            let half = (p.zm_shield as i32 - 1) / 2;
            let mut wall: Vec<(i32, i32)> = Vec::new();
            let mut end = [c, c];
            for (e, sg) in [(0usize, -1i32), (1, 1)] {
                for k in 0..=(half + if sg > 0 { (p.zm_shield as i32 - 1) % 2 } else { 0 }) {
                    if k == 0 && sg > 0 { continue; }
                    let (x, y) = (c.0 + lx * k * sg, c.1 + ly * k * sg);
                    if !line_free(world, z, &there, n_obstacles, x, y) { break; }
                    wall.push((x, y)); end[e] = (x, y);
                }
            }
            if (wall.len() as f64) < p.zm_shield.min(3.0) {
                notify(world, z, "kampf", mapWall, middle.0, middle.1, &format!("Zugang {},{} {} Kacheln breit -- kein Platz fuer eine Schildmauer", middle.0, middle.1, part.len()));
                continue;
            }
            let behind_d = p.zm_behind as i32;
            let mut towers: Vec<(i32, i32)> = Vec::new();
            for (e, sg) in [(end[0], -1i32), (end[1], 1)] {
                let mut best: Option<((i32, i32), i32)> = None;
                for d in -1..=1 { for q in 0..=1 {
                    // seitlich q Kacheln ueber das Ende hinaus, zh (+d) Kacheln hinter der Mauer
                    let (x, y) = (e.0 + lx * sg * q - fx as i32 * (behind_d + d), e.1 + ly * sg * q - fy as i32 * (behind_d + d));
                    if x < 2 || y < 2 || x >= b - 2 || y >= h - 2 { continue; }
                    let mut cause: &'static str = "";
                    if !site_free(world, z, x, y, 1, 1, &there, n_obstacles, &mut cause) || wall.contains(&(x, y)) { continue; }
                    let w = d.abs() * 2 + (1 - q);
                    if best.is_none_or(|bb| w < bb.1) { best = Some(((x, y), w)); }
                } }
                if let Some((t2, _)) = best { towers.push(t2); }
            }
            notify(world, z, "kampf", mapWall, c.0, c.1, &format!("Zugang {},{} {} Kacheln breit: Schildmauer {} Kacheln {} bei {},{}, {} Tuerme dahinter",
                  middle.0, middle.1, part.len(), wall.len(), if lx == 0 { "senkrecht" } else { "waagerecht" }, c.0, c.1, towers.len()));
            for &(x, y) in &wall { PLANNED.with(|gg| gg.borrow_mut()[sp(z)].push((x, y, t))); }
            ACCESSES.with(|zz| zz.borrow_mut()[sp(z)].push(Access { place: c, wall, gate: Vec::new(), towers, width: part.len() as i32, wall_on: false, fortress: false }));
            continue;
        }
        // entlang der laengeren Seite ordnen
        let (x0, x1) = (part.iter().map(|k| k.0).min().unwrap(), part.iter().map(|k| k.0).max().unwrap());
        let (y0, y1) = (part.iter().map(|k| k.1).min().unwrap(), part.iter().map(|k| k.1).max().unwrap());
        if x1 - x0 >= y1 - y0 { part.sort_by_key(|k| (k.0, k.1)); } else { part.sort_by_key(|k| (k.1, k.0)); }
        // Tor: torBreite Kacheln um die Kachel, die der Mitte der Feindwege am naechsten liegt. gebietAuto: breite Zugaenge
        // bekommen ein Tor je angefangene zmMax Kacheln, gleichmaessig verteilt (eines davon auf dem Feindweg)
        let im = (0..part.len()).min_by_key(|&i| wrap_dx(part[i].0 - middle.0).pow(2) + (part[i].1 - middle.1).pow(2)).unwrap();
        let n_gates = if only_enemy_path { 1 } else { part.len().div_ceil(large.max(1)).max(1) };
        let mut centers: Vec<usize> = if n_gates == 1 { vec![im] } else { (0..n_gates).map(|i| part.len() * (2 * i + 1) / (2 * n_gates)).collect() };
        if n_gates > 1 && has_enemy_path { if let Some(j) = (0..n_gates).min_by_key(|&j| (centers[j] as i32 - im as i32).abs()) { centers[j] = im; } }
        let beginnings: Vec<usize> = centers.iter().map(|&c| c.saturating_sub((tb - 1) / 2).min(part.len() - tb)).collect();
        let a = beginnings[0];
        let gate: Vec<(i32, i32)> = beginnings.iter().flat_map(|&a| part[a..a + tb].to_vec()).collect();
        let wall: Vec<(i32, i32)> = part.iter().copied().filter(|k| !gate.contains(k)).filter(|&(x, y)| line_free(world, z, &there, n_obstacles, x, y)).collect();
        // Tuerme: zmHinter Kacheln hinter der Mauer, seitlich neben jedem Tor (mindestens 2 Kacheln von jeder Torkachel)
        let behind = r - p.zm_behind as i32;
        let mut towers: Vec<(i32, i32)> = Vec::new();
        let sides: Vec<i32> = beginnings.iter().flat_map(|&a| [a as i32 - 1, (a + tb) as i32]).collect();
        let _ = a;
        for side in sides {
            if side < 0 || side as usize >= part.len() { continue; }
            let w = part[side as usize];
            let mut best: Option<((i32, i32), i32)> = None;
            for dy in -3..=3 { for dx in -3..=3 {
                let (x, y) = (w.0 + dx, w.1 + dy);
                if x < 2 || y < 2 || x >= b - 2 || y >= h - 2 || g.d_own[(y * b + x) as usize] != behind { continue; }
                if gate.iter().any(|k| wrap_dx(k.0 - x).abs() < 2 && (k.1 - y).abs() < 2) || towers.iter().any(|q| wrap_dx(q.0 - x).abs() < 2 && (q.1 - y).abs() < 2) { continue; }
                let mut cause: &'static str = "";
                if !site_free(world, z, x, y, 1, 1, &there, n_obstacles, &mut cause) { continue; }
                let d = dx * dx + dy * dy;
                if best.is_none_or(|bb| d < bb.1) { best = Some(((x, y), d)); }
            } }
            if let Some((q, _)) = best { towers.push(q); }
        }
        notify(world, z, "kampf", mapWall, gate[0].0, gate[0].1, &format!("Zugang {},{} {} Kacheln breit: Mauer {} Kacheln, {} Tor(e) {} breit bei {},{}, {} Tuerme dahinter",
              middle.0, middle.1, part.len(), wall.len(), n_gates, tb, gate[0].0, gate[0].1, towers.len()));
        // Mauer und Tor sofort sperren, damit nichts anderes dort geplant wird
        for &(x, y) in &wall { PLANNED.with(|gg| gg.borrow_mut()[sp(z)].push((x, y, t))); }
        for &a in &beginnings {
            let tt: &[(i32, i32)] = &part[a..a + tb];
            let (tx0, ty0) = (tt.iter().map(|k| k.0).min().unwrap(), tt.iter().map(|k| k.1).min().unwrap());
            let (tx1, ty1) = (tt.iter().map(|k| k.0).max().unwrap(), tt.iter().map(|k| k.1).max().unwrap());
            GATES.with(|q| q.borrow_mut()[sp(z)].push((tx0, ty0, tx1 - tx0 + 1, ty1 - ty0 + 1)));
        }
        ACCESSES.with(|zz| zz.borrow_mut()[sp(z)].push(Access { place: gate[0], wall, gate, towers, width: part.len() as i32, wall_on: false, fortress: false }));
    }
}

thread_local! {
    static G_PLAN: RefCell<[i32; 8]> = const { RefCell::new([-1_000_000; 8]) };
    /// schon geplante Gebiete je Spieler (Mitte der Basis): einmal je Basis, sonst entstanden Mauern auf mehreren Ringen
    static AREAS: RefCell<[Vec<(i32, i32)>; 8]> = RefCell::new(Default::default());
}

/// Gebiet selbst finden (Missionsmodus, PAR gebietAuto; Nutzer 2026-11-22: "dass die KI das Plateau, auf dem sie sitzt,
/// selber findet, und an Basis 2 die Gegebenheiten besser nutzt"). Je Basis (Hauptbasis, jede unabhaengige zweite Basis):
/// Wegabstand von ihren Gebaeuden, geplanten Plaetzen und Bezirken; der Rand ist der Abstand mit dem schmalsten Ring
/// (3..12 Kacheln) -- an einer Plateaukante bleiben nur die Durchlaesse zwischen den Felsen. Jeder Durchlass wird befestigt
/// (ringBebauen ohne Feindweg-Pflicht): Mauer mit Tor und zwei Tuermen, breite Zugaenge Schildmauer mit Tuermen, schmale
/// bleiben offen. Alle 20000 Ticks neu (die Basis waechst); schon befestigte Zugaenge bleiben.
fn area_plan(world: &mut dyn World, z: &mut State) {
    let _prof = super::helpers::profile::scope("ki::raster/mauer-gebiet");   // op2-ki#47
    let t = world.Tick();
    if t < 8000 || t - G_PLAN.with(|g| g.borrow()[sp(z)]) < 2000 { return; }
    G_PLAN.with(|g| g.borrow_mut()[sp(z)] = t);
    let (all, enemy_k) = super::expansion::colony_space(world, z);
    let mut plan: Vec<(i32, i32)> = Vec::new();
    for i in 0..z.count_sites as usize {
        let q = z.sites[i];
        if q.state == P_FREE || q.state == P_LOCKED { continue; }
        let foot = footprint(world, q.typ as i32);
        for y in q.y0 as i32..q.y0 as i32 + foot.h { for x in q.x0 as i32..q.x0 as i32 + foot.w { plan.push((x, y)); } }
    }
    for (x, y) in super::districts::anchor_points(z) { for dy in -4..=4 { for dx in -4..=4 { plan.push((x + dx, y + dy)); } } }
    let (b, h) = (z.width, z.height);
    let mut cells = vec![0i32; (b * h) as usize];
    for y in 0..h { for x in 0..b { let l = engine(world, z, x, y); cells[(y * b + x) as usize] = world.GetCellType(l); } }
    // Basen: Hauptbasis (Umkreis 35) und die unabhaengigen zweiten (Umkreis 30)
    let mut bases: Vec<(&str, i32, i32, i32)> = vec![("Hauptbasis", z.bx, z.by, 35)];
    for k in 0..super::second_base::MAX_SB {
        let s = super::second_base::zb(z.player, k);
        if s.size == 4 && s.phase >= 5 { bases.push(("zweite Basis", s.x, s.y, super::second_base::BASE_RADIUS)); }
    }
    for (name, cx, cy, radius) in bases {
        if AREAS.with(|g| g.borrow()[sp(z)].contains(&(cx, cy))) { continue; }
        // die Hauptbasis erst, wenn ihre Bezirke feststehen (sie gehoeren ins Gebiet)
        if name == "Hauptbasis" && par(z.player).districts >= 0.5 && super::districts::anchor_points(z).is_empty() { continue; }
        AREAS.with(|g| g.borrow_mut()[sp(z)].push((cx, cy)));
        let near = |&(x, y): &(i32, i32)| wrap_dx(x - cx).pow(2) + (y - cy).pow(2) <= radius * radius;
        let own: Vec<(i32, i32)> = all.iter().chain(plan.iter()).copied().filter(near).collect();
        if own.is_empty() { continue; }
        let g = super::terrain::Terrain::new_sources(&cells, b, h, &own, &enemy_k, &[], 0.4, 1, 1, 0);
        let limit = if g.path > 0 { g.path + (g.path as f64 * 0.4).ceil() as i32 } else { i32::MAX / 4 };
        let far = (radius + 15) * (radius + 15);
        // Ringgroesse je Abstand, im Verhaeltnis zum Umfang, den ein Ring dort ohne Felsen haette (2 pi (R0 + r), R0 =
        // Radius der Bebauung): der kleinste Anteil ist der natuerliche Rand -- dort verengen Felsen den Ring (Plateaukante)
        let mut n = [0usize; 17];
        for y in 2..h - 2 { for x in 2..b - 2 {
            let d = g.d_own[(y * b + x) as usize];
            if (3..=16).contains(&d) && wrap_dx(x - cx).pow(2) + (y - cy).pow(2) <= far { n[d as usize] += 1; }
        } }
        let r0 = ((own.len() as f64) / std::f64::consts::PI).sqrt();
        let share = |r: usize| n[r] as f64 / (std::f64::consts::TAU * (r0 + r as f64));
        let Some(r) = (3..=16).filter(|&r| n[r] > 0).min_by(|&a, &c| share(a).total_cmp(&share(c)).then(a.cmp(&c))) else { continue; };
        let ring: Vec<(i32, i32)> = (2..h - 2).flat_map(|y| (2..b - 2).map(move |x| (x, y)))
            .filter(|&(x, y)| g.d_own[(y * b + x) as usize] == r as i32 && wrap_dx(x - cx).pow(2) + (y - cy).pow(2) <= far).collect();
        let aw: Vec<i32> = (3..=16).map(|r| (share(r) * 100.0).round() as i32).collect();
        notify(world, z, "kampf", mapWall, cx, cy, &format!("Gebiet {}: Rand im Wegabstand {} von der Bebauung, {} offene Kacheln ({:.0} % eines Rings ohne Fels; Abstand 3..16 in %: {:?})",
              name, r, ring.len(), share(r) * 100.0, aw));
        ring_build_on(world, z, &g, ring, r as i32, limit, false);
    }
}

/// Je Schritt: planen; Mauern eines Zugangs vormerken, sobald einer seiner Tuerme steht oder geplant ist (Tuerme vor Mauern).
pub fn access_step(world: &mut dyn World, z: &mut State) {
    if par(z.player).access_wall < 0.5 || z.build_at == 0 { return; }
    if par(z.player).area_auto >= 0.5 { area_plan(world, z); } else { access_plan(world, z); }
    let n = ACCESSES.with(|zz| zz.borrow()[sp(z)].len());
    for i in 0..n {
        let a = ACCESSES.with(|zz| zz.borrow()[sp(z)][i].clone());
        if a.wall_on { continue; }
        if !a.towers.is_empty() && !a.towers.iter().any(|&(x, y)| tower_on(world, z, x, y)) { continue; }
        // die gesperrten Kacheln wieder freigeben, damit vormerken/aufzeichnen sie nicht als schon geplant ueberspringt
        PLANNED.with(|gg| gg.borrow_mut()[sp(z)].retain(|e| !a.wall.contains(&(e.0, e.1))));
        for &(x, y) in &a.wall { reserve(world, z, x, y); }
        ACCESSES.with(|zz| zz.borrow_mut()[sp(z)][i].wall_on = true);
        let k: String = a.wall.iter().map(|m| format!(" {},{}", m.0, m.1)).collect();
        let t: String = a.gate.iter().map(|m| format!(" {},{}", m.0, m.1)).collect();
        notify(world, z, "kampf", mapWall, a.place.0, a.place.1, &format!("Zugangsmauer {} Kacheln vorgemerkt (Turm steht) --{} | Tor{}", a.wall.len(), k, t));
    }
}

/// Gefaehrdung je Zugang (op2-ki#11, Plan 01.12.: "Wo innerhalb der Basis der Turm hinkommt, entscheidet die
/// Schwachstellen-Rechnung"): Naehe zum Feind / (1 + Abwehr dort). Abwehr = Kampfwert der eigenen Tuerme bis
/// ZUGANG_ABWEHR_R Kacheln um den Zugang; Naehe = 1 / (1 + Abstand zur Feindbasis / 32), ohne bekannte Feindbasis 1. Der Wert
/// ist fuer alle Zugaenge einer Basis derselbe und faellt heraus. Der naechste Turm geht an den gefaehrdetsten Zugang -- ein
/// Zugang mit Turm ist weniger gefaehrdet als einer ohne, die Tuerme verteilen sich so auf die Zugaenge, statt einen nach
/// dem anderen zu fuellen. Die Festung der Mission kommt immer zuerst. Ergebnis: Indizes in `alle`, gefaehrdetster zuerst
/// (bei Gleichstand in der alten Reihenfolge).
pub fn after_endangerment(world: &mut dyn World, z: &State, all: &[Access]) -> Vec<usize> {
    let mut towers: Vec<(i32, i32, i32)> = Vec::new();
    for g in world.PlayerBuildingEnum(z.player, mapGuardPost) {
        if !world.IsLive(g) { continue; }
        let lo = world.Location(g); towers.push((ed_x(world, z, lo), ed_y(world, z, lo), combat_value(world, g)));
    }
    let bat: Vec<f64> = all.iter().map(|a| {
        if a.fortress { return f64::INFINITY; }
        let r2 = ACCESS_DEFENSE_R * ACCESS_DEFENSE_R;
        let defense: f64 = towers.iter().filter(|&&(x, y, _)| wrap_dx(x - a.place.0).pow(2) + (y - a.place.1).pow(2) <= r2).map(|t| t.2 as f64).sum();
        let vicinity = if z.enemy_bld != 0 { 1.0 / (1.0 + ((wrap_dx(a.place.0 - z.enemy_x).pow(2) + (a.place.1 - z.enemy_y).pow(2)) as f64).sqrt() / 32.0) } else { 1.0 };
        vicinity / (1.0 + defense / VALUE_WT as f64)
    }).collect();
    let mut i: Vec<usize> = (0..all.len()).collect();
    i.sort_by(|&a, &b| bat[b].partial_cmp(&bat[a]).unwrap_or(std::cmp::Ordering::Equal));
    i
}
/// Umkreis (Kacheln) um einen Zugang, in dem eigene Tuerme als seine Abwehr zaehlen
pub const ACCESS_DEFENSE_R: i32 = 8;

/// Turmplatz an einem Zugang, dessen Tuerme fehlen; der gefaehrdetste zuerst (nachGefaehrdung). -1 = keiner.
pub fn access_tower(world: &mut dyn World, z: &mut State) -> i32 {
    if par(z.player).access_wall < 0.5 { return -1; }
    let all: Vec<Access> = ACCESSES.with(|zz| zz.borrow()[sp(z)].clone());
    let mut there = [Rectangle::default(); 160];
    let n_obstacles = obstacles(world, z, &mut there, 160);
    for i in after_endangerment(world, z, &all) {
        let a = &all[i];
        for &(x, y) in &a.towers {
            if tower_on(world, z, x, y) { continue; }
            // Tuerme einer unabhaengigen zweiten Basis baut sie selbst (zugangTurmBei)
            if super::second_base::group_at(z, x, y) != z.build { continue; }
            let mut g: &'static str = "";
            // Turm darf direkt an seiner eigenen Mauer stehen -- die Festungstuerme sind Teil der Mauer
            let _ = &mut g; if !tower_site_free(world, z, x, y, &there, n_obstacles) { continue; }
            let idx = site_entry(world, z, mapGuardPost, x, y);
            if idx >= 0 { notify(world, z, "kampf", mapGuardPost, x, y, &format!("Wachturm am Zugang {},{} ({} Kacheln breit, {})", a.place.0, a.place.1, a.width, if a.gate.is_empty() { "hinter der Schildmauer" } else { "neben dem Tor" })); }
            return idx;
        }
    }
    -1
}

/// Fehlender Turm eines Zugangs im Umkreis r um (cx, cy) -- fuer die unabhaengige zweite Basis, die ihre Zugangstuerme selbst
/// baut. Ein Platz, der gerade nicht frei ist (Fahrzeug, Bau), wird uebersprungen. Der gefaehrdetste Zugang zuerst
/// (nachGefaehrdung, op2-ki#11).
pub fn access_tower_at(world: &mut dyn World, z: &mut State, cx: i32, cy: i32, r: i32) -> Option<(i32, i32)> {
    if par(z.player).access_wall < 0.5 { return None; }
    let all: Vec<Access> = ACCESSES.with(|zz| zz.borrow()[sp(z)].clone());
    let mut there = [Rectangle::default(); 160];
    let n_obstacles = obstacles(world, z, &mut there, 160);
    for i in after_endangerment(world, z, &all) { let a = &all[i]; for &(x, y) in &a.towers {
        if wrap_dx(x - cx).pow(2) + (y - cy).pow(2) > r * r || tower_on(world, z, x, y) { continue; }
        let mut g: &'static str = "";
        let _ = &mut g; if !tower_site_free(world, z, x, y, &there, n_obstacles) { continue; }
        return Some((x, y));
    } }
    None
}

/// Raumhafen-Festung (Missionsmodus, Nutzer 2026-11-22: "Raumhafen soll in die Mitte und von 3 Seiten mit Mauer und Tuermen
/// verteidigt werden"): Mauerkacheln sofort sperren und als Zugang eintragen -- die Tuerme baut wachtPlatz (zugangTurm) zuerst,
/// die Mauer folgt, sobald ein Turm steht (zugangSchritt).
pub fn fortress_enter(world: &mut dyn World, z: &mut State, place: (i32, i32), mut wall: Vec<(i32, i32)>, towers: Vec<(i32, i32)>) {
    let t = world.Tick();
    // eine Kachel Abstand zu den Ecktuermen
    wall.retain(|&(x, y)| !towers.iter().any(|&(tx, ty)| wrap_dx(tx - x).abs() <= 1 && (ty - y).abs() <= 1));
    for &(x, y) in &wall { PLANNED.with(|gg| gg.borrow_mut()[sp(z)].push((x, y, t))); }
    notify(world, z, "kampf", mapWall, place.0, place.1, &format!("Raumhafen-Festung bei {},{}: Mauer {} Kacheln an drei Seiten, {} Tuerme an den Ecken", place.0, place.1, wall.len(), towers.len()));
    let width = wall.len() as i32;
    // vorn einreihen: die Festung bekommt ihre Tuerme vor den Zugaengen des Gebiets
    ACCESSES.with(|zz| zz.borrow_mut()[sp(z)].insert(0, Access { place, wall, gate: Vec::new(), towers, width, wall_on: false, fortress: true }));
}

/// Fehlt noch ein Turm eines Zugangs oder der Festung (fuer den Anstoss im Missionsmodus)?
pub fn access_tower_missing(world: &mut dyn World, z: &State) -> bool {
    let all: Vec<Access> = ACCESSES.with(|zz| zz.borrow()[sp(z)].clone());
    // nur die Zugaenge dieser Basis (die Tuerme einer zweiten Basis baut sie selbst, zugangTurmBei)
    all.iter().any(|a| a.towers.iter().any(|&(x, y)| super::second_base::group_at(z, x, y) == z.build && !tower_on(world, z, x, y)))
}

/// Platz fuer einen Zugangs- oder Festungsturm: die Kachel bebaubar, kein Gebaeude, kein Plan, kein Fahrzeug darauf -- der Rand
/// darf Mauer sein (an den Festungsecken stehen die Mauern schon, wenn die naechsten Tuerme kommen; platzFrei verlangt einen
/// befahrbaren Rand und lehnte sie ab)
fn tower_site_free(world: &mut dyn World, z: &State, x: i32, y: i32, there: &[Rectangle], n_obstacles: i32) -> bool {
    if x < 2 || y < 2 || x >= z.width - 2 || y >= z.height - 2 { return false; }
    let c = cell(world, z, x, y);
    if !cell_buildable(world, c) { return false; }
    if there[..n_obstacles as usize].iter().any(|r| x >= r.x0 && x < r.x0 + r.w && y >= r.y0 && y < r.y0 + r.h) { return false; }
    let l = engine(world, z, x, y);
    !world.LocationEnumerator(l).into_iter().any(|u| world.IsVehicle(u) && world.GetCurAction(u) == moDone)
}

/// Steht oder kommt neben (x, y) ein Turm (8 Nachbarn)? Gebaut, als Platz aufgezeichnet oder als Turm eines Zugangs vorgesehen.
pub fn tower_beside(world: &mut dyn World, z: &State, x: i32, y: i32) -> bool {
    for dy in -1..=1 { for dx in -1..=1 {
        if dx == 0 && dy == 0 { continue; }
        if tower_on(world, z, x + dx, y + dy) { return true; }
    } }
    ACCESSES.with(|zz| zz.borrow()[sp(z)].iter().any(|a| a.towers.iter().any(|&(tx, ty)| wrap_dx(tx - x).abs() <= 1 && (ty - y).abs() <= 1 && (tx, ty) != (x, y))))
}
