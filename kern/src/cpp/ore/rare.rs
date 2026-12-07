//! Seltenerz: Seltenerz-Mine anlegen und Routen zur Seltenerz-Schmelze.
use super::*;
use super::super::*;
use super::{TECH_RARE_ORE, VALUE_LYNX, BUILDING, ix, exy};

/// C++: void seltenErz(Zustand& z, const Lage& l)  (op2_ki.hpp:3592)
/// C++: void seltenErz(Zustand& z, const Lage& l). Seltenerz-Mine anlegen, Routen zur Seltenerz-Schmelze.
/// Rust 2026-11-18 aufgeteilt (Verhalten gleich).
pub fn rare_ore(world: &mut dyn World, z: &mut State, l: &Situation) {
    if l.bld[ix(mapRareOreSmelter)] == 0 { return; }        // Mine erst, wenn die Schmelze steht
    let p = z.player;
    let t = world.Tick();
    // Missionsmodus: jede Basis ihre eigene Seltenerz-Mine (die der zweiten Basis zaehlt daheim nicht mit), jede Mine zur
    // naechsten Seltenerz-Schmelze
    let mission = super::super::mode::behavior_of(z).bases_separate;
    let mine_home = if mission {
        let r2 = { let r = par(p).mines_radius.max(35.0); (r * r) as i32 };
        world.PlayerBuildingEnum(p, mapRareOreMine).into_iter().any(|m| { let ml = world.Location(m); let (mx, my) = exy(world, z, ml); distance2(world, mx, my, z.bx, z.by) <= r2 })
    } else { l.bld[ix(mapRareOreMine)] > 0 };
    if !mine_home { rare_mine_create(world, z, l, p, t); }
    routes_rare(world, z, p);
}

/// Mine -> Seltenerz-Schmelze, zwei Lastwagen je Mine
pub(super) fn routes_rare(world: &mut dyn World, z: &mut State, p: i32) {
    let mission = super::super::mode::behavior_of(z).bases_separate;
    let all = world.PlayerBuildingEnum(p, mapRareOreSmelter);
    let smelter: Id = all.first().copied().unwrap_or(0);
    if smelter == 0 { return; }
    let mines = rare_mines_the_base(world, p);
    // Mine, die jetzt einer anderen Basis gehoert (deren Seltenerz-Schmelze liegt naeher): Route freigeben, die Lastwagen
    // werden frei (nur mit mehreren Basen; eine tote Mine behaelt ihren Platz wie bisher)
    for i in 0..2 {
        let m = z.rare_mine_id[i];
        if m == 0 || !world.IsLive(m) || world.GetType(m) != mapRareOreMine || mines.contains(&m) { continue; }
        for v in world.GroupEnumerator(z.rare_group[i]) { world.RemoveUnit(z.rare_group[i], v); }
        z.rare_mine_id[i] = 0; z.rare_smelter_id[i] = 0;
        let ml = world.Location(m);
        let (mx, my) = exy(world, z, ml);
        notify(world, z, "mine", mapRareOreMine, mx, my, "Seltenerz-Mine gehoert jetzt der Basis mit der naeheren Seltenerz-Schmelze");
    }
    for mine in mines {
        let target = if mission {
            let ml = world.Location(mine);
            all.iter().copied().min_by_key(|&s| { let sl = world.Location(s); distance2(world, ml.x, ml.y, sl.x, sl.y) }).unwrap_or(smelter)
        } else { smelter };
        if !rare_route(world, z, p, mine, target) { break; }
    }
}

