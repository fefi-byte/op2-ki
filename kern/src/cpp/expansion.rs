//! Erweiterungen der Rust-Fassung (nicht in der C++-KI), zuschaltbar ueber PAR: Gelaende (Tuerme und Wache an der Engstelle).
//! Extensions of the Rust version, switched by parameters: terrain (towers and guard at the chokepoint).
use std::cell::RefCell;

use super::terrain::{Chokepoint, Terrain};
use super::*;

/// Gelaende eines Spielers: einmal gerechnet, alle 10000 Ticks neu (Mauern veraendern die Karte).
#[derive(Default)]
pub struct ExpTerrain { pub tick: i32, pub enemy: (i32, i32), pub g: Option<Terrain>, pub choke: Option<Chokepoint> }

thread_local! {
    pub static TERRAIN: RefCell<[Option<ExpTerrain>; 8]> = RefCell::new(Default::default());
    static WORLD_VIEW: RefCell<[bool; 8]> = const { RefCell::new([false; 8]) };
    /// passMauern: schon aufgezeichnete Mauerstuecke
    static WALLED: RefCell<Vec<(i32, i32, i32)>> = const { RefCell::new(Vec::new()) };
    /// je Spieler der Tick, in dem schon eine Ganzkarten-Rechnung lief (heavy_claim)
    static HEAVY: RefCell<[i32; 8]> = const { RefCell::new([-1; 8]) };
}

/// Ab dieser Kartenflaeche (512x256) laeuft hoechstens eine teure Ganzkarten-Rechnung je KI-Schritt (op2-ki#47).
const HEAVY_AREA: i32 = 512 * 256;

/// Haeppchen fuer grosse Karten (op2-ki#47): Gelaende/Engstellen (chokepoint), Fruehe Wehr und das Gelaende des
/// Gruendungsplaners rechnen je zwei Breitensuchen ueber die ganze Karte (1024x512: 5-15 ms je Stueck). Fallen zwei davon
/// in denselben Schritt (Partiebeginn), wartet die zweite einen Takt und nimmt so lange den alten Stand. true = diese
/// Rechnung darf jetzt laufen (und belegt den Schritt). Auf kleineren Karten immer true.
pub fn heavy_claim(world: &mut dyn World, z: &State) -> bool {
    if z.width * z.height < HEAVY_AREA { return true; }
    let t = world.Tick();
    HEAVY.with(|h| { let mut h = h.borrow_mut(); let k = (z.player & 7) as usize; if h[k] == t { false } else { h[k] = t; true } })
}

pub fn reset_expansion() {
    HEAVY.with(|h| *h.borrow_mut() = [-1; 8]);
    TERRAIN.with(|g| *g.borrow_mut() = Default::default());
    WORLD_VIEW.with(|w| *w.borrow_mut() = [false; 8]);
    WALLED.with(|g| g.borrow_mut().clear());
    super::second_base::reset_second_base();
    super::preplan::reset_preplan();
    super::battle::reset_battle();
    super::pairing::reset_pairing();
    super::helpers::reset_tower_net();
    super::wall::reset_wall();
    super::districts::reset_districts();
}

/// Naechste feindliche Kommandozentrale (Editor-Kacheln), sonst irgendein feindliches Gebaeude.
pub fn enemy_base(world: &mut dyn World, z: &State) -> Option<(i32, i32)> {
    let mut best: Option<(i32, (i32, i32))> = None;
    for p in 0..world.NoPlayers() {
        if p == z.player || world.IsAlliedTo(z.player, p) { continue; }
        let mut ids = world.PlayerBuildingEnum(p, mapCommandCenter);
        if ids.is_empty() { ids = world.PlayerBuildingEnum(p, mapNone); }
        for u in ids {
            let l = world.Location(u);
            let (x, y) = (ed_x(world, z, l), ed_y(world, z, l));
            let d = distance2(world, x, y, z.bx, z.by);
            if best.is_none_or(|b| d < b.0) { best = Some((d, (x, y))); }
        }
    }
    best.map(|b| b.1)
}

