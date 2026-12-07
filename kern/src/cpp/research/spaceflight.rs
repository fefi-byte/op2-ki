//! Raumfahrt: Spaceport-Auftraege (Satellit, EMP-Rakete).
use super::*;
use super::super::*;
use super::{TECH_SPACEFLIGHT, VALUE_WT, VALUE_LYNX, EMP_TECH, BUILDING};

// ---------------------------------------------------------------------------------------------------
// Raumfahrt / space: EDWARD-Satellit auf einer SULV-Rakete starten (schrittweise, jeder Zustand in der Spur).

/// C++: void raumAuftrag(Zustand& z, UnitEx& sp, const Lage& l, int typ, int schritt)  (op2_ki.hpp:6216)
pub fn space_job(world: &mut dyn World, z: &mut State, sp: &mut Id, l: &Situation, typ: i32, step: i32) {
    let cost = world.GetOreCost(typ, z.player);
    let cost_rare = world.GetRareOreCost(typ, z.player);
    let sl = world.Location(*sp);
    if cost > l.ore || cost_rare > l.rare {
        if rare(world, z, 15, 1500) {
            let x = ed_x(world, z, sl);
            let y = ed_y(world, z, sl);
            notify(world, z, "warte", typ, x, y, &format!("Ziel Satellit: Erz {}/{}, Seltenerz {}/{}", l.ore, cost, l.rare, cost_rare));
        }
        return;
    }
    world.DoProduce(*sp, typ, mapNone);
    data::space(world, z, Some(l), typ, false);   // Datensammler, nur beobachten
    z.space_job = typ; z.space_since = world.Tick(); z.space_step = step;
    let x = ed_x(world, z, sl);
    let y = ed_y(world, z, sl);
    notify(world, z, "raum", typ, x, y, &format!("Ziel Satellit: Spaceport stellt her (Erz {}, Seltenerz {})", cost, cost_rare));
}

/// C++: void raumfahrt(Zustand& z, const Lage& l)  (op2_ki.hpp:6230)
pub fn spaceflight(world: &mut dyn World, z: &mut State, l: &Situation) {
    if z.target != 1 || z.target_reached != 0 { return; }
    let p = z.player;
    let t = world.Tick();
    let sats = world.GetSatelliteCount(p, mapEDWARDSatellite);
    if sats > 0 {
        z.target_reached = t;
        notify(world, z, "ziel", mapEDWARDSatellite, z.bx, z.by, &format!("ZIEL ERREICHT: EDWARD-Satellit im All ({}), Startversuch {}", sats, z.space_attempts));
        world.log_line(&format!("Aufbau-KI Spieler {}: ZIEL ERREICHT -- EDWARD-Satellit im All (Tick {})", p, t));
        return;
    }
    space_start(world, z, l, mapEDWARDSatellite, TECH_SPACEFLIGHT);
}

/// Missionsmodus (PAR solar, Nutzer 2026-11-22: "teste auch mal, ob ein Solarkraftwerk moeglich ist, dazu braucht es einen
/// Satelliten"): einen Solarsatelliten auf einer SULV starten, wie den EDWARD; danach baut bauwahl das Solarkraftwerk.
pub fn solar_satellite(world: &mut dyn World, z: &mut State, l: &Situation) {
    if par(z.player).solar < 0.5 || par(z.player).spaceport < 0.5 { return; }
    if z.target == 1 && z.target_reached == 0 { return; }   // der Spaceport gehoert dem EDWARD
    let p = z.player;
    if world.GetSatelliteCount(p, mapSolarSatellite) > 0 {
        if z.space_step != 9 {
            z.space_step = 9;
            notify(world, z, "raum", mapSolarSatellite, z.bx, z.by, &format!("Solarsatellit im All (Startversuch {}) -- Solarkraftwerk moeglich", z.space_attempts));
        }
        return;
    }
    if !has_tech(world, z, 10204) || !has_tech(world, z, 5503) { return; }
    space_start(world, z, l, mapSolarSatellite, 10204);
}

