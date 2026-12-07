//! Rang der Gebaeude fuer die Arbeiter-Rangliste; Vormerkungen von Erz.
use super::*;
use super::super::*;
use super::{SCAN_CYCLE, SCORE_TICK, VALUE_WT, VALUE_LYNX, MAX_WT, OUTER_R, B_COLONY, B_TARGET, B_ECONOMY, B_DEFENSE, B_COUNT, AREA, TECH_RARE_ORE, BUILDING, snp, ix};

/// C++: int rang(const Zustand& z, const Lage& l, int typ)  (op2_ki.hpp:1656)
pub fn rank(world: &mut dyn World, z: &State, l: &Situation, typ: i32) -> i32 {
    let target = z.target == 1 && z.target_reached == 0;
    match typ {
        mapCommandCenter => 100,
        mapTokamak | mapMHDGenerator | mapSolarPowerArray | mapGeothermalPlant => 95,
        mapStructureFactory => 90,
        mapRobotCommand => 60,
        mapGarage => 65,
        mapAgridome => if l.food_net > 60 && l.bld[ix(mapAgridome)] > 1 { 25 } else { 85 }, // ueberzaehlig = unwichtig
        // Nie wegen vollem Lager abwerten: die Schmelze IST das Lager
        mapCommonOreSmelter | mapCommonOreMine => 80,
        mapNursery => 78,
        mapUniversity => 74,
        // PAR medVorrang (2026-11-20): das erste Medical Center ueber den Schmelzen -- ohne es sterben die Leute, und Erz-Ansprueche
        // mit Rang 80 hielten es zehntausende Ticks zurueck (Personal-Engpass frueh)
        mapMedicalCenter => if l.med_cap == 0 && l.people >= 40 { 84 } else { 70 },
        // Labore: so wichtig, wie die Forschung sie gerade braucht (laborBedarf)
        mapAdvancedLab => { let r = 30 + z.lab_benefit[3] * 6 / 10; if target && r < 66 { 66 } else { r } }
        mapStandardLab => { let r = 30 + z.lab_benefit[2] * 6 / 10; if r < 64 { 64 } else { r } }
        // Seltenerz: so wichtig wie gewoehnliches Erz, sobald das gewaehlte Kampffahrzeug Seltenerz braucht
        mapRareOreSmelter | mapRareOreMine => {
            // op2-ki#27: ein Missionsbefehl (Zweitbasis) wartet auf Seltenerz -- ueber Agridome (85), unter Wachtuermen (88)
            if super::super::second_base::rare_for_order(world, z) > 0 && l.rare < l.rare_max.max(1) { return 86; }
            if rare_wanted(world, z) || (emp_possible(world, z) && emp_pays_off(world, z, None)) { 80 } else if target { 62 } else { 30 } // auch fuer die EMP-Rakete
        }
        mapSpaceport => if target { 62 } else if !world.IsEden(z.player) && has_tech(world, z, 12201) { 78 } else { 30 }, // EMP-Rakete
        mapVehicleFactory => {
            // Fehlt Kampfwert gegen einen bekannten Feind, steht sie ueber GORF, Freizeit und Laboren (unter Medizin 70).
            if super::super::registration::second_base_waits(z) { return 82; }   // ConVecs der zweiten Basis
            // Missionsmodus: Armee zerstoert (Nutzer 2026-11-22: "Gebaeude wurden wieder errichtet, aber keine Panzer") -- die
            // Fabrik blieb stillgelegt, Rang 75 bekam kein Personal; unter einem Viertel des Solls geht sie vor (ueber Agridome 85)
            if super::super::mode::behavior_of(z).army_not_rank && z.target_count_army > 0 && (z.own_army + z.own_wt_value) * 4 < z.target_count_army { return 88; }
            if l.vf_running == 0 { return if z.threat >= 50 { 75 } else { 71 }; } // erste Fabrik vor Laboren und Medizin, unter Wohnraum
            if z.threat >= 50 { 75 } else { 55 } // Panzernachschub unter Druck
        }
        mapGuardPost => 88,
        mapRecreationFacility | mapForum => 68, // Moral wie Medizin (Freizeit gehoert dazu)
        mapDIRT | mapGORF => 70, // wie Freizeit: erforscht, aber ohne Betrieb sinkt die Moral (Spieler)
        // Mehr als ein Haus Ueberschuss: unwichtig, damit die Arbeiter-Rangliste eins stilllegt
        mapResidence | mapReinforcedResidence | mapAdvancedResidence => {
            // Ueberschuss nur, wenn die Kolonie auch ohne ein Haus unter 85 % Auslastung bleibt
            let houses = l.bld[ix(mapResidence)] + l.bld[ix(mapReinforcedResidence)] + l.bld[ix(mapAdvancedResidence)];
            let mut per_house = if houses > 0 { l.living_space / houses } else { 25 }; if per_house < 25 { per_house = 25; }
            if !standard_people(world, l) && (l.living_space - per_house) as f64 * par(z.player).living_space_limit / 100.0 >= l.people as f64 { 15 } else { 72 } // Wohnraum traegt die Moral
        }
        // Lager: immer zuerst stilllegen -- ein volles Lager schadet nicht, ein fehlender Arbeiter schon (Spieler).
        mapCommonStorage | mapRareStorage => 10,
        _ => 35,
    }
}

