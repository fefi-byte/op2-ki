//! Bezirke (Missionsmodus, PAR bezirke; Nutzer 2026-11-22: "Die Basis wirkt zu eng. Bau wie Bereiche: kleines
//! Wohngebiet, oder Schmelzen usw."). Statt jedes Gebaeude an den Roehrenstutzen naechst der Mitte zu setzen (ein dichter
//! Klumpen), waechst die Hauptbasis in Bezirken: Industrie zur Erzmine hin, Wohnen vom Feind abgewandt, Forschung und
//! Energie in freien Richtungen, der Kern um die Kommandozentrale. Die Mittelpunkte kommen einmal aus dem Gelaende (genug
//! bebaubare Kacheln, auf kurzem Weg erreichbar); das erste Gebaeude eines Bezirks steht frei an seinem Mittelpunkt (die
//! Roehre folgt ueber anschluss), weitere haengen sich an die Stutzen des Bezirks. Dazwischen bleibt Luft.
//! Districts: the main base grows in industry/housing/research/power districts placed from the terrain.
use std::cell::RefCell;

use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum District { Core = 0, Industry = 1, Living = 2, Research = 3, Energy = 4 }

const NAMES: [&str; 5] = ["Kern", "Industrie", "Wohnen", "Forschung", "Energie"];

/// Bezirk eines Gebaeudetyps
pub fn district(typ: i32) -> District {
    if typ == mapCommonOreSmelter || typ == mapRareOreSmelter || typ == mapVehicleFactory || typ == mapGarage || typ == mapCommonStorage
        || typ == mapRareStorage || typ == mapArachnidFactory || typ == mapConsumerFactory { return District::Industry; }
    if typ == mapResidence || typ == mapReinforcedResidence || typ == mapAdvancedResidence || typ == mapNursery || typ == mapUniversity
        || typ == mapMedicalCenter || typ == mapRecreationFacility || typ == mapForum || typ == mapDIRT || typ == mapGORF || typ == mapAgridome { return District::Living; }
    // Labore und Raumhafen in die Mitte (Nutzer 2026-11-22): sie gehoeren zum Kern
    if typ == mapTokamak || typ == mapSolarPowerArray || typ == mapMHDGenerator { return District::Energy; }
    District::Core
}

#[derive(Clone, Copy, Default)]
struct Anchor { middle: (i32, i32), points: [Option<(i32, i32)>; 5], notified: bool }

thread_local! {
    /// je Spieler und Basis (Basis = z.aktiveBasis)
    static ANCHOR: RefCell<[[Option<Anchor>; MAX_BASES]; 8]> = const { RefCell::new([[None; MAX_BASES]; 8]) };
    /// Roehrenachse je Bezirk: 0 keine, 1 aufgezeichnet, 2 liegt (der Mittelpunkt ist am Netz); dazu der Tick des Auftrags
    static AXIS: RefCell<[[[u8; 5]; MAX_BASES]; 8]> = const { RefCell::new([[[0; 5]; MAX_BASES]; 8]) };
    static AXIS_SINCE: RefCell<[[i32; MAX_BASES]; 8]> = const { RefCell::new([[0; MAX_BASES]; 8]) };
    static EW_SINCE: RefCell<[[i32; MAX_BASES]; 8]> = const { RefCell::new([[-100_000; MAX_BASES]; 8]) };
}
pub fn reset_districts() { SPACE_RESERVE.with(|r| *r.borrow_mut() = [None; 8]); FORTRESS.with(|f| *f.borrow_mut() = [false; 8]); FORTRESS_SINCE.with(|f| *f.borrow_mut() = [0; 8]); ANCHOR.with(|a| *a.borrow_mut() = [[None; MAX_BASES]; 8]); AXIS.with(|a| *a.borrow_mut() = [[[0; 5]; MAX_BASES]; 8]); AXIS_SINCE.with(|a| *a.borrow_mut() = [[0; MAX_BASES]; 8]); EW_SINCE.with(|a| *a.borrow_mut() = [[-100_000; MAX_BASES]; 8]); }

