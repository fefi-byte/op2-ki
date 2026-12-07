//! Angriffsziel waehlen und setzen (Zielstufen), Gruppenwert.
use super::*;
use super::super::*;
use super::{GROUP_MAX, SCAN_CYCLE, VALUE_WT, VALUE_LYNX, EMP_RADIUS, EMP_FLIGHT, EMP_DEPLOYMENT, BUILDING};

/// C++: int gruppenWert(ScGroup& g, int& n)  (op2_ki.hpp:4219)
pub fn groups_value(world: &mut dyn World, g: Group, n: &mut i32) -> i32 {
    // Jede Einheit nur einmal (eine Einheit stand mehrfach in der Gruppe)
    let mut w = 0; *n = 0;
    let mut ids = [0i32; 64]; let mut ni = 0usize;
    for v in world.GroupEnumerator(g) {
        if !world.IsLive(v) || !fighters(world, v) { continue; }
        let mut already = false;
        for i in 0..ni { if ids[i] == v { already = true; break; } }
        if already { continue; }
        if ni < 64 { ids[ni] = v; ni += 1; }
        w += combat_value(world, v); *n += 1;
    }
    w
}

/// C++: bool inGruppeG(ScGroup& g, int id)  (op2_ki.hpp:4235)
pub fn in_group_g(world: &mut dyn World, g: Group, id: i32) -> bool {
    for v in world.GroupEnumerator(g) { if v == id { return true; } }
    false
}

/// C++: UnitEx angriffZielWaehlen(const Zustand& z, int vonX, int vonY, int& stufe)  (op2_ki.hpp:4248)
/// Zielreihenfolge: Zentrale, Strukturfabrik, Kraftwerke, Fahrzeugfabrik, Rest -- je Stufe das naechste.
pub fn attack_target_choose(world: &mut dyn World, z: &State, from_x: i32, from_y: i32, stage: &mut i32) -> Id {
    let mut best: Id = 0; let mut best_d = 1 << 30; *stage = -1;
    // Mehrere Gegner (op2-ki#5): erst nur beim Hauptfeind suchen, sonst wechselte das Ziel je nach Ort der Truppe
    // (Basis, Aufmarschpunkt, Truppenmitte) zwischen den Gegnern hin und her.
    for (passage, only) in [if z.main_enemy > 0 { z.main_enemy - 1 } else { -1 }, -1].into_iter().enumerate() {
    if best != 0 || (passage == 1 && z.main_enemy <= 0) { break; }   // ohne Hauptfeind: ein Durchgang ueber alle (wie bisher)
    let mut s2 = 0usize;
    while s2 < 5 && best == 0 {
        let mut p = 0;
        while p < world.NoPlayers() {
            if p == z.player || world.IsAlliedTo(z.player, p) || (only >= 0 && p != only) { p += 1; continue; }
            if s2 < 4 {
                for k in 0..4 {
                    if STAGE[s2][k] == mapNone { continue; }
                    for b in world.PlayerBuildingEnum(p, STAGE[s2][k]) {
                        let lo = world.Location(b);
                        let (ex, ey) = (ed_x(world, z, lo), ed_y(world, z, lo));
                        let d = distance2(world, ex, ey, from_x, from_y);
                        if d < best_d { best_d = d; best = b; *stage = s2 as i32; }
                    }
                }
            } else {
                for &ty in BUILDING.iter() {
                    for b in world.PlayerBuildingEnum(p, ty) {
                        let lo = world.Location(b);
                        let (ex, ey) = (ed_x(world, z, lo), ed_y(world, z, lo));
                        let d = distance2(world, ex, ey, from_x, from_y);
                        if d < best_d { best_d = d; best = b; *stage = 4; }
                    }
                }
            }
            p += 1;
        }
        s2 += 1;
    }
    }
    best
}

