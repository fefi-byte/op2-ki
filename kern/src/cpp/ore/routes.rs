//! Gewoehnliches Erz: Mine anlegen (Surveyor, Robo-Miner), Erzrouten Mine -> Schmelze, Lastwagen je Route.
use super::*;
use super::super::*;
use super::{TECH_RARE_ORE, VALUE_LYNX, BUILDING, ix, exy};

/// C++: int lastwagenFuerAbstand(double kacheln)  (op2_ki.hpp:3335)
// Lastwagen je Erzroute aus der Entfernung Mine-Schmelze (Erztest): eine Fahrt ~300 + 60 Ticks je Kachel,
// eine Ladung ~500 Erz, die Schmelze verarbeitet hoechstens ~1400 Erz je 1000 Ticks.
pub fn truck_for_distance(world: &mut dyn World, tiles: f64) -> i32 {
    let trip = 300.0 + 60.0 * tiles;                 // Ticks je Fahrt
    let per_truck = (500 * 1000) as f64 / trip;             // Erz je 1000 Ticks und Lastwagen
    let n = (1400.0 / per_truck + 0.85) as i32;              // bis die Schmelze (fast) ausgelastet ist
    if n < 1 { 1 } else if n > 8 { 8 } else { n }
}

/// C++: int lastwagenSoll(const Zustand& z, int i)  (op2_ki.hpp:3341)
pub fn truck_target_count(world: &mut dyn World, z: &State, i: i32) -> i32 {
    let i = i as usize;
    if z.mines_id[i] == 0 || z.smelter_id[i] == 0 { return 2; }
    let m: Id = z.mines_id[i];
    let s: Id = z.smelter_id[i];
    if !world.IsLive(m) || !world.IsLive(s) { return 2; }
    let ml = world.Location(m);
    let sl = world.Location(s);
    let d = (distance2(world, ml.x, ml.y, sl.x, sl.y) as f64).sqrt();
    truck_for_distance(world, d)
}

/// C++: bool lastwagenVergeben(Zustand& z, int id)  (op2_ki.hpp:3349)
pub fn truck_assigned(world: &mut dyn World, z: &mut State, id: i32) -> bool {
    for i in 0..MAX_MINES {
        if z.mines_id[i] == 0 { continue; }
        for v in world.GroupEnumerator(z.mines_group[i]) { if v == id { return true; } }
    }
    for i in 0..2 {
        if z.rare_mine_id[i] == 0 { continue; }
        for v in world.GroupEnumerator(z.rare_group[i]) { if v == id { return true; } }
    }
    false
}

/// C++: void erz(Zustand& z, const Lage& l)  (op2_ki.hpp:3365)
/// Ergebnis der Routensuche fuer eine Schmelze
pub(super) enum Route { Skipped, NoSite, Group(usize) }

/// C++: void erz(Zustand& z, const Lage& l). Rust 2026-11-18 in Schritte aufgeteilt (Verhalten gleich).
pub fn ore(world: &mut dyn World, z: &mut State, l: &Situation) {
    let p = z.player;
    let t = world.Tick();
    // Ziel: naechste freie Bake. Der Surveyor faehrt hin und vermisst; der Miner baut, sobald sie vermessen ist --
    // oder ohne, wenn es keinen Surveyor gibt oder er zu lange braucht.
    mine_done_notify(world, z, l);
    beacons_capture(world, z, t);
    ore_probe(world, z, p, t);
    if l.bld[ix(mapCommonOreMine)] < MAX_MINES as i32 { mine_create(world, z, p, t); }
    ore_routes(world, z, p);
}

/// Nur die Routen halten (Bereichsstufe Halten, z. B. Aussenposten: seine Mine baut seine Bauliste): Seltenerz-Routen, dann
/// Erzrouten -- dieselbe Reihenfolge wie seltenErz + erz
pub fn only_routes(world: &mut dyn World, z: &mut State, l: &Situation) {
    if l.bld[ix(mapRareOreSmelter)] > 0 { super::rare::routes_rare(world, z, z.player); }
    ore_routes(world, z, z.player);
}

