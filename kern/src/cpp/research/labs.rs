//! Laborsteuerung: Thema waehlen (Forschungs-Kuchen), Lynx-Vorrang, konzentrieren, starten; Wissenschaftler verteilen.
use super::*;
use super::super::*;
use super::{TECH_SPACEFLIGHT, VALUE_WT, VALUE_LYNX, EMP_TECH, BUILDING};

/// Lambda `liste` aus forschung(): erstes Thema auf dem Weg zu einer der Techniken in `tl`.
pub(super) fn research_list(world: &mut dyn World, z: &State, techs: &[i32], n: i32, name: &str, lab_typ_id: i32, occupied: &[i32], nb: i32,
                  nm: &mut String, idx: &mut i32, kind: &mut String) {
    let mut i = 0usize;
    while (i as i32) < n && *idx < 0 {
        *idx = target_topic(world, z, techs[i], lab_typ_id, occupied, nb, nm, 96);
        if *idx >= 0 {
            *kind = name.to_string();
            if tech_info(world, *idx).id != techs[i] { // Voraussetzung auf dem Weg
                *kind = short(format!("{}auf dem Weg zu {} -- ", name, techs[i]), 96);
            }
        }
        i += 1;
    }
}

/// Ergebnis eines Laborschritts: weiter mit dem naechsten Labor oder fertig fuer diesen Takt (ein Auftrag je Schritt)
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Step { Further, Done }

/// Gewaehltes Thema fuer ein Labor samt Kuchenanteilen (fuer die Meldung)
pub(super) struct TopicsChoice { idx: i32, nm: String, kind: String, chosen: i32, target_open: bool, ltyp: i32,
                    share_colony: i32, share_target: i32, share_military: i32, share_economy: i32, wait: bool }

/// Eroeffnung der Forschung (Nutzer 2026-11-19, fest): Kindergarten, Universitaet, dann der Weg zum Lynx -- Cybernetic
/// Teleoperation, Focused Microwave Projection, Mobile Weapons Platform. Die Kolonie muss den fruehen Ansturm ueberleben.
pub const OPENING: [i32; 5] = [3304, 3305, 3401, 3408, 3851];

/// Die noch nicht erforschten Themen der Eroeffnung in ihrer Reihenfolge. Leer = vorbei, die KI waehlt frei.
pub fn opening_open(world: &mut dyn World, z: &State) -> Vec<i32> {
    if par(z.player).open_off >= 0.5 { return Vec::new(); }   // Messschalter: altes Verhalten zum Vergleich
    // nur bei fruehem Angriff (geschaetzt aus Bau- und Fahrzeit zur naechsten Feindbasis, planung/scan.rs fruehWehr)
    if z.fw_attack > 0 && z.fw_attack as f64 > par(z.player).open_until { return Vec::new(); }
    let late = kindergarten_lock(world, z);
    // PAR eroeffFolge (Nutzer 2026-11-21, Test fuer Eden): Universitaet zuerst, Kindergarten erst wenn Uni und AdvancedLab stehen
    const SEQUENCE: [i32; 5] = [3305, 3304, 3401, 3408, 3851];
    let list: &[i32] = &SEQUENCE;
    let mut v: Vec<i32> = list.iter().copied().filter(|&id| tech_index(world, id) >= 0 && !has_tech_id(world, z, id) && !(late && id == 3304)).collect();
    if late { v.retain(|&id| id != 3304); }
    v
}

/// 3304 (Kindergarten) gesperrt, solange Universitaet oder AdvancedLab fehlen (eroeffFolge)
pub fn kindergarten_lock(world: &mut dyn World, z: &State) -> bool {
    // PAR eroeffFolge: 3304 erst, wenn Universitaet und AdvancedLab stehen (oder gebaut werden)
    {
        let stands = |world: &mut dyn World, typ: i32| world.PlayerBuildingEnum(z.player, typ).into_iter().any(|u| world.IsLive(u));
        if !stands(world, mapUniversity) || !stands(world, mapAdvancedLab) { return true; }
    }
    false
}

/// Fehlt noch ein Gebaeude der Eroeffnung (Kindergarten, Universitaet, Labor fuer ihr naechstes Thema)? Auch wenn seine
/// Technik noch erforscht wird: die eine BuildingGroup baut der Reihe nach, eine Schmelze davor schiebt alles um ~4000 Ticks
pub fn opening_builds_still(world: &mut dyn World, z: &State, l: &Situation) -> bool {
    let open = opening_open(world, z);
    if open.is_empty() { return false; }
    for typ in [mapNursery, mapUniversity] {
        if has_bld(world, z, l, typ) == 0 && l.in_build[typ as usize] == 0 { return true; }
    }
    let lab = lab_in_path(world, z, l, open[0]);
    lab != 0 && has_bld(world, z, l, lab) == 0 && l.in_build[lab as usize] == 0
}

/// Bereich der Laborsteuerung (0 Kolonie, 1 Ziel, 2 Kampf, 3 Wirtschaft) aus dem Bereich der Tech-Tabelle
fn area_from_tech(id: i32) -> i32 {
    match tb::tech(id).map(|t| t.area) { Some(1) => 2, Some(2) => 3, Some(3) => 1, _ => 0 }
}

/// C++: void forschung(Zustand& z, const Lage& l)  (op2_ki.hpp:5762). Rust 2026-11-18 in Schritte aufgeteilt (Verhalten gleich).
pub fn research(world: &mut dyn World, z: &mut State, l: &Situation) {
    let t = world.Tick();
    tech_notify(world, z, t);
    job_check(world, z, t);
    let types: [i32; 3] = [mapBasicLab, mapStandardLab, mapAdvancedLab];
    lab_probe(world, z, l, t, &types);
    super::helpers::profile::mark("ki::forschung/wecken");
    if labs_wake(world, z, l, &types) { return; }
    super::helpers::profile::mark("ki::forschung/labore");
    let (mut occupied, mut nb) = occupied_topics(world, z, &types);
    for &typ in types.iter() {
        for lab in world.PlayerBuildingEnum(z.player, typ) {
            if !world.IsLive(lab) { continue; } // gerade zerstoert
            if lab_serve(world, z, l, t, typ, lab, &types, &mut occupied, &mut nb) == Step::Done { return; }
        }
    }
}