/// C++: void angriffZielSetzen(Zustand& z, int vonX, int vonY)  (op2_ki.hpp:4286)
pub fn attack_target_set(world: &mut dyn World, z: &mut State, from_x: i32, from_y: i32) {
    let mut stage = -1;
    let mut target: Id = 0;
    // Ziel- und Zermuerbungsangriff: erst das gewaehlte Gebaeude, danach weiter nach Funktion
    { let w: Id = z.attack_wish; if z.attack_wish != 0 && world.IsLive(w) { target = w; stage = 4; } else { z.attack_wish = 0; } }
    if target == 0 { target = attack_target_choose(world, z, from_x, from_y, &mut stage); }
    if target == 0 { return; }
    if target == z.attack_target {
        let old: Id = z.attack_target;
        if world.IsLive(old) {
            // Ziel steht noch: untaetige Fahrzeuge bekommen den Befehl neu
            let ge = attack_enum(world, z);
            // DoAttack bewegt nicht in Reichweite -- ausser Reichweite erst heranfahren.
            let target_loc = world.Location(old);
            // Kampfmodell: wer eine Bedrohung in Reichweite hat, schiesst auf sie, nicht auf das Gebaeude.
            let mut threat = [0 as Id; 128]; let mut nb = 0usize;
            let mut p = 0;
            while p < world.NoPlayers() {
                if p == z.player || world.IsAlliedTo(z.player, p) { p += 1; continue; }
                for u in world.PlayerVehicleEnum(p) { if nb >= 128 { break; } if world.IsLive(u) && combat_value(world, u) > 0 { threat[nb] = u; nb += 1; } }
                for u in world.PlayerBuildingEnum(p, mapGuardPost) { if nb >= 128 { break; } if world.IsLive(u) { threat[nb] = u; nb += 1; } }
                p += 1;
            }
            for v in ge {
                if !world.IsLive(v) || !world.IsVehicle(v) { continue; }
                let act = world.GetCurAction(v);
                if nb != 0 && (act == moDone || act == moMove) {
                    let wi0 = world.GetWeapon(v);
                    let reach0 = if world.GetWeaponRange(wi0, z.player) > 0 { world.GetWeaponRange(wi0, z.player) } else { 4 };
                    let vl0 = world.Location(v);
                    let mut best = (reach0 + 1) * (reach0 + 1) + 1; let mut bi: i32 = -1;
                    for i in 0..nb {
                        if !world.IsLive(threat[i]) { continue; }
                        let bl = world.Location(threat[i]); let d = distance2(world, vl0.x, vl0.y, bl.x, bl.y);
                        if d < best { best = d; bi = i as i32; }
                    }
                    if bi >= 0 { if act == moMove || !world.IsBusy(v) { world.DoAttack(v, threat[bi as usize]); } continue; }
                }
                // In Reichweite: angreifen, auch wenn sie noch "faehrt".
                if act != moDone && act != moMove { continue; }
                let wi = world.GetWeapon(v);
                let reach = if world.GetWeaponRange(wi, z.player) > 0 { world.GetWeaponRange(wi, z.player) } else { 4 };
                let vl = world.Location(v);
                let d2 = distance2(world, vl.x, vl.y, target_loc.x, target_loc.y);
                if d2 <= (reach + 1) * (reach + 1) { if act == moMove || !world.IsBusy(v) { world.DoAttack(v, old); } continue; }
                if act != moDone || world.IsBusy(v) { continue; }
                // Heranfahren bis knapp in Reichweite, nicht auf das Gebaeude selbst
                let d = (d2 as f64).sqrt(); let f = (d - (reach - 1) as f64) / d;
                let there = wrap_loc(z, Loc::new(vl.x + ((wrap_dx(target_loc.x - vl.x) as f64) * f + 0.5) as i32, vl.y + (((target_loc.y - vl.y) as f64) * f + 0.5) as i32));
                world.DoMove(v, there);
            }
            return;
        }
    }
    let lo = world.Location(target);
    let x = ed_x(world, z, lo); let y = ed_y(world, z, lo);
    // Wartezone (SetRect) neben dem Ziel, auf unserer Seite; bewachte Zone ueber der Feindbasis (DoGuardRect).
    {
        let (mut ux, mut uy) = (0.0f64, 0.0f64);
        enemy_direction(world, z, z.bx, z.by, &mut ux, &mut uy);                       // Richtung Feind -> Wartezone davor (unsere Seite)
        let wx = (x as f64 - ux * 3.0 + 0.5) as i32; let wy = (y as f64 - uy * 3.0 + 0.5) as i32;
        let r = Rect::new(engine(world, z, wx - 1, wy - 1), engine(world, z, wx + 1, wy + 1));
        let enemy = Rect::new(engine(world, z, z.enemy_x - 12, z.enemy_y - 12), engine(world, z, z.enemy_x + 12, z.enemy_y + 12));
        guards(world, z.attack, r, &[enemy], 1);
        if z.attack2_at != 0 { guards(world, z.attack2, r, &[enemy], 1); }
    }
    z.attack_target = target;
    let target_type = world.GetType(target);
    let nm = name(world, target_type);
    notify(world, z, "kampf", target_type, x, y, &format!("Angriffsziel: {} {} bei {},{}", KIND[if stage < 0 { 4 } else { stage as usize }], nm, x, y));
}