/// Erzrouten: jede fertige Schmelze eine Mine, Lastwagen je Route
pub(super) fn ore_routes(world: &mut dyn World, z: &mut State, p: i32) {
    // 3) Erzrouten: jede fertige Schmelze bekommt eine Mine, eine Mine versorgt bis zu 2 Schmelzen.
    //    Je Route eine MiningGroup mit zwei Lastwagen.
    let mut smelters: Vec<Id> = Vec::new();
    for u in world.PlayerBuildingEnum(p, mapCommonOreSmelter) {
        if smelters.len() >= MAX_MINES { break; }
        // nur lebende (wie C++): eine gerade zerstoerte Schmelze steht noch in der Liste
        if world.IsLive(u) && world.GetCurAction(u) != moObjWait && world.GetCurAction(u) != moDevelop { smelters.push(u); }
    }
    let mut mines: Vec<Id> = Vec::new();
    for u in world.PlayerBuildingEnum(p, mapCommonOreMine) {
        if mines.len() >= MAX_MINES { break; }
        if world.IsLive(u) && world.GetCurAction(u) != moDevelop && world.GetCurAction(u) != moObjWait { mines.push(u); }
    }
    let ns = smelters.len();
    let nm = mines.len();
    routes_dissolve(world, z, &smelters, &mines);
    if ns == 0 || nm == 0 { return; }   // erst nach dem Aufloesen (wie C++)
    for k in 0..ns {
        let gu = match smelter_route(world, z, p, &smelters, &mines, k) { Route::Group(g) => g, Route::Skipped => continue, Route::NoSite => break };
        truck_allocate(world, z, p, gu);
    }
}

/// Meldung, wenn eine neue Mine steht
pub(super) fn mine_done_notify(world: &mut dyn World, z: &mut State, l: &Situation) {
    if l.bld[ix(mapCommonOreMine)] > z.mines_seen {
        let txt = format!("Mine steht ({}) -- Weg {} hat funktioniert", l.bld[ix(mapCommonOreMine)], z.miner_path);
        notify(world, z, "fertig", mapCommonOreMine, z.bx, z.by, &txt);
    }
    z.mines_seen = l.bld[ix(mapCommonOreMine)];
}

/// Zielpunkt fuer den Minenbau (Ecke unten rechts der 2x1-Grundflaeche mit Rand): Bake rechts wie bisher. PAR mineSeite
/// (2026-11-21): ist der Rand dort nicht befahrbar, die Bake links -- die Engine nimmt die Bake unter jeder der beiden
/// Kacheln. ml2_10 Bake 75,102: Randkachel 73,101 ist Fels, "can't build here", Platz 1 bekam seine nahe Mine nie.
pub fn mines_corner(world: &mut dyn World, z: &State, bl: Loc) -> Loc {
    let right = Loc::new(bl.x + 1, bl.y + 1);
    let (ex, ey) = (ed_x(world, z, bl), ed_y(world, z, bl));
    let free = |world: &mut dyn World, x0: i32| -> bool {
        for y in (ey - 1)..=(ey + 1) { for x in x0..=(x0 + 3) {
            if !on_map(world, z, x, y, 0) { return false; }
            let c = cell(world, z, x, y);
            if !cell_passable(world, c) { return false; }
        } }
        true
    };
    if free(world, ex - 2) { return right; }
    if free(world, ex - 1) {
        notify(world, z, "mine", mapCommonOreMine, ex, ey, "Mine mit der Bake links: rechts ist der Rand nicht befahrbar");
        return Loc::new(bl.x + 2, bl.y + 1);
    }
    right
}

/// Erzbaken der Karte erfassen (alle 5000 Ticks, hoechstens 32)
pub fn beacons_capture(world: &mut dyn World, z: &mut State, t: i32) {
    if z.kb_status == 0 || t - z.kb_status > 5000 {
        z.kb_status = if t > 0 { t } else { 1 };
        z.kb_n = 0;
        let until = highest_unit(world);
        let mut id = 1;
        while id <= until && z.kb_n < 32 {
            let u: Id = id;
            id += 1;
            if !world.IsLive(u) || world.GetType(u) != mapMiningBeacon { continue; }
            let bl = world.Location(u);
            let (x, y) = exy(world, z, bl);
            z.kb_x[z.kb_n as usize] = x as i16;
            z.kb_y[z.kb_n as usize] = y as i16;
            z.kb_n += 1;
        }
    }
}

