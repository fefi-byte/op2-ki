//! EMP-Rakete bauen, Staerke an einem Ort, Reservegruppe (Eingreifen) fuehren.
use super::*;
use super::super::*;
use super::{GROUP_MAX, SCAN_CYCLE, VALUE_WT, VALUE_LYNX, EMP_RADIUS, EMP_FLIGHT, EMP_DEPLOYMENT, BUILDING};

/// C++: void empRaketeBauen(Zustand& z, const Lage& l)  (op2_ki.hpp:4376)
/// EMP-Rakete bauen, sobald Erz und Seltenerz reichen und sie sich gegen die jetzige Abwehr lohnt.
pub fn emp_rocket_build(world: &mut dyn World, z: &mut State, l: &Situation) {
    let t = world.Tick();
    if !emp_possible(world, z) || t % 200 >= CYCLE { return; }
    // Missionsmodus ohne eigene Angriffe: die Rakete startet nur mit einem Angriff -- nicht bauen (Nutzer 2026-11-22: "Rakete
    // wurde gebaut, aber nicht gestartet"; sie kostete 3000 Erz und 1500 Seltenerz)
    let emp_order = super::super::order::emp(z);
    if emp_order == Some(false) { return; }
    if super::super::mode::behavior_of(z).order_combat && !super::super::mode::own_attacks(z, t) && super::super::mode::needed(z) == 0 && emp_order.is_none() { return; }
    if super::super::order::script(z) && emp_order.is_none() { return; }
    let mut sp: Id = 0;
    for u in world.PlayerBuildingEnum(z.player, mapSpaceport) { if world.IsLive(u) && world.GetCurAction(u) != moObjWait { sp = u; break; } }
    if sp == 0 { z.emp_rocket = 0; z.emp_job = 0; return; }   // kein (fertiger) Raumhafen: auch keine Rakete
    if z.emp_rocket != 0 { return; }
    if z.emp_job != 0 {
        // fertig, sobald der Raumhafen nicht mehr baut
        if t - z.emp_job_since > 200 && world.GetCurAction(sp) != moDevelop && !world.IsBusy(sp) {
            z.emp_job = 0; z.emp_rocket = 1;
            let sl = world.Location(sp); let (ex, ey) = (ed_x(world, z, sl), ed_y(world, z, sl));
            notify(world, z, "kampf", mapEMPMissile, ex, ey, "EMP-Rakete steht auf der Rampe");
        }
        return;
    }
    if world.IsBusy(sp) || world.GetCurAction(sp) != moDone { return; }
    if l.ore < world.GetOreCost(mapEMPMissile, z.player) || l.rare < world.GetRareOreCost(mapEMPMissile, z.player) { return; }
    let mut value = 0;
    if !emp_pays_off(world, z, Some(&mut value)) && emp_order != Some(true) { return; }
    world.DoProduce(sp, mapEMPMissile, mapNone);
    z.emp_job = 1; z.emp_job_since = t;
    let sl = world.Location(sp); let (ex, ey) = (ed_x(world, z, sl), ed_y(world, z, sl));
    let (cost_ore, cost_rare) = (world.GetOreCost(mapEMPMissile, z.player), world.GetRareOreCost(mapEMPMissile, z.player));
    let combat_val = emp_cost_value(world, z);
    notify(world, z, "kampf", mapEMPMissile, ex, ey,
          &format!("EMP-Rakete wird gebaut ({} Erz, {} Seltenerz; dichteste Abwehr Wert {}, Rakete ~{})", cost_ore, cost_rare, value, combat_val));
}

/// C++: int feindStaerkeBei(const Zustand& z, int x, int y, int r)  (op2_ki.hpp:4402)
pub fn enemy_strength_at(world: &mut dyn World, z: &State, x: i32, y: i32, r: i32) -> i32 {
    let mut d = 0;
    let mut p = 0;
    while p < world.NoPlayers() {
        if p == z.player || world.IsAlliedTo(z.player, p) { p += 1; continue; }
        for u in world.PlayerVehicleEnum(p) {
            if world.IsLive(u) && combat_value(world, u) > 0 {
                let l = world.Location(u); let (ex, ey) = (ed_x(world, z, l), ed_y(world, z, l));
                if distance2(world, ex, ey, x, y) <= r * r { d += combat_value(world, u); }
            }
        }
        p += 1;
    }
    d
}