/// Seltenerz-Minen, die die gerade bearbeitete Basis fuehrt (op2-ki#29): jede Mine des Spielers gehoert der Basis mit der
/// naechsten Seltenerz-Schmelze -- nicht der, in deren Gebiet sie steht. Sonst sah die Startbasis eine Mine im Gebiet einer
/// belieferten Basis nicht (Sicht je Basis), diese ohne Seltenerz-Schmelze schloss sie nie an, und die Startbasis legte an
/// derselben Bake immer neue Minen an (gross_5 Seed 6). Ohne Seltenerz-Schmelze beim Spieler: die Minen, die die Basis sieht.
/// Mit nur einer Basis sind das genau ihre Minen in derselben Reihenfolge.
pub fn rare_mines_the_base(world: &mut dyn World, p: i32) -> Vec<Id> {
    let sight = world.PlayerBuildingEnum(p, mapRareOreMine);
    let (all_m, all_s) = super::super::base_world::without_sight(|| (world.PlayerBuildingEnum(p, mapRareOreMine), world.PlayerBuildingEnum(p, mapRareOreSmelter)));
    if all_s.is_empty() { return sight; }
    let own = world.PlayerBuildingEnum(p, mapRareOreSmelter);
    let place: Vec<(Id, Loc)> = all_s.iter().map(|&s| (s, world.Location(s))).collect();
    all_m.into_iter().filter(|&m| {
        let ml = world.Location(m);
        let next = place.iter().min_by_key(|(_, sl)| distance2(world, ml.x, ml.y, sl.x, sl.y)).map(|&(s, _)| s);
        next.map_or(false, |s| own.contains(&s))
    }).collect()
}

/// Seltenerz-Bake waehlen, vermessen lassen, Robo-Miner reservieren und einsetzen
pub(super) fn rare_mine_create(world: &mut dyn World, z: &mut State, l: &Situation, p: i32, t: i32) {
    let f = beacon_search(world, z, 1);
    if f.best == 0 {
        if rare(world, z, 11, 5000) {
            let txt = format!("keine freie Seltenerz-Bake (gesehen {}, Seltenerz {}, frei {})", f.seen, f.common, f.free);
            notify(world, z, "warte", mapMiningBeacon, z.bx, z.by, &txt);
        }
    } else {
        let b: Id = f.best;
        let bl = world.Location(b);
        let (blx, bly) = exy(world, z, bl);
        if z.rare_beacon != b {
            z.rare_beacon = b; z.rare_beacon_since = t;
            let txt = format!("Seltenerz-Bake {} wird erschlossen", b);
            notify(world, z, "info", mapMiningBeacon, blx, bly, &txt);
        }
        let surveyed = (world.GetSurveyedBy(b) & (1 << p)) != 0;
        let surveyor_present = l.veh[ix(mapRoboSurveyor)] > 0;
        // Bauen, sobald vermessen -- oder ohne, wenn es keinen Surveyor gibt oder er zu lange braucht.
        let may = surveyed || !surveyor_present || t - z.rare_beacon_since > 1200;
        // Surveyor hinschicken, wenn er frei ist (wie beim gewoehnlichen Erz)
        if !surveyed && rare(world, z, 14, 400) {
            for s in world.PlayerVehicleEnum(p) {
                if world.GetType(s) != mapRoboSurveyor || world.IsBusy(s) || world.GetCurAction(s) != moDone { continue; }
                let mut target = bl;
                let sl = world.Location(s);
                if distance2(world, sl.x, sl.y, bl.x, bl.y) > 2 { target.x += 1; }
                world.DoMove(s, target);
                let txt = format!("Surveyor {} faehrt zur Seltenerz-Bake", s);
                notify(world, z, "vermessen", mapMiningBeacon, blx, bly, &txt);
                break;
            }
        }
        let m: Id = z.rare_miner;
        let alive = z.rare_miner != 0 && world.IsLive(m) && world.GetType(m) == mapRoboMiner && world.OwnerID(m) == p;
        if !alive {
            z.rare_miner = 0; z.rare_miner_since = 0;
            for u in world.PlayerVehicleEnum(p) {
                if world.GetType(u) != mapRoboMiner || world.IsBusy(u) || world.GetCurAction(u) != moDone { continue; }
                if u == z.beacon_miner && t - z.miner_since < 300 { continue; }   // baut gerade gewoehnliches Erz
                z.rare_miner = u;
                let ul = world.Location(u);
                let (ux, uy) = exy(world, z, ul);
                let txt = format!("Robo-Miner {} fuer Seltenerz reserviert", u);
                notify(world, z, "info", mapRoboMiner, ux, uy, &txt);
                break;
            }
            if z.rare_miner == 0 && rare(world, z, 12, 3000) {
                notify(world, z, "warte", mapRareOreMine, blx, bly, "kein freier Robo-Miner fuer die Seltenerz-Mine");
            }
        } else if may && z.build_at != 0 && z.rare_miner_since == 0 {
            // BuildingGroup setzt den Robo-Miner ein (Ort = Bake)
            world.TakeUnit(z.build, m);
            let place = bl;
            world.RecordBuilding(z.build, place, mapRareOreMine, mapNone);
            z.rare_miner_since = t;
            let txt = format!("BuildingGroup: Robo-Miner {} baut Seltenerz-Mine ({})", m,
                              if surveyed { "Bake vermessen" } else { "unvermessen" });
            notify(world, z, "mine", mapRareOreMine, blx, bly, &txt);
        } else if z.rare_miner_since != 0 && t - z.rare_miner_since > 3000 && !world.IsBusy(m) && world.GetCurAction(m) == moDone {
            // Rueckfall: die Gruppe hat ihn nicht eingesetzt -> direkter Befehl wie beim gewoehnlichen Erz
            let corner = super::mines_corner(world, z, bl); world.DoBuild(m, mapRareOreMine, corner);
            z.rare_miner_since = t - 2000;
            let txt = format!("BuildingGroup setzt Robo-Miner {} nicht ein -- direkter DoBuild", m);
            notify(world, z, "fehler", mapRareOreMine, blx, bly, &txt);
        }
    }
}