/// Sonde (PAR sonde): Minen, Schmelzen, Zielbake in die Spur
pub(super) fn ore_probe(world: &mut dyn World, z: &mut State, p: i32, t: i32) {
    let probe_at = par(z.player).probe;
    if probe_at > 0.0 && (t % 100 < CYCLE || (probe_at >= 2.0 && (t as f64) >= probe_at && (t as f64) < probe_at + 600.0)) {
        let v: Vec<(i32, i32, bool)> = world.PlayerBuildingEnum(p, mapCommonOreMine).into_iter().map(|u| (u, world.GetCurAction(u), world.IsLive(u))).collect();
        let s2: Vec<(i32, i32, bool)> = world.PlayerBuildingEnum(p, mapCommonOreSmelter).into_iter().map(|u| (u, world.GetCurAction(u), world.IsLive(u))).collect();
        notify(world, z, "sonde", mapNone, 0, 0, &format!("Sonde Minen {:?} Schmelzen {:?}", v, s2));
    }
    if par(z.player).probe > 0.0 && (t % 100 < CYCLE || (probe_at >= 2.0 && (t as f64) >= probe_at && (t as f64) < probe_at + 600.0)) && z.beacon_target > 0 {
        let lo = world.Location(z.beacon_target);
        let v: Vec<(i32, i32, i32, i32)> = world.LocationEnumerator(lo).into_iter().map(|u| (u, world.GetType(u), world.OwnerID(u), world.GetCurAction(u))).collect();
        let w: Vec<(i32, i32)> = world.InRangeEnumerator(lo, 1).into_iter().map(|u| (u, world.GetType(u))).collect();
        let txt = format!("Sonde Bake {} bei {},{}: LocationEnumerator {:?}, InRange1 {:?}, mineAuf {}", z.beacon_target, lo.x, lo.y, v, w, mine_on(world, lo));
        notify(world, z, "sonde", mapNone, lo.x, lo.y, &txt);
    }
    if probe_at >= 2.0 && (t as f64) >= probe_at && (t as f64) < probe_at + 600.0 {
        let until = highest_unit(world);
        let mut v = Vec::new();
        for id in 1..=until {
            if !world.IsLive(id) || world.GetType(id) != mapMiningBeacon { continue; }
            let lo = world.Location(id);
            let locked = (0..8).any(|i| z.lock_beacon[i] == id && t < z.lock_until[i]);
            v.push(format!("{}:{}{}{}", id, world.GetOreType(id), if mine_on(world, lo) { "M" } else { "" }, if locked { "S" } else { "" }));
        }
        notify(world, z, "sonde", mapNone, 0, 0, &format!("Sonde Baken ziel {} [{}]", z.beacon_target, v.join(" ")));
    }
}

/// Naechste freie Bake waehlen, vermessen lassen und den Robo-Miner einsetzen
pub(super) fn mine_create(world: &mut dyn World, z: &mut State, p: i32, t: i32) {
    let f = beacon_search(world, z, 0);
    if f.best == 0 {
        if rare(world, z, 8, 5000) {
            let txt = format!("keine freie Erz-Bake (gesehen {}, gewoehnlich {}, frei {}, Einheiten bis {})",
                              f.seen, f.common, f.free, f.units);
            notify(world, z, "warte", mapMiningBeacon, z.bx, z.by, &txt);
        }
    } else {
        let b: Id = f.best;
        let bl = world.Location(b);
        let (blx, bly) = exy(world, z, bl);
        if z.beacon_target != b {
            z.beacon_target = b; z.beacon_since = t;
            let mut known = false;
            let mut bb = b;
            let bars = beacons_bars(world, z, &mut bb, Some(&mut known));
            let txt = format!("Bake {} gewaehlt: {} Balken{}, Wert {:.2} (gesehen {}, frei {})",
                              b, bars, if known { "" } else { " (erwartet, unvermessen)" }, f.value, f.seen, f.free);
            notify(world, z, "info", mapMiningBeacon, blx, bly, &txt);
        }
        let surveyed = (world.GetSurveyedBy(b) & (1 << p)) != 0;
        let (s, surveyor) = surveyor_lead(world, z, p, &f, b, bl, blx, bly, surveyed);
        explore(world, z, p, s, f.unsurveyed);
        miner_deploy(world, z, p, t, b, bl, blx, bly, surveyed, surveyor);
    }
}

