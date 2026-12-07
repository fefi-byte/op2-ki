//! Lagegroessen: Feindrichtung, Tuerme bei, Soll der mobilen Truppe, Rohstoff-Bilanz und Erzwahl, Kampf fehlt.
use super::*;
use super::super::*;
use super::{SCAN_CYCLE, SCORE_TICK, VALUE_WT, VALUE_LYNX, MAX_WT, OUTER_R, B_COLONY, B_TARGET, B_ECONOMY, B_DEFENSE, B_COUNT, AREA, TECH_RARE_ORE, BUILDING, snp, ix};

/// C++: void feindRichtung(const Zustand& z, int x, int y, double& ux, double& uy)  (op2_ki.hpp:1416)
pub fn enemy_direction(world: &mut dyn World, z: &State, x: i32, y: i32, ux: &mut f64, uy: &mut f64) {
    let dx = if z.enemy_bld != 0 { wrap_dx(z.enemy_x - x) } else { 1 };
    let dy = if z.enemy_bld != 0 { z.enemy_y - y } else { 0 };
    let len = ((dx * dx + dy * dy) as f64).sqrt();
    *ux = if len > 0.0 { dx as f64 / len } else { 1.0 };
    *uy = if len > 0.0 { dy as f64 / len } else { 0.0 };
}

/// C++: int tuermeBei(const Zustand& z, int x, int y, int r = 6)  (op2_ki.hpp:1422)
pub fn towers_at(world: &mut dyn World, z: &State, x: i32, y: i32, r: i32) -> i32 {
    let mut n = 0;
    for b in world.PlayerBuildingEnum(z.player, mapGuardPost) {
        let l = world.Location(b);
        let ex = ed_x(world, z, l);
        let ey = ed_y(world, z, l);
        if distance2(world, ex, ey, x, y) <= r * r { n += 1; }
    }
    for i in 0..z.count_sites as usize {
        let q = z.sites[i];
        if q.typ as i32 == mapGuardPost && (q.state == P_TRIP || q.state == P_BUILDS) && distance2(world, q.x0 as i32, q.y0 as i32, x, y) <= r * r { n += 1; }
    }
    n
}


/// C++: int mobilSoll(const Zustand& z, bool mitAngriff = true)  (op2_ki.hpp:1458)
pub fn mobile_target_count(world: &mut dyn World, z: &State, with_attack: bool) -> i32 {
    let mut n = 0;
    for i in 0..6 { n += outer_vehicles(world, z, i) * VALUE_LYNX; }
    n += base_guards(world, z).iter().sum::<i32>() * VALUE_LYNX;   // Wachen je Basis (op2-ki#11)
    // Ziel "Gegner vernichten": die Angriffstruppe IST das Ziel -- auch ohne Erz-Ueberschuss
    let par_ = par(z.player);
    if with_attack && z.enemy_bld != 0 && ((z.enemy_factories != 0 && z.ore_surplus != 0) || (z.target == 3 && z.target_reached == 0)) {
        let mut a = (((z.enemy_wt * VALUE_WT + z.enemy_army) as f64) * par_.superiority) as i32;
        // Gegen eine wehrlose Basis: genug Feuerkraft, dass ihre Gebaeude in der Reaktionszeit fallen
        if z.target == 3 && z.target_reached == 0 {
            let fire = z.enemy_bld * 2 * 850 / (par_.reaction as i32) * VALUE_LYNX + VALUE_LYNX;
            if fire > a { a = fire; }
        }
        // Eskalation: jeder Angriff staerker als der letzte
        if z.attack_start > 0 {
            let st = (z.attack_start as f64 * par_.increase + 0.5) as i32;
            if st > a { a = st; }
        }
        n += a;
    }
    n
}

/// C++: int erzRouten(const Zustand& z)  (op2_ki.hpp:1505)
pub fn ore_routes(world: &mut dyn World, z: &State) -> i32 {
    let mut n = 0; for i in 0..MAX_MINES { if z.mines_id[i] != 0 { n += 1; } } n
}

