//! Diagnose-Spur: Lastwagen/Erzrouten, Stau an Schmelzen, Spur-Zeile "stand" je SPUR_TAKT.
use super::*;
use super::super::*;
use super::{SCORE_TICK, SCAN_CYCLE, B_COUNT, BUILDING, OreTypeCommon, Bar3, Bar2, VariantRandom, AI_MEASUREMENT};

/// C++: void lkwDiagnose(Zustand& z)  (op2_ki.hpp:6453)
// Lastwagen-Diagnose: alle 500 Ticks die Erzrouten (Mine, Schmelze, Lastwagen in der Gruppe) und jeder Lastwagen mit Ort,
// Aktion, Ladung, bisherigen Fahrten und Route als Zeile "art":"lkw". Truck diagnostics.
/// Lastwagen-Diagnose (Spur "lkw" alle 1000 Ticks): Routen und Lastwagen; Stau an einer Schmelze einmal melden.
/// Rust 2026-11-18 aufgeteilt (Ausgabe gleich).
pub fn truck_diagnose(world: &mut dyn World, z: &mut State) {
    truck_trace(world, z);
    if let Some(sm) = jam_detect(world, z) { jam_notify(world, z, sm); }
}

/// Spur "lkw": Erzrouten [Nr, Mine lebt, x, y, Schmelze lebt, x, y, Lastwagen] und alle Lastwagen
pub(super) fn truck_trace(world: &mut dyn World, z: &mut State) {
    let mut p = Buffer::default();
    p.f(&format!("{{\"t\":{},\"art\":\"lkw\",\"p\":{},\"routen\":[", world.Tick(), z.player));
    let mut first = true;
    for i in 0..MAX_MINES {
        if z.mines_id[i] == 0 { continue; }
        let m: Id = z.mines_id[i];
        let s: Id = z.smelter_id[i];
        let ml = if world.IsLive(m) { world.Location(m) } else { Loc::new(0, 0) };
        let sl = if s != 0 && world.IsLive(s) { world.Location(s) } else { Loc::new(0, 0) };
        let m_alive = if world.IsLive(m) { 1 } else { 0 };
        let s_alive = if s != 0 && world.IsLive(s) { 1 } else { 0 };
        let (mx, my, sx, sy) = (ed_x(world, z, ml), ed_y(world, z, ml), ed_x(world, z, sl), ed_y(world, z, sl));
        let tc = world.TotalUnitCount(z.mines_group[i]);
        p.f(&format!("{}[{},{},{},{},{},{},{},{}]", if first { "" } else { "," }, i, m_alive, mx, my, s_alive, sx, sy, tc));
        first = false;
    }
    p.raw("],\"lkw\":[");
    first = true;
    for u in world.PlayerVehicleEnum(z.player) {
        if world.GetType(u) != mapCargoTruck || !world.IsLive(u) { continue; }
        let mut route = -1;
        let mut i = 0;
        while i < MAX_MINES && route < 0 {
            if z.mines_id[i] != 0 {
                for v in world.GroupEnumerator(z.mines_group[i]) { if v == u { route = i as i32; break; } }
            }
            i += 1;
        }
        let lo = world.Location(u);
        // [unitID, x, y, Aktion, beschaeftigt, Ladungsart, Menge, Fahrten bisher, Route, Schaden]
        let (lx, ly) = (ed_x(world, z, lo), ed_y(world, z, lo));
        p.f(&format!("{}[{},{},{},{},{},{},{},{},{},{}]", if first { "" } else { "," }, u, lx, ly, world.GetCurAction(u),
            if world.IsBusy(u) { 1 } else { 0 }, world.GetCargoType(u), world.GetCargoAmount(u), world.GetNumTruckLoadsSoFar(u), route, world.GetDamage(u)));
        first = false;
    }
    p.raw("]}");
    p.write(world);
}