/// Gelaende rechnen (oder aus dem Speicher). Liefert die gewaehlte Engstelle (die naechste im Suchbereich).
pub fn chokepoint(world: &mut dyn World, z: &State) -> Option<Chokepoint> {
    let _prof = super::helpers::profile::scope("ki::raster/engstelle");   // op2-ki#47
    let p = par(z.player);
    if p.terrain <= 0.0 { return None; }
    let sp = (z.player & 7) as usize;
    let t = world.Tick();
    let turn = p.access >= 0.5;
    let new = TERRAIN.with(|g| g.borrow()[sp].as_ref().is_none_or(|e| t - e.tick >= if turn { 3000 } else { 10000 }));
    if new && heavy_claim(world, z) {   // grosse Karte: sonst im naechsten Schritt, bis dahin der alte Stand (op2-ki#47)
        let enemy = enemy_base(world, z)?;
        let (b, h) = (z.width, z.height);
        let mut cells = vec![0i32; (b * h) as usize];
        for y in 0..h { for x in 0..b { let l = engine(world, z, x, y); cells[(y * b + x) as usize] = world.GetCellType(l); } }
        let (g, choke) = if turn {
            // Rust (PAR zugang, Nutzer 2026-11-17): Zugaenge zum ganzen Kolonie-Raum (Gebaeude, Minen, Lastwagenwege) statt
            // zur Basismitte; die schmalste Stelle im Suchbereich, egal wie breit.
            let (own, enemy_k) = colony_space(world, z);
            if own.is_empty() || enemy_k.is_empty() { return None; }
            let g = Terrain::new_sources(&cells, b, h, &own, &enemy_k, &[], 0.4, p.eng_min as i32, (p.eng_max as i32).min(16), 999);
            // Wertung: Breite + halber Abstand vor der Kolonie (nah und schmal); die bisherige bleibt, solange die neue nicht
            // mindestens 15 % besser ist (sonst springt die Wache bei jeder Neuberechnung)
            let value = |e: &Chokepoint| e.width as f64 + 0.5 * e.distance as f64;
            let mut choke = g.chokepoints.iter().min_by(|a, b| value(a).partial_cmp(&value(b)).unwrap_or(std::cmp::Ordering::Equal)).cloned();
            let old = TERRAIN.with(|gg| gg.borrow()[sp].as_ref().and_then(|e| e.choke.clone()));
            if let (Some(n), Some(a)) = (choke.as_ref(), old.as_ref()) {
                if let Some(a2) = g.chokepoints.iter().find(|e| (e.distance - a.distance).abs() <= 1) {
                    if value(n) > value(a2) * 0.85 { choke = Some(a2.clone()); }
                }
            }
            (g, choke)
        } else {
            let g = Terrain::new(&cells, b, h, (z.bx, z.by), enemy, 0.4, p.eng_min as i32, p.eng_max as i32, p.eng_width as i32);
            let choke = g.chokepoints.first().cloned();
            (g, choke)
        };
        if let Some(e) = &choke {
            notify(world, z, "gelaende", mapNone, e.passes[0].middle.0, e.passes[0].middle.1, &format!(
                "Engstelle {} Wegkacheln vor der Basis, {} Kacheln breit, {} Pass/Paesse (Weg zum Feind {})", e.distance, e.width, e.passes.len(), g.path));
        } else {
            notify(world, z, "gelaende", mapNone, z.bx, z.by, &format!("keine Engstelle bis {} Wegkacheln (Weg zum Feind {}) -- offenes Feld", p.eng_max as i32, g.path));
        }
        TERRAIN.with(|gg| gg.borrow_mut()[sp] = Some(ExpTerrain { tick: t, enemy, g: Some(g), choke }));
    }
    TERRAIN.with(|g| g.borrow()[sp].as_ref().and_then(|e| e.choke.clone()))
}