/// Missionsmodus, Rolle Kolonie: weitere untaetige Vermesser erkunden die Umgebung -- je zur naechsten unvermessenen Bake,
/// die nicht das Ziel des ersten Vermessers ist und nicht naeher am Feind liegt als an der eigenen Basis
fn explore(world: &mut dyn World, z: &mut State, p: i32, first: Id, already_target: Id) {
    if !super::super::mode::behavior_of(z).scout || !rare(world, z, 12, 600) { return; }
    let other: Vec<Id> = world.PlayerVehicleEnum(p).into_iter()
        .filter(|&u| u != first && world.GetType(u) == mapRoboSurveyor && world.IsLive(u) && !world.IsBusy(u) && world.GetCurAction(u) == moDone).collect();
    if other.is_empty() { return; }
    let mut beacons: Vec<(Id, Loc)> = Vec::new();
    let until = highest_unit(world);
    for id in 1..=until {
        let u: Id = id;
        if !world.IsLive(u) || world.GetType(u) != mapMiningBeacon || u == already_target { continue; }
        if world.GetSurveyedBy(u) & (1 << p) != 0 { continue; }
        let lo = world.Location(u); let (bx, by) = exy(world, z, lo);
        if z.enemy_bld != 0 && distance2(world, bx, by, z.enemy_x, z.enemy_y) < distance2(world, bx, by, z.bx, z.by) { continue; }
        beacons.push((u, lo));
    }
    for s in other {
        let sl = world.Location(s);
        let Some(&(u, lo)) = beacons.iter().min_by_key(|(_, lo)| distance2(world, sl.x, sl.y, lo.x, lo.y)) else { return };
        let mut there = lo; if distance2(world, sl.x, sl.y, lo.x, lo.y) > 2 { there.x += 1; }   // erst daneben, dann drauf
        world.DoMove(s, there);
        beacons.retain(|b| b.0 != u);
        let (bx, by) = exy(world, z, lo);
        notify(world, z, "vermessen", mapRoboSurveyor, bx, by, &format!("Kolonie: Vermesser {} erkundet die Bake bei {},{}", s, bx, by));
    }
}

/// Surveyor: zur Zielbake (bis sie vermessen ist), danach die naechste unvermessene Bake
#[allow(clippy::too_many_arguments)]
pub(super) fn surveyor_lead(world: &mut dyn World, z: &mut State, p: i32, f: &BeaconsFind, b: Id, bl: Loc, blx: i32, bly: i32, surveyed: bool) -> (Id, bool) {
    // Surveyor
    let mut s: Id = 0;
    let mut surveyor = false;
    for u in world.PlayerVehicleEnum(p) { if world.GetType(u) == mapRoboSurveyor { s = u; surveyor = true; break; } }
    // Ziel schon vermessen: der Surveyor vermisst die naechste unvermessene Bake
    if surveyed && surveyor && f.unsurveyed != 0 && !world.IsBusy(s) && world.GetCurAction(s) == moDone && rare(world, z, 11, 600) {
        let ul = world.Location(f.unsurveyed);
        let sl2 = world.Location(s);
        let mut there = ul;
        if distance2(world, sl2.x, sl2.y, ul.x, ul.y) > 2 { there.x += 1; }   // erst daneben, dann drauf
        world.DoMove(s, there);
        let (ux, uy) = exy(world, z, ul);
        let txt = format!("Surveyor {} vermisst die naechste Bake (Ertrag noch unbekannt)", s);
        notify(world, z, "vermessen", mapMiningBeacon, ux, uy, &txt);
    }
    if !surveyed && surveyor && !world.IsBusy(s) && world.GetCurAction(s) == moDone && rare(world, z, 9, 400) {
        let sl = world.Location(s);
        let there = distance2(world, sl.x, sl.y, bl.x, bl.y) <= 2;
        let mut target = bl;
        if !there { target.x += 1; }
        world.DoMove(s, target);
        let txt = if there { format!("Surveyor {} steht an der Bake, noch nicht vermessen -- faehrt drauf", s) }
                  else { format!("Surveyor {} faehrt zur Bake", s) };
        notify(world, z, "vermessen", mapMiningBeacon, blx, bly, &txt);
    }
    (s, surveyor)
}