/// Stau erkennen: beladener Lastwagen einer Route steht bei 3 Messungen (3000 Ticks) am selben Fleck nahe seiner Schmelze.
/// Liefert die Schmelze, einmal je Stau.
pub(super) fn jam_detect(world: &mut dyn World, z: &mut State) -> Option<Id> {
    let sp = (z.player & 7) as usize;
    let mut new_id = [0i32; 16];
    let mut new_x = [0i32; 16];
    let mut new_y = [0i32; 16];
    let mut new_z = [0i32; 16];
    let mut nn = 0usize;
    let mut jam_smelter = -1;
    let st = TRUCK_STATICS.with(|s| s.borrow().clone());
    for v in world.PlayerVehicleEnum(z.player) {
        if nn >= 16 { break; }
        if world.GetType(v) != mapCargoTruck || !world.IsLive(v) || world.GetCargoAmount(v) <= 0 { continue; }
        let mut route: i32 = -1;
        let mut i = 0;
        while i < MAX_MINES && route < 0 {
            if z.mines_id[i] != 0 && z.smelter_id[i] != 0 {
                for w in world.GroupEnumerator(z.mines_group[i]) { if w == v { route = i as i32; break; } }
            }
            i += 1;
        }
        if route < 0 { continue; }
        let sm: Id = z.smelter_id[route as usize];
        if !world.IsLive(sm) { continue; }
        let vl = world.Location(v);
        let sl = world.Location(sm);
        if distance2(world, vl.x, vl.y, sl.x, sl.y) > 6 * 6 { continue; }
        let mut zz = 1;
        for k in 0..16 { if st.alt_id[sp][k] == v && st.alt_x[sp][k] == vl.x && st.alt_y[sp][k] == vl.y { zz = st.counter[sp][k] + 1; } }
        new_id[nn] = v; new_x[nn] = vl.x; new_y[nn] = vl.y; new_z[nn] = zz; nn += 1;
        if zz >= 3 { jam_smelter = z.smelter_id[route as usize]; }
    }
    let notified = TRUCK_STATICS.with(|s| {
        let mut s = s.borrow_mut();
        for k in 0..16 {
            s.alt_id[sp][k] = if k < nn { new_id[k] } else { 0 };
            s.alt_x[sp][k] = if k < nn { new_x[k] } else { 0 };
            s.alt_y[sp][k] = if k < nn { new_y[k] } else { 0 };
            s.counter[sp][k] = if k < nn { new_z[k] } else { 0 };
        }
        if jam_smelter < 0 { s.notified[sp] = 0; return None; }
        if s.notified[sp] != 0 { return None; }
        s.notified[sp] = 1;
        Some(())
    });
    if notified.is_none() { return None; }
    Some(jam_smelter)
}

/// Stau melden: was auf der Anlegestelle steht, Zustand der Schmelze; Ansicht dorthin (fuer ein Bildschirmfoto)
pub(super) fn jam_notify(world: &mut dyn World, z: &mut State, sm: Id) {
    let sl = world.Location(sm);
    let dl = world.GetDockLocation(sm);
    let mut q = Buffer::default();
    let (sx, sy, dx_, dy_) = (ed_x(world, z, sl), ed_y(world, z, sl), ed_x(world, z, dl), ed_y(world, z, dl));
    q.f(&format!("{{\"t\":{},\"art\":\"lkwstau\",\"p\":{},\"schmelze\":[{},{}],\"dock\":[{},{}],\"zustand\":[{},{},{},{},{}],\"aufDock\":[",
        world.Tick(), z.player, sx, sy, dx_, dy_, if world.IsBusy(sm) { 1 } else { 0 }, world.GetCurAction(sm),
        if world.HasPower(sm) { 1 } else { 0 }, if world.HasWorkers(sm) { 1 } else { 0 }, world.GetDamage(sm)));
    // alles, was auf der Anlegestelle und den Kacheln daneben steht: [x, y, Typ, Besitzer, Aktion]
    let mut first2 = true;
    for dy in -1..=1 {
        for dx in -1..=1 {
            for o in world.LocationEnumerator(Loc::new(dl.x + dx, dl.y + dy)) {
                let ol = world.Location(o);
                let (ox, oy) = (ed_x(world, z, ol), ed_y(world, z, ol));
                q.f(&format!("{}[{},{},{},{},{}]", if first2 { "" } else { "," }, ox, oy, world.GetType(o), world.OwnerID(o), world.GetCurAction(o)));
                first2 = false;
            }
        }
    }
    q.f(&format!("],\"zelleDock\":{}}}", world.GetCellType(dl)));
    q.write(world);
    let lp = world.LocalPlayer();
    world.CenterViewOn(lp, dl.x, dl.y);
}