/// Wachturm an einem Pass: je Pass bis engTuerme Tuerme, engHinter Kacheln hinter dem Querschnitt, 2 Kacheln
/// auseinander, freies Schussfeld zum Feind. Liefert den Platz-Index wie koloniePlatz, -1 = kein Platz (dann wie bisher).
pub fn pass_tower(world: &mut dyn World, z: &mut State) -> i32 {
    let Some(e) = chokepoint(world, z) else { return -1 };
    let p = par(z.player);
    let sp = (z.player & 7) as usize;
    let mut there = [Rectangle::default(); 160];
    let n_obstacles = obstacles(world, z, &mut there, 160);
    let towers: Vec<(i32, i32)> = world.PlayerBuildingEnum(z.player, mapGuardPost).into_iter()
        .map(|u| { let l = world.Location(u); (ed_x(world, z, l), ed_y(world, z, l)) }).collect();
    let planned: Vec<(i32, i32)> = (0..z.count_sites as usize).filter(|&i| z.sites[i].typ as i32 == mapGuardPost && (z.sites[i].state == P_TRIP || z.sites[i].state == P_BUILDS))
        .map(|i| (z.sites[i].x0 as i32, z.sites[i].y0 as i32)).collect();
    let d_own = TERRAIN.with(|g| g.borrow()[sp].as_ref().and_then(|x| x.g.as_ref().map(|g| (g.d_own.clone(), g.b))));
    let Some((d_own, b)) = d_own else { return -1 };
    let target = e.distance - p.eng_behind as i32;
    for pass in &e.passes {
        let near = |t: &(i32, i32)| pass.tiles.iter().any(|k| wrap_dx(k.0 - t.0).abs() <= 4 && (k.1 - t.1).abs() <= 4);
        let already = towers.iter().chain(planned.iter()).filter(|t| near(t)).count();
        if already as f64 >= p.eng_towers { continue; }
        // Kandidaten: Kacheln im Abstand ziel..ziel+1 von der Basis, nahe am Pass, nach Naehe zur Passmitte
        let mut cand: Vec<(i32, i32, i32)> = Vec::new();
        for &(kx, ky) in &pass.tiles {
            for dy in -4..=4 { for dx in -4..=4 {
                let (x, y) = (kx + dx, ky + dy);
                if x < 2 || y < 2 || x >= z.width - 2 || y >= z.height - 2 { continue; }
                let d = d_own[(y * b + x) as usize];
                if d < target - 1 || d > target + 1 { continue; }
                let m = wrap_dx(x - pass.middle.0).pow(2) + (y - pass.middle.1).pow(2);
                if !cand.iter().any(|k| k.0 == x && k.1 == y) { cand.push((x, y, m)); }
            } }
        }
        cand.sort_by_key(|k| k.2);
        for (x, y, _) in cand {
            if towers.iter().chain(planned.iter()).any(|t| wrap_dx(t.0 - x).abs() < 2 && (t.1 - y).abs() < 2) { continue; }
            let mut g: &'static str = "";
            if !site_free(world, z, x, y, 1, 1, &there, n_obstacles, &mut g) || !field_of_fire_free(world, z, &there, n_obstacles, x, y, pass.to_enemy.0, pass.to_enemy.1) { continue; }
            let idx = site_entry(world, z, mapGuardPost, x, y);
            if idx >= 0 {
                notify(world, z, "kampf", mapGuardPost, x, y, &format!("Wachturm am Pass {},{} ({} Kacheln breit, {} von {} Tuermen)",
                    pass.middle.0, pass.middle.1, pass.tiles.len(), already + 1, p.eng_towers as i32));
            }
            return idx;
        }
    }
    -1
}

/// Warteplatz der Wache hinter dem (breitesten) Pass, statt 8 Kacheln Richtung Feind. None = wie bisher.
pub fn guard_point(world: &mut dyn World, z: &State) -> Option<(i32, i32)> {
    let _prof = super::helpers::profile::scope("ki::raster/wachpunkt");   // op2-ki#47
    let e = chokepoint(world, z)?;
    // Rust (PAR zugang): der Zugang, den der Feind am schnellsten erreicht (kleinster Wegabstand zum Feind)
    let pass = if par(z.player).access >= 0.5 {
        let sp = (z.player & 7) as usize;
        let df = TERRAIN.with(|g| g.borrow()[sp].as_ref().and_then(|x| x.g.as_ref().map(|g| (g.d_enemy.clone(), g.b))));
        match df {
            Some((d, b)) => e.passes.iter().min_by_key(|p| { let v = d[(p.middle.1 * b + p.middle.0) as usize]; if v < 0 { i32::MAX } else { v } })?,
            None => e.passes.first()?,
        }
    } else { e.passes.first()? };
    let r = par(z.player).eng_behind + 3.0;
    let x = (pass.middle.0 as f64 - pass.to_enemy.0 * r + 0.5) as i32;
    let y = (pass.middle.1 as f64 - pass.to_enemy.1 * r + 0.5) as i32;
    Some((x.clamp(2, z.width - 3), y.clamp(2, z.height - 3)))
}