/// C++: int eigeneGruppeBei(const Zustand& z, ScGroup& g, int x, int y, int r)  (op2_ki.hpp:4411)
pub fn own_group_at(world: &mut dyn World, z: &State, g: Group, x: i32, y: i32, r: i32) -> i32 {
    let mut e = 0;
    for v in world.GroupEnumerator(g) {
        if world.IsLive(v) && world.IsVehicle(v) {
            let l = world.Location(v); let (ex, ey) = (ed_x(world, z, l), ed_y(world, z, l));
            if distance2(world, ex, ey, x, y) <= r * r { e += combat_value(world, v); }
        }
    }
    e
}

/// C++: int bereichWert(const Zustand& z, int x, int y, int r)  (op2_ki.hpp:4417)
pub fn area_value(world: &mut dyn World, z: &State, x: i32, y: i32, r: i32) -> i32 {
    let mut w = 0;
    for b in world.PlayerBuildingEnum(z.player, mapNone) {
        if world.IsLive(b) {
            let l = world.Location(b); let (ex, ey) = (ed_x(world, z, l), ed_y(world, z, l));
            if distance2(world, ex, ey, x, y) <= r * r { w += world.GetOreCost(world.GetType(b), z.player); }
        }
    }
    w
}

/// C++: void reserveFuehren(Zustand& z)  (op2_ki.hpp:4425)
/// Eingreifreserve: geht dorthin, wo Luecke x Wert am groessten ist -- nur, wenn sie die Luecke schlagen kann.
pub fn reserve_lead(world: &mut dyn World, z: &mut State) {
    if z.reserve_at == 0 { return; }
    let t = world.Tick();
    let mut nr = 0; let intervene_val = groups_value(world, z.intervene, &mut nr);
    if nr == 0 { z.reserve_place = -2; return; }
    const R: i32 = 14;
    let mut best_place = -1; let mut bx = z.bx; let mut by = z.by; let mut best = 0.0f64;
    for i in -1i32..6 {
        if i >= 0 && z.outer_id[i as usize] == 0 { continue; }
        let x = if i < 0 { z.bx } else { z.outer_x[i as usize] }; let y = if i < 0 { z.by } else { z.outer_y[i as usize] };
        let d = enemy_strength_at(world, z, x, y, R);
        if d == 0 { continue; }
        let mut before_place = own_group_at(world, z, z.guard, x, y, R);
        if i >= 0 && z.outer_at[i as usize] != 0 { before_place += own_group_at(world, z, z.outer_group[i as usize], x, y, R); }
        for g in world.PlayerBuildingEnum(z.player, mapGuardPost) {
            if world.IsLive(g) {
                let l = world.Location(g); let (ex, ey) = (ed_x(world, z, l), ed_y(world, z, l));
                if distance2(world, ex, ey, x, y) <= R * R { before_place += combat_value(world, g); }
            }
        }
        let gap = d - before_place;
        if gap <= 0 || intervene_val < gap { continue; }
        let score = gap as f64 * (area_value(world, z, x, y, R) + 1) as f64;
        if score > best { best = score; best_place = i; bx = x; by = y; }
    }
    // Nicht bei jedem Schwanken umdrehen: mindestens 300 Ticks bleiben
    if best_place < 0 && z.reserve_place >= -1 && t - z.reserve_since < 300 { return; }
    let place = if best_place >= 0 { best_place } else { -3 };
    if place == z.reserve_place { return; }
    if place == -3 { bx = z.bx; by = z.by + 4; freer_waiting_site_far(world, z, &mut bx, &mut by, 2, false); }   // daheim
    let wait = Rect::new(engine(world, z, bx - 2, by - 2), engine(world, z, bx + 2, by + 2));
    let protection = Rect::new(engine(world, z, bx - 8, by - 8), engine(world, z, bx + 8, by + 8));
    guards(world, z.intervene, wait, &[protection], 1);
    {
        let target_loc = engine(world, z, bx, by);
        for v in world.GroupEnumerator(z.intervene) { if world.IsLive(v) && world.IsVehicle(v) { world.DoMove(v, target_loc); } }
    }
    z.reserve_place = place; z.reserve_since = t;
    let text = if place == -3 { format!("Reserve ({} Fahrzeuge) zurueck in die Basis", nr) }
               else { format!("Reserve ({} Fahrzeuge) verteidigt den Bereich bei {},{}", nr, bx, by) };
    notify(world, z, "kampf", mapLynx, bx, by, &text);
}
