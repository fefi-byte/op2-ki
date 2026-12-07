//! Dringlichkeit der Bereiche (Kuchenanteile), Moralzahl, erwartete Fabrik/Seltenerz, Notfall.
use super::*;
use super::super::*;
use super::{SCAN_CYCLE, SCORE_TICK, VALUE_WT, VALUE_LYNX, MAX_WT, OUTER_R, B_COLONY, B_TARGET, B_ECONOMY, B_DEFENSE, B_COUNT, AREA, TECH_RARE_ORE, BUILDING, snp, ix};

/// C++: int moralZahl(const Zustand& z)  (op2_ki.hpp:2041)
pub fn morale_number(world: &mut dyn World, z: &State) -> i32 {
    // C++: if (isInited && playerArray) { r[16] in 0..100 -> return r[16]; } (Welt::MoraleRoh)
    let r = world.MoraleRaw(z.player);
    if (0..=100).contains(&r) { return r; }
    100 - 25 * world.MoraleLevel(z.player)
}

pub(super) fn limit(v: i32) -> i32 { if v < 0 { 0 } else if v > 100 { 100 } else { v } }
pub(super) fn col(d: &mut Urgency, v: i32, g: &'static str) { let v = limit(v); if v > d.colony { d.colony = v; d.colony_reason = g; } }
pub(super) fn econ(d: &mut Urgency, v: i32, g: &'static str) { let v = limit(v); if v > d.economy { d.economy = v; d.economy_reason = g; } }

/// C++: Dringlichkeit dringlichkeit(const Zustand& z, const Lage& l)  (op2_ki.hpp:2052)
pub fn urgency(world: &mut dyn World, z: &State, l: &Situation) -> Urgency {
    let mut d = Urgency { colony: 0, target: 0, economy: 0, defense: 0, combat_research: 0, colony_reason: "-", economy_reason: "-" };
    let par_ = par(z.player);
    let mov = if l.people > 0 { l.people } else { 1 };
    if has_bld(world, z, l, mapNursery) == 0 { col(&mut d, 100, "kein Kindergarten -- keine Geburten"); }
    if has_bld(world, z, l, mapUniversity) == 0 { let v = if world.Kids(z.player) > 0 { 80 } else { 40 }; col(&mut d, v, "keine Universitaet -- Kinder werden nicht ausgebildet"); }
    // PAR moralFest (Nutzer 2026-11-21, Mehrspieler mit stabiler Moral 75): Wohnraum, Medizin, Freizeit und Moral zaehlen nicht
    if !standard_people(world, l) && !morale_fixed_active(world, z) {
        if l.living_space <= 0 { col(&mut d, 100, "kein Wohnraum"); }
        else { let g = par_.living_space_limit as i32; col(&mut d, (l.people * 100 / l.living_space - g) * 100 / (if 100 - g > 1 { 100 - g } else { 1 }), "Wohnraum-Auslastung"); }
        col(&mut d, 100 - l.med_cap * 100 / mov, "Medizin-Abdeckung");
        if kit_possible(world, z, mapRecreationFacility) || has_bld(world, z, l, mapRecreationFacility) != 0 {
            col(&mut d, 100 - l.leisure_cap * 100 / mov, "Freizeit-Abdeckung");
        }
        let morale = morale_number(world, z);
        col(&mut d, 100 - morale, "Moral");
    }
    {
        // Ein Engpass zaehlt nur, wenn es eine Massnahme dagegen gibt (Schmelze, Seltenerz-Schmelze, neue Mine)
        let bal = balance(world, z, l);
        let ore_pick = ore_choice(world, z, l, &bal);
        // ... und nur, wenn sich die Massnahme im Horizont bezahlt (dasselbe Kriterium wie beim Bauen)
        if ore_pick.benefit >= par_.smelter_benefit && ore_pick.typ == mapCommonOreSmelter && bal.demand_ore > 0 { econ(&mut d, bal.bottleneck_ore * 100 / bal.demand_ore, "Erz-Engpass, Schmelze lohnt sich"); }
        if ore_pick.benefit >= par_.smelter_benefit && ore_pick.typ == mapRareOreSmelter && bal.demand_rare > 0 { econ(&mut d, bal.bottleneck_rare * 100 / bal.demand_rare, "Seltenerz-Engpass, Seltenerz-Schmelze lohnt sich"); }
        // Neue Mine: ab PAR schmelzenJeMine Schmelzen je Mine
        if l.bld[ix(mapCommonOreMine)] > 0 && l.bld[ix(mapCommonOreSmelter)] as f64 >= par_.smelters_per_mine * l.bld[ix(mapCommonOreMine)] as f64
            && l.bld[ix(mapCommonOreMine)] < MAX_MINES as i32 && bal.bottleneck_ore > 0 && bal.demand_ore > 0 && l.vf != 0 {
            econ(&mut d, bal.bottleneck_ore * 100 / bal.demand_ore / 2, "Erz-Engpass, Minen ausgelastet -- neue Mine");
        }
    }
    if has_bld(world, z, l, mapVehicleFactory) == 0 && kit_possible(world, z, mapVehicleFactory) {
        let mut w: std::borrow::Cow<'static, str> = std::borrow::Cow::Borrowed("");
        let fb = vehicle_demand(world, z, l, &mut w);
        econ(&mut d, fb, "Fahrzeuge gebraucht, keine Fahrzeugfabrik");
    }
    let before = l.before_ore + l.before_over;
    if l.ore_max > 0 && before > l.ore_max { econ(&mut d, (before - l.ore_max) * 100 / before, "Lager zu klein fuer ein Vorhaben"); }
    if z.lab_wish != 0 && has_bld(world, z, l, z.lab_wish) == 0 && kit_possible(world, z, z.lab_wish) { econ(&mut d, z.lab_value, "Labor fehlt fuer die Forschung"); }
    {
        let missing = combat_missing(world, z, l);
        if missing > 0 && kit_possible(world, z, mapGuardPost) {
            let share = missing * 100 / (if z.target_count_army > 0 { z.target_count_army } else { missing });
            d.defense = limit(z.threat * (if share > 100 { 100 } else { share }) / 100);
        }
        if outer_tower_missing(world, z) >= 0 && kit_possible(world, z, mapGuardPost) && z.threat > d.defense { d.defense = z.threat; }
    }
    // Militaerforschung: Bedrohung -- oder Blockade
    d.combat_research = z.threat;
    // Vorsorge: ohne erforschtes Kampffahrzeug ein Mindestanteil, sobald eine Feindkolonie bekannt ist
    if z.enemy_bld > 0 && chassis_choice(world, z, 1 << 20) == 0 && par_.precaution > d.combat_research as f64 { d.combat_research = par_.precaution as i32; }
    {
        // Qualitaet: ist das staerkste gesehene Feindfahrzeug besser als unser bestes baubares, waechst die Militaerforschung mit der Luecke
        let veh = chassis_choice(world, z, 1 << 20);
        let own = if veh != 0 { let weapon = weapon_choice(world, z, veh, 1 << 20); sdk_value_t(world, veh, weapon) } else { 0 };
        if z.enemy_best_value > own {
            let v = if own > 0 { (z.enemy_best_value - own) * 100 / own } else { 100 };
            if v > d.combat_research { d.combat_research = if v > 100 { 100 } else { v }; }
        }
    }
    // Proaktiv aufruesten: Anteil des Feind-Potenzials an der Summe aus Potenzial und eigener Staerke
    if z.enemy_potential > 0 {
        let v = z.enemy_potential * 100 / (z.enemy_potential + z.own_army);
        if v > d.combat_research { d.combat_research = v; }
    }
    let mut blocked = false;
    {
        let missing = combat_missing(world, z, l);
        if missing > 0 && !kit_possible(world, z, mapGuardPost) && chassis_choice(world, z, 1 << 20) == 0 {
            blocked = true;
            let gap = limit(missing * 100 / (if z.target_count_army > 0 { z.target_count_army } else { missing }));
            // Hat der Feind Fabriken oder schon eine Armee, kann er jederzeit kommen
            let vicinity = if z.enemy_factories != 0 || z.enemy_army != 0 { 100 } else { 50 };
            let v = gap * vicinity / 100;
            if v > d.combat_research { d.combat_research = v; }
        }
    }
    // Erweiterung Gelaende (Rust): ein unbesetzter Pass zum Feind macht die Verteidigung dringlich (dort ist ein Turm viel wert)
    if par_.terrain > 0.0 && z.enemy_bld != 0 && kit_possible(world, z, mapGuardPost) && super::expansion::pass_open(world, z) {
        if d.defense < par_.eng_urgency as i32 { d.defense = par_.eng_urgency as i32; }
    }
    if z.target >= 1 && z.target_reached == 0 {
        let mut m = d.colony; if d.economy > m { m = d.economy; } if d.defense > m { m = d.defense; }
        if blocked && d.combat_research > m { m = d.combat_research; } // Blockade der Verteidigung geht dem Ziel vor
        let rest = 100 - m;
        // Satellit: eigener Bereich. Bevoelkerung: der Rest geht an die Kolonie. Vernichtung: an Militaer und Angriffstruppe.
        if z.target == 1 { d.target = rest; }
        else if z.target == 2 { if rest > d.colony { d.colony = rest; d.colony_reason = "Ziel Bevoelkerung"; } }
        else if z.target == 3 { if rest > d.combat_research { d.combat_research = rest; } if rest > d.defense && z.enemy_bld != 0 { d.defense = rest / 2; } }
    }
    // Fruehe Wehr: im Fenster um den fruehesten Angriff (planung/scan.rs fruehWehr) geht die Verteidigung vor, solange die
    // Mindestabwehr fehlt -- die anderen Bereiche um PAR fwVorrang gedaempft. Steht sie, verteilt die KI wieder frei.
    let t = world.Tick();
    if z.fw_attack > 0 && t >= z.fw_attack - par_.fw_lead_time as i32 && t <= z.fw_attack + par_.fw_after as i32
        && d.defense > 0 && combat_missing(world, z, l) > 0 {
        let f = 1.0 - par_.fw_priority.clamp(0.0, 1.0);
        d.colony = (d.colony as f64 * f) as i32; d.target = (d.target as f64 * f) as i32; d.economy = (d.economy as f64 * f) as i32;
    }
    d
}

/// C++: void bauKuchen(const Zustand& z, const Lage& l, int* anteil)  (op2_ki.hpp:2152)
pub fn build_cake(world: &mut dyn World, z: &State, l: &Situation, share: &mut [i32]) {
    // Anteile = Dringlichkeiten (siehe dringlichkeit()), normiert auf 100 -- keine Grundanteile mehr
    let d = urgency(world, z, l);
    let raw = [d.colony, d.target, d.economy, d.defense];
    let sum = raw[0] + raw[1] + raw[2] + raw[3];
    for i in 0..B_COUNT as usize { share[i] = if sum > 0 { raw[i] * 100 / sum } else { 0 }; }
}

/// C++: bool aufWegZu(int ziel, int id, int tiefe)  (op2_ki.hpp:2162)
pub fn on_path_to(world: &mut dyn World, target: i32, id: i32, depth: i32) -> bool {
    if target == id { return true; }
    let target_idx = tech_index(world, target); if target_idx < 0 || depth > 6 { return false; }
    let ti = super::research::tech_info(world, target_idx);
    for r in 0..ti.required.len() {
        let rid = super::research::tech_info(world, ti.required[r]).id;
        if on_path_to(world, rid, id, depth + 1) { return true; }
    }
    false
}

/// C++: bool fabrikErwartet(const Zustand& z, const Lage& l)  (op2_ki.hpp:2175)
pub fn factory_expected(world: &mut dyn World, z: &State, l: &Situation) -> bool {
    if has_bld(world, z, l, mapVehicleFactory) != 0 || l.in_build[ix(mapVehicleFactory)] != 0 || !kit_possible(world, z, mapVehicleFactory) { return false; }
    let sp = (z.player & 7) as usize;
    let mut started = g_weapon_started.with(|v| v.borrow()[sp]);
    if world.Tick() < 10 { started = 0; } // neues Spiel
    if started == 0 && has_tech(world, z, 3851) { started = 1; }
    const LABS: [i32; 2] = [mapStandardLab, mapAdvancedLab];
    for &typ in LABS.iter() {
        for lab in world.PlayerBuildingEnum(z.player, typ) {
            if started != 0 { break; }
            if !world.IsLive(lab) { continue; }
            let cur_topic = world.GetLabCurrentTopic(lab); if cur_topic <= 0 { continue; }
            let ii = if cur_topic < world.GetTechCount() { cur_topic } else { tech_index(world, cur_topic) }; if ii < 0 { continue; }
            let id = super::research::tech_info(world, ii).id;
            if !has_tech(world, z, id) && on_path_to(world, 3851, id, 0) { started = 1; }
        }
    }
    g_weapon_started.with(|v| v.borrow_mut()[sp] = started);
    started != 0
}

/// C++: bool seltenErwartet(const Zustand& z, const Lage& l)  (op2_ki.hpp:2196)
pub fn rare_expected(world: &mut dyn World, z: &State, l: &Situation) -> bool {
    if has_bld(world, z, l, mapRareOreSmelter) != 0 || l.in_build[ix(mapRareOreSmelter)] != 0 || l.bld[ix(mapVehicleFactory)] == 0 { return false; }
    // op2-ki#27: auch, wenn ein Missionsbefehl oder die Zweitbasis Seltenerz braucht, das fehlt (ConVec/Lastwagen nach Tech 5317)
    if !has_tech(world, z, TECH_RARE_ORE) || !kit_possible(world, z, mapRareOreSmelter) { return false; }
    if !rare_wanted(world, z) && super::super::second_base::rare_for_order(world, z) == 0 { return false; }
    rare_beacon_present(world, z)
}

pub(super) fn emergency(w: &mut Choice, typ: i32, text: String) {
    w.typ = typ; w.area = -1;
    let text = snp(text, 120);
    w.why = snp(format!("Notfall: {}", text), 200);
}