/// Miner. HFLs DoDeployMiner faehrt nur hin; DoBuild mit der beim ConVec gemessenen Lesart baut die Mine.
/// Die BuildingGroup bleibt als Rueckfall; schlagen alle Wege fehl, wird die Bake gesperrt.
#[allow(clippy::too_many_arguments)]
pub(super) fn miner_deploy(world: &mut dyn World, z: &mut State, p: i32, t: i32, b: Id, bl: Loc, blx: i32, bly: i32, surveyed: bool, surveyor: bool) {
    let m: Id = z.beacon_miner;
    let miner_alive = z.beacon_miner != 0 && world.IsLive(m) && world.GetType(m) == mapRoboMiner;
    let miner_at_plant = miner_alive && (world.IsBusy(m) || world.GetCurAction(m) != moDone);
    let may = surveyed || !surveyor || t - z.beacon_since > 1200;
    let group_works = z.miner_path == 2 && z.mines_build_at != 0 && world.TotalUnitCount(z.mines_build) > 0;
    if group_works && t - z.miner_since > 3000 {
        // Weg 1 und Weg 2 erfolglos: an dieser Bake geht es nicht -- Miner frei, Bake sperren
        if miner_alive { world.RemoveUnit(z.mines_build, m); }
        world.Destroy(z.mines_build); z.mines_build_at = 0;                      // alter Bauauftrag darf nicht mitwandern
        let mut k = 0usize;
        for i in 1..8 { if z.lock_until[i] < z.lock_until[k] { k = i; } }
        z.lock_beacon[k] = b; z.lock_until[k] = t + 40000;
        let txt = format!("Mine an Bake {} kommt nicht zustande -- Bake bis Tick {} gesperrt, naechste Bake", b, z.lock_until[k]);
        notify(world, z, "fehler", mapCommonOreMine, blx, bly, &txt);
        z.miner_path = 1; z.beacon_target = 0; z.beacon_miner = 0;
        if miner_alive { world.DoStop(m); }
    } else if group_works {
        if rare(world, z, 10, 2000) {
            let txt = format!("BuildingGroup soll den Miner einsetzen ({} Einheiten)", world.TotalUnitCount(z.mines_build));
            notify(world, z, "warte", mapCommonOreMine, blx, bly, &txt);
        }
    } else if may && !miner_at_plant {
        // >= : der Einsatz laeuft alle 300 Ticks; mit > kam nie ein anderer Weg, nur derselbe Befehl erneut (mp4_41)
        if miner_alive && t - z.miner_since >= 300 {
            let txt = format!("Robo-Miner {} steht, Mine nicht gebaut (Weg {}, vermessen: {})",
                              m, z.miner_path, if surveyed { "ja" } else { "nein" });
            notify(world, z, "fehler", mapCommonOreMine, blx, bly, &txt);
            z.miner_path = if z.miner_path == 1 { 2 } else if z.miner_path == 2 { 0 } else { 1 };
        }
        // der vorgefahrene Miner zuerst (steht schon an der Bake)
        let mut miner = world.PlayerVehicleEnum(p);
        if let Some(i) = miner.iter().position(|&u| u == z.miner_before) { let v = miner.remove(i); miner.insert(0, v); }
        for u in miner {
            // der vorgefahrene Miner zaehlt auch, solange er noch faehrt: sein einziger Auftrag ist das Vorfahren, und
            // bleibt er unterwegs haengen, waere er sonst fuer immer "beschaeftigt" (mp2_05: nie eine Mine)
            if world.GetType(u) != mapRoboMiner || (world.IsBusy(u) && u != z.miner_before) { continue; }
            if u == z.rare_miner { continue; }                              // fuer Seltenerz reserviert
            if u == z.beacon_miner && t - z.miner_since < 300 { break; }           // gleicher Auftrag, kurz warten
            let path: &str;
            if z.miner_path == 1 {
                // wie beim ConVec: Zielpunkt = Ecke unten rechts der Grundflaeche (2x1, Bake rechts) mit Rand
                let corner = mines_corner(world, z, bl); world.DoBuild(u, mapCommonOreMine, corner);
                path = "Weg 1: DoBuild";
            } else if z.miner_path == 2 {
                if z.mines_build_at == 0 {
                    z.mines_build = world.CreateBuildingGroup(p);
                    let a = engine(world, z, z.bx - 3, z.by + 6);
                    let c = engine(world, z, z.bx + 3, z.by + 9);
                    let rest = Rect::new(a, c);
                    world.SetRect(z.mines_build, rest);
                    z.mines_build_at = 1;
                }
                world.TakeUnit(z.mines_build, u);
                let place = bl;
                world.RecordBuilding(z.mines_build, place, mapCommonOreMine, mapNone);
                path = "Weg 2: BuildingGroup";
            } else {
                world.DoDeployMiner(u, bl);
                path = "Weg 0: HFL DoDeployMiner";
            }
            z.beacon_miner = u; z.miner_since = t; z.miner_before = 0;
            truck_drive_up(world, z, p, b, bl);
            let txt = format!("Robo-Miner {} baut Mine ({}, {})", u, path,
                              if surveyed { "Bake vermessen" } else if surveyor { "Surveyor braucht zu lange" } else { "ohne Surveyor" });
            notify(world, z, "mine", mapCommonOreMine, blx, bly, &txt);
            break;
        }
    } else if !may && !miner_at_plant && !group_works {
        // Vermessung laeuft: ein freier Robo-Miner faehrt schon zur Bake und wartet dort (spart den Anfahrtsweg)
        let before = z.miner_before;
        let before_alive = before != 0 && world.IsLive(before) && world.GetType(before) == mapRoboMiner;
        if !before_alive {
            for u in world.PlayerVehicleEnum(p) {
                if world.GetType(u) != mapRoboMiner || world.IsBusy(u) || world.GetCurAction(u) != moDone || u == z.rare_miner { continue; }
                world.DoMove(u, Loc::new(bl.x + 2, bl.y + 2));
                z.miner_before = u;
                notify(world, z, "mine", mapRoboMiner, blx, bly, &format!("Robo-Miner {} faehrt schon zur Bake, waehrend sie vermessen wird", u));
                break;
            }
        }
    }
}

