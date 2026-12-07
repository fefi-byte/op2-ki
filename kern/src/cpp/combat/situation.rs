//! Laufendes Gefecht: Rueckzug pruefen, Verfolgen, Spinnen-Einsatz.
use super::*;
use super::super::*;
use super::{GROUP_MAX, SCAN_CYCLE, VALUE_WT, VALUE_LYNX, EMP_RADIUS, EMP_FLIGHT, EMP_DEPLOYMENT, BUILDING};

/// C++: void rueckzugPruefen(Zustand& z, FightGroup& wache)  (op2_ki.hpp:4084)
/// Rueckzug: sobald die Truppe vor Ort unterliegt, fahren die mit >= 50 % HP heim.
pub fn retreat_check(world: &mut dyn World, z: &mut State, guard: Group) {
    if z.bal_back != 0 || z.bal_start == 0 || z.bal_k[0] < 0 { return; }
    let t = world.Tick();
    if t % 100 >= CYCLE { return; }
    let (mut mx, mut my, mut k) = (0, 0, 0);
    for v in attack_enum(world, z) { if world.IsLive(v) && world.IsVehicle(v) { let l = world.Location(v); mx += l.x; my += l.y; k += 1; } }
    if k == 0 { return; }
    let (mut near, mut all, mut e, mut d) = (0, 0, 0, 0);
    contact_strengths(world, z, mx / k, my / k, &mut near, &mut all, &mut e, &mut d);
    // Rust (PAR parallel): zwei getrennte Haelften -- der gemeinsame Schwerpunkt liegt zwischen ihnen (oft hinter Felsen).
    // Je Haelfte am eigenen Schwerpunkt messen; eigene Staerke zusammen, Abwehr die groessere der beiden.
    if z.deployment2_x != 0 && z.attack2_at != 0 {
        let heavy = |world: &mut dyn World, g: Group| -> Option<(i32, i32)> {
            let (mut sx, mut sy, mut n) = (0, 0, 0);
            for v in world.GroupEnumerator(g) { if world.IsLive(v) && world.IsVehicle(v) { let l = world.Location(v); sx += l.x; sy += l.y; n += 1; } }
            if n == 0 { None } else { Some((sx / n, sy / n)) }
        };
        if let (Some(c1), Some(c2)) = (heavy(world, z.attack), heavy(world, z.attack2)) {
            if distance2(world, c1.0, c1.1, c2.0, c2.1) > 24 * 24 {
                let (mut n1, mut a1, mut e1, mut d1) = (0, 0, 0, 0);
                let (mut n2, mut a2, mut e2, mut d2) = (0, 0, 0, 0);
                contact_strengths(world, z, c1.0, c1.1, &mut n1, &mut a1, &mut e1, &mut d1);
                contact_strengths(world, z, c2.0, c2.1, &mut n2, &mut a2, &mut e2, &mut d2);
                near = n1 + n2; all = a1; e = e1 + e2; d = d1.max(d2);
            }
        }
    }
    if d <= 0 || e as f64 >= d as f64 * par(z.player).retreat_ab { return; }
    z.bal_back = 1;
    let mut out = [0 as Id; 64]; let mut n = 0usize;
    for v in attack_enum(world, z) {
        if n >= 64 { break; }
        if !world.IsLive(v) || !world.IsVehicle(v) || !fighters(world, v) { continue; }
        let mut already = false; for i in 0..n { if out[i] == v { already = true; } }
        if already { continue; }
        // alle fahren heim -- wer zurueckbleibt, stirbt gegen die Ueberzahl ohne Gegenwert; daheim repariert die Garage
        // ueber die Wache
        out[n] = v; n += 1;
    }
    let home = engine(world, z, z.bx, z.by + 4);
    for i in 0..n {
        let (mut ore, mut rare_cost) = (0, 0); veh_cost(world, z.player, &mut out[i], &mut ore, &mut rare_cost); z.bal_back_ore += ore;
        if world.TotalUnitCount(guard) >= GROUP_MAX { world.DoMove(out[i], home); continue; }   // bleibt in der Angriffsgruppe
        attack_out(world, z, out[i]); world.TakeUnit(guard, out[i]); world.DoMove(out[i], home);
    }
    notify(world, z, "kampf", mapLynx, mx / k - z.ux, my / k - z.uy,
          &format!("Rueckzug: {} von {} Fahrzeugen fahren heim (vor Ort eigene Staerke {} gegen {})", n, all, e, d));
}