/// C++: void spur(const Zustand& z, const Lage& l)  (op2_ki.hpp:6533)
/// Spur-Zeile "stand" (JSON) je Takt: Vorrat, Bevoelkerung, Kuchen, Kampf, inaktive Gebaeude, alle Gebaeude/Fahrzeuge,
/// Plaetze und Roehren. Rust 2026-11-18 in Abschnitte aufgeteilt (Ausgabe gleich).
pub fn trace(world: &mut dyn World, z: &State, l: &Situation) {
    let mut p = Buffer::default();
    trace_status(world, z, l, &mut p);
    // Unbekannte Felder der Spielerstruktur (HFL OP2Player) -- Messung, um den genauen Moralwert zu finden.
    hint(world, z, "ki::spur/1");
    // FEHLT: Rohspeicher der Spielerstruktur (isInited && playerArray, ",\"roh\":[...]") -- in Welt nicht verfuegbar, entfaellt
    // Tafel: Bau-Kuchen, Vormerkung und Stand der Teilziele (ok / bau / frei = baubar / Tech = Technik fehlt)
    hint(world, z, "ki::spur/2");
    trace_board(world, z, l, &mut p);
    // Kontrolle: fertige Gebaeude, die nicht laufen (ohne Arbeiter, Wissenschaftler oder Strom), ausser den
    // bewusst stillgelegten. Check: finished buildings that are not running, except deliberately idled ones.
    hint(world, z, "ki::spur/3");
    trace_inactive(world, z, l, &mut p);
    p.raw(",\"geb\":[");
    hint(world, z, "ki::spur/4");
    trace_building(world, z, l, &mut p);
    p.raw("],\"fz\":[");
    hint(world, z, "ki::spur/5");
    trace_vehicles(world, z, l, &mut p);
    p.raw("],\"plaetze\":[");
    hint(world, z, "ki::spur/6");
    trace_sites_tubes(world, z, l, &mut p);
    p.raw("]}");
    p.write(world);
    // einmal je Thread lesen (wie OP2KI_PROFIL/OP2KI_KAMERA), nicht je Schritt -- Bufke, GitHub fefi-byte/op2-ki#2
    thread_local! { static AT: bool = std::env::var("OP2KI_ARMEE_SPUR").is_ok(); }
    if AT.with(|a| *a) { trace_army(world, z); }
}