/// Mine geht in Bau: bis zu zwei freie Lastwagen fahren schon zur Bake (zugeteilt werden sie, wenn die Mine steht)
fn truck_drive_up(world: &mut dyn World, z: &mut State, p: i32, b: Id, bl: Loc) {
    if z.truck_before_beacon == b { return; }
    z.truck_before_beacon = b;
    let mut n = 0;
    for u in world.PlayerVehicleEnum(p) {
        if n >= 2 { break; }
        if world.GetType(u) != mapCargoTruck || world.IsBusy(u) || !world.IsLive(u) || world.GetCurAction(u) != moDone { continue; }
        if truck_assigned(world, z, u) { continue; }
        world.DoMove(u, Loc::new(bl.x + 3, bl.y + 2 + n));
        z.truck_before[n as usize] = u;
        n += 1;
    }
    if n > 0 {
        let (bx, by) = exy(world, z, bl);
        notify(world, z, "mine", mapCargoTruck, bx, by, &format!("{} Lastwagen fahren schon zur neuen Mine", n));
    }
}

/// Routen, deren Mine oder Schmelze nicht mehr steht, aufloesen -- die Lastwagen vorher aus der Gruppe nehmen
pub(super) fn routes_dissolve(world: &mut dyn World, z: &mut State, smelters: &[Id], mines: &[Id]) {
    let (ns, nm) = (smelters.len(), mines.len());
    hint(world, z, "ki::erz/routen-pruefen");
    for i in 0..MAX_MINES {
        if z.mines_id[i] == 0 { continue; }
        let mut m = false;
        let mut sm = false;
        for k in 0..nm { if mines[k] == z.mines_id[i] { m = true; } }
        for k in 0..ns { if smelters[k] == z.smelter_id[i] { sm = true; } }
        if !m || !sm {
            hint(world, z, "ki::erz/route-aufloesen");
            let mut out: Vec<Id> = Vec::new();
            // nur lebende Lastwagen herausnehmen
            for v in world.GroupEnumerator(z.mines_group[i]) {
                if out.len() >= 8 { break; }
                if world.IsLive(v) && world.GetType(v) == mapCargoTruck { out.push(v); }
            }
            let nr = out.len() as i32;
            for &r in &out { world.RemoveUnit(z.mines_group[i], r); }
            z.mines_id[i] = 0; z.smelter_id[i] = 0;
            let txt = format!("Erzroute aufgeloest ({} zerstoert), {} Lastwagen frei", if !m { "Mine" } else { "Schmelze" }, nr);
            notify(world, z, "mine", mapCommonOreMine, z.bx, z.by, &txt);
        }
    }
}

