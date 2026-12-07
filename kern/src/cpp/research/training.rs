//! Ausbildung an der Universitaet (Wissenschaftler), mit PAR wissArbeit weniger, solange Arbeiter fehlen.
use super::*;
use super::super::*;
use super::{TECH_SPACEFLIGHT, VALUE_WT, VALUE_LYNX, EMP_TECH, BUILDING};

/// C++: void ausbildung(Zustand& z, const Lage& l)  (op2_ki.hpp:6174)
// Universitaet: Wissenschaftler ausbilden; die Ausbildung ist so wichtig wie das, wofuer sie ausbildet.
pub fn training(world: &mut dyn World, z: &mut State, l: &Situation) {
    if standard_people(world, l) { return; }
    let sci_demand = claimed(world, l, M_SCI as i32, 0, -1);
    let for_building = sci_demand > l.sci_free;
    let mut gap = 0;
    let mut sites = 0;
    let mut rank_lab = 0;
    research_gap(world, z, l, &mut gap, &mut sites, &mut rank_lab);
    let rank_research = if sites > 0 { rank_lab * gap / sites } else { 0 };
    let mut demand = for_building || (l.sci_free == 0 && gap > l.sci_free);
    // Rust (PAR wissArbeit): fuer die Forschung nur ausbilden, wenn kein Gebaeude auf Arbeiter wartet (unbesetzt oder
    // offener Arbeiterwunsch) -- die Industrie geht vor (Nutzer 2026-11-17: keine Wissenschaftler ausgebildet).
    if !for_building {
        let wish = super::super::registration::workers_wish(world, z).is_some();
        let unoccupied = (0..128).any(|t| l.unoccupied[t] > 0 && world.GetWorkersRequired(t as i32, z.player) > 0);
        if wish || unoccupied { demand = false; }
    }
    let rank_training = if for_building && highest_claim(world, l, M_SCI as i32) > rank_research { highest_claim(world, l, M_SCI as i32) } else { rank_research };
    let left_over = l.wrk_free - claimed(world, l, M_WRK as i32, rank_training, -1);
    if !demand || left_over < 3 { return; }
    for uni in world.PlayerBuildingEnum(z.player, mapUniversity) {
        if world.GetCurAction(uni) != moDone || world.IsBusy(uni) || !world.HasScientists(uni) || world.GetWorkersInTraining(uni) > 0 { continue; }
        let mut n = left_over - 2;
        if n > 5 { n = 5; }
        if n <= 0 { return; }
        world.DoTrainScientists(uni, n);
        let lo = world.Location(uni);
        let x = ed_x(world, z, lo);
        let y = ed_y(world, z, lo);
        notify(world, z, "ausbildung", mapUniversity, x, y,
            &format!("{} Arbeiter werden zu Wissenschaftlern (Rang {}; frei: {} Arbeiter, {} Wissenschaftler; Gebaeude brauchen {} Wiss.)",
                n, rank_training, l.wrk_free, l.sci_free, sci_demand));
        return;
    }
}