/// Eignung eines Mittelpunkts: bebaubare Kacheln im 9x9-Feld, -1 = nicht (auf kurzem Weg) erreichbar
fn suitability(world: &mut dyn World, z: &State, x: i32, y: i32, r: f64) -> i32 {
    if x < 6 || y < 6 || x >= z.width - 6 || y >= z.height - 6 { return -1; }
    let a = path_distance(world, z, x, y);
    if a < 0 || a as f64 > 2.5 * r + 12.0 { return -1; }
    let mut n = 0;
    for yy in (y - 4)..=(y + 4) { for xx in (x - 4)..=(x + 4) { let c = cell(world, z, xx, yy); if cell_buildable(world, c) { n += 1; } } }
    n
}

/// Winkelabstand (0..pi)
fn dev(a: f64, b: f64) -> f64 { let d = (a - b).rem_euclid(std::f64::consts::TAU); d.min(std::f64::consts::TAU - d) }

/// Mittelpunkte der Bezirke (einmal je Basismitte)
fn anchor(world: &mut dyn World, z: &mut State) -> Anchor {
    let sp = (z.player & 7) as usize;
    if let Some(a) = ANCHOR.with(|a| a.borrow()[sp][base_num(z)]) { if a.middle == (z.bx, z.by) { return a; } }
    let (bx, by) = (z.bx, z.by);
    let (mut ex, mut ey) = (0.0f64, 0.0f64);
    enemy_direction(world, z, bx, by, &mut ex, &mut ey);
    let enemy = if ex != 0.0 || ey != 0.0 { Some(libm::atan2(ey, ex)) } else { None };
    // Erz: naechste eigene Mine, sonst die naechste Bake
    let mut ore: Option<(i32, (i32, i32))> = None;
    for typ in [mapCommonOreMine, mapRareOreMine] { for u in world.PlayerBuildingEnum(z.player, typ) {
        let lo = world.Location(u); let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo)); let d = wrap_dx(x - bx).pow(2) + (y - by).pow(2);
        if ore.is_none_or(|e| d < e.0) { ore = Some((d, (x, y))); }
    } }
    if ore.is_none() { for i in 0..z.kb_n.max(0) as usize { let (x, y) = (z.kb_x[i] as i32, z.kb_y[i] as i32); let d = wrap_dx(x - bx).pow(2) + (y - by).pow(2);
        if ore.is_none_or(|e| d < e.0) { ore = Some((d, (x, y))); } } }
    let ore_w = ore.map(|e| libm::atan2((e.1 .1 - by) as f64, wrap_dx(e.1 .0 - bx) as f64));
    // Kandidaten: 16 Richtungen, Abstand 14 (sonst 16, 12, 18). Gebaut wird im Bezirk erst, wenn seine Roehrenachse liegt
    // (roehrenSchritt) -- ohne das standen bei 14 schon die Startgebaeude lange ohne Strom und Personal (cm03)
    let mut cand: Vec<(f64, (i32, i32), i32)> = Vec::new();
    for k in 0..16 {
        let w = k as f64 * std::f64::consts::PI / 8.0;
        for r in [14.0, 16.0, 12.0, 18.0] {
            let p = ((bx as f64 + libm::cos(w) * r).round() as i32, (by as f64 + libm::sin(w) * r).round() as i32);
            let e = suitability(world, z, p.0, p.1, r);
            if e >= 45 { cand.push((w, p, e)); break; }
        }
    }
    let mut a = Anchor { middle: (bx, by), points: [None; 5], notified: false };
    let mut chosen: Vec<f64> = Vec::new();
    let mut choose = |mov: &dyn Fn(f64, i32) -> f64, distance: f64, chosen: &mut Vec<f64>| -> Option<(i32, i32)> {
        let best = cand.iter().filter(|c| chosen.iter().all(|&g| dev(c.0, g) >= distance))
            .max_by(|x, y| mov(x.0, x.2).total_cmp(&mov(y.0, y.2)))?;
        chosen.push(best.0); Some(best.1)
    };
    let path = |w: f64| enemy.map(|f| dev(w, f) / std::f64::consts::PI).unwrap_or(0.5);   // 1 = vom Feind abgewandt
    a.points[District::Industry as usize] = choose(&|w, e| ore_w.map(|o| 2.0 * (1.0 - dev(w, o) / std::f64::consts::PI)).unwrap_or(0.0) + e as f64 / 81.0, 0.0, &mut chosen);
    a.points[District::Living as usize] = choose(&|w, e| 2.0 * path(w) + e as f64 / 81.0, std::f64::consts::FRAC_PI_2, &mut chosen);
    a.points[District::Energy as usize] = choose(&|w, e| path(w) + e as f64 / 81.0, 1.17, &mut chosen);
    // Energie etwas weiter hinaus (Tokamaks explodieren mit Flaechenschaden)
    if let Some(p) = a.points[District::Energy as usize] {
        let (dx, dy) = ((p.0 - bx) as f64, (p.1 - by) as f64); let l = (dx * dx + dy * dy).sqrt().max(1.0);
        let q = ((p.0 as f64 + dx / l * 2.0).round() as i32, (p.1 as f64 + dy / l * 2.0).round() as i32);
        if suitability(world, z, q.0, q.1, l + 2.0) >= 45 { a.points[District::Energy as usize] = Some(q); }
    }
    ANCHOR.with(|x| x.borrow_mut()[sp][base_num(z)] = Some(a));
    spaceport_earmark(world, z, &a);
    a
}

