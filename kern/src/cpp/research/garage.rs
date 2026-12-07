//! Garage (Fahrzeuge einlagern/reparieren) und Reparatur beschaedigter Gebaeude und Fahrzeuge.
use super::*;
use super::super::*;
use super::{TECH_SPACEFLIGHT, VALUE_WT, VALUE_LYNX, EMP_TECH, BUILDING};

/// C++: void garageAblauf(Zustand& z, const Lage& l)  (op2_ki.hpp:4990)
pub fn garage_flow(world: &mut dyn World, z: &mut State, l: &Situation) {
    let t = world.Tick();
    let mut g: Id = 0;
    let mut present = false;
    for u in world.PlayerBuildingEnum(z.player, mapGarage) {
        if world.IsLive(u) && world.GetCurAction(u) != moObjWait && world.GetCurAction(u) != moDevelop { g = u; present = true; break; }
    }
    if !present {
        for i in 0..6 { z.gar_bay[i] = 0; z.gar_free[i] = 0; }
        z.gar_on = 0; z.gar_out = 0;
        return;
    }
    if !world.HasPower(g) || !world.HasWorkers(g) { return; }
    let dock = world.GetDockLocation(g);
    // 1. Frisch herausgeholt: vom Dock weg und zurueck zur Wache
    hint(world, z, "ki::garage/1");
    if z.gar_out != 0 {
        // Erst wenn es wirklich wieder auf der Karte steht (Befehl waehrend der Ausfahrt stuerzt ab, 00475EF5).
        let mut outside = false;
        let mut v: Id = 0;
        for u in world.PlayerVehicleEnum(z.player) { if u == z.gar_out { v = u; outside = true; break; } }
        let rl = if outside { world.Location(v) } else { dock };
        if outside && t - z.gar_out_since >= 100 && world.IsLive(v) && world.GetCurAction(v) == moDone && rl.x == dock.x && rl.y == dock.y {
            z.gar_out = 0; // zuerst: ein Absturz darf den Ablauf nicht festhalten
            let there = engine(world, z, z.bx, z.by + 4);
            hint(world, z, "ki::garage/1b");
            world.DoMove(v, there);
            let guard = z.guard;
            safe_take(world, z, guard, v);
            hint(world, z, "ki::garage/1c");
            let dx = ed_x(world, z, dock);
            let dy = ed_y(world, z, dock);
            let d = world.GetDamage(v);
            notify(world, z, "reparatur", mapGarage, dx, dy, &format!("Garage: Fahrzeug repariert (Schaden jetzt {}) zurueck zur Wache", d));
        } else if t - z.gar_out_since > 800 {
            z.gar_out = 0;
        }
        return;
    }
    hint(world, z, "ki::garage/2");
    // Die Reparatur braucht Erz: ohne Erz steht sie still, die Frist laeuft dann nicht weiter
    if l.ore < 50 { for i in 0..6 { if z.gar_bay[i] != 0 { z.gar_free[i] += CYCLE; } } }
    // 2. Fertig reparierte Bucht leeren, wenn das Dock frei ist
    if z.gar_on == 0 {
        for i in 0..6 {
            if z.gar_bay[i] != 0 && t >= z.gar_free[i] {
                world.DoTransferCargo(g, i as i32);
                z.gar_out = z.gar_bay[i]; z.gar_out_since = t; z.gar_bay[i] = 0;
                return;
            }
        }
    }
    // 3. Unterwegs zum Dock: dort angekommen in eine freie Bucht
    hint(world, z, "ki::garage/3");
    if z.gar_on != 0 {
        let v: Id = z.gar_on;
        if !world.IsLive(v) || !world.IsVehicle(v) || t - z.gar_on_since > 2500 {
            if world.IsLive(v) && world.IsVehicle(v) { let guard = z.guard; safe_take(world, z, guard, v); }
            z.gar_on = 0;
            return;
        }
        let vl = world.Location(v);
        if world.GetCurAction(v) == moDone && vl.x == dock.x && vl.y == dock.y {
            for i in 0..6 {
                if z.gar_bay[i] == 0 {
                    let d = world.GetDamage(v);
                    world.DoTransferCargo(g, i as i32);
                    z.gar_bay[i] = v; z.gar_free[i] = t + d * 100 / 70 + 200;
                    z.gar_on = 0; z.gar_count += 1;
                    let vt = world.GetType(v);
                    let dx = ed_x(world, z, dock);
                    let dy = ed_y(world, z, dock);
                    let nm = name(world, vt);
                    let free = z.gar_free[i];
                    notify(world, z, "reparatur", vt, dx, dy, &format!("Garage: {} (Schaden {}) in Bucht {}, frei ab Tick {}", nm, d, i, free));
                    return;
                }
            }
        } else if world.GetCurAction(v) == moDone {
            world.DoDock(v, dock);
        }
        return;
    }
    hint(world, z, "ki::garage/4");
    // 4. Naechstes Fahrzeug: am staerksten beschaedigt, aus der Wache, Erz fuer die Reparatur da, kein Feind in der Naehe
    if t % 100 >= CYCLE || z.enemy_en_route > 0 || z.enemy_near > 0 { return; }
    let mut free_b = false;
    for i in 0..6 { if z.gar_bay[i] == 0 { free_b = true; } }
    if !free_b { return; }
    let mut best: Id = 0;
    let mut best_d = -1;
    for v in world.GroupEnumerator(z.guard) {
        if !world.IsLive(v) || !fighters(world, v) || world.GetType(v) == mapScorpion || world.GetCurAction(v) != moDone { continue; }
        let hp = world.GetHitPoints(world.GetType(v), z.player);
        if hp <= 0 || world.GetDamage(v) * 100 / hp < 30 { continue; }
        if world.GetDamage(v) > best_d { best_d = world.GetDamage(v); best = v; }
    }
    if best_d < 0 || l.ore < 200 { return; }
    hint(world, z, "ki::garage/5");
    world.RemoveUnit(z.guard, best);
    world.DoDock(best, dock);
    z.gar_on = best; z.gar_on_since = t;
}