/// Vorrat, Strom, Bevoelkerung, Ziel, Arbeit, DIRT
pub(super) fn trace_status(world: &mut dyn World, z: &State, l: &Situation, p: &mut Buffer) {
    let pl = z.player;
    p.f(&format!("{{\"t\":{},\"art\":\"stand\",\"p\":{},\"erz\":{},\"erzMax\":{},\"selten\":{},\"nahrung\":{},\"nahrungNetto\":{},\
\"strom\":[{},{}],\"kinder\":{},\"arbeiter\":{},\"wiss\":{},\"wohnraum\":{},\"moral\":{}",
        world.Tick(), pl, l.ore, l.ore_max, world.RareOre(pl), l.food, l.food_net,
        world.GetAmountPowerGenerated(pl), world.GetAmountPowerConsumed(pl),
        world.Kids(pl), world.Workers(pl), world.Scientists(pl), l.living_space, world.MoraleLevel(pl)));
    { let net_val = net_value(world, z, l); if net_val > -1e8 { p.f(&format!(",\"netzWert\":{:.0}", net_val)); } }   // Wertnetz (falls geladen)
    p.f(&format!(",\"ziel\":{},\"zielErreicht\":{},\"raumSchritt\":{},\"satelliten\":{},\"seltenMax\":{}",
        z.target, z.target_reached, z.space_step, world.GetSatelliteCount(pl, mapEDWARDSatellite), l.rare_max));
    // Bevoelkerung und Arbeit: frei/benoetigt, stillgelegte/aktive Gebaeude, Kapazitaeten (Medizin, Freizeit, Forum)
    p.f(&format!(",\"arbFrei\":{},\"arbBedarf\":{},\"wissFrei\":{},\"wissBedarf\":{},\"wissForschung\":{},\
\"stillgelegt\":{},\"aktiv\":{},\"ohneStrom\":{},\"kap\":[{},{},{}]",
        world.GetNumAvailableWorkers(pl), world.GetNumWorkersRequired(pl),
        world.GetNumAvailableScientists(pl), world.GetNumScientistsRequired(pl),
        world.GetNumScientistsAssignedToResearch(pl),
        world.GetNumIdleBuildings(pl), world.GetNumActiveBuildings(pl), world.GetNumUnpoweredStructures(pl),
        world.GetTotalMedCenterCapacity(pl), world.GetTotalRecreationFacilityCapacity(pl),
        world.GetTotalForumCapacity(pl)));
    p.f(&format!(",\"dirt\":[{},{},{}]", l.dirt_coverage, l.gorf_running, l.connected));   // DIRT-Abdeckung %, GORF in Betrieb, angeschlossene Gebaeude
}

/// Bau-Kuchen, Vormerkung, Bilanz, Lernen, Dringlichkeit, Kampf und Tafel der Teilziele
pub(super) fn trace_board(world: &mut dyn World, z: &State, l: &Situation, p: &mut Buffer) {
    let pl = z.player;
    let mut share = [0i32; B_COUNT as usize];
    build_cake(world, z, l, &mut share);
    p.f(&format!(",\"kuchen\":{{\"Kolonie\":{},\"Ziel\":{},\"Wirtschaft\":{},\"Verteidigung\":{}}},\"vorgemerkt\":[{},{},\"{}\"]",
        share[0], share[1], share[2], share[3], l.before_ore, l.before_rare, l.before_for));
    // Kampf: [Feind Armee, davon nahe, Feind-Gebaeude, eigener Wert, Soll, Bedrohung, Angriffe, Wache]
    // dazu: groesste Feindarmee, mobil eigen/soll, Modus (0 Wache 1 Abfangen 2 Angriff), Aussenposten mit Gruppe
    let mut outer = 0;
    for i in 0..6 { if z.outer_at[i] != 0 { outer += 1; } }
    {
        let bal = balance(world, z, l);
        // Bilanz: [Bedarf Erz, Bedarf Seltenerz, Engpass Erz, Engpass Seltenerz, Zufluss Erz, Zufluss Seltenerz je 1000 Ticks]
        p.f(&format!(",\"bilanz\":[{},{},{},{},{},{}]", bal.demand_ore, bal.demand_rare, bal.bottleneck_ore, bal.bottleneck_rare,
            z.inflow_ore as i32, z.inflow_rare as i32));
        let rare_adv = (100.0 * rare_advantage(world, z)) as i32;
        p.f(&format!(",\"seltenVorteil\":{},\"seltenSpart\":{}", rare_adv, if l.rare_saves { 1 } else { 0 }));   // % mehr Kampfkraft je Erz
    }
    {
        let d = urgency(world, z, l);
        p.f(&format!(",\"potenzial\":{}", z.enemy_potential));
        let lp = run_points(world, z);
        p.f(&format!(",\"lernen\":{{\"lauf\":{},\"reserve\":{:.2},\"unterwegs\":{},\"punkte\":{},\"zerstoert\":{},\"verloren\":{}}}", z.run_num, z.reserve,
            z.enemy_en_route, lp, z.destroyed_value, z.lost_value));
        p.f(&format!(",\"dringlich\":{{\"Kolonie\":{},\"Ziel\":{},\"Wirtschaft\":{},\"Verteidigung\":{},\"Militaerforschung\":{},\"Wellenabstand\":{},\"warumKolonie\":\"{}\",\"warumWirtschaft\":\"{}\"}}",
            d.colony, d.target, d.economy, d.defense, d.combat_research, z.waves_distance, d.colony_reason, d.economy_reason));
    }
    let ms = mobile_target_count(world, z, true);
    p.f(&format!(",\"kampf\":[{},{},{},{},{},{},{},{},{},{},{},{},{}]", z.enemy_army, z.enemy_near, z.enemy_bld, z.own_army, z.target_count_army,
        z.threat, z.attacks, z.guard_count, z.strongest_attack, z.own_mobile, ms, z.combat_mode, outer));
    const PARTS: [i32; 9] = [mapNursery, mapUniversity, mapMedicalCenter, mapStandardLab, mapAdvancedLab,
                             mapVehicleFactory, mapRareOreSmelter, mapRareOreMine, mapSpaceport];
    p.raw(",\"tafel\":{");
    let mut first = true;
    for t in PARTS {
        let tu = t as usize;
        let st = if l.bld[tu] > l.in_build[tu] { "ok" }
                 else if l.in_build[tu] != 0 || planned(world, z, t) != 0 || l.kits_in_game[tu] != 0 { "bau" }
                 else if kit_possible(world, z, t) { "frei" } else { "Tech" };
        let nm = name(world, t);
        p.f(&format!("{}\"{}\":\"{}\"", if first { "" } else { "," }, nm, st));
        first = false;
    }
    p.f(&format!(",\"Satellit\":\"{}\"}}", if z.target_reached != 0 { "ok" } else if z.target == 1 { "offen" } else { "-" }));
}