/// Mittelpunkte der Bezirke (fuer das Gebiet der Basis; leer ohne bezirke)
pub fn anchor_points(z: &State) -> Vec<(i32, i32)> {
    ANCHOR.with(|a| a.borrow()[(z.player & 7) as usize][base_num(z)].map(|a| a.points.iter().flatten().copied().collect()).unwrap_or_default())
}

/// Bauplatz im Bezirk des Typs (Index in z.plaetze), None = wie bisher (Kern, kein Bezirk, nichts frei)
pub fn site(world: &mut dyn World, z: &mut State, typ: i32) -> Option<i32> {
    let b = district(typ);
    if b == District::Core { return None; }
    let mut a = anchor(world, z);
    if !a.notified && world.Tick() > 0 {
        a.notified = true; ANCHOR.with(|x| x.borrow_mut()[(z.player & 7) as usize][base_num(z)] = Some(a));
        let txt: Vec<String> = (1..5).map(|i| match a.points[i] { Some(p) => format!("{} {},{}", NAMES[i], p.0, p.1), None => format!("{} am Kern", NAMES[i]) }).collect();
        notify(world, z, "plan", mapCommandCenter, z.bx, z.by, &format!("Bezirke der Basis: {}", txt.join(", ")));
    }
    let (ax, ay) = a.points[b as usize]?;
    // Roehren zuerst (Nutzer 2026-11-22): solange die Achse zum Bezirk nicht liegt, baut der Kern
    if AXIS.with(|x| x.borrow()[(z.player & 7) as usize][base_num(z)][b as usize]) != 2 { return None; }
    let g = footprint(world, typ);
    let mut there = [Rectangle::default(); 160];
    let n_obstacles = obstacles(world, z, &mut there, 160);
    // an die Stutzen, gemessen vom Mittelpunkt des Bezirks -- nur wenn der Platz im Bezirk liegt
    let (bx, by) = (z.bx, z.by);
    z.bx = ax; z.by = ay;
    let (bat, x, y, _, _) = site_at_trim(world, z, typ, &there, n_obstacles);
    z.bx = bx; z.by = by;
    if bat && wrap_dx(x + g.w / 2 - ax).pow(2) + (y + g.h / 2 - ay).pow(2) <= 49 {
        let i = site_entry(world, z, typ, x, y);
        if i >= 0 { return Some(i); }
    }
    // sonst frei nahe dem Mittelpunkt (erstes Gebaeude des Bezirks); die Roehre legt anschluss
    // erst nahe, dann weiter hinaus (der Bezirk waechst; cm03: ab ~78 Gebaeuden fand das Tokamak sonst keinen Platz mehr, und
    // dahinter wartete der ganze Ausbau)
    let mut best: Option<(i32, i32, i32)> = None;
    let expl_rr = explosions_rectangles(world, z, typ);   // einmal statt je Ort (op2-ki#34)
    for rr in [7, 10, 13] {
    if best.is_some() { break; }
    for dy in -rr..=rr { for dx in -rr..=rr {
        let d2 = dx * dx + dy * dy;
        if d2 > rr * rr || best.is_some_and(|bb| d2 >= bb.0) { continue; }
        let (x0, y0) = (ax + dx - g.w / 2, ay + dy - g.h / 2);
        let mut cause: &'static str = "";
        if !site_free(world, z, x0, y0, g.w, g.h, &there, n_obstacles, &mut cause) { continue; }
        let w = d2 + explosions_penalty_off(&expl_rr, x0, y0, g.w, g.h);
        if best.is_none_or(|bb| w < bb.0) { best = Some((w, x0, y0)); }
    } }
    }
    let (_, x0, y0) = best?;
    let i = site_entry(world, z, typ, x0, y0);
    if i < 0 { return None; }
    notify(world, z, "plan", typ, x0, y0, &format!("Bezirk {}: Platz {},{} nahe dem Mittelpunkt {},{} (Roehre folgt)", NAMES[b as usize], x0, y0, ax, ay));
    Some(i)
}