/// C++: int seltenRouten(const Zustand& z)  (op2_ki.hpp:1506)
pub fn rare_routes(world: &mut dyn World, z: &State) -> i32 {
    let mut n = 0; for i in 0..2 { if z.rare_mine_id[i] != 0 { n += 1; } } n
}

/// C++: Bilanz bilanz(const Zustand& z, const Lage& l)  (op2_ki.hpp:1508)
pub fn balance(world: &mut dyn World, z: &State, l: &Situation) -> Balance {
    let mut b = Balance { demand_ore: 0, demand_rare: 0, ore_stuck_at_rare: 0, bottleneck_ore: 0, bottleneck_rare: 0, route_ore: 0, route_rare: 0, driver: "-" };
    let (mut rare_target, mut rare_combat) = (0i32, 0i32);
    let sp = z.player;
    let par_ = par(sp);
    // Ziel: was noch fehlt (Gebaeude, Rakete, Satellit)
    if z.target == 1 && z.target_reached == 0 {
        const TARGET: [i32; 3] = [mapStandardLab, mapAdvancedLab, mapSpaceport];
        for &t in TARGET.iter() {
            if l.bld[ix(t)] + planned(world, z, t) + l.kits_in_game[ix(t)] != 0 { continue; }
            b.demand_ore += world.GetOreCost(t, sp); rare_target += world.GetRareOreCost(t, sp);
            if world.GetRareOreCost(t, sp) > 0 { b.ore_stuck_at_rare += world.GetOreCost(t, sp); }
        }
        const SPACE: [i32; 2] = [mapSULV, mapEDWARDSatellite];
        for &t in SPACE.iter() {
            let (ore, rare_cost) = (world.GetOreCost(t, sp), world.GetRareOreCost(t, sp));   // aus der Welt (gemoddete Tabellen)
            b.demand_ore += ore; rare_target += rare_cost; if rare_cost > 0 { b.ore_stuck_at_rare += ore; }
        }
    }
    // Verteidigung: fehlende Kampfwerte als Fahrzeuge mit dem gewaehlten Fahrgestell und der gewaehlten Waffe
    {
        let mut missing = 0;
        let k = combat_missing(world, z, l);
        let m = mobile_target_count(world, z, z.target == 3 && z.target_reached == 0) - z.own_mobile;
        if k > 0 { missing += k; }
        if m > 0 { missing += m; }
        let veh = chassis_choice(world, z, 1 << 20); // was die KI bauen wuerde, wenn Seltenerz da waere
        if missing > 0 && veh != 0 {
            let weapon = weapon_choice(world, z, veh, 1 << 20);
            let sw = sdk_value_t(world, veh, weapon);
            let n = (missing + sw - 1) / sw;
            b.demand_ore += n * (world.GetOreCost(veh, sp) + world.GetOreCost(weapon, sp));
            rare_combat += n * (world.GetRareOreCost(veh, sp) + world.GetRareOreCost(weapon, sp));
            if world.GetRareOreCost(veh, sp) + world.GetRareOreCost(weapon, sp) > 0 { b.ore_stuck_at_rare += n * (world.GetOreCost(veh, sp) + world.GetOreCost(weapon, sp)); }
        } else if missing > 0 {
            b.demand_ore += (missing + VALUE_WT - 1) / VALUE_WT * world.GetOreCost(mapGuardPost, sp);
        }
    }
    // EMP-Rakete (Plymouth), wenn sie sich gegen die jetzige Abwehr lohnt
    if emp_possible(world, z) && z.emp_rocket == 0 && emp_pays_off(world, z, None) {
        b.demand_ore += world.GetOreCost(mapEMPMissile, sp); rare_combat += world.GetRareOreCost(mapEMPMissile, sp);
        b.ore_stuck_at_rare += world.GetOreCost(mapEMPMissile, sp);
    }
    // Neues Modell: der Bebauungsplan nennt, was im Horizont gebaut wird -- seine Kosten sind Erzbedarf
    if par_.ore_expansion >= 0.5 {
        for q in super::preplan::reserved(z) { b.demand_ore += world.GetOreCost(q.typ, sp); }
    }
    b.demand_rare = rare_target + rare_combat;
    b.driver = if rare_target >= rare_combat { if rare_target != 0 { "Ziel" } else { "-" } } else { "Verteidigung" };
    // Netto-Fluss nur, wenn er positiv ist
    b.bottleneck_ore = b.demand_ore - l.ore - ((if z.inflow_ore > 0.0 { z.inflow_ore } else { 0.0 }) * par_.horizon / 1000.0) as i32;
    b.bottleneck_rare = b.demand_rare - l.rare - ((if z.inflow_rare > 0.0 { z.inflow_rare } else { 0.0 }) * par_.horizon / 1000.0) as i32;
    // Ertrag einer weiteren Route
    let re = ore_routes(world, z);
    let rs = rare_routes(world, z);
    let mut d_mine: f64 = -1.0; // ohne Mine: 10 Kacheln
    for i in 0..MAX_MINES {
        if z.mines_id[i] == 0 { continue; }
        let m: Id = z.mines_id[i];
        if !world.IsLive(m) { continue; }
        let ml = world.Location(m);
        let ex = ed_x(world, z, ml);
        let ey = ed_y(world, z, ml);
        let d = (distance2(world, ex, ey, z.bx, z.by) as f64).sqrt();
        if d_mine < 0.0 || d < d_mine { d_mine = d; }
    }
    if d_mine < 0.0 { d_mine = 10.0; }
    let mut estimated = 2.0 * 500.0 * 1000.0 / (300.0 + 60.0 * d_mine);
    if estimated > 1400.0 { estimated = 1400.0; }
    let preset = if z.ore_per_route_learned > estimated { z.ore_per_route_learned } else { estimated };
    let per_ore = if re > 0 && z.inflow_ore / re as f64 > preset { z.inflow_ore / re as f64 } else { preset };
    let per_rare = if rs > 0 && z.inflow_rare > 0.0 { z.inflow_rare / rs as f64 } else { per_ore / 2.0 };
    b.route_ore = (per_ore * par_.horizon / 1000.0) as i32;
    b.route_rare = (per_rare * par_.horizon / 1000.0) as i32;
    b
}