/// Ist ein Pass der Engstelle noch nicht mit engTuerme Tuermen besetzt?
pub fn pass_open(world: &mut dyn World, z: &State) -> bool {
    let Some(e) = chokepoint(world, z) else { return false };
    let target_count = par(z.player).eng_towers as usize;
    let towers: Vec<(i32, i32)> = world.PlayerBuildingEnum(z.player, mapGuardPost).into_iter()
        .map(|u| { let l = world.Location(u); (ed_x(world, z, l), ed_y(world, z, l)) }).collect();
    e.passes.iter().any(|p| towers.iter().filter(|t| p.tiles.iter().any(|k| wrap_dx(k.0 - t.0).abs() <= 4 && (k.1 - t.1).abs() <= 4)).count() < target_count)
}
/// Zusaetzliche Tuerme ueber MAX_WT hinaus fuer die Paesse.
pub fn pass_towers_target_count(world: &mut dyn World, z: &State) -> i32 {
    chokepoint(world, z).map(|e| e.passes.len() as i32 * par(z.player).eng_towers as i32).unwrap_or(0)
}

/// Schmalen Pass bis auf eine Luecke zumauern, sobald dort ein Turm steht (der Feind muss einzeln durch). Einmal je Pass.
pub fn pass_walls(world: &mut dyn World, z: &mut State) {
    let p = par(z.player);
    if p.terrain <= 0.0 || p.eng_wall_width <= 0.0 || z.build_at == 0 { return; }
    let Some(e) = chokepoint(world, z) else { return };
    let mut towers: Vec<(i32, i32)> = Vec::new();
    for u in world.PlayerBuildingEnum(z.player, mapGuardPost) {
        if world.GetCurAction(u) == moObjWait { continue; }
        let l = world.Location(u); let (x, y) = (ed_x(world, z, l), ed_y(world, z, l)); towers.push((x, y));
    }
    for pass in &e.passes {
        if pass.tiles.len() as f64 > p.eng_wall_width || pass.tiles.len() < 2 { continue; }
        let already = WALLED.with(|g| g.borrow().iter().any(|&(s, x, y)| s == z.player && x == pass.middle.0 && y == pass.middle.1));
        if already { continue; }
        if !towers.iter().any(|t| pass.tiles.iter().any(|k| wrap_dx(k.0 - t.0).abs() <= 4 && (k.1 - t.1).abs() <= 4)) { continue; }
        // die Kachel naechst der Mitte bleibt offen
        let open = *pass.tiles.iter().min_by_key(|k| wrap_dx(k.0 - pass.middle.0).pow(2) + (k.1 - pass.middle.1).pow(2)).unwrap();
        let mut n = 0;
        for &(x, y) in &pass.tiles {
            if (x, y) == open { continue; }
            super::wall::reserve(world, z, x, y);
            n += 1;
        }
        WALLED.with(|g| g.borrow_mut().push((z.player, pass.middle.0, pass.middle.1)));
        notify(world, z, "kampf", mapWall, pass.middle.0, pass.middle.1, &format!("Pass {},{} bis auf eine Luecke zugemauert ({} Mauerkacheln)", pass.middle.0, pass.middle.1, n));
    }
}