/// C++: void reparatur(Zustand& z, const Lage& l)  (op2_ki.hpp:5067)
// Reparatur: ein freies Reparaturfahrzeug bzw. eine Spinne; sonst ein ConVec (nur Gebaeude, nicht, wenn ein Bau ihn braucht).
// Tokamaks ab 5 % Schaden, alle anderen Gebaeude sofort. Nicht mitten im Gefecht.
/// Reparaturziel: Gebaeude oder Fahrzeug, Wertung, Schaden in %
#[derive(Clone, Copy, Default)]
pub(super) struct RepTarget { u: Id, value: i32, pct: i32, veh: bool }

/// In die nach Wertung sortierte Liste der 6 besten einreihen (volle Liste: nur Bessere, wie jetzt C++)
pub(super) fn enqueue(best: &mut [RepTarget; 6], nb: &mut usize, target_rep: RepTarget) {
    if *nb == 6 && best[5].value >= target_rep.value { return; }
    let mut k = if *nb < 6 { *nb += 1; *nb - 1 } else { 5 };
    best[k] = target_rep;
    while k > 0 && best[k].value > best[k - 1].value { best.swap(k, k - 1); k -= 1; }
}

/// C++: void reparatur(Zustand& z, const Lage& l). Rust 2026-11-18 aufgeteilt (Verhalten gleich).
pub fn repair(world: &mut dyn World, z: &mut State, l: &Situation) {
    let t = world.Tick();
    if t % 100 >= CYCLE { return; }
    let mut free: [Id; 6] = [0; 6];
    let mut n_free: usize = 0;
    for u in world.PlayerVehicleEnum(z.player) {
        let ty = world.GetType(u);
        if ty != mapRepairVehicle && ty != mapSpider { continue; }
        if world.GetCurAction(u) == moDone && !world.IsBusy(u) && n_free < 6 { free[n_free] = u; n_free += 1; }
    }
    // C++: Ziel beste[6] uninitialisiert (wert = Stapelmuell); hier 0.
    let mut best = [RepTarget::default(); 6];
    let mut nb: usize = 0;
    building_damage(world, z, l, &mut best, &mut nb);
    if n_free != 0 { vehicle_damage(world, z, &mut best, &mut nb); }
    if nb == 0 { return; }
    if n_free == 0 && !convec_help_out(world, z, l, &mut best, &mut nb, &mut free, &mut n_free) { return; }
    // Missionsmodus: je Ziel das naechste freie Reparaturgeraet (Spinne/Reparaturfahrzeug) derselben Basis; fehlt dort eines,
    // hilft ein ConVec derselben Basis (convecAushelfen)
    if super::super::mode::behavior_of(z).bases_separate && n_free > 0 {
        let mut used = [false; 6];
        for j in 0..nb {
            let target = best[j].u;
            let target_loc = world.Location(target);
            let mut choice: Option<usize> = None; let mut bd = i32::MAX;
            for i in 0..n_free {
                if used[i] { continue; }
                let ul = world.Location(free[i]); let d = distance2(world, ul.x, ul.y, target_loc.x, target_loc.y);
                if d < bd { bd = d; choice = Some(i); }
            }
            if let Some(i) = choice {
                used[i] = true;
                world.DoRepair(free[i], target);
                if rare(world, z, 26, 300) {
                    let bt = world.GetType(target); let (x, y) = (ed_x(world, z, target_loc), ed_y(world, z, target_loc)); let nm = name(world, bt);
                    let who = if world.GetType(free[i]) == mapSpider { "Spinne" } else { "Reparaturfahrzeug" };
                    notify(world, z, "reparatur", bt, x, y, &format!("{} hat {} % Schaden -- {} derselben Basis repariert", nm, best[j].pct, who));
                }
            } else if !best[j].veh {
                let mut b1 = [best[j], RepTarget::default(), RepTarget::default(), RepTarget::default(), RepTarget::default(), RepTarget::default()];
                let (mut n1, mut f1, mut nf1) = (1usize, [0 as Id; 6], 0usize);
                if convec_help_out(world, z, l, &mut b1, &mut n1, &mut f1, &mut nf1) { world.DoRepair(f1[0], target); }
            }
        }
        return;
    }
    let mut i = 0;
    while i < n_free && i < nb {
        world.DoRepair(free[i], best[i].u);
        let lo = world.Location(best[i].u);
        if rare(world, z, 26 + (i as i32 & 1), 300) {
            let bt = world.GetType(best[i].u);
            let x = ed_x(world, z, lo);
            let y = ed_y(world, z, lo);
            let nm = name(world, bt);
            let who = if world.GetType(free[i]) == mapConVec { "ConVec" } else { "Reparaturfahrzeug" };
            notify(world, z, "reparatur", bt, x, y, &format!("{} hat {} % Schaden -- {} repariert", nm, best[i].pct, who));
        }
        i += 1;
    }
}