/// Fertige Gebaeude, die nicht laufen (ohne Arbeiter, Wissenschaftler oder Strom)
pub(super) fn trace_inactive(world: &mut dyn World, z: &State, l: &Situation, p: &mut Buffer) {
    let pl = z.player;
    p.raw(",\"inaktiv\":[");
    let mut first = true;
    for &t in BUILDING {
        let wrk_n = world.GetWorkersRequired(t, pl);
        let sci_n = world.GetScientistsRequired(t, pl);
        for u in world.PlayerBuildingEnum(pl, t) {
            if !world.IsLive(u) { continue; }
            if world.GetCurAction(u) != moDone || world.IsBusy(u) { continue; }
            let reason = if wrk_n > 0 && !world.HasWorkers(u) { Some("Arbeiter") }
                        else if sci_n > 0 && !world.HasScientists(u) { Some("Wissenschaftler") }
                        else if world.GetPowerRequired(t, pl) > 0 && !world.HasPower(u) { Some("Strom") } else { None };
            let reason = match reason { Some(g) => g, None => continue };
            let nm = name(world, t);
            p.f(&format!("{}[\"{}\",\"{}\"]", if first { "" } else { "," }, nm, reason));
            first = false;
        }
    }
    p.raw("]");
}

/// Alle Gebaeude (hoechstens 120): Name, Ort, beschaeftigt, Aktion, Strom, Arbeiter, Id
pub(super) fn trace_building(world: &mut dyn World, z: &State, l: &Situation, p: &mut Buffer) {
    let pl = z.player;
    let mut first = true;
    let mut k = 0;
    for &t in BUILDING {
        for u in world.PlayerBuildingEnum(pl, t) {
            let further = k < 120; k += 1;
            if !further { break; }
            let lo = world.Location(u);
            // [Name, x, y, beschaeftigt, Aktion, Strom, Arbeiter, unitID] -- fertig, angeschlossen, besetzt?
            let nm = name(world, t);
            let (lx, ly) = (ed_x(world, z, lo), ed_y(world, z, lo));
            p.f(&format!("{}[\"{}\",{},{},{},{},{},{},{}]", if first { "" } else { "," }, nm, lx, ly, if world.IsBusy(u) { 1 } else { 0 },
                world.GetCurAction(u), if world.HasPower(u) { 1 } else { 0 }, if world.HasWorkers(u) { 1 } else { 0 }, u));
            first = false;
        }
    }
}