/// Weltbild (nur Rust, Messung fuer den Abgleich Simulator/Original): einmal beim ersten Schritt alle Typwerte und
/// Koloniewerte, die die KI abfragt, als Spurzeile "art":"welt". Aendert nichts am Spiel.
pub fn world_view(world: &mut dyn World, z: &State, l: &Situation) {
    let _prof = super::helpers::profile::scope("ki::welt");   // op2-ki#47
    let pl = z.player;
    if WORLD_VIEW.with(|w| { let mut w = w.borrow_mut(); let old = w[(pl & 7) as usize]; w[(pl & 7) as usize] = true; old }) { return; }
    let mut p = Buffer::default();
    p.f(&format!("{{\"t\":{},\"art\":\"welt\",\"p\":{},\"typen\":{{", world.Tick(), pl));
    let mut first = true;
    // nur Typen mit Einheitendaten (tb::EINHEIT) -- UnitInfo fremder Nummern stuerzt im Original ab
    for e in super::tb::UNIT.iter() {
        let t = e.typ;
        let v = [world.GetHitPoints(t, pl), world.GetArmor(t, pl), world.GetOreCost(t, pl), world.GetRareOreCost(t, pl), world.GetWorkersRequired(t, pl),
            world.GetScientistsRequired(t, pl), world.GetPowerRequired(t, pl), world.GetWeaponRange(t, pl), world.GetProductionCapacity(t, pl),
            world.GetReloadTime(t, pl), world.GetPenetrationDamage(t, pl), world.GetConcussionDamage(t, pl), world.GetBuildTime(t, pl)];
        if v.iter().all(|&x| x == 0) { continue; }
        if !first { p.f(","); } first = false;
        p.f(&format!("\"{}\":{:?}", t, v));
    }
    p.f(&format!("}},\"kolonie\":{:?}", [world.Ore(pl), world.RareOre(pl), world.GetMaxOre(pl), world.GetMaxRareOre(pl), world.Workers(pl), world.Scientists(pl), world.Kids(pl),
        world.GetNumAvailableWorkers(pl), world.GetNumAvailableScientists(pl), world.GetAmountPowerGenerated(pl), world.GetAmountPowerConsumed(pl),
        world.GetAmountPowerAvailable(pl), world.GetNumIdleBuildings(pl), world.GetNumActiveBuildings(pl), world.GetNumUnpoweredStructures(pl),
        world.GetNumWorkersRequired(pl), world.GetNumScientistsRequired(pl), world.GetNumScientistsAssignedToResearch(pl), world.GetNetFoodProduction(pl),
        world.GetTotalResidenceCapacity(pl), world.GetTotalMedCenterCapacity(pl), world.GetTotalRecreationFacilityCapacity(pl), world.GetTotalForumCapacity(pl),
        world.MoraleLevel(pl), world.MoraleRaw(pl), world.FoodStored(pl)]));
    p.f(",\"lage\":"); p.str(&format!("{:?}", l));
    p.f(&format!(",\"zustand\":[{},{},{},{}]", z.threat, z.target_count_army, z.own_army, z.enemy_army));
    p.f(",\"einheiten\":[");
    let mut first = true;
    for q in 0..world.NoPlayers() {
        for u in world.PlayerUnitEnum(q) {
            let lo = world.Location(u);
            if !first { p.f(","); } first = false;
            p.f(&format!("[{},{},{},{},{},{},{}]", q, world.GetType(u), ed_x(world, z, lo), ed_y(world, z, lo), world.GetCurAction(u), world.GetDamage(u), world.GetCargo(u)));
        }
    }
    p.f("],\"techs\":[");
    for i in 0..world.GetTechCount() {
        let ti = world.GetTechInfo(i);
        if i > 0 { p.f(","); }
        let req: Vec<i32> = (0..ti.required.len()).map(|r| world.GetTechInfo(ti.required[r]).id).collect();
        p.f(&format!("[{},{},{},{},{},{},{},{:?},{}]", ti.id, ti.valid as i32, ti.category, ti.eden_cost, ti.plymouth_cost, ti.lab, ti.max_scientists, req,
            world.GetPlayerHasTech(i, pl) as i32));
    }
    p.f("],\"vorh\":[");
    for b in 0..=2i32 {
        let mut v = [Forecast::default(); 6];
        let n = super::research::area_targets(world, z, l, b, &mut v, 6);
        if b > 0 { p.f(","); }
        p.f(&format!("{:?}", (0..n as usize).map(|i| (v[i].id, (v[i].benefit * 10.0).round() / 10.0, v[i].cost)).collect::<Vec<_>>()).replace('(', "[").replace(')', "]"));
    }
    let mut tr = [Troop::default(); 16];
    let nt = super::research::troops(world, z, &mut tr, 16);
    p.f(&format!("],\"truppen\":{:?}", (0..nt as usize).map(|i| [tr[i].carrier, tr[i].weapon, tr[i].count]).collect::<Vec<_>>()));
    p.f("}");
    p.write(world);
}

