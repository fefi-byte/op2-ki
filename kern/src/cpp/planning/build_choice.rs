//! Bauwahl: was als Naechstes gebaut wird (Kuchen der Bereiche Kolonie/Ziel/Wirtschaft/Verteidigung, bauWahl, weitereFabrikLohnt).
use super::*;
use super::super::*;
use super::{SCAN_CYCLE, SCORE_TICK, VALUE_WT, VALUE_LYNX, MAX_WT, OUTER_R, B_COLONY, B_TARGET, B_ECONOMY, B_DEFENSE, B_COUNT, AREA, TECH_RARE_ORE, BUILDING, snp, ix};

/// C++: bool weitereFabrikLohnt(const Zustand& z, const Lage& l, char* text, int n)  (op2_ki.hpp:1749)
pub fn further_factory_pays_off(world: &mut dyn World, z: &State, l: &Situation, text: &mut String, n: i32) -> bool {
    let sp = z.player;
    let par_ = par(sp);
    let f = l.bld[ix(mapVehicleFactory)];
    if f <= 0 || f >= MAX_VF as i32 || standard_people(world, l) { return false; }
    if has_bld(world, z, l, mapVehicleFactory) > f || l.in_build[ix(mapVehicleFactory)] != 0 { return false; } // eine ist schon unterwegs
    let veh = chassis_choice(world, z, l.rare);
    if veh == 0 { return false; }
    let rs = l.rare - world.GetRareOreCost(veh, sp);
    let weapon = weapon_choice(world, z, veh, rs);
    let sw = sdk_value_t(world, veh, weapon);
    let value = if sw > 0 { sdk_value_t(world, veh, weapon) } else { VALUE_LYNX };
    let mut missing = 0;
    let k = combat_missing(world, z, l);
    let m = mobile_target_count(world, z, true) - z.own_mobile;
    if k > 0 { missing += k; }
    if m > 0 { missing += m; }
    let piece = (missing + value - 1) / value;
    // Rust (PAR fabrikErz, Nutzer 2026-11-17): Fabriken nach der Wirtschaft -- bringen die Erzrouten mehr Erz, als die
    // vorhandenen Fabriken verbauen koennen, lohnt eine weitere, auch wenn das Armee-Soll schon erreichbar ist.
    if par_.factory_ore >= 0.5 {
        let cost_e = (world.GetOreCost(veh, sp) + world.GetOreCost(weapon, sp)).max(1) as f64;
        let bl_e = balance(world, z, l);
        let mut inflow_e = ore_routes(world, z) as f64 * bl_e.route_ore as f64 * 1000.0 / par_.horizon;
        if z.inflow_ore > inflow_e { inflow_e = z.inflow_ore; }
        let per_veh_e = if world.GetBuildTime(veh, sp) > 0 && world.GetProductionCapacity(mapVehicleFactory, sp) > 0 {
            world.GetBuildTime(veh, sp) as f64 * world.GetProductionCapacity(mapVehicleFactory, sp) as f64 / 128.0 } else { BUILD_VEH as f64 };
        let use_up = f as f64 * cost_e * 1000.0 / per_veh_e;          // Erz je 1000 Ticks, das f Fabriken in Fahrzeuge stecken
        let rn_e = rank_new(world, z, l, mapVehicleFactory, f);
        let bea_e = claimed(world, l, M_WRK as i32, rn_e, mapVehicleFactory);
        let reserve_e = research_reserve(world, z);
        let wrk_ok = world.GetWorkersRequired(mapVehicleFactory, sp) <= l.wrk_free + l.wrk_idleable[5] - bea_e + reserve_e;
        if inflow_e > use_up * par_.factory_utilization && wrk_ok {
            *text = snp(format!("Fahrzeugfabrik {}: Erzzufluss {:.0} je 1000 Ticks, {} Fabrik(en) verbauen hoechstens {:.0}", f + 1, inflow_e, f, use_up), n as usize);
            return true;
        }
    }
    if piece <= 1 { if world.Tick() % 5000 < CYCLE { notify(world, z, "fabrik", mapVehicleFactory, z.bx, z.by, &format!("zweite Fabrik nein: Armee fehlt nur {} Fahrzeug(e)", piece.max(0))); } return false; }
    let cost = world.GetOreCost(veh, sp) + world.GetOreCost(weapon, sp);
    // Erz-Zeit: was ueber den Vorrat hinaus fehlt, kommt mit dem Zufluss (je 1000 Ticks)
    let bal = balance(world, z, l);
    let mut inflow = ore_routes(world, z) as f64 * bal.route_ore as f64 * 1000.0 / par_.horizon;
    if z.inflow_ore > inflow { inflow = z.inflow_ore; }
    if inflow < 1.0 { inflow = 1.0; }
    let missing_ore = piece * cost - l.ore;
    let t_ore = if missing_ore > 0 { missing_ore as f64 * 1000.0 / inflow } else { 0.0 };
    // Rust (kampfModell): Bauzeit je Fahrzeug aus dem SDK -- Baupunkte des Fahrgestells x Fabrikleistung / 128 (Produce
    // 0x40E913 / Werks-Countdown; Lynx 600 Baupunkte, Leistung 128 -> 600 Ticks, wie gemessen), sonst der alte Schaetzwert.
    let per_veh = if world.GetBuildTime(veh, sp) > 0 && world.GetProductionCapacity(mapVehicleFactory, sp) > 0 {
        world.GetBuildTime(veh, sp) as f64 * world.GetProductionCapacity(mapVehicleFactory, sp) as f64 / 128.0
    } else { BUILD_VEH as f64 };
    let duration = |factories: i32| -> f64 { let tf = piece as f64 * per_veh / factories as f64; if tf > t_ore { tf } else { t_ore } };
    let now = duration(f);
    let then = duration(f + 1);
    if now <= par_.reaction || then > now * par_.factory_gain { if world.Tick() % 5000 < CYCLE { notify(world, z, "fabrik", mapVehicleFactory, z.bx, z.by, &format!("zweite Fabrik nein: {} Fahrzeuge, mit {} Fabrik(en) {} Ticks, mit einer mehr {} (Erz-Grenze {}, Reaktion {})", piece, f, now as i32, then as i32, t_ore as i32, par_.reaction as i32)); } return false; } // schnell genug, oder das Erz begrenzt
    // Arbeiter nur aus freien oder ueberzaehligen Stellen (Rang < 50)
    let rn = rank_new(world, z, l, mapVehicleFactory, f);
    let bea = claimed(world, l, M_WRK as i32, rn, mapVehicleFactory);
    // Rust (PAR wissArbeit): Wissenschaftler, die die Forschung abgeben kann (Teams ueber 1), springen als Arbeiter ein
    let sci_reserve = research_reserve(world, z);
    let wrk_vf = world.GetWorkersRequired(mapVehicleFactory, sp);
    if wrk_vf > l.wrk_free + l.wrk_idleable[5] - bea + sci_reserve { if world.Tick() % 5000 < CYCLE { notify(world, z, "fabrik", mapVehicleFactory, z.bx, z.by, &format!("zweite Fabrik nein: Arbeiter fehlen (braucht {}, frei {}, stilllegbar {}, beansprucht {}, aus Forschung {})", wrk_vf, l.wrk_free, l.wrk_idleable[5], bea, sci_reserve)); } return false; }
    let nm = name(world, veh);
    *text = snp(format!("Fahrzeugfabrik {}: {} {} fehlen, mit {} Fabrik(en) {} Ticks, mit einer mehr {} (Erz-Grenze {})",
                        f + 1, piece, nm, f, now as i32, then as i32, t_ore as i32), n as usize);
    true
}