/// Route der Schmelze k: bestehende Gruppe oder neue Route zur Mine mit den wenigsten Routen (hoechstens 2)
pub(super) fn smelter_route(world: &mut dyn World, z: &mut State, p: i32, smelters: &[Id], mines: &[Id], k: usize) -> Route {
    let nm = mines.len();
    let mut g: i32 = -1;
    for i in 0..MAX_MINES { if z.mines_id[i] != 0 && z.smelter_id[i] == smelters[k] { g = i as i32; } }
    if g < 0 {
        // Mine mit den wenigsten Routen (hoechstens 2), bei Gleichstand die naechste
        let mut best: i32 = -1;
        let mut best_n = 3;
        let mut best_d = 1 << 30;
        if !world.IsLive(smelters[k]) { return Route::Skipped; }              // gerade zerstoert
        hint(world, z, "ki::erz/route-suchen");
        let sl = world.Location(smelters[k]);
        for m in 0..nm {
            let mut n = 0;
            for i in 0..MAX_MINES { if z.mines_id[i] == mines[m] { n += 1; } }
            if !world.IsLive(mines[m]) { continue; }
            let ml = world.Location(mines[m]);
            let d = distance2(world, ml.x, ml.y, sl.x, sl.y);
            // Erweiterung Zweitbasis (Rust): die naechste Mine, nicht die mit den wenigsten Routen (sonst faehrt die
            // Schmelze der Zweitbasis zur Mine der Hauptbasis)
            let zb = par(z.player).second_base > 0.0 || super::super::mode::behavior_of(z).bases_separate;
            if n < 2 && (if zb { d < best_d } else { n < best_n || (n == best_n && d < best_d) }) { best = m as i32; best_n = n; best_d = d; }
        }
        if best < 0 { return Route::Skipped; }                                     // jede Mine hat schon zwei Schmelzen
        // Nicht mitten im Gefecht: Mine/Schmelze schwer beschaedigt oder Feind in der Naehe -> spaeter
        {
            let mut danger = false;
            let pr: [Id; 2] = [mines[best as usize], smelters[k]];
            for &u2 in pr.iter() {
                let hp = world.GetHitPoints(world.GetType(u2), p);
                if !world.IsLive(u2) || (hp > 0 && world.GetDamage(u2) * 2 > hp) { danger = true; }
                let lo = world.Location(u2);
                for f in 0..z.enemy_pos_n as usize {
                    let (ox, oy) = exy(world, z, lo);
                    if distance2(world, z.enemy_pos_x[f], z.enemy_pos_y[f], ox, oy) < 12 * 12 { danger = true; }
                }
            }
            if danger { return Route::Skipped; }
        }
        for i in 0..MAX_MINES { if z.mines_id[i] == 0 { g = i as i32; break; } }
        if g < 0 { return Route::NoSite; }
        hint(world, z, "ki::erz/route-anlegen");
        let gu = g as usize;
        z.mines_group[gu] = world.CreateMiningGroup(p);
        z.mines_id[gu] = mines[best as usize];
        z.smelter_id[gu] = smelters[k];
        let ml = world.Location(mines[best as usize]);
        let area = Rect::new(Loc::new(sl.x - 3, sl.y - 3), Loc::new(sl.x + 3, sl.y + 3));
        world.Setup(z.mines_group[gu], ml, sl, area);
        let (mx, my) = exy(world, z, ml);
        let (sx, sy) = exy(world, z, sl);
        let txt = format!("Erzroute Mine {},{} -> Schmelze {},{} ({}. Route dieser Mine)", mx, my, sx, sy, best_n + 1);
        notify(world, z, "mine", mapCommonOreMine, mx, my, &txt);
    }
    Route::Group(g as usize)
}