/// Spur: abgeschlossene Forschung melden (alle 200 Ticks)
pub(super) fn tech_notify(world: &mut dyn World, z: &mut State, t: i32) {
    if t >= z.next_tech_check {
        // Diagnose beim ersten Schritt (OP2KI_TB_ABGLEICH=1, aendert nichts am Spiel): eingebaute Tabellen (tb.rs) gegen die der Welt
        if z.next_tech_check == 0 && std::env::var("OP2KI_TB_ABGLEICH").is_ok_and(|v| v == "1") {
            let a = tb_deviations(world, z.player);
            notify(world, z, "info", mapNone, z.bx, z.by, &format!("tb-Abgleich: {} Abweichungen", a.len()));
            for s in a { notify(world, z, "info", mapNone, z.bx, z.by, &format!("tb-Abgleich: {}", s)); }
        }
        z.next_tech_check = t + 200;
        let mut i = 0usize;
        while (i as i32) < tb::CNT_TECH && i < 512 {
            if z.tech_notified[i] == 0 && has_tech(world, z, tb::TECH[i].id) {
                z.tech_notified[i] = 1;
                if t > 0 { notify(world, z, "techFertig", mapNone, z.bx, z.by, &format!("Tech {} abgeschlossen", tb::TECH[i].id)); }
            }
            i += 1;
        }
    }
}

/// Kalibrierung: hat der letzte Auftrag ein Thema gestartet?
pub(super) fn job_check(world: &mut dyn World, z: &mut State, t: i32) {
    if z.research_lab != 0 && t - z.research_since > 60 {
        let lab: Id = z.research_lab;
        if world.IsLive(lab) && !world.HasPower(lab) {
            let ty = world.GetType(lab);
            notify(world, z, "info", ty, z.bx, z.by, "Labor ohne Strom -- Lesart von DoResearch noch offen");
        } else if world.IsLive(lab) {
            let topic = world.GetLabCurrentTopic(lab);
            // Nicht mehr umschalten: DoResearch nimmt den Tabellenindex (Absturz 00472D78 mit techID).
            let ty = world.GetType(lab);
            if topic <= 0 && world.GetCurAction(lab) != moDoResearch {
                notify(world, z, "info", ty, z.bx, z.by, "Labor hat nicht angefangen (Strom, Wissenschaftler oder Leerlauf)");
            } else {
                let reading = if z.research_mode != 0 { "Index" } else { "techID" };
                notify(world, z, "info", ty, z.bx, z.by, &format!("Forschung laeuft (Thema {}, Lesart {})", topic, reading));
            }
        }
        z.research_lab = 0;
    }
}

/// Sonde (PAR sonde): Zustand aller Labore in die Spur
pub(super) fn lab_probe(world: &mut dyn World, z: &mut State, l: &Situation, t: i32, types: &[i32; 3]) {
    if par(z.player).probe >= 2.0 && (t as f64) >= par(z.player).probe && (t as f64) < par(z.player).probe + 200.0 {
        let mut v = Vec::new();
        for &typ in types.iter() { for lab in world.PlayerBuildingEnum(z.player, typ) {
            v.push(format!("{}:{} busy{} akt{} thema{} wiss{} strom{}", lab, typ, world.IsBusy(lab) as i32, world.GetCurAction(lab), world.GetLabCurrentTopic(lab), world.GetLabScientistCount(lab), world.HasPower(lab) as i32));
        } }
        let verf = world.GetNumAvailableScientists(z.player);
        notify(world, z, "sonde", mapNone, 0, 0, &format!("Sonde Labore wissFrei {} verfuegbar {}: {}", l.sci_free, verf, v.join("; ")));
    }
}

/// Stillgelegte Labore wecken, sobald es fuer ihren Labortyp ein Ziel- oder Kolonie-Thema gibt. Laeuft eine Forschung
/// unter ihrem Maximum, darf kein weiteres Labor starten (Konzentration) -- dann auch keins wecken. true = geweckt.
pub(super) fn labs_wake(world: &mut dyn World, z: &mut State, l: &Situation, types: &[i32; 3]) -> bool {
    let mut concentrated = false;
    if !standard_people(world, l) {
        for &typ in types.iter() {
            for lab in world.PlayerBuildingEnum(z.player, typ) {
                if !world.IsLive(lab) { continue; } // gerade zerstoert
                let cur_topic = world.GetLabCurrentTopic(lab);
                if cur_topic <= 0 { continue; }
                let i2 = if cur_topic < world.GetTechCount() { cur_topic } else { tech_index(world, cur_topic) };
                if i2 >= 0 && world.GetLabScientistCount(lab) < tech_info(world, i2).max_scientists { concentrated = true; }
            }
        }
    }
    for &typ in types.iter() {
        for lab in world.PlayerBuildingEnum(z.player, typ) {
            if !world.IsLive(lab) { continue; } // gerade zerstoert
            if !is_parked(world, z, lab) || concentrated { continue; }
            // Braucht die Forschung diesen Labortyp? Dann wecken.
            let lt = lab_typ(world, typ);
            if z.lab_benefit[lt as usize] > 0 {
                let why = short(format!("die Forschung braucht dieses Labor (Dringlichkeit {})", z.lab_benefit[lt as usize]), 140);
                idle_wake(world, z, lab, &why);
                return true;
            }
            const WAKE_T: [i32; 9] = [5104, TECH_SPACEFLIGHT, 3502, 3304, 3305, 3303, 3406, 5307, 3403];
            let mut nm = String::new();
            let empty: [i32; 1] = [0];
            for &zt in WAKE_T.iter() {
                if (zt == 5104 || zt == TECH_SPACEFLIGHT || zt == 3502) && (z.target != 1 || z.target_reached != 0) { continue; }
                if target_topic(world, z, zt, lt, &empty, 0, &mut nm, 96) >= 0 {
                    let why = short(format!("Thema fuer dieses Labor: {}", nm), 140);
                    idle_wake(world, z, lab, &why);
                    return true;
                }
            }
        }
    }
    false
}