/// Beschaedigte fertige Gebaeude ausserhalb von Gefechten (Tokamak erst ab 5 %)
/// Startbasis mit belieferten Basen (op2-ki#21, vorher je Art: automatische Zweitbasen): sie repariert deren Gebaeude mit, denn
/// ConVecs und Spinnen bleiben bei ihr (Bereich Reparatur dort aus). Selbststaendige Basen reparieren selbst.
pub(super) fn building_damage(world: &mut dyn World, z: &mut State, l: &Situation, best: &mut [RepTarget; 6], nb: &mut usize) {
    let second = base_num(z) == 0 && (1..count_bases(z)).any(|j| z.bases[j].founding == 1);
    let mapping = if second { Some(super::super::second_base::Mapping::from(z)) } else { None };
    for &ty in BUILDING.iter() {
        let list = match mapping {
            None => world.PlayerBuildingEnum(z.player, ty),
            Some(a) => super::super::base_world::without_sight(|| world.PlayerBuildingEnum(z.player, ty)).into_iter().filter(|&b| {
                let k = a.base_from(&*world, b);
                k == 0 || supplied(z, k)
            }).collect(),
        };
        for b in list {
            // Im Bau zaehlt die fehlende Bauleistung als Schaden -- das ist keine Reparatur.
            let act = world.GetCurAction(b);
            if act == moObjWait || act == moDevelop || act == moOperationalWait { continue; }
            if in_buildup(world, z, b, ty) { continue; }
            let dmg = world.GetDamage(b);
            if dmg <= 0 { continue; }
            let hp = world.GetHitPoints(ty, z.player);
            let pct = if hp > 0 { dmg * 100 / hp } else { 0 };
            if ty == mapTokamak && pct < 5 { continue; }
            let lo = world.Location(b);
            let bx = ed_x(world, z, lo);
            let by = ed_y(world, z, lo);
            let mut battle = false;
            let mut f = 0;
            while f < z.enemy_pos_n && !battle {
                if distance2(world, z.enemy_pos_x[f as usize], z.enemy_pos_y[f as usize], bx, by) < 8 * 8 { battle = true; }
                f += 1;
            }
            if battle { continue; }
            let value = pct * 2 + rank(world, z, l, ty) / 2 + if ty == mapGuardPost { 40 } else { 0 };
            enqueue(best, nb, RepTarget { u: b, value, pct, veh: false });
        }
    }
}