/// C++: int baubar(const Zustand& z, const Lage& l, int typ, bool darfVorgemerktes, char* grund, int n)  (op2_ki.hpp:1787)
pub fn buildable(world: &mut dyn World, z: &State, l: &Situation, typ: i32, may_reserved: bool, reason: &mut String, n: i32) -> i32 {
    let n = n as usize;
    if !kit_possible(world, z, typ) { let tf = tech_for(world, typ); *reason = snp(format!("Technik {} fehlt", tf), n); return 1; }
    let sp = z.player;
    let ore = world.GetOreCost(typ, sp);
    let rare_cost = world.GetRareOreCost(typ, sp);
    // Wichtigere Vorhaben halten ihr Erz und ihre Arbeiter fest (Ansprueche); das Gebaeude bekommt nur den Rest.
    let hg = has_bld(world, z, l, typ);
    let mut r = rank_new(world, z, l, typ, hg);
    if r < 0 { r = 0; }
    let free = (if may_reserved { l.ore } else { l.ore - l.before_ore }) - claimed(world, l, M_ORE as i32, r, typ);
    let free_sel = (if may_reserved { l.rare } else { l.rare - l.before_rare }) - claimed(world, l, M_RARE as i32, r, typ);
    // Seltenerz nur pruefen, wenn das Gebaeude welches kostet
    if ore > free || (rare_cost > 0 && rare_cost > free_sel) {
        *reason = snp(format!("Erz {}/{}, Seltenerz {}/{} (Rest nach {}Anspruechen ab Rang {})", free, ore, free_sel, rare_cost,
                             if may_reserved { "" } else { "Vormerkung und " }, r), n);
        return 2;
    }
    if standard_people(world, l) { return 0; }
    // Steht schon eins dieses Typs ohne Personal da, bringt ein weiteres nichts
    if typ < 128 && l.unoccupied[ix(typ)] > 0 {
        let nm = name(world, typ);
        *reason = snp(format!("schon {} {} ohne Personal", l.unoccupied[ix(typ)], nm), n);
        return 4;
    }
    // Arbeiter: frei + stilllegbar (unwichtigere Gebaeude) - was gleich wichtige oder wichtigere Ansprueche brauchen
    let wrk = world.GetWorkersRequired(typ, sp);
    let still = l.wrk_idleable[if r / 10 > 10 { 10 } else { (r / 10) as usize }];
    let occupied = claimed(world, l, M_WRK as i32, r, typ);
    let available = l.wrk_free + still - occupied;
    if wrk > available {
        *reason = snp(format!("fehlen {} Arbeiter (frei {}, stilllegbar {}, beansprucht ab Rang {}: {})", wrk - available,
                             l.wrk_free, still, r, occupied), n);
        return 3;
    }
    0
}

/// C++: void vorhabenMerken(const Zustand& z, const Lage& l, int typ)  (op2_ki.hpp:1820)
pub fn project_remember(world: &mut dyn World, z: &State, l: &Situation, typ: i32) {
    let sp = (z.player & 7) as usize;
    let mut a = Claim::default();
    a.typ = typ; a.project = true;
    let hg = has_bld(world, z, l, typ);
    a.rank = rank_new(world, z, l, typ, hg);
    a.amount[M_WRK] = world.GetWorkersRequired(typ, z.player); a.amount[M_SCI] = world.GetScientistsRequired(typ, z.player);
    a.amount[M_ORE] = world.GetOreCost(typ, z.player); a.amount[M_RARE] = world.GetRareOreCost(typ, z.player);
    g_n_project.with(|nv| g_project.with(|gv| {
        let mut nv = nv.borrow_mut();
        let mut gv = gv.borrow_mut();
        let mut k: i32 = -1;
        for i in 0..nv[sp] as usize { if gv[sp][i].typ == typ { return; } } // schon gemerkt
        if (nv[sp] as usize) < MAX_PROJECT { k = nv[sp]; nv[sp] += 1; }
        else {
            for i in 0..MAX_PROJECT {
                if gv[sp][i].rank < a.rank && (k < 0 || gv[sp][i].rank < gv[sp][k as usize].rank) { k = i as i32; }
            }
        }
        if k >= 0 { gv[sp][k as usize] = a; }
    }));
}

/// C++: bool waehle(const Zustand& z, const Lage& l, int typ, int bereich, bool vorgemerkt, Wahl& w, const char* fmt, ...)  (op2_ki.hpp:1833)
pub fn choose(world: &mut dyn World, z: &State, l: &Situation, typ: i32, area: i32, reserved: bool, w: &mut Choice, text: &str) -> bool {
    let mut reason = String::new();
    let not = buildable(world, z, l, typ, reserved, &mut reason, 160);
    if not == 2 || not == 3 { project_remember(world, z, l, typ); }
    if not != 0 {
        // Den Grund des wichtigsten Kandidaten merken, auch wenn er nicht baubar ist (fuer die Spur).
        if w.why.is_empty() {
            let nm = name(world, typ);
            w.why = snp(format!("{} {} wartet: {}", AREA[area as usize], nm, reason), 200);
        }
        return false;
    }
    let text = snp(text.to_string(), 160);
    w.typ = typ; w.area = area;
    w.why = snp(format!("{}: {}", AREA[area as usize], text), 200);
    true
}