/// Themen, an denen gerade ein Labor arbeitet (nicht doppelt vergeben)
pub(super) fn occupied_topics(world: &mut dyn World, z: &mut State, types: &[i32; 3]) -> ([i32; 16], i32) {
    let mut occupied = [0i32; 16];
    let mut nb: i32 = 0;
    for &typ in types.iter() {
        for lab in world.PlayerBuildingEnum(z.player, typ) {
            if !world.IsLive(lab) { continue; } // gerade zerstoert
            let cur_topic = world.GetLabCurrentTopic(lab);
            if cur_topic > 0 && nb < 16 { occupied[nb as usize] = cur_topic; nb += 1; }
        }
    }
    (occupied, nb)
}

/// Ein Labor bedienen: Lynx-Vorrang, Bereitschaft, Thema waehlen (Kuchen), konzentrieren, starten
#[allow(clippy::too_many_arguments)]
pub(super) fn lab_serve(world: &mut dyn World, z: &mut State, l: &Situation, t: i32, typ: i32, lab: Id, types: &[i32; 3], occupied: &mut [i32; 16], nb: &mut i32) -> Step {
    if let Some(s) = lynx_priority(world, z, l, t, typ, lab, types) { return s; }
    if let Some(s) = lab_not_ready(world, z, typ, lab) { return s; }
    // 3304 gilt als belegt, solange gesperrt (die Wahl ueberspringt belegte Themen)
    let (mut taken, mut nbel) = (*occupied, *nb);
    if kindergarten_lock(world, z) && (nbel as usize) < 16 { taken[nbel as usize] = 3304; nbel += 1; }
    let TopicsChoice { mut idx, mut nm, kind, chosen, target_open, ltyp, share_colony, share_target, share_military, share_economy, wait } =
        topic_for_lab(world, z, l, typ, &taken, nbel);
    if wait {
        if rare(world, z, 26, 3000) {
            let lo = world.Location(lab);
            let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
            notify(world, z, "warte", typ, x, y, "Eroeffnung: kein Thema der Eroeffnung passt in dieses Labor -- es bleibt frei");
        }
        return Step::Further;
    }
    // Bei echter Bevoelkerung keine weiteren Nebenthemen, solange das Ziel offen ist (Wissenschaftler freihalten)
    if idx < 0 && target_open && world.Scientists(z.player) < 100 {
        if rare(world, z, 22, 4000) {
            let lo = world.Location(lab);
            let x = ed_x(world, z, lo);
            let y = ed_y(world, z, lo);
            let s = world.Scientists(z.player);
            notify(world, z, "warte", typ, x, y, &format!("kein Ziel- oder Kolonie-Thema fuer dieses Labor -- haelt {} Wissenschaftler frei", s));
        }
        return Step::Further;
    }
    if idx < 0 { idx = topic_choose(world, z, ltyp, &mut nm, 96); }
    if idx < 0 {
        if rare(world, z, 3, 6000) {
            let lo = world.Location(lab);
            let x = ed_x(world, z, lo);
            let y = ed_y(world, z, lo);
            notify(world, z, "warte", typ, x, y, "kein erforschbares Thema fuer dieses Labor");
        }
        return Step::Further;
    }
    let ti = tech_info(world, idx);
    let shares = [share_colony, share_target, share_military, share_economy];
    if let Some(s) = concentrate(world, z, l, t, typ, lab, types, idx, &nm, chosen, shares) { return s; }
    let mut sci = world.GetNumAvailableScientists(z.player);
    if sci > ti.max_scientists { sci = ti.max_scientists; }
    if sci <= 0 {
        if rare(world, z, 4, 3000) {
            let lo = world.Location(lab);
            let x = ed_x(world, z, lo);
            let y = ed_y(world, z, lo);
            notify(world, z, "warte", typ, x, y, &format!("keine freien Wissenschaftler fuer {}", nm));
        }
        return Step::Further;
    }
    let value = idx; // immer Tabellenindex (siehe Kalibrierung oben)
    world.DoResearch(lab, value, sci);
    data::research(world, z, l, value, typ, sci);   // Datensammler, nur beobachten
    if chosen >= 0 { z.res_started[chosen as usize] += 1; }
    area_remember(z, lab, chosen);
    z.research_lab = lab; z.research_value = value; z.research_since = t;
    if *nb < 16 { occupied[*nb as usize] = ti.id; *nb += 1; }
    let lo = world.Location(lab);
    let x = ed_x(world, z, lo);
    let y = ed_y(world, z, lo);
    notify(world, z, "forschung", typ, x, y, &format!("{}{} (Tech {}, {} Wissenschaftler) [Kuchen K{} Z{} M{} W{}]",
        kind, nm, ti.id, sci, share_colony, share_target, share_military, share_economy));
    return Step::Done; // ein Auftrag je Schritt
}