/// Roehren zuerst (Nutzer 2026-11-22): nach dem Start je Bezirk eine Roehrenachse vom Netz bis zu seinem Mittelpunkt, eine
/// nach der anderen (Wohnen, Industrie, Energie, Forschung), jeweils erst wenn keine andere Roehre offen ist. Gebaut wird im
/// Bezirk erst, wenn seine Achse liegt; bis dahin waechst der Kern.
pub fn tubes_step(world: &mut dyn World, z: &mut State) {
    if par(z.player).districts < 0.5 || z.build_at == 0 { return; }
    let t = world.Tick();
    if t < 3000 || t % 200 >= CYCLE { return; }
    let sp = (z.player & 7) as usize;
    let a = anchor(world, z);
    // eine Roehre offen: abwarten. Wartet eine schon lange (der eine Earthworker legt Achsen, Anschluesse und Mauern),
    // einen zweiten bauen lassen (hoechstens zwei, einer je 10000 Ticks)
    let oldest = (0..z.count_tubes.max(0) as usize).filter(|&i| z.tubes[i].state == 1).map(|i| t - z.tubes[i].since).max();
    if let Some(old) = oldest {
        let ew = world.PlayerVehicleEnum(z.player).into_iter().filter(|&u| world.GetType(u) == mapEarthworker).count();
        if old > 6000 && ew < 2 && t - EW_SINCE.with(|e| e.borrow()[sp][base_num(z)]) > 10000 && world.Ore(z.player) >= world.GetOreCost(mapEarthworker, z.player) {
            let vf = world.PlayerBuildingEnum(z.player, mapVehicleFactory).into_iter().find(|&v| !world.IsBusy(v) && world.HasPower(v) && world.HasWorkers(v));
            if let Some(v) = vf {
                world.DoProduce(v, mapEarthworker, mapNone); EW_SINCE.with(|e| e.borrow_mut()[sp][base_num(z)] = t);
                notify(world, z, "bau", mapEarthworker, z.bx, z.by, &format!("zweiter Earthworker in Auftrag: Roehren warten seit {} Ticks", old));
            }
        }
        return;
    }
    let net = net_tiles(world, z);
    let bb = grid_size(z).0;
    let in_net = |x: i32, y: i32| x >= 0 && y >= 0 && x < bb && y < grid_size(z).1 && net[(y * bb + x) as usize];
    for b in [District::Living, District::Industry, District::Energy, District::Research] {
        let Some((ax, ay)) = a.points[b as usize] else { continue; };
        let st = AXIS.with(|x| x.borrow()[sp][base_num(z)][b as usize]);
        if st == 2 { continue; }
        if in_net(ax, ay) || (-1..=1).any(|dy| (-1..=1).any(|dx| { let c = cell(world, z, ax + dx, ay + dy); cell_tube(world, c) && in_net(ax + dx, ay + dy) })) {
            AXIS.with(|x| x.borrow_mut()[sp][base_num(z)][b as usize] = 2);
            notify(world, z, "plan", mapTube, ax, ay, &format!("Bezirk {}: Roehrenachse liegt nach {} Ticks -- ab jetzt wird dort gebaut", NAMES[b as usize], t - AXIS_SINCE.with(|x| x.borrow()[sp][base_num(z)])));
            continue;
        }
        // Weg vom Netz zum Mittelpunkt (4er-Nachbarschaft wie die Roehren, ueber bebaubare Kacheln und vorhandene Roehren)
        let mut there = [Rectangle::default(); 160];
        let n_obstacles = obstacles(world, z, &mut there, 160);
        let hh = grid_size(z).1;
        let docks = dock_tiles(world, z);
        let free = |world: &mut dyn World, x: i32, y: i32| -> bool {
            if docks.contains(&(x, y)) { return false; }
            if x < 1 || y < 1 || x >= bb - 1 || y >= hh - 1 { return false; }
            let c = cell(world, z, x, y);
            (cell_buildable(world, c) || cell_tube(world, c)) && !there[..n_obstacles as usize].iter().any(|r| x >= r.x0 && x < r.x0 + r.w && y >= r.y0 && y < r.y0 + r.h)
                && !super::wall::planned_in(z, x, y, 1, 1)
        };
        let mut before = vec![-2i32; (bb * hh) as usize];
        let mut q = std::collections::VecDeque::new();
        for y in 1..hh - 1 { for x in 1..bb - 1 {
            if !in_net(x, y) { continue; }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                let i = (ny * bb + nx) as usize;
                if before[i] == -2 && !in_net(nx, ny) && free(world, nx, ny) { before[i] = -1; q.push_back((nx, ny)); }
            }
        } }
        let mut target: Option<(i32, i32)> = None;
        while let Some((x, y)) = q.pop_front() {
            if wrap_dx(x - ax).abs() <= 1 && (y - ay).abs() <= 1 { target = Some((x, y)); break; }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 1 || ny < 1 || nx >= bb - 1 || ny >= hh - 1 { continue; }
                let i = (ny * bb + nx) as usize;
                if before[i] != -2 || in_net(nx, ny) || !free(world, nx, ny) { continue; }
                before[i] = y * bb + x; q.push_back((nx, ny));
            }
        }
        let Some((mut cx, mut cy)) = target else {
            if st == 0 { notify(world, z, "fehler", mapTube, ax, ay, &format!("Bezirk {}: kein Weg fuer die Roehrenachse -- der Bezirk entfaellt", NAMES[b as usize])); }
            AXIS.with(|x| x.borrow_mut()[sp][base_num(z)][b as usize] = 2);   // nicht blockieren: dann eben ohne Achse
            continue;
        };
        let mut path: Vec<(i32, i32)> = Vec::new();
        loop { path.push((cx, cy)); let v = before[(cy * bb + cx) as usize]; if v < 0 || path.len() > 60 { break; } cx = v % bb; cy = v / bb; }
        let mut new = 0;
        for &(x, y) in path.iter().rev() {
            let c = cell(world, z, x, y);
            if cell_tube(world, c) { continue; }
            let place = engine(world, z, x, y);
            world.RecordTube(z.build, place);
            if (z.count_tubes as usize) < MAX_TUBES {
                let i = z.count_tubes as usize; z.count_tubes += 1;
                let r = &mut z.tubes[i];
                r.x1 = x as i16; r.x2 = x as i16; r.y1 = y as i16; r.y2 = y as i16; r.state = 1; r.attempts = 0; r.since = t;
            }
            new += 1;
        }
        AXIS.with(|x| x.borrow_mut()[sp][base_num(z)][b as usize] = 1);
        AXIS_SINCE.with(|x| x.borrow_mut()[sp][base_num(z)] = t);
        notify(world, z, "plan", mapTube, ax, ay, &format!("Bezirk {}: Roehrenachse {} Kacheln ({} neu) vom Netz zum Mittelpunkt {},{} aufgezeichnet", NAMES[b as usize], path.len(), new, ax, ay));
        return;
    }
}