/// Lastwagen je Route nach Entfernung (gemessen, lastwagenSoll)
pub(super) fn truck_allocate(world: &mut dyn World, z: &mut State, p: i32, gu: usize) {
    hint(world, z, "ki::erz/lastwagen");
    let g = gu as i32;
    let has = world.TotalUnitCount(z.mines_group[gu]);
    let target_count = truck_target_count(world, z, g);
    if has < target_count {
        // die zur Mine vorgefahrenen zuerst, auch wenn sie noch fahren: ihr einziger Auftrag ist das Vorfahren, und bleiben
        // sie an der Mine haengen, waeren sie sonst fuer immer "beschaeftigt" (mp2_05: Route ohne Lastwagen, kein Erz)
        let mut truck = truck_candidates(world, z, p);
        // Missionsmodus: der naechste Lastwagen zuerst (die zweite Basis baut ihre eigenen); ebenso die Zweitbasis mit geteilter Gruppe
        if super::super::mode::behavior_of(z).bases_separate || is_second(z) { let sl = world.Location(z.smelter_id[gu]); truck.sort_by_key(|&u| { let ul = world.Location(u); distance2(world, ul.x, ul.y, sl.x, sl.y) }); }
        for &v in z.truck_before.iter().rev() { if let Some(i) = truck.iter().position(|&u| u == v && v != 0) { let x = truck.remove(i); truck.insert(0, x); } }
        for u in truck {
            let before = u != 0 && z.truck_before.contains(&u);
            if world.GetType(u) != mapCargoTruck || (world.IsBusy(u) && !before) || !world.IsLive(u) { continue; }
            if truck_assigned(world, z, u) { continue; }
            for v in z.truck_before.iter_mut() { if *v == u { *v = 0; } }
            world.TakeUnit(z.mines_group[gu], u);
            let ul = world.Location(u);
            let (ux, uy) = exy(world, z, ul);
            let txt = format!("Lastwagen {} faehrt Erz", u);
            notify(world, z, "mine", mapCargoTruck, ux, uy, &txt);
            break;
        }
    }
}

/// Lastwagen, die die gerade bearbeitete Basis fuer ihre Routen nehmen kann: die sie sieht. Die automatische Zweitbasis
/// (geteilte Gruppe, BASIS_ZWEIT) baut keine Fahrzeuge -- sie nimmt freie des Spielers, die keiner Route einer anderen Basis
/// gehoeren (die Startbasis baut die Lastwagen fuer alle Routen, ihre Lage zaehlt die Schmelzen und Minen aller Basen).
pub fn truck_candidates(world: &mut dyn World, z: &State, p: i32) -> Vec<Id> {
    if !is_second(z) { return world.PlayerVehicleEnum(p); }
    let all = super::super::base_world::without_sight(|| world.PlayerVehicleEnum(p));
    let a = base_num(z);
    let mut foreign: Vec<Id> = Vec::new();
    for j in 0..count_bases(z) {
        if j == a { continue; }
        let b = if j == 0 { &z.bases[a] } else { &z.bases[j] };
        for i in 0..MAX_MINES { if b.mines_id[i] != 0 { foreign.extend(world.GroupEnumerator(b.mines_group[i])); } }
        for i in 0..2 { if b.rare_mine_id[i] != 0 { foreign.extend(world.GroupEnumerator(b.rare_group[i])); } }
    }
    all.into_iter().filter(|&u| world.GetType(u) == mapCargoTruck && !foreign.contains(&u)).collect()
}

/// C++: bool seltenAktiv(const Zustand& z)  (op2_ki.hpp:3585)
// Seltenerz abbauen: fuers Satellitenziel oder sobald das gewaehlte Kampffahrzeug Seltenerz kostet.
pub fn rare_active(world: &mut dyn World, z: &State) -> bool {
    if !has_tech(world, z, TECH_RARE_ORE) { return false; }
    if z.target == 1 && z.target_reached == 0 { return true; }
    if emp_possible(world, z) && emp_pays_off(world, z, None) { return true; }   // EMP-Rakete kostet 1500 Seltenerz
    if super::super::second_base::rare_for_order(world, z) > 0 { return true; }   // Befehl/Zweitbasis wartet darauf (op2-ki#27)
    rare_wanted(world, z)
}