/// C++: ErzWahl erzWahl(const Zustand& z, const Lage& l, const Bilanz& b)  (op2_ki.hpp:1591)
pub fn ore_choice(world: &mut dyn World, z: &State, l: &Situation, b: &Balance) -> OreChoice {
    let mut w = OreChoice { typ: mapNone, benefit: 0.0 };
    let sp = z.player;
    let smelt = l.bld[ix(mapCommonOreSmelter)] + planned(world, z, mapCommonOreSmelter) + l.kits_in_game[ix(mapCommonOreSmelter)];
    let mn = l.bld[ix(mapCommonOreMine)];
    // Arbeiter fuer eine neue Schmelze nur aus freien oder ueberzaehligen (Rang < 50)
    // Erz-gebundene Fabrik: ihre Arbeiter zaehlen fuer die Schmelze mit
    let mut ore_bound = 0;
    if l.ore < 2000 && b.bottleneck_ore > b.route_ore && b.route_ore > 0 {
        ore_bound = world.GetWorkersRequired(mapVehicleFactory, sp) * l.bld[ix(mapVehicleFactory)];
    }
    let idleable_s = l.wrk_idleable[5];
    let rank_s = rank_new(world, z, l, mapCommonOreSmelter, smelt);
    let smelt_workers = standard_people(world, l) || world.GetWorkersRequired(mapCommonOreSmelter, sp)
        <= l.wrk_free + idleable_s + ore_bound - claimed(world, l, M_WRK as i32, rank_s, mapCommonOreSmelter);
    if mn > 0 && smelt < 2 * mn && smelt < MAX_MINES as i32 && b.bottleneck_ore > 0 && smelt_workers && kit_possible(world, z, mapCommonOreSmelter) {
        let mut n = (if b.bottleneck_ore < b.route_ore { b.bottleneck_ore } else { b.route_ore }) as f64 / (world.GetOreCost(mapCommonOreSmelter, sp) + 1) as f64;
        if smelt >= 1 && super::research::opening_builds_still(world, z, l) { n = 0.0; }
        if n > w.benefit { w = OreChoice { typ: mapCommonOreSmelter, benefit: n }; }
    }
    let rare_cost = l.bld[ix(mapRareOreSmelter)] + planned(world, z, mapRareOreSmelter) + l.kits_in_game[ix(mapRareOreSmelter)];
    if rare_cost == 0 && b.bottleneck_rare > 0 && kit_possible(world, z, mapRareOreSmelter) && rare_beacon_present(world, z) {
        // Ohne jeden Seltenerz-Zufluss sind die Vorhaben, die Seltenerz brauchen, ganz blockiert -- ihr Erz-Wert zaehlt mit
        let mut gain = (if b.bottleneck_rare < b.route_rare { b.bottleneck_rare } else { b.route_rare }) as f64;
        if z.inflow_rare <= 0.0 && rare_routes(world, z) == 0 { gain += b.ore_stuck_at_rare as f64; }
        let n = gain / (world.GetOreCost(mapRareOreSmelter, sp) + 1) as f64;
        if n > w.benefit { w = OreChoice { typ: mapRareOreSmelter, benefit: n }; }
    }
    w
}