/// Grosslabor fuer den Lynx: fehlt er bei bekanntem Feind, startet hier nichts anderes, Laufendes wird gestoppt.
pub(super) fn lynx_priority(world: &mut dyn World, z: &mut State, l: &Situation, t: i32, typ: i32, lab: Id, types: &[i32; 3]) -> Option<Step> {
    if typ == mapAdvancedLab && z.enemy_notified != 0 && !has_tech_id(world, z, 3851) && !standard_people(world, l) {
        let lt = tb::tech(3851);
        let li = tech_index(world, 3851);
        if let Some(lt) = lt {
            if li >= 0 && own_cost(world, z, lt) >= 0 {
                let lti = tech_info(world, li);
                let mut ready = true;
                for r in 0..lti.required.len() {
                    let rid = tech_info(world, lti.required[r]).id;
                    if !has_tech_id(world, z, rid) { ready = false; }
                }
                let cur_topic = world.GetLabCurrentTopic(lab);
                let ti2 = if cur_topic > 0 { if cur_topic < world.GetTechCount() { cur_topic } else { tech_index(world, cur_topic) } } else { -1 };
                if ti2 == li { return Some(Step::Further); } // forscht schon den Lynx
                if cur_topic > 0 || world.IsBusy(lab) || world.GetCurAction(lab) == moDoResearch {
                    if ready && lab_ready(world, z, lab, typ) {
                        world.DoStop(lab);
                        let lo = world.Location(lab);
                        let x = ed_x(world, z, lo);
                        let y = ed_y(world, z, lo);
                        let th_id = if ti2 >= 0 { tech_info(world, ti2).id } else { cur_topic };
                        notify(world, z, "forschung", typ, x, y, &format!("Grosslabor gestoppt (Thema {}) -- der Lynx hat Vorrang", th_id));
                    }
                    return Some(Step::Further);
                }
                if !ready {
                    // Fehlt eine Voraussetzung, die selbst ins Grosslabor gehoert (gemoddeter Baum, Bufke GitHub #4: 03851 braucht
                    // zusaetzlich 03901, das 03402 im Grosslabor), forscht es diese, statt zu warten. Im Standardbaum liegen alle
                    // Voraussetzungen des Lynx im Standardlabor -- dort aendert sich nichts.
                    let (taken, nbel) = occupied_topics(world, z, types);
                    let mut vnm = String::new();
                    let vi = target_topic(world, z, 3851, ltAdvanced, &taken, nbel, &mut vnm, 96);
                    if vi >= 0 && world.HasPower(lab) && lab_ready(world, z, lab, typ) {
                        let vti = tech_info(world, vi);
                        let sci = world.GetNumAvailableScientists(z.player).min(vti.max_scientists);
                        if sci > 0 {
                            world.DoResearch(lab, vi, sci);
                            data::research(world, z, l, vi, typ, sci);   // Datensammler, nur beobachten
                            area_remember(z, lab, 2);   // Weg zum Lynx = Kampf
                            z.research_lab = lab; z.research_value = vi; z.research_since = t;
                            let lo = world.Location(lab);
                            let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
                            notify(world, z, "forschung", typ, x, y, &format!("Kampf (Lynx-Vorrang): auf dem Weg zu 3851 -- {} (Tech {}, {} Wissenschaftler)", vnm, vti.id, sci));
                            return Some(Step::Done);
                        }
                    }
                    if rare(world, z, 24, 3000) {
                        let lo = world.Location(lab);
                        let x = ed_x(world, z, lo);
                        let y = ed_y(world, z, lo);
                        notify(world, z, "warte", typ, x, y, "Grosslabor wartet auf den Lynx (Voraussetzungen fehlen noch)");
                    }
                    return Some(Step::Further);
                }
                if !world.HasPower(lab) { return Some(Step::Further); }
                if !lab_ready(world, z, lab, typ) { return Some(Step::Further); }
                let mut sci = world.GetNumAvailableScientists(z.player);
                // Zu wenige frei: andere Labore geben bis auf einen ab, dann einmal kurz warten
                if sci < lti.max_scientists && z.lynx_free_since == 0 {
                    let mut free = 0;
                    for &typ2 in types.iter() {
                        for l2 in world.PlayerBuildingEnum(z.player, typ2) {
                            if world.IsLive(l2) && l2 != lab && world.GetLabCurrentTopic(l2) > 0 && world.GetLabScientistCount(l2) > 1 {
                                free += world.GetLabScientistCount(l2) - 1;
                                world.SetLabScientistCount(l2, 1);
                            }
                        }
                    }
                    z.lynx_free_since = t;
                    if free != 0 {
                        world.RecalculateValues(z.player);
                        let lo = world.Location(lab);
                        let x = ed_x(world, z, lo);
                        let y = ed_y(world, z, lo);
                        notify(world, z, "wiss", typ, x, y, &format!("andere Labore geben {} Wissenschaftler fuer den Lynx ab", free));
                        return Some(Step::Further);
                    }
                }
                if sci > lti.max_scientists { sci = lti.max_scientists; }
                if sci <= 0 { return Some(Step::Further); }
                world.DoResearch(lab, li, sci);
                data::research(world, z, l, li, typ, sci);   // Datensammler, nur beobachten
                area_remember(z, lab, 2);   // Lynx = Kampf
                z.research_lab = lab; z.research_value = li; z.research_since = t;
                let lo = world.Location(lab);
                let x = ed_x(world, z, lo);
                let y = ed_y(world, z, lo);
                notify(world, z, "forschung", typ, x, y, &format!("Kampf (Lynx-Vorrang): Mobile Waffenplattform (Tech 3851, {} Wissenschaftler)", sci));
                return Some(Step::Done);
            }
        }
    }
    None
}

/// Labor beschaeftigt, ohne Strom oder (neues Modell) ohne Arbeiter / nicht betriebsbereit
pub(super) fn lab_not_ready(world: &mut dyn World, z: &mut State, typ: i32, lab: Id) -> Option<Step> {
    if world.IsBusy(lab) || world.GetCurAction(lab) == moDoResearch || world.GetLabCurrentTopic(lab) > 0 { return Some(Step::Further); }
    if !world.HasPower(lab) {
        if rare(world, z, 7, 3000) {
            let lo = world.Location(lab);
            let x = ed_x(world, z, lo);
            let y = ed_y(world, z, lo);
            notify(world, z, "warte", typ, x, y, "Labor ohne Strom");
        }
        return Some(Step::Further);
    }
    // Neues Modell: ohne Arbeiter (z.B. noch ohne Roehre) nimmt das Labor keinen Auftrag an -- der Befehl alle
    // 20 Ticks waere verschenkt und blockierte die anderen Labore in dieser Runde.
    // Die Engine nimmt Auftraege nur an, solange der Schaden unter 3/4 der Trefferpunkte liegt (IsEnabled 0x483710)
    // -- auch ein Gebaeude im Aufbau steht so lange still.
    if !lab_ready(world, z, lab, typ) {
        if rare(world, z, 5, 3000) {
            let lo = world.Location(lab);
            let x = ed_x(world, z, lo);
            let y = ed_y(world, z, lo);
            notify(world, z, "warte", typ, x, y, "Labor ohne Arbeiter oder noch nicht betriebsbereit");
        }
        return Some(Step::Further);
    }
    None
}