/// Kampffahrzeuge in Basisnaehe: nur ueber 50 % Schaden, nur mit echtem Reparaturgeraet, nicht im Gefecht
pub(super) fn vehicle_damage(world: &mut dyn World, z: &mut State, best: &mut [RepTarget; 6], nb: &mut usize) {
    for v in world.PlayerVehicleEnum(z.player) {
        if !world.IsLive(v) || !fighters(world, v) || world.GetType(v) == mapScorpion { continue; }
        let hp = world.GetHitPoints(world.GetType(v), z.player);
        let pct = if hp > 0 { world.GetDamage(v) * 100 / hp } else { 0 };
        if pct <= 50 { continue; }
        let lo = world.Location(v);
        let vx = ed_x(world, z, lo);
        let vy = ed_y(world, z, lo);
        if distance2(world, vx, vy, z.bx, z.by) > 30 * 30 { continue; }
        let mut battle = false;
        let mut f = 0;
        while f < z.enemy_pos_n && !battle {
            if distance2(world, z.enemy_pos_x[f as usize], z.enemy_pos_y[f as usize], vx, vy) < 10 * 10 { battle = true; }
            f += 1;
        }
        if battle { continue; }
        let value = (pct - 50) * 2 + 40;
        enqueue(best, nb, RepTarget { u: v, value, pct, veh: true });
    }
}

/// Ohne Reparaturgeraet: ein ConVec repariert ein Gebaeude, wenn mehr ConVecs frei sind, als Bauauftraege warten.
/// false = keiner frei.
#[allow(clippy::too_many_arguments)]
pub(super) fn convec_help_out(world: &mut dyn World, z: &mut State, l: &Situation, best: &mut [RepTarget; 6], nb: &mut usize, free: &mut [Id; 6], n_free: &mut usize) -> bool {
    // ConVec: nur Gebaeude, und nur, wenn mehr ConVecs frei sind, als Bauauftraege warten
    let mut g: i32 = -1;
    let mut i = 0;
    while i < *nb && g < 0 { if !best[i].veh { g = i as i32; } i += 1; }
    if g < 0 { return false; }
    best[0] = best[g as usize];
    *nb = 1;
    let mut jobs = l.kits_factory;
    let mut quiet = 0;
    for i in 0..z.count_sites as usize {
        if z.sites[i].state == P_TRIP && z.sites[i].convec == 0 { jobs += 1; }
    }
    let mut candidate: Id = 0;
    // Missionsmodus (Nutzer 2026-11-22: "es sieht so aus, als wuerde die 2. Basis von der ersten aus gebaut"): nur ein ConVec
    // derselben Basis repariert, der naechste -- sonst fuhren ConVecs ~150 Kacheln zwischen den Basen hin und her
    let mission = super::super::mode::behavior_of(z).bases_separate;
    let target = best[0].u;
    let zl = world.Location(target);
    let mut best_dist = i32::MAX;
    for u in world.PlayerVehicleEnum(z.player) {
        if world.GetType(u) == mapConVec && world.GetCurAction(u) == moDone && !world.IsBusy(u) && (world.GetCargo(u) <= 0 || world.GetCargo(u) == mapNone) {
            quiet += 1;
            if !mission { if candidate == 0 { candidate = u; } continue; }
            let ul = world.Location(u);
            let d = distance2(world, ul.x, ul.y, zl.x, zl.y);
            if d < best_dist { best_dist = d; candidate = u; }
        }
    }
    if candidate == 0 || quiet <= jobs { return false; }
    free[*n_free] = candidate;
    *n_free += 1;
    true
}