/// Route einer Seltenerz-Mine: Gruppe, Ziel Schmelze, zwei Lastwagen (notfalls von einer Erzroute). false = kein Platz.
pub(super) fn rare_route(world: &mut dyn World, z: &mut State, p: i32, mine: Id, smelter: Id) -> bool {
    let mut g: i32 = -1;
    for i in 0..2 { if z.rare_mine_id[i] == mine { g = i as i32; } }
    if g < 0 {
        for i in 0..2 { if z.rare_mine_id[i] == 0 { g = i as i32; break; } }
        if g < 0 { return false; }
        let gu = g as usize;
        z.rare_group[gu] = world.CreateMiningGroup(p);
        z.rare_mine_id[gu] = mine;
        z.rare_smelter_id[gu] = 0;
        let ml = world.Location(mine);
        let (mx, my) = exy(world, z, ml);
        notify(world, z, "fertig", mapRareOreMine, mx, my, "Seltenerz-Mine steht");
    }
    let gu = g as usize;
    if z.rare_smelter_id[gu] != smelter {
        let ml = world.Location(mine);
        let sl = world.Location(smelter);
        let area = Rect::new(Loc::new(sl.x - 3, sl.y - 3), Loc::new(sl.x + 3, sl.y + 3));
        world.Setup(z.rare_group[gu], ml, sl, area);
        z.rare_smelter_id[gu] = smelter;
        let (mx, my) = exy(world, z, ml);
        let (sx, sy) = exy(world, z, sl);
        let txt = format!("Seltenerz-Route Mine -> Schmelze {},{}", sx, sy);
        notify(world, z, "mine", mapRareOreMine, mx, my, &txt);
    }
    // Lastwagen mit gewoehnlichem Erz (kam beladen von einer Erzroute) schickt die Gruppe nie zum Dock -- er stand bis zum
    // Ende neben der Seltenerz-Mine (op2-ki#42, +haeufig gross_4 Seed 2). Freigeben; die Route nimmt einen leeren.
    for v in world.GroupEnumerator(z.rare_group[gu]) {
        if world.IsLive(v) && foreign_loaded(world, v) {
            world.RemoveUnit(z.rare_group[gu], v);
            let vl = world.Location(v);
            let (vx, vy) = exy(world, z, vl);
            notify(world, z, "mine", mapCargoTruck, vx, vy, &format!("Lastwagen {} verlaesst die Seltenerz-Route (hat gewoehnliches Erz geladen)", v));
        }
    }
    if world.TotalUnitCount(z.rare_group[gu]) < 2 {
        let mut truck = super::routes::truck_candidates(world, z, p);
        // Missionsmodus: der naechste Lastwagen (die zweite Basis baut ihre eigenen); ebenso die Zweitbasis mit geteilter Gruppe
        if super::super::mode::behavior_of(z).bases_separate || is_second(z) { let sl = world.Location(smelter); truck.sort_by_key(|&u| { let ul = world.Location(u); distance2(world, ul.x, ul.y, sl.x, sl.y) }); }
        for u in truck {
            if world.GetType(u) != mapCargoTruck || world.IsBusy(u) || !world.IsLive(u) { continue; }
            if truck_assigned(world, z, u) || foreign_loaded(world, u) { continue; }
            world.TakeUnit(z.rare_group[gu], u);
            let ul = world.Location(u);
            let (ux, uy) = exy(world, z, ul);
            let txt = format!("Lastwagen {} faehrt Seltenerz", u);
            notify(world, z, "mine", mapCargoTruck, ux, uy, &txt);
            break;
        }
        // Kein freier Lastwagen und keiner baubar: eine Erzroute mit mindestens zwei Lastwagen gibt einen ab.
        if world.TotalUnitCount(z.rare_group[gu]) == 0 {
            for i in 0..MAX_MINES {
                if z.mines_id[i] == 0 || world.TotalUnitCount(z.mines_group[i]) < 2 { continue; }
                let mut hand_over: Id = 0;
                for v in world.GroupEnumerator(z.mines_group[i]) { if world.IsLive(v) && world.GetType(v) == mapCargoTruck && !foreign_loaded(world, v) { hand_over = v; } }
                if hand_over == 0 { continue; }
                world.RemoveUnit(z.mines_group[i], hand_over);
                world.TakeUnit(z.rare_group[gu], hand_over);
                let al = world.Location(hand_over);
                let (ax, ay) = exy(world, z, al);
                let txt = format!("Lastwagen {} wechselt von der Erzroute zur Seltenerz-Route (kein Lastwagen baubar ohne Seltenerz)", hand_over);
                notify(world, z, "mine", mapCargoTruck, ax, ay, &txt);
                break;
            }
        }
        // Zweitbasis (op2-ki#31): ihre Erzrouten haben selten zwei Lastwagen -- dann gibt eine Erzroute einer anderen Basis
        // einen ab (der naechste). Sonst blieb ihre Seltenerz-Route leer: Lastwagen kosten mit Tech 5317 Seltenerz, und die
        // Mine, die bis dahin daheim lieferte, gehoert nach ihrer Seltenerz-Schmelze ihr (seltenMinenDerBasis) -- gross_1
        // Seed 5 ab Tick 127 643 kein Seltenerz mehr.
        if world.TotalUnitCount(z.rare_group[gu]) == 0 && is_second(z) {
            let a = base_num(z);
            let sl = world.Location(smelter);
            let mut best: Option<(i32, Id, Group)> = None;
            for j in 0..count_bases(z) {
                if j == a { continue; }
                let b = if j == 0 { &z.bases[a] } else { &z.bases[j] };
                for i in 0..MAX_MINES {
                    if b.mines_id[i] == 0 { continue; }
                    let g = b.mines_group[i];
                    if world.TotalUnitCount(g) < 2 { continue; }
                    for v in world.GroupEnumerator(g) {
                        if !world.IsLive(v) || world.GetType(v) != mapCargoTruck || foreign_loaded(world, v) { continue; }
                        let vl = world.Location(v);
                        let d = distance2(world, vl.x, vl.y, sl.x, sl.y);
                        if best.map_or(true, |(bd, _, _)| d < bd) { best = Some((d, v, g)); }
                    }
                }
            }
            if let Some((_, v, g)) = best {
                world.RemoveUnit(g, v);
                world.TakeUnit(z.rare_group[gu], v);
                let vl = world.Location(v);
                let (vx, vy) = exy(world, z, vl);
                notify(world, z, "mine", mapCargoTruck, vx, vy, &format!("Lastwagen {} wechselt von einer Erzroute einer anderen Basis zur Seltenerz-Route der Zweitbasis (kein Lastwagen baubar ohne Seltenerz)", v));
            }
        }
    }
    true
}

/// Hat der Lastwagen etwas anderes als Seltenerz geladen (meist gewoehnliches Erz von seiner Erzroute)? Die Bergbaugruppe der
/// Seltenerz-Mine schickt ihn weder zur Mine noch zur Schmelze (MiningGroup: Ladung weder leer noch ihre Erzart), und einen
/// Befehl zum Abladen hat die KI nicht. Fuer die Seltenerz-Route nur leere oder mit Seltenerz beladene (op2-ki#42).
pub(super) fn foreign_loaded(world: &mut dyn World, u: Id) -> bool {
    let c = world.GetCargoType(u);
    c != truckEmpty && c != truckRareOre && world.GetCargoAmount(u) > 0
}