/// Rust (PAR zugang): Kolonie-Raum (eigene Gebaeudeflaechen, Lastwagenwege Mine -> Schmelze) und feindliche Gebaeudeflaechen
/// in Editor-Kacheln.
pub fn colony_space(world: &mut dyn World, z: &State) -> (Vec<(i32, i32)>, Vec<(i32, i32)>) {
    let mut own: Vec<(i32, i32)> = Vec::new();
    let mut enemy: Vec<(i32, i32)> = Vec::new();
    for p in 0..world.NoPlayers() {
        let foreign = p != z.player && !world.IsAlliedTo(z.player, p);
        if p != z.player && !foreign { continue; }
        for &typ in BUILDING.iter() {
            for u in world.PlayerBuildingEnum(p, typ) {
                if !world.IsLive(u) { continue; }
                let lo = world.Location(u);
                let (ex, ey) = (ed_x(world, z, lo), ed_y(world, z, lo));
                let r = rectangle_around(world, typ, ex, ey);
                for y in r.y0..r.y0 + r.h { for x in r.x0..r.x0 + r.w { if foreign { enemy.push((x, y)); } else { own.push((x, y)); } } }
            }
        }
    }
    // Lastwagenwege: gerade Linie Mine -> Schmelze (die Lastwagen fahren ungefaehr so)
    for i in 0..MAX_MINES {
        let (m, s) = (z.mines_id[i], z.smelter_id[i]);
        if m == 0 || s == 0 || !world.IsLive(m) || !world.IsLive(s) { continue; }
        let (lm, ls) = (world.Location(m), world.Location(s));
        let (x0, y0, x1, y1) = (ed_x(world, z, lm), ed_y(world, z, lm), ed_x(world, z, ls), ed_y(world, z, ls));
        let n = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        for k in 0..=n { own.push((x0 + (x1 - x0) * k / n, y0 + (y1 - y0) * k / n)); }
    }
    (own, enemy)
}