/// C++: void verfolgen(Zustand& z)  (op2_ki.hpp:4113)
/// Verfolgung beschaedigter Feinde in Basisnaehe durch wenige gesunde Wachfahrzeuge.
pub fn pursue(world: &mut dyn World, z: &mut State) {
    let t = world.Tick();
    if t - z.hunt_cycle < 100 { return; }
    z.hunt_cycle = t;
    let mut target: Id = 0; let mut has = false; let mut best = 1 << 30;
    let mut p = 0;
    while p < world.NoPlayers() {
        if p == z.player || world.IsAlliedTo(z.player, p) { p += 1; continue; }
        for u in world.PlayerVehicleEnum(p) {
            if !world.IsLive(u) || combat_value(world, u) <= 0 { continue; }
            let hp = world.GetHitPoints(world.GetType(u), p);
            if hp <= 0 || world.GetDamage(u) * 10 < hp * 4 { continue; }              // unter 60 % HP
            let l = world.Location(u); let x = ed_x(world, z, l); let y = ed_y(world, z, l);
            let d = distance2(world, x, y, z.bx, z.by);
            if d > 40 * 40 || d >= best { continue; }
            let mut tower = false;
            for w in world.PlayerBuildingEnum(p, mapGuardPost) {
                if tower { break; }
                if world.IsLive(w) { let wl = world.Location(w); if distance2(world, wl.x, wl.y, l.x, l.y) <= 8 * 8 { tower = true; } }
            }
            if tower { continue; }
            best = d; target = u; has = true;
        }
        p += 1;
    }
    if !has { z.hunt_target = 0; return; }
    if z.hunt_target != target { z.hunt_target = target; z.hunt_since = t; }
    let target_loc = world.Location(target);
    // bis zu 4 gesunde, freie Wachfahrzeuge, die naechsten zuerst
    // ABWEICHUNG: dj[3] ist in C++ beim 4. Kandidaten uninitialisiert; hier i32::MAX (der 4. wird aufgenommen).
    let mut jg = [0 as Id; 4]; let mut d_hunter = [i32::MAX; 4]; let mut n_hunter = 0usize;
    for v in world.GroupEnumerator(z.guard) {
        if !world.IsLive(v) || !fighters(world, v) { continue; }
        let hp = world.GetHitPoints(world.GetType(v), z.player);
        if hp <= 0 || world.GetDamage(v) * 2 > hp { continue; }
        let l = world.Location(v); let d = distance2(world, l.x, l.y, target_loc.x, target_loc.y);
        if n_hunter == 4 && d_hunter[3] <= d { continue; }   // volle Liste: nur Naehere (wie jetzt C++)
        let mut k = if n_hunter < 4 { n_hunter += 1; n_hunter - 1 } else { 3 };
        jg[k] = v; d_hunter[k] = d;
        while k > 0 && d_hunter[k] < d_hunter[k - 1] { jg.swap(k, k - 1); d_hunter.swap(k, k - 1); k -= 1; }
    }
    for i in 0..n_hunter {
        let wi = world.GetWeapon(jg[i]);
        let reach = if world.GetWeaponRange(wi, z.player) > 0 { world.GetWeaponRange(wi, z.player) } else { 4 };
        if d_hunter[i] <= reach * reach { world.DoAttack(jg[i], target); } else { world.DoMove(jg[i], target_loc); }
    }
}

/// C++: void spinnenEinsatz(Zustand& z)  (op2_ki.hpp:4158)
/// Spinnen folgen einem EMP-Angriff und uebernehmen gelaehmte Feinde; die erste bleibt daheim.
pub fn spiders_deployment(world: &mut dyn World, z: &mut State) {
    if world.IsEden(z.player) { return; }
    let t = world.Tick();
    if t - z.spider_cycle < 40 { return; }
    z.spider_cycle = t;
    // Uebernahmen zaehlen
    for i in 0..8 {
        if z.spider_target[i] != 0 {
            let u: Id = z.spider_target[i];
            if world.IsLive(u) && world.IsVehicle(u) && world.OwnerID(u) == z.player {
                z.bal_over += 1; z.spider_target[i] = 0;
                notify(world, z, "kampf", mapSpider, z.bx, z.by, &format!("Spinne hat ein Feindfahrzeug uebernommen ({} in diesem Angriff)", z.bal_over));
            } else if !world.IsLive(u) || !world.IsVehicle(u) { z.spider_target[i] = 0; }
        }
    }
    let mut sp = [0 as Id; 8]; let mut n_spiders = 0usize;
    for u in world.PlayerVehicleEnum(z.player) { if n_spiders >= 8 { break; } if world.IsLive(u) && world.GetType(u) == mapSpider { sp[n_spiders] = u; n_spiders += 1; } }
    if n_spiders < 2 { return; }
    let attack = z.combat_mode >= 2 && (z.target_emp > 0 || z.emp_rocket != 0 || z.combat_mode == 4);
    let (mut mx, mut my, mut k) = (0, 0, 0);
    if attack { for v in attack_enum(world, z) { if world.IsLive(v) && world.IsVehicle(v) { let l = world.Location(v); mx += l.x; my += l.y; k += 1; } } }
    for i in 1..n_spiders {
        let s = sp[i];
        if world.GetCurAction(s) != moDone || world.IsBusy(s) { continue; }
        let sl = world.Location(s);
        let mut target: Id = 0; let mut best = 12 * 12 + 1;
        let mut p = 0;
        while p < world.NoPlayers() {
            if p == z.player || world.IsAlliedTo(z.player, p) { p += 1; continue; }
            for u in world.PlayerVehicleEnum(p) {
                if !world.IsLive(u) || !world.IsEMPed(u) { continue; }
                let l = world.Location(u); let d = distance2(world, sl.x, sl.y, l.x, l.y);
                if d < best { best = d; target = u; }
            }
            p += 1;
        }
        if target != 0 { world.DoReprogram(s, target); z.spider_target[i] = target; continue; }
        if attack && k != 0 { let there = Loc::new(mx / k, my / k); if distance2(world, sl.x, sl.y, there.x, there.y) > 6 * 6 { world.DoMove(s, there); } }
        else if !attack {
            let (ex, ey) = (ed_x(world, z, sl), ed_y(world, z, sl));
            if distance2(world, ex, ey, z.bx, z.by) > 25 * 25 { let there = engine(world, z, z.bx, z.by + 5); world.DoMove(s, there); }
        }
    }
}