/// Rang einer Fahrzeugbestellung in der Erz-Rangliste ueber alle Basen (op2-ki#25, Plan op2-ki#9 "eine Rangliste nach Nutzen"):
/// der Rang des Gebaeudes, dem das Fahrzeug dient -- Robo-Miner und Lastwagen der Mine, ConVec und Earthworker der
/// Strukturfabrik (ohne sie baut keine Basis). Andere Fahrzeuge (Kampf, Spaeher, Raumfahrt): None, sie pruefen weiter nur
/// das Lager.
pub fn vehicle_rank(world: &mut dyn World, z: &State, l: &Situation, typ: i32) -> Option<i32> {
    match typ {
        mapRoboMiner | mapCargoTruck => Some(rank(world, z, l, mapCommonOreMine)),
        mapConVec | mapEarthworker => Some(rank(world, z, l, mapStructureFactory)),
        _ => None,
    }
}

/// C++: int rangNeu(const Zustand& z, const Lage& l, int typ, int schon)  (op2_ki.hpp:1713)
pub fn rank_new(world: &mut dyn World, z: &State, l: &Situation, typ: i32, already: i32) -> i32 {
    let r = rank(world, z, l, typ);
    if already <= 0 { return r; }
    match typ {
        mapCommonOreSmelter | mapRareOreSmelter | mapVehicleFactory | mapNursery | mapUniversity
        | mapMedicalCenter | mapGarage | mapRobotCommand | mapSpaceport | mapStandardLab | mapAdvancedLab
        | mapGORF => r - 15,
        _ => r,
    }
}

/// C++: void vormerkungen(const Zustand& z, const Lage& l, int& erz, int& selten, const char** wofuer)  (op2_ki.hpp:1726)
pub fn reservations(world: &mut dyn World, z: &State, l: &Situation, ore: &mut i32, rare: &mut i32, what_for: &mut &'static str) {
    *ore = 0; *rare = 0; *what_for = "-";
    if z.target != 1 || z.target_reached != 0 { return; }
    const ROW: [i32; 3] = [mapStandardLab, mapAdvancedLab, mapSpaceport]; // Seltenerz entscheidet die Bilanz
    for &t in ROW.iter() {
        if has_bld(world, z, l, t) != 0 { continue; }
        if !kit_possible(world, z, t) { return; } // Technik fehlt noch: noch nichts vormerken
        *ore = world.GetOreCost(t, z.player); *rare = world.GetRareOreCost(t, z.player); *what_for = name(world, t);
        return;
    }
    if l.bld[ix(mapSpaceport)] != 0 { *ore = 2500; *rare = 700; *what_for = "EDWARD+SULV"; } // UnitInfo kennt Raumfahrzeuge nicht sicher
}
