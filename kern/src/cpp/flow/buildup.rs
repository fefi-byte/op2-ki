//! Startaufstellung: Startausruestung, Basis aufbauen, Baken sichern (Missionsstart).
use super::*;
use super::super::*;
use super::{SCORE_TICK, SCAN_CYCLE, B_COUNT, BUILDING, OreTypeCommon, Bar3, Bar2, VariantRandom, AI_MEASUREMENT};

/// C++: void startausruestung(const Zustand& z, int x, int y, int stufe = 0)  (op2_ki.hpp:6681)
// Startausruestung "von null": ConVecs mit Bausaetzen, Bergbau- und Hilfsfahrzeuge um (x, y).
// `stufe`: 0 knapp (wie bisher), 1 normal (+1 Wohnhaus), 2 komfortabel (+2 Wohnhaeuser, +1 Agridome).
pub fn start_equipment(world: &mut dyn World, z: &State, x: i32, y: i32, stage: i32) {
    // (typ, fracht, dx, dy)
    const PARTS: [(i32, i32, i32, i32); 10] = [
        (mapConVec, mapCommandCenter, 0, 0),      (mapConVec, mapStructureFactory, 1, 0),
        (mapConVec, mapTokamak, 2, 0),            (mapConVec, mapCommonOreSmelter, -1, 0),
        (mapConVec, mapAgridome, 0, 1),           (mapRoboMiner, mapNone, 1, 1),
        (mapRoboSurveyor, mapNone, 2, 1),         (mapCargoTruck, mapNone, -1, 1),
        (mapCargoTruck, mapNone, -2, 1),          (mapEarthworker, mapNone, -2, 0),
    ];
    const EXTRA: [(i32, i32, i32, i32); 3] = [
        (mapConVec, mapResidence, 3, 0), (mapConVec, mapResidence, 3, 1), (mapConVec, mapAgridome, -3, 0),
    ];
    let mut convecs = 0;
    for t in PARTS.iter() {
        // Stufe 3 ("Basis steht"): die Gebaeude stehen schon (basisAufbauen) -- nur zwei leere ConVecs
        if stage >= 3 && t.0 == mapConVec { convecs += 1; if convecs > 2 { continue; } }
        let cargo = if stage >= 3 && t.0 == mapConVec { mapNone } else { t.1 };
        // Abseits der Basis parken: stehende Fahrzeuge blockieren Bauplaetze.
        let lo = engine(world, z, x + 2 * t.2, y + 9 + t.3);
        world.CreateUnit(t.0, lo, z.player, cargo, 0);
    }
    let more = if stage <= 0 { 0 } else if stage == 1 { 1 } else if stage == 2 { 3 } else { 0 };
    for i in 0..more {
        let e = EXTRA[i];
        let lo = engine(world, z, x + 2 * e.2, y + 9 + e.3);
        world.CreateUnit(e.0, lo, z.player, e.1, 0);
    }
}

/// C++: void basisAufbauen(Zustand& z)  (op2_ki.hpp:6710)
// Stufe 3 ("Basis steht"): die Gebaeude der Startausruestung plus Wohnhaus, Standard Lab und ein zweites Agridome
// stehen schon, an den Plaetzen, die die KI selbst gewaehlt haette.
pub fn base_build_up(world: &mut dyn World, z: &mut State) {
    const BLD: [i32; 8] = [mapCommandCenter, mapStructureFactory, mapTokamak, mapCommonOreSmelter, mapAgridome,
                           mapResidence, mapStandardLab, mapAgridome];
    for typ in BLD {
        let i = site_choose(world, z, typ);
        if i < 0 {
            let nm = name(world, typ);
            notify(world, z, "fehler", typ, z.bx, z.by, &format!("Basis steht: kein Platz fuer {}", nm));
            continue;
        }
        let iu = i as usize;
        let g = footprint(world, typ);
        let lo = engine(world, z, z.sites[iu].x0 as i32 + g.w / 2, z.sites[iu].y0 as i32 + g.h / 2);
        world.CreateUnit(typ, lo, z.player, mapNone, 0);
        z.sites[iu].state = P_STANDS; z.sites[iu].since = world.Tick();
        let nm = name(world, typ);
        let (px, py) = (z.sites[iu].x0 as i32, z.sites[iu].y0 as i32);
        notify(world, z, "info", typ, px, py, &format!("Basis steht: {} gesetzt (Platz {}x{})", nm, g.w, g.h));
    }
}

/// C++: void bakenSichern(Zustand& z)  (op2_ki.hpp:6728)
// Ohne gewoehnliche Erz-Bake in Reichweite der Basis zwei anlegen (Teil der Startausruestung).
pub fn beacons_secure(world: &mut dyn World, z: &mut State) {
    let f = beacon_search(world, z, 0);
    let b: Id = f.best;
    if b != 0 {
        let bl = world.Location(b);
        let (ex, ey) = (ed_x(world, z, bl), ed_y(world, z, bl));
        if distance2(world, ex, ey, z.bx, z.by) < 40 * 40 { return; }
    }
    let mut set = 0;
    const RX: [i32; 16] = [1, 1, 0, -1, -1, -1, 0, 1, 1, 0, -1, 0, 1, -1, 1, -1];
    const RY: [i32; 16] = [0, 1, 1, 1, 0, -1, -1, -1, 0, 1, 0, -1, 1, 1, -1, -1];
    let mut r = 12;
    while r <= 30 && set < 2 {
        let mut k = 0usize;
        while k < 16 && set < 2 {
            let x = z.bx + RX[k] * r;
            let y = z.by + RY[k] * r + 2;
            if !on_map(world, z, x - 2, y - 2, 3) || !on_map(world, z, x + 2, y + 2, 3) { k += 1; continue; }
            let mut free = true;
            let mut yy = y - 1;
            while yy <= y + 1 && free {
                let mut xx = x - 2;
                while xx <= x + 2 && free {
                    let c = cell(world, z, xx, yy);
                    if !cell_buildable(world, c) { free = false; }
                    xx += 1;
                }
                yy += 1;
            }
            if !free { k += 1; continue; }
            let l = engine(world, z, x, y);
            let back = world.CreateBeacon(mapMiningBeacon, l.x, l.y, OreTypeCommon, if set == 0 { Bar2 } else { Bar3 }, VariantRandom);
            if z.count_beacons < 4 { z.beacons_x[z.count_beacons as usize] = x; z.beacons_y[z.count_beacons as usize] = y; z.count_beacons += 1; }
            let new: Id = back;
            let typ_there = if back > 0 && back < 4096 { world.GetType(new) } else { -1 };
            notify(world, z, "info", mapMiningBeacon, x, y, &format!("keine Erz-Bake nahe der Basis -- Bake angelegt (Rueckgabe {}, Typ dort {}, Bake ist Typ {})",
                back, typ_there, mapMiningBeacon));
            set += 1;
            k += 7;                                                   // zweite Bake in eine andere Richtung
            k += 1;
        }
        r += 3;
    }
}

// ---------------------------------------------------------------------------------------------------
// Langzeit-Wissen / long-term knowledge (KI-Wissen.txt im Log-Ordner, ueber alle Laeufe und Missionen)