/// Satellit herstellen, mit SULV auf die Rampe und starten (schrittweise, jeder Zustand in der Spur).
fn space_start(world: &mut dyn World, z: &mut State, l: &Situation, sat: i32, tech: i32) {
    let p = z.player;
    let t = world.Tick();
    let sats = world.GetSatelliteCount(p, sat);
    if !has_tech(world, z, tech) { return; }
    let mut sp: Id = world.PlayerBuildingEnum(p, mapSpaceport).first().copied().unwrap_or(0);
    if sp == 0 { return; }
    if is_parked(world, z, sp) { idle_wake(world, z, sp, "Ziel Satellit braucht den Spaceport"); return; }
    let sl = world.Location(sp);
    let sx = ed_x(world, z, sl);
    let sy = ed_y(world, z, sl);
    let mut bay_edward = -1;
    // char buchten[96]: am Ende auf 95 Bytes gekuerzt
    let mut bays = String::new();
    for bay in 0..6 {
        let k = world.GetFactoryCargo(sp, bay);
        if k == sat && bay_edward < 0 { bay_edward = bay; }
        let nm = if k > 0 && k != mapNone { name(world, k) } else { "-" };
        bays.push_str(if bay != 0 { "," } else { "" });
        bays.push_str(nm);
    }
    let bays = short(bays, 96);
    let ramp = world.GetLaunchPadCargo(sp);
    let works = world.IsBusy(sp) || world.GetCurAction(sp) == moDevelop;
    let ramp_name = |world: &mut dyn World| -> &'static str { if ramp > 0 && ramp != mapNone { name(world, ramp) } else { "-" } };
    if rare(world, z, 13, 400) {
        let rn = ramp_name(world);
        let act = world.GetCurAction(sp);
        let power = world.HasPower(sp) as i32;
        let wrk = world.HasWorkers(sp) as i32;
        notify(world, z, "raum", mapSpaceport, sx, sy, &format!("Schritt {}: Rampe {} ({}), Buchten [{}], Aktion {}, arbeitet {}, Strom {}, Arbeiter {}, Satelliten {}",
            z.space_step, rn, ramp, bays, act, if works { 1 } else { 0 }, power, wrk, sats));
    }
    if works {
        if z.space_job != 0 && t - z.space_since > 2 * PATIENCE_KIT && rare(world, z, 16, 2000) {
            notify(world, z, "fehler", z.space_job, sx, sy, &format!("Spaceport braucht schon {} Ticks", t - z.space_since));
        }
        return;
    }
    if z.space_job != 0 { // Auftrag beendet: festhalten, wo das Ergebnis liegt
        let rn = ramp_name(world);
        notify(world, z, "raum", z.space_job, sx, sy, &format!("fertig nach {} Ticks: Rampe {}, Buchten [{}]", t - z.space_since, rn, bays));
        z.space_job = 0;
        z.space_since = t; // Wartezeiten der Folgeschritte ab hier zaehlen
    }
    if !world.HasPower(sp) || !world.HasWorkers(sp) {
        if rare(world, z, 17, 1500) { notify(world, z, "warte", mapSpaceport, sx, sy, "Spaceport ohne Strom oder Arbeiter"); }
        return;
    }
    let edward_present = bay_edward >= 0 || ramp == sat;
    match z.space_step {
        0 => { // Satellit herstellen
            if edward_present { z.space_step = 1; } else { space_job(world, z, &mut sp, l, sat, 0); }
        }
        1 => { // SULV herstellen
            if !edward_present { z.space_step = 0; } else { space_job(world, z, &mut sp, l, mapSULV, 2); }
        }
        2 => { // Satellit auf die Startrampe
            if ramp == sat || bay_edward < 0 { z.space_step = 3; z.space_since = t; }
            else if t - z.space_since < 200 {
                world.DoTransferCargo(sp, bay_edward);
                if rare(world, z, 18, 200) {
                    notify(world, z, "raum", sat, sx, sy, &format!("Satellit aus Bucht {} auf die Startrampe (TransferCargo)", bay_edward));
                }
            } else {
                world.SetLaunchPadCargo(sp, sat);
                world.SetFactoryCargo(sp, bay_edward, mapNone, mapNone);
                notify(world, z, "raum", sat, sx, sy, &format!("TransferCargo greift nicht -- Satellit aus Bucht {} direkt auf die Rampe gesetzt", bay_edward));
                z.space_step = 3; z.space_since = t;
            }
        }
        3 => { // starten
            let px = sl.x * 32 + 16;
            let py = sl.y * 32 + 16;
            z.space_attempts += 1;
            if z.space_attempts % 2 != 0 { world.DoLaunch(sp, px, py, true); } else { world.DoLaunch(sp, 0, 0, false); }
            data::space(world, z, Some(l), sat, true);   // Datensammler, nur beobachten
            let rn = ramp_name(world);
            notify(world, z, "raum", mapSULV, sx, sy, &format!("Start! DoLaunch (Versuch {}, {}), Rampe {}", z.space_attempts,
                if z.space_attempts % 2 != 0 { "Ziel Spaceport, erzwungen" } else { "ohne Ziel" }, rn));
            z.space_step = 4; z.space_since = t;
        }
        4 => { // warten, ob er oben ankommt
            if t - z.space_since > 600 {
                let rn = ramp_name(world);
                notify(world, z, "fehler", mapSULV, sx, sy, &format!("nach 600 Ticks kein Satellit im All -- Rampe {}, Buchten [{}]", rn, bays));
                // Rakete noch da (Satellit auf der Rampe)? Erneut starten, sonst von vorn.
                z.space_step = if ramp == sat && z.space_attempts < 6 { 3 } else { 0 };
            }
        }
        _ => {}
    }
}