/// Luftiger Kern (Nutzer 2026-11-22: "Die Startbasis darf auch schon ein paar Roehren haben, damit dort alles luftiger
/// ist"): Platz um die Mitte (z.bx, z.by) mit mindestens 2 Kacheln Luft zu jedem Gebaeude -- die Luecke ueberbrueckt eine
/// kurze Roehre (anschluss), kurze Roehren bevorzugt; die Mittelpunkte der Bezirke bleiben frei. Auch fuer die zweite Basis
/// (dort ist z.bx, z.by ihre Mitte). None = nichts gefunden (dann wie bisher am Stutzen).
pub fn core_site(world: &mut dyn World, z: &mut State, typ: i32) -> Option<i32> {
    if typ == mapCommandCenter { return None; }
    // nur mit Erz fuer die Roehren: knapp gebaut stand die Fahrzeugfabrik ohne Roehre und damit ohne Personal (cm03)
    if world.Ore(z.player) < 1500 { return None; }
    let g = footprint(world, typ);
    let mut there = [Rectangle::default(); 160];
    let n_obstacles = obstacles(world, z, &mut there, 160);
    let dist = net_distance(world, z, &there, n_obstacles);
    if !dist.iter().any(|&v| v == 0) { return None; }   // noch kein Netz (Kommandozentrale fehlt)
    let anchor = anchor_points(z);
    let bb = grid_size(z).0;
    let (mx, my) = (z.bx, z.by);
    // in Stufen hinaus: 18 Kacheln mit kurzer Roehre, dann 24 und 30 mit laengerer (cm03: bei ~80 Gebaeuden fanden Wohnhaus
    // und Agrarkuppel keinen Platz mehr -- Hungersnot)
    let mut best: Option<(i32, i32, i32)> = None;
    let expl_rr = explosions_rectangles(world, z, typ);   // einmal statt je Ort (op2-ki#34)
    for (rr, max_tube) in [(18, 3), (24, 6), (30, 10)] {
    if best.is_some() { break; }
    for dy in -rr..=rr { for dx in -rr..=rr {
        let d2 = dx * dx + dy * dy;
        if d2 > rr * rr || best.is_some_and(|bb2| d2 >= bb2.0) { continue; }
        let (x0, y0) = (mx + dx - g.w / 2, my + dy - g.h / 2);
        let (cx, cy) = (x0 + g.w / 2, y0 + g.h / 2);
        if anchor.iter().any(|a| wrap_dx(a.0 - cx).pow(2) + (a.1 - cy).pow(2) < 36) { continue; }
        // 2 Kacheln Luft
        if there[..n_obstacles as usize].iter().any(|r| overlaps(world, x0 - 2, y0 - 2, g.w + 4, g.h + 4, r.x0, r.y0, r.w, r.h)) { continue; }
        // Roehre: kuerzester Anschluss ueber eine Seitenkachel
        let rr = Rectangle { x0, y0, w: g.w, h: g.h, trim: true };
        let mut tube = i32::MAX;
        for y in (y0 - 1)..=(y0 + g.h) { for x in (x0 - 1)..=(x0 + g.w) {
            if x < 0 || y < 0 || x >= bb || (y * bb + x) as usize >= dist.len() || !at_footprint(world, &rr, x, y) { continue; }
            let v = dist[(y * bb + x) as usize]; if v >= 0 && v < tube { tube = v; }
        } }
        if tube == i32::MAX || tube > max_tube { continue; }
        let w = d2 + 6 * tube;
        if best.is_some_and(|bb2| w >= bb2.0) { continue; }
        let mut cause: &'static str = "";
        if !site_free(world, z, x0, y0, g.w, g.h, &there, n_obstacles, &mut cause) { continue; }
        let w = w + explosions_penalty_off(&expl_rr, x0, y0, g.w, g.h);
        if best.is_none_or(|bb2| w < bb2.0) { best = Some((w, x0, y0)); }
    } }
    }
    let (_, x0, y0) = best?;
    let i = site_entry(world, z, typ, x0, y0);
    if i < 0 { None } else { Some(i) }
}