/// Rust (PAR zugang, Nutzer 2026-11-17): die Wache auf die Zugaenge verteilen. Die Hauptwache steht hinter dem Zugang, den
/// der Feind am schnellsten erreicht (wachePunkt); die uebrigen Paesse (bis 3) bekommen eigene Gruppen, Anteil nach Breite und
/// Feindnaehe. Ist der Feind an einem Pass deutlich staerker, zieht die Gruppe fuer 1500 Ticks zur Basis zurueck.
pub fn access_guards(world: &mut dyn World, z: &mut State, base: Rect) {
    let Some(e) = chokepoint(world, z) else { return };
    let sp = (z.player & 7) as usize;
    let Some((df, b)) = TERRAIN.with(|g| g.borrow()[sp].as_ref().and_then(|x| x.g.as_ref().map(|g| (g.d_enemy.clone(), g.b)))) else { return };
    let d_enemy = |x: i32, y: i32| { let v = df[(y * b + x) as usize]; if v < 0 { 999 } else { v } };
    let mut passes: Vec<&super::terrain::Pass> = e.passes.iter().collect();
    passes.sort_by_key(|p| d_enemy(p.middle.0, p.middle.1));
    let weight = |p: &super::terrain::Pass| p.tiles.len() as f64 / (d_enemy(p.middle.0, p.middle.1) as f64 + 10.0);
    let sum: f64 = passes.iter().map(|p| weight(p)).sum();
    if sum <= 0.0 { return; }
    // Kaempfer in Hauptwache und Zugangsgruppen
    let mut total = 0;
    for v in world.GroupEnumerator(z.guard) { if world.IsLive(v) && fighters(world, v) { total += 1; } }
    // die Eingreifreserve wartet ohnehin daheim: sie gehoert mit in den Topf fuer die Zugaenge
    if z.reserve_at != 0 { for v in world.GroupEnumerator(z.intervene) { if world.IsLive(v) && fighters(world, v) { total += 1; } } }
    for j in 1..4 { if z.turn_at[j] != 0 { for v in world.GroupEnumerator(z.turn_group[j]) { if world.IsLive(v) && fighters(world, v) { total += 1; } } } }
    let t = world.Tick();
    let behind = par(z.player).eng_behind + 3.0;
    if t % 5000 < CYCLE {
        let cnt: Vec<i32> = (1..4).map(|j| if z.turn_at[j] != 0 { world.GroupEnumerator(z.turn_group[j]).into_iter().filter(|&v| world.IsLive(v)).count() as i32 } else { 0 }).collect();
        let target_count: Vec<i32> = (1..4).map(|j| passes.get(j).map_or(0, |p| (total as f64 * weight(p) / sum).floor() as i32)).collect();
        notify(world, z, "kampf", mapLynx, z.bx, z.by, &format!("Zugaenge: {} Paesse, Wache+Reserve {} Fahrzeuge, Zugangsgruppen {:?} (Soll {:?})", passes.len(), total, cnt, target_count));
    }
    for j in 1..4usize {
        let pass = passes.get(j);
        if z.turn_at[j] == 0 { if pass.is_none() { continue; } z.turn_group[j] = world.CreateFightGroup(z.player); z.turn_at[j] = 1; z.turn_x[j] = -1; }
        let g = z.turn_group[j];
        let target_count = pass.map_or(0, |p| (total as f64 * weight(p) / sum).floor() as i32);
        let members: Vec<Id> = world.GroupEnumerator(g).into_iter().filter(|&v| world.IsLive(v) && fighters(world, v)).collect();
        let mut n = members.len() as i32;
        // zu viele: zurueck in die Hauptwache
        for &v in members.iter() { if n <= target_count { break; } world.RemoveUnit(g, v); world.TakeUnit(z.guard, v); n -= 1; }
        // zu wenige: aus der Hauptwache
        if n < target_count {
            for source in [z.intervene, z.guard] {
                if source == z.intervene && z.reserve_at == 0 { continue; }
                let free: Vec<Id> = world.GroupEnumerator(source).into_iter().filter(|&v| world.IsLive(v) && fighters(world, v) && !world.IsBusy(v)).collect();
                for v in free { if n >= target_count { break; } world.RemoveUnit(source, v); world.TakeUnit(g, v); n += 1; }
            }
        }
        let Some(p) = pass else { continue };
        if n == 0 { continue; }
        // Rueckzug: Feind am Pass deutlich staerker als die Gruppe
        let mut own = 0; for v in world.GroupEnumerator(g) { if world.IsLive(v) { own += combat_value(world, v); } }
        let mut enemy = 0;
        for q in 0..world.NoPlayers() {
            if q == z.player || world.IsAlliedTo(z.player, q) { continue; }
            for u in world.PlayerVehicleEnum(q) {
                if !world.IsLive(u) { continue; }
                let lo = world.Location(u);
                let (ux, uy) = (ed_x(world, z, lo), ed_y(world, z, lo));
                if distance2(world, ux, uy, p.middle.0, p.middle.1) <= 10 * 10 { enemy += combat_value(world, u); }
            }
        }
        if enemy as f64 > own as f64 * 1.2 && t >= z.turn_back[j] {
            z.turn_back[j] = t + 1500; z.turn_x[j] = -2;
            let wait = Rect::new(engine(world, z, z.bx - 3, z.by - 3), engine(world, z, z.bx + 3, z.by + 3));
            super::combat::guards(world, g, wait, &[base], 1);
            notify(world, z, "kampf", mapLynx, p.middle.0, p.middle.1, &format!("Zugang {},{}: Feind zu stark ({} gegen {}) -- {} Fahrzeuge ziehen zur Basis", p.middle.0, p.middle.1, enemy, own, n));
            continue;
        }
        if t < z.turn_back[j] { continue; }
        if z.turn_x[j] == p.middle.0 && z.turn_y[j] == p.middle.1 { continue; }
        z.turn_x[j] = p.middle.0; z.turn_y[j] = p.middle.1;
        let wx = (p.middle.0 as f64 - p.to_enemy.0 * behind + 0.5) as i32;
        let wy = (p.middle.1 as f64 - p.to_enemy.1 * behind + 0.5) as i32;
        let (wx, wy) = (wx.clamp(3, z.width - 4), wy.clamp(3, z.height - 4));
        let wait = Rect::new(engine(world, z, wx - 2, wy - 2), engine(world, z, wx + 2, wy + 2));
        let protection = Rect::new(engine(world, z, p.middle.0 - 5, p.middle.1 - 5), engine(world, z, p.middle.0 + 5, p.middle.1 + 5));
        super::combat::guards(world, g, wait, &[protection], 1);
        notify(world, z, "kampf", mapLynx, wx, wy, &format!("Zugang {},{} ({} Kacheln breit): {} von {} Wachfahrzeugen", p.middle.0, p.middle.1, p.tiles.len(), n, total));
    }
}