/// Alle Fahrzeuge (hoechstens 120): Name, Ort, Ladung, Aktion, Id
pub(super) fn trace_vehicles(world: &mut dyn World, z: &State, l: &Situation, p: &mut Buffer) {
    let pl = z.player;
    let mut first = true;
    let mut k = 0;
    for u in world.PlayerVehicleEnum(pl) {
        let further = k < 120; k += 1;
        if !further { break; }
        // Zerstoerte Fahrzeuge koennen noch in der Liste stehen (Duell 13: 3x Absturz 00475EF5 hier, immer im Gefecht)
        if !world.IsLive(u) { continue; }
        let lo = world.Location(u);
        let ty = world.GetType(u);
        let ca = world.GetCargo(u);
        let (n1, n2) = (name(world, ty), name(world, ca));
        let (lx, ly) = (ed_x(world, z, lo), ed_y(world, z, lo));
        p.f(&format!("{}[\"{}\",{},{},\"{}\",{},{}]", if first { "" } else { "," }, n1, lx, ly,
            n2, world.GetCurAction(u), u));
        first = false;
    }
}

/// Bauplaetze und Roehrenauftraege
pub(super) fn trace_sites_tubes(world: &mut dyn World, z: &State, l: &Situation, p: &mut Buffer) {
    let pl = z.player;
    for i in 0..z.count_sites as usize {
        let q = z.sites[i];
        let g = footprint(world, q.typ as i32);
        let nm = name(world, q.typ as i32);
        p.f(&format!("{}[\"{}\",{},{},{},{},{}]", if i != 0 { "," } else { "" }, nm, q.x0, q.y0, g.w, g.h, q.state as i32));
    }
    p.raw("],\"roehren\":[");
    hint(world, z, "ki::spur/7");
    for i in 0..z.count_tubes as usize {
        let r = z.tubes[i];
        p.f(&format!("{}[{},{},{},{},{}]", if i != 0 { "," } else { "" }, r.x1, r.y1, r.x2, r.y2, r.state as i32));
    }
}

// ---------------------------------------------------------------------------------------------------
// Oeffentliche Schnittstelle / public interface

/// Nur mit OP2KI_ARMEE_SPUR: Spur-Zeile "armee" -- Kampffahrzeuge je Fahrgestell/Waffe (GetWeapon; GetCargo liefert bei
/// Kampffahrzeugen keine Waffe)
fn trace_army(world: &mut dyn World, z: &State) {
    let mut n: Vec<(String, i32)> = Vec::new();
    for u in world.PlayerVehicleEnum(z.player) {
        if !world.IsLive(u) || combat_value(world, u) <= 0 { continue; }
        let (ty, weapon) = (world.GetType(u), world.GetWeapon(u));
        let k = format!("{}/{}", name(world, ty), name(world, weapon));
        match n.iter_mut().find(|e| e.0 == k) { Some(e) => e.1 += 1, None => n.push((k, 1)) }
    }
    let txt: Vec<String> = n.iter().map(|e| format!("\"{}\":{}", e.0, e.1)).collect();
    // Labore: [Typ, Thema (Tech-ID, 0 = keins), Wissenschaftler]
    let mut lab: Vec<String> = Vec::new();
    for &ty in [mapBasicLab, mapStandardLab, mapAdvancedLab].iter() {
        for b in world.PlayerBuildingEnum(z.player, ty) {
            if !world.IsLive(b) { continue; }
            let cur_topic = world.GetLabCurrentTopic(b);
            let id = if cur_topic > 0 { let i = if cur_topic < world.GetTechCount() { cur_topic } else { super::super::research::tech_index(world, cur_topic) }; if i >= 0 { super::super::research::tech_info(world, i).id } else { cur_topic } } else { 0 };
            lab.push(format!("[\"{}\",{},{}]", name(world, ty), id, world.GetLabScientistCount(b)));
        }
    }
    let mut p = Buffer::default();
    p.raw(&format!("{{\"t\":{},\"art\":\"armee\",\"p\":{},\"n\":{{{}}},\"labore\":[{}]}}", world.Tick(), z.player, txt.join(","), lab.join(",")));
    p.write(world);
}