/// Raumhafen in die Mitte (Missionsmodus, Nutzer 2026-11-22): naechster Platz an der Kommandozentrale, um den ringsum 3 Kacheln
/// frei sind -- dort entsteht die Festung: Mauer 2 Kacheln um den Raumhafen an drei Seiten, die Seite zur Kommandozentrale offen
/// (Roehre, Lastwagen, ConVecs), Tuerme an den vier Ecken.
pub fn spaceport_site(world: &mut dyn World, z: &mut State, typ: i32) -> Option<i32> {
    let g = footprint(world, typ);
    let sp = (z.player & 7) as usize;
    // reservierter Platz: die Reserve aufheben (sonst sperrt sie sich selbst), dann pruefen
    let reserve = SPACE_RESERVE.with(|r| r.borrow_mut()[sp].take());
    let mut there = [Rectangle::default(); 160];
    let n_obstacles = obstacles(world, z, &mut there, 160);
    let (mx, my) = (z.bx, z.by);
    let mut best: Option<(i32, i32, i32)> = None;
    if let Some((x0, y0)) = reserve {
        let mut cause: &'static str = "";
        if site_free(world, z, x0, y0, g.w, g.h, &there, n_obstacles, &mut cause) { best = Some((0, x0, y0)); }
        else {
            // gerade belegt (Fahrzeug): warten, nicht woanders bauen -- eigene Fahrzeuge darauf fahren weg (von der Zentrale fort)
            SPACE_RESERVE.with(|r| r.borrow_mut()[sp] = Some((x0, y0)));
            if world.Tick() % 400 < CYCLE {
                let (cx, cy) = (x0 + g.w / 2, y0 + g.h / 2);
                let (vx, vy) = ((cx - mx).signum(), (cy - my).signum());
                let target = (cx + vx * (g.w + 8), cy + vy * (g.h + 8));
                for u in world.PlayerVehicleEnum(z.player) {
                    let lo = world.Location(u); let (ux, uy) = (ed_x(world, z, lo), ed_y(world, z, lo));
                    if ux >= x0 - 3 && ux < x0 + g.w + 3 && uy >= y0 - 3 && uy < y0 + g.h + 3 && world.GetCurAction(u) == moDone {
                        let l = engine(world, z, target.0, target.1); world.DoMove(u, l);
                    }
                }
            }
            return Some(-1);
        }
    }
    for dy in -16..=16 { for dx in -16..=16 {
        let d2 = dx * dx + dy * dy;
        if d2 < 16 || d2 > 256 || best.is_some_and(|b| d2 >= b.0 || b.0 == 0) { continue; }
        let (x0, y0) = (mx + dx - g.w / 2, my + dy - g.h / 2);
        let mut cause: &'static str = "";
        // Platz samt 3 Kacheln Rand frei (dort stehen Mauer und Tuerme)
        if !site_free(world, z, x0 - 3, y0 - 3, g.w + 6, g.h + 6, &there, n_obstacles, &mut cause) { continue; }
        best = Some((d2, x0, y0));
    } }
    let (_, x0, y0) = best?;
    let i = site_entry(world, z, typ, x0, y0);
    if i < 0 { return None; }
    // offene Seite: zur Kommandozentrale
    let (cx, cy) = (x0 + g.w / 2, y0 + g.h / 2);
    let (vx, vy) = (mx - cx, my - cy);
    let open = if vx.abs() >= vy.abs() { if vx > 0 { 0 } else { 1 } } else if vy > 0 { 2 } else { 3 };   // 0 rechts, 1 links, 2 unten, 3 oben
    let (ax, ay, bx2, by2) = (x0 - 2, y0 - 2, x0 + g.w + 1, y0 + g.h + 1);
    let corners = [(ax, ay), (bx2, ay), (ax, by2), (bx2, by2)];
    let mut wall = Vec::new();
    for x in ax..=bx2 { for y in [ay, by2] { wall.push((x, y)); } }
    for y in (ay + 1)..by2 { for x in [ax, bx2] { wall.push((x, y)); } }
    wall.retain(|&(x, y)| !corners.contains(&(x, y)) && match open { 0 => x != bx2, 1 => x != ax, 2 => y != by2, _ => y != ay });
    notify(world, z, "plan", typ, x0, y0, &format!("Raumhafen in der Mitte: Platz {},{} ({} Kacheln von der Kommandozentrale), offene Seite zur Kommandozentrale", x0, y0, (wrap_dx(cx - mx).pow(2) + (cy - my).pow(2)) as f64));
    FORTRESS.with(|f| f.borrow_mut()[(z.player & 7) as usize] = true);
    super::wall::fortress_enter(world, z, (cx, cy), wall, corners.to_vec());
    Some(i)
}