/// C++: int wohnTyp(const Zustand& z, const Lage& l)  (op2_ki.hpp:1855)
pub fn living_typ(world: &mut dyn World, z: &State, l: &Situation) -> i32 {
    let sp = z.player;
    let mut best = mapResidence;
    let mut best_cap = world.GetProductionCapacity(mapResidence, sp);
    let mut best_per_site = if best_cap > 0 { world.GetOreCost(mapResidence, sp) as f64 / best_cap as f64 } else { 1e9 };
    const LARGER: [i32; 2] = [mapReinforcedResidence, mapAdvancedResidence];
    for &t in LARGER.iter() {
        let tf = tech_for(world, t);
        if !has_tech(world, z, tf) { continue; }
        let cap = world.GetProductionCapacity(t, sp);
        let ore = world.GetOreCost(t, sp);
        if cap <= 0 { continue; }
        let per_site = ore as f64 / cap as f64;
        if if l.ore - l.before_ore >= 2 * ore { cap > best_cap } else { per_site < best_per_site } { best = t; best_cap = cap; best_per_site = per_site; }
    }
    best
}

/// C++: bool bereichWahl(const Zustand& z, const Lage& l, int b, Wahl& w)  (op2_ki.hpp:1873)
pub fn area_choice(world: &mut dyn World, z: &State, l: &Situation, b: i32, w: &mut Choice) -> bool {
    if b == B_COLONY { return choice_colony(world, z, l, b, w); }
    if b == B_TARGET { return choice_target(world, z, l, b, w); }
    if b == B_DEFENSE { return choice_defense(world, z, l, b, w); }
    choice_economy(world, z, l, b, w)
}