/// C++: int kampfFehlt(const Zustand& z, const Lage& l)  (op2_ki.hpp:1632)
pub fn combat_missing(world: &mut dyn World, z: &State, l: &Situation) -> i32 {
    let en_route = (planned(world, z, mapGuardPost) + l.kits_in_game[ix(mapGuardPost)] + l.in_build[ix(mapGuardPost)]) * VALUE_WT
        + (if is_combat_veh(world, z.veh_typ) { VALUE_LYNX } else { 0 });
    z.target_count_army - z.own_army - en_route
}

/// C++: int hatGeb(const Zustand& z, const Lage& l, int t)  (op2_ki.hpp:1638)
pub fn has_bld(world: &mut dyn World, z: &State, l: &Situation, t: i32) -> i32 {
    l.bld[ix(t)] + planned(world, z, t) + l.kits_in_game[ix(t)]
}

/// C++: bool standardVolk(const Lage& l)  (op2_ki.hpp:1639)
/// Stabile Moral: aus dem Spiel (Mehrspieler-Option "Moral stabil", Welt::MoralStabil) oder erzwungen mit PAR moralFest
pub fn morale_fixed_active(world: &mut dyn World, z: &State) -> bool { par(z.player).morale_fixed >= 0.5 || world.MoraleStable() }

pub fn standard_people(world: &mut dyn World, l: &Situation) -> bool { l.people >= 8000 } // KI-Kolonisten der Engine

/// C++: int kolonieGewicht(const Lage& l)  (op2_ki.hpp:1643)
pub fn colony_weight(world: &mut dyn World, l: &Situation) -> i32 {
    if standard_people(world, l) { return 20; }
    let g = 100 - (l.people - 50);
    if g > 100 { 100 } else if g < 20 { 20 } else { g }
}

/// C++: int nahrungsReichweite(const Lage& l)  (op2_ki.hpp:1650)
pub fn food_range(world: &mut dyn World, l: &Situation) -> i32 {
    if l.food_net >= 0 { return 1 << 30; }
    l.food * 100 / (-l.food_net) // netto ist je 100 Ticks (eine Markierung)
}