thread_local! {
    static FORTRESS: RefCell<[bool; 8]> = const { RefCell::new([false; 8]) };
    static FORTRESS_SINCE: RefCell<[i32; 8]> = const { RefCell::new([0; 8]) };
    /// reservierter Platz des Raumhafens (oben links) samt Festungsrand, bis er gebaut wird
    static SPACE_RESERVE: RefCell<[Option<(i32, i32)>; 8]> = const { RefCell::new([None; 8]) };
}

/// Reserviertes Rechteck des Raumhafens samt 3 Kacheln Rand (fuer hindernisse: dort baut nichts anderes)
pub fn spaceport_reserve(world: &mut dyn World, z: &State) -> Option<Rectangle> {
    let (x0, y0) = SPACE_RESERVE.with(|r| r.borrow()[(z.player & 7) as usize])?;
    let g = footprint(world, mapSpaceport);
    Some(Rectangle { x0: x0 - 3, y0: y0 - 3, w: g.w + 6, h: g.h + 6, trim: false })
}

/// Platz fuer Raumhafen und Festung frueh reservieren (beim Festlegen der Bezirke): naechste Flaeche an der Kommandozentrale
/// (5..12 Kacheln), auf der Raumhafen und 3 Kacheln Rand bebaubar und frei sind -- spaeter war die Mitte zugebaut
fn spaceport_earmark(world: &mut dyn World, z: &mut State, a: &Anchor) {
    if par(z.player).spaceport < 0.5 { return; }
    let g = footprint(world, mapSpaceport);
    let mut there = [Rectangle::default(); 160];
    let n_obstacles = obstacles(world, z, &mut there, 160);
    let (mx, my) = (z.bx, z.by);
    let mut best: Option<(i32, i32, i32)> = None;
    for dy in -12..=12 { for dx in -12..=12 {
        let d2 = dx * dx + dy * dy;
        if !(25..=144).contains(&d2) || best.is_some_and(|b| d2 >= b.0) { continue; }
        let (x0, y0) = (mx + dx - g.w / 2, my + dy - g.h / 2);
        let (cx, cy) = (x0 + g.w / 2, y0 + g.h / 2);
        if a.points.iter().flatten().any(|p| wrap_dx(p.0 - cx).pow(2) + (p.1 - cy).pow(2) < 100) { continue; }
        let mut cause: &'static str = "";
        if !site_free(world, z, x0 - 3, y0 - 3, g.w + 6, g.h + 6, &there, n_obstacles, &mut cause) { continue; }
        best = Some((d2, x0, y0));
    } }
    if let Some((_, x0, y0)) = best {
        SPACE_RESERVE.with(|r| r.borrow_mut()[(z.player & 7) as usize] = Some((x0, y0)));
        notify(world, z, "plan", mapSpaceport, x0, y0, &format!("Platz fuer den Raumhafen der Mission reserviert bei {},{} (samt Festungsrand)", x0, y0));
    }
}

/// Missionsmodus: fehlende Festungs- und Zugangstuerme anstossen (sonst baute die KI Tuerme nur nach Bedrohung) -- einer je
/// 4000 Ticks, wenn kein anderer Bau der Hauptbasis offen ist
pub fn fortress_step(world: &mut dyn World, z: &mut State) {
    let sp = (z.player & 7) as usize;
    let t = world.Tick();
    if !FORTRESS.with(|f| f.borrow()[sp]) || t - FORTRESS_SINCE.with(|f| f.borrow()[sp]) < 4000 || z.build_at == 0 { return; }
    if world.Ore(z.player) < 800 || !super::wall::access_tower_missing(world, z) { return; }
    let open = (0..z.count_sites.max(0) as usize).any(|i| { let q = z.sites[i]; q.state == P_TRIP || q.state == P_BUILDS });
    if open { return; }
    FORTRESS_SINCE.with(|f| f.borrow_mut()[sp] = t);
    build_record(world, z, mapGuardPost, "Turm der Raumhafen-Festung bzw. eines Zugangs");
}