/// Kolonie: Labor/Kindergarten/Uni zuerst, dann die groesste Luecke (Wohnraum, Medizin, Freizeit, Forum, GORF, DIRT)
pub(super) fn choice_colony(world: &mut dyn World, z: &State, l: &Situation, b: i32, w: &mut Choice) -> bool {
    let mov = l.people;
    let people = standard_people(world, l);
    // Fehlt Kindergarten oder Uni die Technik und gibt es noch kein Labor, ist das Labor der erste Kolonie-Schritt
    let growth_needs_lab = (has_bld(world, z, l, mapNursery) == 0 && !kit_possible(world, z, mapNursery))
        || (has_bld(world, z, l, mapUniversity) == 0 && !kit_possible(world, z, mapUniversity));
    if growth_needs_lab && has_bld(world, z, l, mapStandardLab) == 0 && has_bld(world, z, l, mapBasicLab) == 0
        && choose(world, z, l, mapStandardLab, b, false, w, "Labor zuerst -- Kindergarten/Uni brauchen erst Forschung") { return true; }
    // Kindergarten vor Uni, dann nach groesster Luecke: Wohnraum, Medizin, Freizeit, Forum.
    if has_bld(world, z, l, mapNursery) == 0 && choose(world, z, l, mapNursery, b, false, w, "Kindergarten -- ohne ihn keine neuen Kinder") { return true; }
    if has_bld(world, z, l, mapUniversity) == 0 && choose(world, z, l, mapUniversity, b, false, w, "Universitaet -- bildet Arbeiter und Wissenschaftler aus") { return true; }
    if people { return false; }
    // PAR moralFest: stabile Moral -- Wohnraum, Medizin, Freizeit, Forum, GORF, DIRT bringen nichts
    if morale_fixed_active(world, z) { return false; }
    #[derive(Clone, Copy)]
    struct K { typ: i32, value: i32, text: &'static str }
    let mut k = [K { typ: 0, value: 0, text: "" }; 12];
    let mut nk = 0usize;
    let med = if mov > 0 { l.med_cap * 100 / mov } else { 100 };
    let leisure = if mov > 0 { l.leisure_cap * 100 / mov } else { 100 };
    let frm = if mov > 0 { l.forum_cap * 100 / mov } else { 100 };
    let mut living_en_route = false;
    const HOUSES: [i32; 3] = [mapResidence, mapReinforcedResidence, mapAdvancedResidence];
    for &t in HOUSES.iter() {
        if l.in_build[ix(t)] + planned(world, z, t) + l.kits_in_game[ix(t)] > 0 { living_en_route = true; }
    }
    let living_kind = living_typ(world, z, l);
    // Wohnraum-Puffer: 10 Plaetze, beim Bevoelkerungsziel so viel, wie die Kolonie gerade waechst (ein Haus mehr)
    let buffer = if z.target == 2 && z.target_reached == 0 { 25 } else { 10 };
    if mov + buffer > l.living_space && !living_en_route { k[nk] = K { typ: living_kind, value: 60 + mov - l.living_space, text: "Wohnraum" }; nk += 1; }
    if med < 100 && l.in_build[ix(mapMedicalCenter)] == 0 { k[nk] = K { typ: mapMedicalCenter, value: 100 - med, text: "Medizin" }; nk += 1; }
    // Freizeitzentrum nach Luecke, wie Medizin
    if leisure < 100 && l.in_build[ix(mapRecreationFacility)] == 0 { k[nk] = K { typ: mapRecreationFacility, value: 100 - leisure, text: "Freizeit" }; nk += 1; }
    // Forum nur, wenn seine Technik fuer diese Kolonie erreichbar ist
    let tf_f = tech_for(world, mapForum);
    let forum_tech = tb::tech(tf_f);
    let forum_goes = match forum_tech { None => true, Some(t) => own_cost_t(world, z, t) >= 0 };
    if forum_goes && frm < 100 && mov > 60 && l.in_build[ix(mapForum)] == 0 { k[nk] = K { typ: mapForum, value: (100 - frm) / 2, text: "Forum" }; nk += 1; }
    // Missionsmodus (PAR raumhafen, Nutzer 2026-11-22): ein Raumhafen in der Mitte der Basis, ohne Satelliten-Ziel
    if par(z.player).spaceport >= 0.5 && !super::super::order::script(z) && has_bld(world, z, l, mapSpaceport) == 0 && l.in_build[ix(mapSpaceport)] == 0
        && planned(world, z, mapSpaceport) == 0 && kit_possible(world, z, mapSpaceport) && mov > 60 {
        k[nk] = K { typ: mapSpaceport, value: 80, text: "Raumhafen der Mission" }; nk += 1;
    }
    // Missionsmodus, Plymouth (PAR spinnen, Nutzer 2026-11-22: "fuege jetzt noch die Spinnen hinzu"): Spinnenfabrik -- nur sie
    // baut Spinnen (Spielregel); die Spinnen reparieren je Basis
    // (die Spinnenfabrik einer zweiten Basis zaehlt nicht -- sonst bekam die Hauptbasis nie Spinnen)
    let af_main = world.PlayerBuildingEnum(z.player, mapArachnidFactory).len();
    if par(z.player).spiders >= 0.5 && !super::super::order::script(z) && !world.IsEden(z.player) && af_main == 0
        && l.in_build[ix(mapArachnidFactory)] == 0 && planned(world, z, mapArachnidFactory) == 0 && kit_possible(world, z, mapArachnidFactory) && mov > 60 {
        k[nk] = K { typ: mapArachnidFactory, value: 55, text: "Spinnenfabrik der Mission" }; nk += 1;
    }
    // Missionsmodus (PAR mhd, Nutzer 2026-11-22: "wenn Seltenerz verfuegbar ist, soll ein MHD-Generator gebaut werden")
    if par(z.player).mhd >= 0.5 && !super::super::order::script(z) && has_bld(world, z, l, mapMHDGenerator) == 0 && l.in_build[ix(mapMHDGenerator)] == 0
        && planned(world, z, mapMHDGenerator) == 0 && kit_possible(world, z, mapMHDGenerator)
        && (has_bld(world, z, l, mapRareOreMine) > 0 || l.rare >= world.GetRareOreCost(mapMHDGenerator, z.player)) {
        k[nk] = K { typ: mapMHDGenerator, value: 60, text: "MHD-Generator der Mission (Seltenerz da)" }; nk += 1;
    }
    // Missionsmodus (PAR solar): Solarkraftwerk, sobald ein Solarsatellit im All ist (forschung/raumfahrt.rs startet ihn)
    if par(z.player).solar >= 0.5 && !super::super::order::script(z) && world.GetSatelliteCount(z.player, mapSolarSatellite) > 0
        && has_bld(world, z, l, mapSolarPowerArray) == 0 && l.in_build[ix(mapSolarPowerArray)] == 0 && planned(world, z, mapSolarPowerArray) == 0
        && kit_possible(world, z, mapSolarPowerArray) {
        k[nk] = K { typ: mapSolarPowerArray, value: 60, text: "Solarkraftwerk der Mission (Satellit im All)" }; nk += 1;
    }
    // GORF und DIRT: nach Auslastung -- GORF genau eins in Betrieb, DIRT bis die angeschlossenen Gebaeude abgedeckt sind
    {
        let tg = tech_for(world, mapGORF);
        if has_tech(world, z, tg) && l.gorf_running == 0 && has_bld(world, z, l, mapGORF) == 0 && l.in_build[ix(mapGORF)] == 0 {
            k[nk] = K { typ: mapGORF, value: 60, text: "GORF (keins in Betrieb)" }; nk += 1;
        }
        let td = tech_for(world, mapDIRT);
        if has_tech(world, z, td) && l.dirt_coverage < 100 && l.in_build[ix(mapDIRT)] == 0 && planned(world, z, mapDIRT) + l.kits_in_game[ix(mapDIRT)] == 0 {
            k[nk] = K { typ: mapDIRT, value: 100 - l.dirt_coverage, text: "DIRT-Abdeckung" }; nk += 1;
        }
    }
    for i in 0..nk { for j in i + 1..nk { if k[j].value > k[i].value { let t = k[i]; k[i] = k[j]; k[j] = t; } } }
    for i in 0..nk {
        // Kleine Luecken (unter 20 %) schliesst die Upgrade-Forschung
        if k[i].typ != living_kind && (k[i].value < 20 || (k[i].value < 30 && l.wrk_free < 2)) { continue; }
        if choose(world, z, l, k[i].typ, b, false, w, &format!("{} (Wohnraum {}, Medizin {} %, Freizeit {} %, Forum {} % bei {} Bewohnern)",
                  k[i].text, l.living_space, med, leisure, frm, mov)) { return true; }
    }
    return false;
}

/// Ziel Satellit: Labor, Advanced Lab, Spaceport der Reihe nach
pub(super) fn choice_target(world: &mut dyn World, z: &State, l: &Situation, b: i32, w: &mut Choice) -> bool {
    if z.target != 1 || z.target_reached != 0 { return false; }
    // Die Seltenerz-Schmelze ist kein fester Schritt: die Rohstoff-Bilanz entscheidet.
    const ROW: [i32; 3] = [mapStandardLab, mapAdvancedLab, mapSpaceport];
    const WHY: [&str; 3] = ["Labor fuer die Forschungskette", "Space Program braucht ein Advanced Lab", "Spaceport"];
    for i in 0..3 {
        if has_bld(world, z, l, ROW[i]) != 0 { continue; }
        if choose(world, z, l, ROW[i], b, true, w, &format!("{}", WHY[i])) { return true; }
        if kit_possible(world, z, ROW[i]) { return false; } // naechster Schritt baubar, aber noch nicht leistbar: warten
    }
    return false;
}

/// Verteidigung: Aussenpostenturm, Fahrzeugfabrik, Raumhafen fuer EMP, weitere Fabrik, sonst Tuerme bis zum Turmanteil
pub(super) fn choice_defense(world: &mut dyn World, z: &State, l: &Situation, b: i32, w: &mut Choice) -> bool {
    let missing = combat_missing(world, z, l);
    let outer = outer_tower_missing(world, z);
    if outer >= 0 && has_bld(world, z, l, mapGuardPost) < MAX_WT + 2
        && choose(world, z, l, mapGuardPost, b, z.threat >= 50, w, &format!("Wachturm fuer den Aussenposten bei {},{} (Bedrohung {})",
                  z.outer_x[outer as usize], z.outer_y[outer as usize], z.threat)) { return true; }
    if missing <= 0 { return false; }
    // Lynx erforscht, aber keine Fahrzeugfabrik: die zuerst
    if has_tech(world, z, 3851) && has_bld(world, z, l, mapVehicleFactory) == 0
        && choose(world, z, l, mapVehicleFactory, b, z.threat >= 50, w, &format!("Fahrzeugfabrik fuer Lynx (fehlt {} Kampfwert)", missing)) { return true; }
    // Weitere Fahrzeugfabrik, wenn die vorhandenen zu langsam nachruesten und Erz und Arbeiter sie tragen
    {
        let mut text = String::new();
        // Raumhafen fuer die EMP-Rakete
        let mut emp_value = 0;
        if emp_possible(world, z) && has_bld(world, z, l, mapSpaceport) == 0 && l.bld[ix(mapRareOreMine)] > 0 && emp_pays_off(world, z, Some(&mut emp_value)) {
            let combat_val = emp_cost_value(world, z);
            if choose(world, z, l, mapSpaceport, b, false, w, &format!("Raumhafen fuer EMP-Raketen (dichteste Feindabwehr Wert {}, Rakete kostet ~{})",
                      emp_value, combat_val)) { return true; }
        }
        if further_factory_pays_off(world, z, l, &mut text, 160) {
            let t2 = text.clone();
            if choose(world, z, l, mapVehicleFactory, b, false, w, &format!("{}", t2)) { return true; }
        }
    }
    let (share, laser_extra) = tower_share_now(world, z);
    let extra_wt = laser_extra + if par(z.player).terrain > 0.0 { super::expansion::pass_towers_target_count(world, z) } else { 0 };
    if has_bld(world, z, l, mapGuardPost) >= MAX_WT + extra_wt { return false; }
    // Weniger Tuerme: Tuerme nur, solange noch kein Kampffahrzeug gebaut werden kann, oder bis zum Turm-Anteil am Soll
    {
        let vehicle_goes = chassis_choice(world, z, 1 << 20) != 0 && has_bld(world, z, l, mapVehicleFactory) != 0;
        // Eigenes Budget je Basis (op2-ki#11 Stufe 2): mit mehreren Basen zaehlen nur die Tuerme der Startbasis (ihre Sicht);
        // die Zweitbasen rechnen ihr Soll selbst (basisTurmSoll). Mit einer Basis ist das z.eigeneWTWert.
        let wt_value = if count_bases(z) > 1 { tower_value_present(world, z) } else { z.own_wt_value };
        let tower_value = wt_value + (planned(world, z, mapGuardPost) + l.kits_in_game[ix(mapGuardPost)] + l.in_build[ix(mapGuardPost)]) * VALUE_WT;
        let tower_value = if par(z.player).terrain > 0.0 && super::expansion::pass_open(world, z) { (tower_value as f64 / 2.0) as i32   /* Turm am Pass zaehlt halb (frueher engTurmFaktor) */ } else { tower_value };
        let probe_at = par(z.player).probe;
        if probe_at >= 2.0 && (world.Tick() as f64) >= probe_at && (world.Tick() as f64) < probe_at + 600.0 {
            let (g, k1, k2, hg) = (planned(world, z, mapGuardPost), l.kits_in_game[ix(mapGuardPost)], l.in_build[ix(mapGuardPost)], has_bld(world, z, l, mapGuardPost));
            notify(world, z, "sonde", mapGuardPost, 0, 0, &format!("Sonde Turm fahrzeugGeht {} turmWert {} (wt {} geplant {} kits {} imBau {}) soll {} anteil {:.6} wt {}",
                vehicle_goes as i32, tower_value, z.own_wt_value, g, k1, k2, z.target_count_army, z.tower_share, hg));
        }
        if vehicle_goes && tower_value as f64 >= z.target_count_army as f64 * share { return false; }
    }
    // Unter Druck darf die Verteidigung auch vorgemerktes Erz nehmen
    return choose(world, z, l, mapGuardPost, b, z.threat >= 50, w, &format!("Wachturm (Feind Wert {}, eigener {}, Soll {}, fehlt {}, Bedrohung {})",
                  z.enemy_army, z.own_army, z.target_count_army, missing, z.threat));
}

/// Turm-Anteil am Armee-Soll und Zuschlag an Tuermen zur Zeit (fuer jede Basis gleich). Eden ohne Railgun (Nutzer
/// 2026-11-20): Laser verliert gegen Mikrowelle (Arena: ein Drittel bis doppelt so viel Erz noetig), eine Turmstellung haelt
/// dagegen -- mehr Tuerme (PAR laserTuerme) und ein eigener Turmanteil (laserTurmAnteil).
pub fn tower_share_now(world: &mut dyn World, z: &State) -> (f64, i32) {
    let laser_time = world.IsEden(z.player) && !has_tech_id(world, z, 5506);
    let share = if laser_time && par(z.player).laser_tower_share > 0.0 { par(z.player).laser_tower_share } else { z.tower_share };
    (share, if laser_time { par(z.player).laser_towers as i32 } else { 0 })
}

/// Kampfwert der fertigen Tuerme, die diese Welt sieht (in der Basis-Schleife: die der Basis)
pub fn tower_value_present(world: &mut dyn World, z: &State) -> i32 {
    let mut w = 0;
    for b in world.PlayerBuildingEnum(z.player, mapGuardPost) {
        if world.IsLive(b) && world.GetCurAction(b) != moObjWait { w += combat_value(world, b); }
    }
    w
}

/// Hoechstens so viele Tuerme hat eine belieferte Basis (ohne eigene Strukturfabrik; Nutzer 01.12.: als Bausaetze von daheim)
pub const TOWER_SUPPLIED_MAX: i32 = 2;

/// Gewicht des Turmsolls einer Basis gegen die Startbasis (op2-ki#11 Stufe 2): Wert x (0,5 + Bedrohung dort) gegen dasselbe
/// der Startbasis, hoechstens 1. Die Startbasis hat 1 (ihr Soll wie bisher).
pub fn tower_weight(w0: f64, b0: f64, wk: f64, bk: f64) -> f64 {
    let n = w0.max(1.0) * (0.5 + b0.clamp(0.0, 1.0));
    (wk.max(0.0) * (0.5 + bk.clamp(0.0, 1.0)) / n).clamp(0.0, 1.0)
}

/// Turmsoll der Basis k (op2-ki#11 Stufe 2, Plan 01.12.): dieselbe Rechnung wie die Startbasis (wahlVerteidigung: Turm-Anteil
/// am Armee-Soll, Hoechstzahl MAX_WT + Laser-Zuschlag), mit eigenem Budget je Basis: Soll-Kampfwert = Armee-Soll x Anteil x
/// turmGewicht (Wert wie bei den Wachen: Basiswert + Kommandozentrale als Ziel, Bedrohung am Ort aus den Zwecken). Ohne
/// moegliches Kampffahrzeug wie daheim bis zur Hoechstzahl. Belieferte Basen (ohne eigene Strukturfabrik) hoechstens
/// TURM_BELIEFERT_MAX. Ergebnis: (Soll-Kampfwert, Hoechstzahl).
pub fn base_tower_target_count(world: &mut dyn World, z: &State, l: &Situation, k: usize, supplied: bool) -> (f64, i32) {
    let (share, laser_extra) = tower_share_now(world, z);
    let mut highest = MAX_WT + laser_extra;
    if supplied { highest = highest.min(TOWER_SUPPLIED_MAX); }
    let vehicle_goes = chassis_choice(world, z, 1 << 20) != 0 && l.bld[ix(mapVehicleFactory)] != 0;
    if !vehicle_goes { return (f64::MAX, highest); }
    let cc = super::combat::weak_target_value(world, mapCommandCenter, z.player) as f64;
    let g = if k == 0 || k >= count_bases(z) { 1.0 } else {
        tower_weight(super::super::purposes::base_value(z, 0) + cc, z.bases[0].threat, super::super::purposes::base_value(z, k) + cc, z.bases[k].threat)
    };
    (z.target_count_army as f64 * share * g, highest)
}

/// Wirtschaft: Labor fuer die Forschung, Fahrzeugfabrik, Schmelze, Garage, Robot Command Center, Erz/Seltenerz, Lager
pub(super) fn choice_economy(world: &mut dyn World, z: &State, l: &Situation, b: i32, w: &mut Choice) -> bool {
    let sp = z.player;
    // Labor, das die Forschung braucht
    if z.lab_wish != 0 && has_bld(world, z, l, z.lab_wish) == 0 {
        let nm = name(world, z.lab_wish);
        if choose(world, z, l, z.lab_wish, b, false, w, &format!("{} -- die Forschung Richtung {} braucht es (Dringlichkeit {})",
                  nm, z.lab_for, z.lab_value)) { return true; }
    }
    if has_bld(world, z, l, mapVehicleFactory) == 0 && choose(world, z, l, mapVehicleFactory, b, false, w, "Fahrzeuge nachbauen") { return true; }
    // Neues Modell: die Schmelze vor Garage und Robot Command Center -- sie bezahlt sich in wenigen tausend Ticks, das RCC in
    // zehntausenden; wartet sie hinter einem RCC, das auf Erz wartet, kommt sie nie (gemessen: eine Schmelze die ganze Partie).
    if par(sp).ore_expansion >= 0.5 {
        let bal = balance(world, z, l);
        let ore_pick = ore_choice(world, z, l, &bal);
        if ore_pick.typ == mapCommonOreSmelter && ore_pick.benefit >= par(sp).smelter_benefit
            && choose(world, z, l, ore_pick.typ, b, false, w, &format!("CommonOreSmelter -- Bilanz: Erz fehlt {} im Horizont, Nutzen {:.1} (Route bringt {})",
                      bal.bottleneck_ore, ore_pick.benefit, bal.route_ore)) { return true; }
    }
    // Garage: wenn die Ersparnis an den beschaedigten Fahrzeugen in Basisnaehe die Baukosten erreicht
    if has_bld(world, z, l, mapGarage) == 0 && kit_possible(world, z, mapGarage) {
        let mut saving = 0.0f64;
        for v in world.PlayerVehicleEnum(sp) {
            if !world.IsLive(v) || !fighters(world, v) || world.GetType(v) == mapScorpion { continue; }
            let lo = world.Location(v);
            let ex = ed_x(world, z, lo);
            let ey = ed_y(world, z, lo);
            if distance2(world, ex, ey, z.bx, z.by) > 35 * 35 { continue; }
            let ct = world.GetType(v);
            let wt = world.GetWeapon(v);
            let hp = world.GetHitPoints(ct, sp);
            if hp > 0 { saving += 0.5 * (world.GetOreCost(ct, sp) + world.GetOreCost(wt, sp)) as f64 * world.GetDamage(v) as f64 / hp as f64; }
        }
        if saving >= world.GetOreCost(mapGarage, sp) as f64
            && choose(world, z, l, mapGarage, b, false, w, &format!("Garage -- beschaedigte Fahrzeuge, Ersparnis {} Erz", saving as i32)) { return true; }
    }
    // Robot Command Center: schaltet die bessere Wegfindung frei. Lohnt, wenn der Zeitgewinn der Lastwagen die Baukosten einbringt.
    if has_bld(world, z, l, mapRobotCommand) == 0 && ore_routes(world, z) > 0 && has_bld(world, z, l, mapVehicleFactory) != 0 && kit_possible(world, z, mapRobotCommand) {
        let blr = balance(world, z, l);
        let mut flow = ore_routes(world, z) as f64 * blr.route_ore as f64 * 1000.0 / par(sp).horizon; // Erz je 1000 Ticks
        if z.inflow_ore > flow { flow = z.inflow_ore; }
        let rk = world.GetOreCost(mapRobotCommand, sp);
        let gain_per_tick = 0.03 * flow / 1000.0;
        let now_t = world.Tick();
        let score_t = score_tick(z.player); let rest = if score_t - now_t > 40000 { score_t - now_t } else { 40000 };
        if gain_per_tick > 0.0 && rk as f64 / gain_per_tick < rest as f64
            && choose(world, z, l, mapRobotCommand, b, false, w, &format!("Robot Command Center -- bessere Wegfindung, bringt die Kosten in {} Ticks ein", (rk as f64 / gain_per_tick) as i32)) { return true; }
    }
    // Erz oder Seltenerz: aus der Rohstoff-Bilanz, ohne feste Reihenfolge. Nur, was sich im Horizont bezahlt.
    {
        let bal = balance(world, z, l);
        let ore_pick = ore_choice(world, z, l, &bal);
        if ore_pick.typ != mapNone && ore_pick.benefit >= par(sp).smelter_benefit {
            let nm = name(world, ore_pick.typ);
            if choose(world, z, l, ore_pick.typ, b, ore_pick.typ == mapRareOreSmelter && z.target == 1 && z.target_reached == 0, w,
                      &format!("{} -- Bilanz: Erz fehlt {}, Seltenerz fehlt {} (Treiber {}), Nutzen {:.1} (Route bringt {} bzw. {} im Horizont)",
                               nm, bal.bottleneck_ore, bal.bottleneck_rare, bal.driver, ore_pick.benefit, bal.route_ore, bal.route_rare)) { return true; }
        }
    }
    // Lager nur, wenn ein vorgemerktes Vorhaben mehr Erz braucht, als ins Lager passt -- ein volles Lager ist kein Grund.
    let storage = has_bld(world, z, l, mapCommonStorage);
    if storage < 2 && l.ore_max > 0 && l.before_ore + l.before_over > l.ore_max && l.in_build[ix(mapCommonStorage)] == 0
        && choose(world, z, l, mapCommonStorage, b, false, w, &format!("{} braucht {} Erz, Lager fasst {} (Lager {} von max. 2)",
                  l.before_for, l.before_ore + l.before_over, l.ore_max, storage)) { return true; }
    false
}


/// C++: Wahl bauWahl(const Zustand& z, const Lage& l)  (op2_ki.hpp:2202)
pub fn build_choice(world: &mut dyn World, z: &State, l: &Situation) -> Choice {
    let mut w = Choice { typ: mapNone, area: -1, why: String::new() };
    let sp7 = (z.player & 7) as usize;
    let tick = world.Tick();
    g_n_project.with(|v| v.borrow_mut()[sp7] = 0);
    g_project_tick.with(|v| v.borrow_mut()[sp7] = tick); // die Vorhaben dieser Wahl ersetzen die alten
    // Drehbuch der Mission (befehl.rs): ohne Grundversorgung nur die Liste der Phase
    if super::super::order::script(z) && !super::super::order::basic_supply(z) {
        if let Some(w) = super::super::order::build_choice(world, z, l) { return w; }
    }
    // 1. Notfaelle
    if has_bld(world, z, l, mapCommandCenter) == 0 { emergency(&mut w, mapCommandCenter, "keine Kommandozentrale".to_string()); return w; }
    if has_bld(world, z, l, mapStructureFactory) == 0 { emergency(&mut w, mapStructureFactory, "keine Strukturfabrik".to_string()); return w; }
    if has_bld(world, z, l, mapTokamak) == 0 { emergency(&mut w, mapTokamak, "kein Kraftwerk".to_string()); return w; }
    if has_bld(world, z, l, mapCommonOreSmelter) == 0 { emergency(&mut w, mapCommonOreSmelter, "keine Erzschmelze".to_string()); return w; }
    if has_bld(world, z, l, mapAgridome) == 0 { emergency(&mut w, mapAgridome, "keine Nahrung".to_string()); return w; }
    let tokamak_en_route = planned(world, z, mapTokamak) + l.kits_in_game[ix(mapTokamak)] + l.in_build[ix(mapTokamak)];
    let agri_en_route = planned(world, z, mapAgridome) + l.kits_in_game[ix(mapAgridome)] + l.in_build[ix(mapAgridome)];
    // Strompuffer: Reserve ein Fuenftel der Erzeugung, damit ein verlorenes Kraftwerk nicht sofort die Kolonie abschaltet.
    let power_buffer = 25 + world.GetAmountPowerGenerated(z.player) / 5;
    if l.power_free < power_buffer && tokamak_en_route == 0 { emergency(&mut w, mapTokamak, format!("nur {} Strom frei (Puffer {})", l.power_free, power_buffer)); return w; }
    let range = food_range(world, l);
    if (range < 3000 || l.food < 300) && l.food_net <= 0 && agri_en_route == 0 {
        emergency(&mut w, mapAgridome, format!("Nahrung {}, netto {:+}", l.food, l.food_net)); return w;
    }
    // Drehbuch mit Grundversorgung: nach den Notfaellen Wohnraum, wenn ueberbelegt, sonst die Liste der Phase
    if super::super::order::script(z) {
        if !standard_people(world, l) && l.people > l.living_space && planned(world, z, mapResidence) + l.kits_in_game[ix(mapResidence)] + l.in_build[ix(mapResidence)] == 0 {
            let wt = living_typ(world, z, l);
            if choose(world, z, l, wt, B_COLONY, false, &mut w, &format!("Drehbuch, Grundversorgung: Wohnraum ({} Bewohner auf {} Plaetzen)", l.people, l.living_space)) { return w; }
        }
        // Bevoelkerung: die Kolonie-Bauten (Wohnen, Kindergarten, Universitaet, Medizin, Freizeit, DIRT, Nahrung) entscheidet
        // die KI weiter selbst -- nur mit der Bauliste starb die Kolonie aus (Sim cm03: 5 Arbeiter, 0 Kinder bei 120 000)
        if !standard_people(world, l) {
            // Kindergarten, Universitaet und Medizinzentrum baut sonst die Eroeffnung -- im Drehbuch hier
            for (typ, txt) in [(mapNursery, "Kindergarten (sonst keine Geburten)"), (mapUniversity, "Universitaet (Ausbildung)"), (mapMedicalCenter, "Medizinzentrum")] {
                if has_bld(world, z, l, typ) == 0 && kit_possible(world, z, typ)
                    && choose(world, z, l, typ, B_COLONY, false, &mut w, &format!("Drehbuch, Grundversorgung: {}", txt)) { return w; }
            }
            if choice_colony(world, z, l, B_COLONY, &mut w) { return w; }
        }
        if let Some(w2) = super::super::order::build_choice(world, z, l) { return w2; }
    }
    // PAR wohnVorrang (2026-11-20, Personal-Engpass frueh): ueberbelegt (mehr Bewohner als Wohnraum) und kein Wohnhaus
    // unterwegs -> Wohnhaus vor der Eroeffnung. Gemessen: 54 Bewohner auf 50 Plaetzen bis Tick ~12700, die Moralstufe
    // senkt Geburten und hebt das Sterben (morale.txt CROWDED).
    // wohnVorrang >= 1.5 (2026-11-21): erst nach den Gebaeuden der Eroeffnung -- vorher schob das Wohnhaus den Kindergarten
    let wv_stage = 3.0;   // wohnVorrang fest 3
    // wohnVorrang >= 2.5 (Nutzer 2026-11-21): nur als Teil der Eroeffnung -- Wohnhaus, Kindergarten, Universitaet
    let wv_lock = if wv_stage >= 2.5 { !super::research::opening_builds_still(world, z, l) } else { wv_stage >= 1.5 && super::research::opening_builds_still(world, z, l) };
    if wv_stage >= 0.5 && !wv_lock && !morale_fixed_active(world, z) && !standard_people(world, l) && l.people > l.living_space
        && planned(world, z, mapResidence) + l.kits_in_game[ix(mapResidence)] + l.in_build[ix(mapResidence)] == 0 && kit_possible(world, z, mapResidence) {
        if choose(world, z, l, mapResidence, B_COLONY, false, &mut w, &format!("Wohnraum vor allem anderen: {} Bewohner auf {} Plaetzen", l.people, l.living_space)) { return w; }
    }
    // Eroeffnung der Forschung: das Labor fuer eines ihrer offenen Themen zuerst (der Lynx braucht das Advanced Lab;
    // es baut sich ~3300 Ticks, bestellt erst nach Universitaet und Wohnraum stand es zu spaet)
    // ... aber in der Reihenfolge Kindergarten, Universitaet, Labor (Nutzer 2026-11-19): sie sind der Zweck der ersten
    // Eroeffnungsthemen (3304, 3305). Drueckte das Labor den Kindergarten nach hinten, fehlten spaeter die Arbeiter, ihn zu
    // besetzen -- die Kolonie starb aus (mp6_31 Seed 1)
    // PAR eroeffFolge (Nutzer 2026-11-21): Universitaet, AdvancedLab, dann Kindergarten
    let sequence: &[(i32, &str)] = &[(mapUniversity, "Eroeffnung (Folge): Universitaet zuerst"),
        (mapAdvancedLab, "Eroeffnung (Folge): AdvancedLab nach der Universitaet"),
        (mapNursery, "Eroeffnung (Folge): Kindergarten nach Universitaet und Labor")];
    if !opening_open(world, z).is_empty() {
        for &(typ, text) in sequence.iter() {
            if has_bld(world, z, l, typ) == 0 && kit_possible(world, z, typ) {
                if choose(world, z, l, typ, B_COLONY, false, &mut w, text) { return w; }
            }
        }
    }
    for id in opening_open(world, z) {
        let lab = lab_in_path(world, z, l, id);
        if lab == 0 { continue; }
        if has_bld(world, z, l, lab) == 0 && kit_possible(world, z, lab) {
            let nm = name(world, lab);
            if choose(world, z, l, lab, B_ECONOMY, false, &mut w, &format!("Eroeffnung: {} fuer Tech {}", nm, id)) { return w; }
        }
        break;
    }
    // Fabrik frueh: sobald ihre Technik da ist und die Waffenforschung begonnen hat, die erste Fahrzeugfabrik bauen
    if factory_expected(world, z, l) {
        if choose(world, z, l, mapVehicleFactory, B_DEFENSE, z.threat >= 50, &mut w, "Fabrik frueh: Waffenforschung begonnen, Fahrzeugfabrik soll bereitstehen") { return w; }
    }
    // Seltenerz-Schmelze, sobald Seltenerz-Fahrzeuge sich lohnen (Parameter seltenGewinn)
    if rare_expected(world, z, l) {
        let rare_adv = (100.0 * rare_advantage(world, z)) as i32;
        let rare_gain_pct = (100.0 * par(z.player).rare_gain) as i32;
        let order = super::super::second_base::rare_for_order(world, z);
        let text = if rare_wanted(world, z) { format!("Seltenerz-Schmelze: Fahrzeuge mit Seltenerz bringen {} % mehr Kampfkraft je Erz (Schwelle {} %)", rare_adv, rare_gain_pct) }
            else { format!("Seltenerz-Schmelze: Befehl/Zweitbasis braucht {} Seltenerz (ConVec/Lastwagen), vorhanden {}", order, l.rare) };
        if choose(world, z, l, mapRareOreSmelter, B_ECONOMY, false, &mut w, &text) { return w; }
    }
    // Rust (PAR fabrikErz): weitere Fahrzeugfabrik, sobald der Erzzufluss mehr ist, als die Fabriken verbauen -- unabhaengig
    // vom Bau-Kuchen und vom Armee-Soll (Nutzer 2026-11-17: die KI hatte nur eine Fabrik und griff zu selten an)
    if par(z.player).factory_ore >= 0.5 && l.bld[ix(mapVehicleFactory)] > 0 {
        let mut text = String::new();
        if further_factory_pays_off(world, z, l, &mut text, 160) && choose(world, z, l, mapVehicleFactory, B_DEFENSE, false, &mut w, &text) { return w; }
    }
    // 2. Bau-Kuchen: Bereiche nach Anteil absteigend probieren
    let mut share = [0i32; B_COUNT as usize];
    build_cake(world, z, l, &mut share);
    let mut row = [0usize, 1, 2, 3];
    for i in 0..B_COUNT as usize {
        for j in i + 1..B_COUNT as usize { if share[row[j]] > share[row[i]] { let t = row[i]; row[i] = row[j]; row[j] = t; } }
    }
    for k in 0..B_COUNT as usize {
        if share[row[k]] == 0 { break; }
        if area_choice(world, z, l, row[k] as i32, &mut w) {
            let text = snp(format!("{} [Kuchen K{} Z{} W{} V{}]", w.why, share[0], share[1], share[2], share[3]), 200);
            w.why = snp(text, 200);
            return w;
        }
    }
    // 3. Lueckenfueller: nur mit Erz, das nicht vorgemerkt ist
    let mut reason = String::new();
    if l.power_free < 150 && tokamak_en_route == 0
        && buildable(world, z, l, mapTokamak, false, &mut reason, 120) == 0 {
        w.typ = mapTokamak; w.area = -1;
        w.why = snp(format!("Lueckenfueller: nur {} Strom frei", l.power_free), 200); return w;
    }
    if l.food_net < 0 && agri_en_route == 0 && buildable(world, z, l, mapAgridome, false, &mut reason, 120) == 0 {
        w.typ = mapAgridome; w.area = -1;
        w.why = snp(format!("Lueckenfueller: Nahrung netto {:+}, reicht {} Ticks", l.food_net, range), 200); return w;
    }
    w.typ = mapNone; // w.warum enthaelt ggf. den Grund des wichtigsten wartenden Kandidaten
    w
}

/// Rust (PAR wissArbeit): Wissenschaftler in Forschungsteams ueber dem ersten je Labor -- so viele koennen als Arbeiter
/// einspringen, wenn die Forschung sie abgibt.
pub fn research_reserve(world: &mut dyn World, z: &State) -> i32 {
    let mut n = 0;
    for &lt in [mapBasicLab, mapStandardLab, mapAdvancedLab].iter() {
        for lab in world.PlayerBuildingEnum(z.player, lt) {
            if !world.IsLive(lab) || world.GetLabCurrentTopic(lab) <= 0 { continue; }
            n += (world.GetLabScientistCount(lab) - 1).max(0);
        }
    }
    n
}