/// Forschungs-Kuchen: Kolonie, Ziel (Satellit), Kampf, Wirtschaft nach Anteil; Katastrophen als Lueckenfueller
/// Kandidaten je Bereich aus der Techbaum-Vorhersage (Nutzen pro Wegkosten): Kampf (Lynx und EMP-Rakete vorn bzw. hinten),
/// Wirtschaft, Kolonie, Raumfahrt (nur bei offenem Ziel)
pub(super) struct Listen { combat: [i32; 7], n_combat: usize, econ: [i32; 6], n_econ: usize, col_v: [i32; 6], n_col_v: usize, space: [i32; 6], n_space: usize }

/// Forschungs-Kuchen: Kolonie, Ziel (Satellit), Kampf, Wirtschaft nach Anteil; Katastrophen als Lueckenfueller.
/// (Die C++-Liste KOLONIE_T wurde berechnet, aber nie benutzt -- entfaellt, sie war ohne Nebenwirkung.)
pub(super) fn topic_for_lab(world: &mut dyn World, z: &mut State, l: &Situation, typ: i32, occupied: &[i32; 16], nb: i32) -> TopicsChoice {
    let mut nm = String::new();
    // Drehbuch der Mission: nur die Forschungsliste der Phase (Voraussetzungen forscht forschungListe mit)
    if let Some(list) = super::super::order::research(world, z) {
        let ltyp = lab_typ(world, typ);
        let (mut idx, mut kind) = (-1, String::new());
        research_list(world, z, &list, list.len() as i32, "Drehbuch: ", ltyp, occupied, nb, &mut nm, &mut idx, &mut kind);
        // mit Grundversorgung: ist aus der Liste nichts moeglich, die Kolonie-Themen selbst (weiter unten, ohne Kampf/Wirtschaft)
        if idx >= 0 || !super::super::order::basic_supply(z) {
            return TopicsChoice { idx, nm, kind, chosen: 0, target_open: false, ltyp, share_colony: 0, share_target: 0, share_military: 0,
                                share_economy: 0, wait: idx < 0 };
        }
        nm.clear();
    }
    let only_colony = super::super::order::script(z);
    const FILLER_T: [i32; 4] = [3201, 3202, 5302, 5303];
    let target_open = z.target == 1 && z.target_reached == 0;
    // Moral nicht "Great" und Kolonie klein: Kolonie-Forschung vor dem Ziel (Spieler)
    super::helpers::profile::mark("ki::forschung/dringlichkeit");
    let dr = urgency(world, z, l);
    super::helpers::profile::mark("ki::forschung/vorhersage");
    // Missionsmodus (Nutzer 2026-11-22: "Die KI darf im Missionsmodus das Forum bauen sowie Freizeitanlagen und bessere
    // Wohnmodule"): sobald die Basis steht, Freizeit (3306), Forum (5108) und die besseren Wohnmodule (8105 Plymouth, 8104
    // Eden) in die Kolonie-Forschung -- vorher blieb das Freizeitzentrum ueber 200 000 Ticks "Technik 3306 fehlt"
    let colony_plus: Vec<i32> = if super::super::mode::behavior_of(z).colony_expansion && l.living_space >= 100 {
        let living = if world.IsEden(z.player) { 8104 } else { 8105 };
        let space = if par(z.player).spaceport >= 0.5 { 5405 } else { 3306 };   // Raumhafen der Mission
        let spider = if par(z.player).spiders >= 0.5 && !world.IsEden(z.player) { 5116 } else { 3306 };   // Legged Robots: Spinnenfabrik
        // Kraftwerke der Mission: MHD (Seltenerz), Solar (SULV + Solarsatellit, Raumhafen noetig)
        let mhd = if par(z.player).mhd >= 0.5 { 5107 } else { 3306 };
        let (sulv, solar) = if par(z.player).solar >= 0.5 && par(z.player).spaceport >= 0.5 { (5503, 10204) } else { (3306, 3306) };
        [3306, 5108, living, space, spider, mhd, sulv, solar].into_iter().filter(|&t| !has_tech_id(world, z, t) && tb::tech(t).is_some_and(|tt| own_cost_t(world, z, tt) >= 0)).collect()
    } else { Vec::new() };
    let share_colony = if colony_plus.is_empty() { dr.colony } else { dr.colony.max(30) };
    let share_target = if target_open && !only_colony { dr.target } else { 0 }; // bekommt, was uebrig bleibt
    let mut idx: i32 = -1;
    let mut kind = String::new();
    let ltyp = lab_typ(world, typ);
    // Kampf und Wirtschaft aus der Techbaum-Vorhersage (Nutzen pro Wegkosten); PAR forschKampf gewichtet den Kampf-Anteil
    // (Nutzer 2026-11-19: mehr Fokus auf Kampf -- Standard 1)
    let share_military = if only_colony { 0 } else { (dr.combat_research as f64 * 10.0) as i32   /* forschKampf fest 10 */ };
    let share_economy = if only_colony { 0 } else { dr.economy };
    // Eroeffnung: solange offen, nur ihre Themen (oder deren Voraussetzungen) in ihrer Reihenfolge; passt keines in dieses
    // Labor, bleibt es frei -- seine Wissenschaftler stehen der Eroeffnung zur Verfuegung
    let open = if only_colony { Vec::new() } else { opening_open(world, z) };
    if !open.is_empty() {
        let (mut e_idx, mut e_nm, mut e_kind) = (-1, String::new(), String::new());
        research_list(world, z, &open, open.len() as i32, "Eroeffnung: ", ltyp, occupied, nb, &mut e_nm, &mut e_idx, &mut e_kind);
        // Sicherheitsventil: kommt die Eroeffnung laenger als PAR eroeffWarten nicht weiter (z.B. ihr Labor ohne Anschluss),
        // forscht ein freies Labor wieder wie sonst -- sonst stand die ganze Forschung still (mp6_31: 23000 Ticks, die
        // Kolonie starb aus)
        let t = world.Tick();
        if e_idx >= 0 { z.open_wait_since = 0; }
        else if z.open_wait_since == 0 { z.open_wait_since = t; }
        if e_idx >= 0 || (t - z.open_wait_since) < par(z.player).open_wait as i32 {
            let chosen = if e_idx >= 0 { area_from_tech(open[0]) } else { -1 };
            return TopicsChoice { idx: e_idx, nm: e_nm, kind: e_kind, chosen, target_open, ltyp, share_colony, share_target,
                                share_military, share_economy, wait: e_idx < 0 };
        }
    }
    let Listen { combat: combat_t, n_combat, econ: econ_t, n_econ, col_v: mut col_v_t, n_col_v: mut n_col_v, space: space_t, n_space } =
        forecast_listen(world, z, l, share_military, target_open);
    // Uni vor (Spieler 2026-11-07): ohne akute Bedrohung kommt sie zuerst -- erst nach dem Kindergarten.
    super::helpers::profile::mark("ki::forschung/liste");
    let uni_first = has_tech_id(world, z, 3304) && !has_tech_id(world, z, 3305) && z.threat < 50;
    if uni_first {
        if n_col_v >= 6 { n_col_v = 5; }
        let mut i = n_col_v;
        while i > 0 { col_v_t[i] = col_v_t[i - 1]; i -= 1; }
        col_v_t[0] = 3305;
        n_col_v += 1;
    }
    #[derive(Clone)]
    struct Share { techs: Vec<i32>, n: i32, name: &'static str, value: i32, area: i32, rank: f64 }
    let mut row: [Share; 4] = [
        Share { techs: col_v_t.to_vec(), n: n_col_v as i32, name: "Kolonie (Vorhersage): ", value: share_colony, area: 0, rank: 0.0 },
        Share { techs: space_t.to_vec(), n: n_space as i32, name: "Ziel Satellit (Vorhersage): ", value: share_target, area: 1, rank: 0.0 },
        Share { techs: combat_t.to_vec(), n: n_combat as i32, name: "Kampf (Vorhersage): ", value: share_military, area: 2, rank: 0.0 },
        Share { techs: econ_t.to_vec(), n: n_econ as i32, name: "Wirtschaft (Vorhersage): ", value: share_economy, area: 3, rank: 0.0 },
    ];
    // Kuchen anteilig: wer im Verhaeltnis zu seinem Anteil am wenigsten Themen bekommen hat, ist dran.
    for a in row.iter_mut() {
        a.rank = if a.value > 0 { a.value as f64 / (1.0 + z.res_started[a.area as usize] as f64) } else { -1.0 };
    }
    if uni_first { row[0].rank = 1e9; }
    // Missionsmodus: die fehlenden Kolonie-Techniken vorn in die Kolonie-Liste
    // Missionsmodus (aufstieg): schwerere Fahrgestelle und die Waffen der Paarungs-Arena vorn in die Kampf-Liste
    if par(z.player).rise >= 0.5 {
        let weapons: [i32; 3] = if world.IsEden(z.player) { [5506, 8503, 10102] } else { [5602, 7103, 5508] };
        let mut techs: Vec<i32> = [5201, 8201].into_iter().chain(weapons).filter(|&t| !has_tech_id(world, z, t) && tb::tech(t).is_some_and(|tt| own_cost_t(world, z, tt) >= 0)).collect();
        if !techs.is_empty() {
            for &t in row.iter().find(|a| a.area == 2).map(|a| a.techs[..a.n.max(0) as usize].to_vec()).unwrap_or_default().iter() { if !techs.contains(&t) { techs.push(t); } }
            if let Some(a) = row.iter_mut().find(|a| a.area == 2) { a.n = techs.len() as i32; a.techs = techs; }
        }
    }
    if !colony_plus.is_empty() {
        let mut techs: Vec<i32> = colony_plus.clone();
        for &t in row.iter().find(|a| a.area == 0).map(|a| a.techs[..a.n.max(0) as usize].to_vec()).unwrap_or_default().iter() { if !techs.contains(&t) { techs.push(t); } }
        if let Some(a) = row.iter_mut().find(|a| a.area == 0) { a.n = techs.len() as i32; a.techs = techs; }
    }
    for a in 0..4 {
        for b2 in (a + 1)..4 { if row[b2].rank > row[a].rank { row.swap(a, b2); } }
    }
    let mut chosen: i32 = -1;
    for a in 0..4 {
        let before = idx;
        research_list(world, z, &row[a].techs, row[a].n, row[a].name, ltyp, occupied, nb, &mut nm, &mut idx, &mut kind);
        if before < 0 && idx >= 0 { chosen = row[a].area; }
    }
    let target_path = idx >= 0;
    // Lueckenfueller (Katastrophen) nur, wenn das Ziel erreicht ist (oder Standardvolk)
    if idx < 0 && (!target_open || standard_people(world, l)) {
        research_list(world, z, &FILLER_T, 4, "Lueckenfueller Katastrophen: ", ltyp, occupied, nb, &mut nm, &mut idx, &mut kind);
    }
    TopicsChoice { idx, nm, kind, chosen, target_open, ltyp, share_colony, share_target, share_military, share_economy, wait: false }
}

pub(super) fn forecast_listen(world: &mut dyn World, z: &mut State, l: &Situation, share_military: i32, target_open: bool) -> Listen {
    let mut combat_t = [0i32; 7];
    let mut econ_t = [0i32; 6];
    let mut col_v_t = [0i32; 6];
    let mut space_t = [0i32; 6];
    let mut n_combat = 0usize;
    let mut n_econ = 0usize;
    let mut n_col_v = 0usize;
    let mut n_space = 0usize;
    let mut emp_behind = false;
    {
        // ein Feld fuer alle Aufrufe, wie in C++ (Reste des vorigen Aufrufs bleiben stehen)
        let mut v = [Forecast::default(); 6];
        // Noch gar kein Kampffahrzeug: Mobile Waffenplattform (Lynx) zuerst.
        if share_military > 0 && chassis_choice(world, z, 1 << 20) == 0 && !has_tech_id(world, z, 3851) { combat_t[n_combat] = 3851; n_combat += 1; }
        // EMP-Rakete (nur Plymouth): vorne, wenn die Abwehr doppelt so viel wert ist wie die Rakete kostet, sonst hinten.
        if share_military > 0 && !world.IsEden(z.player) && !has_tech_id(world, z, EMP_TECH) && chassis_choice(world, z, 1 << 20) != 0 {
            let mut ew = 0;
            if emp_pays_off(world, z, Some(&mut ew)) {
                if ew as f64 >= (2 * emp_cost_value(world, z)) as f64 * par(z.player).emp_threshold {
                    let mut i = n_combat;
                    while i > 0 { combat_t[i] = combat_t[i - 1]; i -= 1; }
                    combat_t[0] = EMP_TECH;
                    n_combat += 1;
                } else {
                    emp_behind = true;
                }
            }
        }
        super::helpers::profile::mark("ki::forschung/v-kampf");
        if share_military > 0 {
            let n = area_targets(world, z, l, 1, &mut v, 4);
            if n > 0 { line_set(z.player, 1, v[0].id); }
            for i in 0..n as usize { combat_t[n_combat] = v[i].id; n_combat += 1; }
        }
        if emp_behind && n_combat < 6 { combat_t[n_combat] = EMP_TECH; n_combat += 1; }
        super::helpers::profile::mark("ki::forschung/v-wirtschaft");
        let mut n2 = area_targets(world, z, l, 2, &mut v, 6);
        if n2 > 0 { line_set(z.player, 2, v[0].id); }
        for i in 0..n2 as usize { econ_t[n_econ] = v[i].id; n_econ += 1; }
        super::helpers::profile::mark("ki::forschung/v-kolonie");
        n2 = area_targets(world, z, l, 0, &mut v, 6);
        if n2 > 0 { line_set(z.player, 0, v[0].id); }
        for i in 0..n2 as usize { col_v_t[n_col_v] = v[i].id; n_col_v += 1; }
        super::helpers::profile::mark("ki::forschung/v-raum");
        if target_open {
            n2 = area_targets(world, z, l, 3, &mut v, 6);
            if n2 > 0 { line_set(z.player, 3, v[0].id); }
            for i in 0..n2 as usize { space_t[n_space] = v[i].id; n_space += 1; }
        }
    }
    Listen { combat: combat_t, n_combat, econ: econ_t, n_econ, col_v: col_v_t, n_col_v, space: space_t, n_space }
}

/// Konzentrieren: lieber eine Forschung auf Maximum als zwei halbe (Spieler). Wartet oder laesst ein unwichtigeres
/// Labor Wissenschaftler abgeben.
#[allow(clippy::too_many_arguments)]
pub(super) fn concentrate(world: &mut dyn World, z: &mut State, l: &Situation, t: i32, typ: i32, lab: Id, types: &[i32; 3], idx: i32, nm: &str,
                            area: i32, shares: [i32; 4]) -> Option<Step> {
    let ti = tech_info(world, idx);
    if !standard_people(world, l) {
        // forschungVorrang: Rang = Kuchen-Anteil des Bereichs (Fueller 0); Themen ohne gemerkten Bereich (Lynx-Vorrang)
        // werden nicht angetastet
        let priority = true;   // forschungVorrang fest
        let share = |b: i32| if (0..4).contains(&b) { shares[b as usize] } else { 0 };
        let g_new = if priority { share(area) } else { topic_group(world, ti.id) };
        let mut wait = false;
        let mut hand_over: Id = 0;
        let mut ab_cnt = 0;
        let mut ab_tech = 0;
        for &typ2 in types.iter() {
            for lab2 in world.PlayerBuildingEnum(z.player, typ2) {
                if !world.IsLive(lab2) || lab2 == lab { continue; } // zerstoert (Absturz 00472D78)
                let cur_topic = world.GetLabCurrentTopic(lab2);
                if cur_topic <= 0 { continue; }
                let i2 = if cur_topic < world.GetTechCount() { cur_topic } else { tech_index(world, cur_topic) };
                if i2 < 0 { continue; }
                let t2 = tech_info(world, i2);
                let g2 = if priority { match remembered_area(z, lab2) { Some(b) => share(b), None => i32::MAX } } else { topic_group(world, t2.id) };
                let cnt = world.GetLabScientistCount(lab2);
                if g2 >= g_new && cnt < t2.max_scientists { wait = true; }
                if g2 < g_new && cnt > 1 && cnt > ab_cnt { hand_over = lab2; ab_cnt = cnt; ab_tech = t2.id; }
            }
        }
        if wait {
            if rare(world, z, 23, 3000) {
                let lo = world.Location(lab);
                let x = ed_x(world, z, lo);
                let y = ed_y(world, z, lo);
                notify(world, z, "warte", typ, x, y, &format!("konzentriert: {} wartet, bis die laufende Forschung voll besetzt ist", nm));
            }
            return Some(Step::Further);
        }
        if par(z.player).probe >= 2.0 && (t as f64) >= par(z.player).probe && (t as f64) < par(z.player).probe + 200.0 {
            notify(world, z, "sonde", typ, 0, 0, &format!("Sonde Konzentration Labor {} Thema {} (idx {}, max {}) gNeu {} warten {} abgeben {} ({} Wiss, Tech {}) wissFrei {}", lab, ti.id, idx, ti.max_scientists, g_new, wait, hand_over, ab_cnt, ab_tech, l.sci_free));
        }
        if l.sci_free < ti.max_scientists && hand_over != 0 {
            world.SetLabScientistCount(hand_over, 1);
            world.RecalculateValues(z.player);
            z.research_since = t; // Umverteilung wartet die Neuberechnung ab
            let lo = world.Location(lab);
            let x = ed_x(world, z, lo);
            let y = ed_y(world, z, lo);
            notify(world, z, "wiss", typ, x, y, &format!("Tech {} gibt {} Wissenschaftler ab fuer {} (wichtiger)", ab_tech, ab_cnt - 1, nm));
            return Some(Step::Done);
        }
    }
    None
}

/// C++: void wissenschaftlerVerteilen(Zustand& z, const Lage& l)  (op2_ki.hpp:6090)
// Wissenschaftler in laufenden Forschungen umverteilen. Vorrang: Ziel > Kolonie > Lueckenfueller/Sonstiges.
pub fn scientists_distribute(world: &mut dyn World, z: &mut State, l: &Situation) {
    let t = world.Tick();
    if t < z.next_distribution || standard_people(world, l) { return; }
    // Nach einem Forschungsstart erst neu rechnen lassen.
    if t - z.research_since < 60 { return; }
    z.next_distribution = t + 200;
    #[derive(Clone, Copy, Default)]
    struct Lab { u: Id, cnt: i32, max: i32, group: i32, tech: i32 }
    let mut labs = [Lab::default(); 8];
    let mut n = 0usize;
    let types: [i32; 3] = [mapBasicLab, mapStandardLab, mapAdvancedLab];
    let count_techs = world.GetTechCount();
    for &typ in types.iter() {
        for lab in world.PlayerBuildingEnum(z.player, typ) {
            if n >= 8 { break; }
            if !world.IsLive(lab) { continue; }
            let cur_topic = world.GetLabCurrentTopic(lab);
            if cur_topic <= 0 { continue; }
            let idx = if cur_topic < count_techs { cur_topic } else { tech_index(world, cur_topic) }; // Index oder techID -- beides abfangen
            if idx < 0 { continue; }
            let ti = tech_info(world, idx);
            if !ti.valid { continue; }
            labs[n].u = lab;
            labs[n].cnt = world.GetLabScientistCount(lab);
            labs[n].max = ti.max_scientists;
            labs[n].group = topic_group(world, ti.id);
            labs[n].tech = ti.id;
            n += 1;
        }
    }
    if n == 0 { return; }
    // Wichtigste Forschung unter ihrem Maximum
    let mut target: i32 = -1;
    for i in 0..n {
        if labs[i].cnt < labs[i].max && (target < 0 || labs[i].group > labs[target as usize].group) { target = i as i32; }
    }
    if target < 0 { return; }
    let target_lab = labs[target as usize];
    let free_before = world.GetNumAvailableScientists(z.player);
    // Personal-Luecken gehen vor; ausserdem 1 Wissenschaftler Reserve.
    let really_free = free_before - claimed(world, l, M_SCI as i32, 0, -1) - 1;
    let mut in_addition;
    let mut source: i32 = -1;
    if really_free > 0 {
        in_addition = if really_free < target_lab.max - target_lab.cnt { really_free } else { target_lab.max - target_lab.cnt };
    } else {
        // Unwichtigste Forschung mit mehr als einem Wissenschaftler als Quelle
        for i in 0..n {
            if i as i32 != target && labs[i].group < target_lab.group && labs[i].cnt > 1 && (source < 0 || labs[i].group < labs[source as usize].group) { source = i as i32; }
        }
        if source < 0 { return; }
        let q = labs[source as usize];
        let transferable = q.cnt - 1;
        in_addition = if transferable < target_lab.max - target_lab.cnt { transferable } else { target_lab.max - target_lab.cnt };
        if in_addition <= 0 { return; }
        world.SetLabScientistCount(q.u, q.cnt - in_addition);
    }
    if in_addition <= 0 { return; }
    world.SetLabScientistCount(target_lab.u, target_lab.cnt + in_addition);
    world.RecalculateValues(z.player);
    let target_type = world.GetType(target_lab.u);
    let lo = world.Location(target_lab.u);
    let x = ed_x(world, z, lo);
    let y = ed_y(world, z, lo);
    let text = format!("Tech {}: {} -> {} Wissenschaftler (max {}), {} {}, frei vorher {} (Personal fehlt {})",
        target_lab.tech, target_lab.cnt, target_lab.cnt + in_addition, target_lab.max, if source >= 0 { "abgezogen von Tech" } else { "freie, Quelle" },
        if source >= 0 { labs[source as usize].tech } else { 0 }, free_before, l.sci_missing);
    notify(world, z, "wiss", target_type, x, y, &text);
}

/// C++: void forschungsLuecke(const Zustand& z, const Lage& l, int& luecke, int& plaetze, int& rangLabor)  (op2_ki.hpp:6152)
// Forschungs-Luecke: freie Forscherplaetze der laufenden Themen und alle Plaetze, dazu der hoechste Laborrang.
pub fn research_gap(world: &mut dyn World, z: &State, l: &Situation, gap: &mut i32, sites: &mut i32, rank_lab: &mut i32) {
    *gap = 0; *sites = 0; *rank_lab = 0;
    let types: [i32; 3] = [mapBasicLab, mapStandardLab, mapAdvancedLab];
    let count_techs = world.GetTechCount();
    for &typ in types.iter() {
        for lab in world.PlayerBuildingEnum(z.player, typ) {
            if !world.IsLive(lab) { continue; }
            let cur_topic = world.GetLabCurrentTopic(lab);
            if cur_topic <= 0 { continue; }
            let idx = if cur_topic < count_techs { cur_topic } else { tech_index(world, cur_topic) };
            if idx < 0 { continue; }
            let ti = tech_info(world, idx);
            if !ti.valid { continue; }
            let mx = ti.max_scientists;
            let cnt = world.GetLabScientistCount(lab);
            *sites += mx;
            *gap += if mx > cnt { mx - cnt } else { 0 };
            let r = rank(world, z, l, typ);
            if r > *rank_lab { *rank_lab = r; }
        }
    }
}

/// forschungVorrang: Bereich des in Labor lab gestarteten Themas merken
pub(super) fn area_remember(z: &mut State, lab: Id, area: i32) {
    let i = (0..8).find(|&i| z.res_lab[i] == lab).or_else(|| (0..8).find(|&i| z.res_lab[i] == 0)).unwrap_or(7);
    z.res_lab[i] = lab; z.res_lab_area[i] = area;
}

pub(super) fn remembered_area(z: &State, lab: Id) -> Option<i32> {
    (0..8).find(|&i| z.res_lab[i] == lab && lab != 0).map(|i| z.res_lab_area[i])
}
