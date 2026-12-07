//! Selbstpruefung (Widersprueche erkennen), Stillstandsgruende, Vorhersage in die Spur.
use super::*;
use super::super::*;
use super::{TECH_SPACEFLIGHT, VALUE_WT, VALUE_LYNX, EMP_TECH, BUILDING};

/// C++: const char* stillstandGrund(UnitEx u)  (op2_ki.hpp:5661)
// Rueckgabe "" steht fuer nullptr (kein Stillstand).
pub fn standstill_reason(world: &mut dyn World, u: Id) -> &'static str {
    if u == 0 || !world.IsLive(u) { return "fehlt"; }
    if world.GetCurAction(u) == moObjWait || world.GetCurAction(u) == moDevelop { return "im Bau"; }
    // Gebaeude ohne Strom- und Personalbedarf (Minen, ...) koennen nicht stillstehen
    {
        let ty = world.GetType(u);
        if world.GetPowerRequired(ty, 0) <= 0 && world.GetWorkersRequired(ty, 0) <= 0 && world.GetScientistsRequired(ty, 0) <= 0 { return ""; }
    }
    if world.IsBusy(u) && !world.HasPower(u) && !world.HasWorkers(u) && world.GetCurAction(u) == moDone { return "stillgelegt"; }
    if !world.HasPower(u) { return "ohne Strom"; }
    if !world.HasWorkers(u) { return "ohne Personal"; }
    ""
}

/// C++: void selbstpruefung(Zustand& z, const Lage& l)  (op2_ki.hpp:5672)
// Selbstpruefung: Widersprueche zwischen "wird dringend gebraucht" und "tut sich nichts", mit Ursache. Meldet als "diagnose".
pub fn self_check(world: &mut dyn World, z: &mut State, l: &Situation) {
    let t = world.Tick();
    if t < z.next_check { return; }
    z.next_check = t + 2000;
    // 1. Labore, die die Forschung braucht
    const LAB_TYPE: [i32; 4] = [0, mapBasicLab, mapStandardLab, mapAdvancedLab];
    for lt in 2..=3usize {
        if z.lab_benefit[lt] < 30 { continue; }
        let mut reason: &'static str = "fehlt";
        for lab in world.PlayerBuildingEnum(z.player, LAB_TYPE[lt]) {
            if !world.IsLive(lab) { continue; } // gerade zerstoert
            reason = standstill_reason(world, lab);
            if reason.is_empty() { break; }
        }
        if !reason.is_empty() && reason != "im Bau" {
            let nm = name(world, LAB_TYPE[lt]);
            let ln = z.lab_benefit[lt];
            notify(world, z, "diagnose", LAB_TYPE[lt], z.bx, z.by, &format!("Blockade: die Forschung braucht ein {} (Dringlichkeit {}), es {}", nm, ln, reason));
        }
    }
    // 2. Kampfwert fehlt, aber seit langem kein Kampffahrzeug
    {
        let missing = combat_missing(world, z, l);
        let mob = mobile_target_count(world, z, true) - z.own_mobile;
        if missing > 0 || mob > 0 { if z.combat_demand_since == 0 { z.combat_demand_since = t; } } else { z.combat_demand_since = 0; }
        let since = if z.last_combat_veh > z.combat_demand_since { z.last_combat_veh } else { z.combat_demand_since };
        if z.combat_demand_since != 0 && t - since > 5000 {
            let reason: String;
            let veh = chassis_choice(world, z, 1 << 20);
            if veh == 0 {
                let lab = lab_in_path(world, z, l, 3851);
                let al: Id = world.PlayerBuildingEnum(z.player, mapAdvancedLab).first().copied().unwrap_or(0);
                let lg = standstill_reason(world, al);
                let lab_name = if lab != 0 { name(world, lab) } else { "" };
                reason = short(format!("kein Kampffahrzeug erforscht (Lynx 3851){}{}{}{}",
                    if lab != 0 { ", es fehlt ein " } else { "" }, lab_name,
                    if lab == 0 && !lg.is_empty() { ", Advanced Lab " } else { "" }, if lab == 0 && !lg.is_empty() { lg } else { "" }), 200);
            } else if l.vf == 0 {
                reason = "keine Fahrzeugfabrik".to_string();
            } else {
                let vg = standstill_reason(world, l.vf);
                if !vg.is_empty() {
                    reason = short(format!("Fahrzeugfabrik {}", vg), 200);
                } else {
                    let nm = name(world, veh);
                    reason = short(format!("{} baubar, Erz {} / Seltenerz {} -- anderes Fahrzeug hatte Vorrang?", nm, l.ore, l.rare), 200);
                }
            }
            let ms = mobile_target_count(world, z, true);
            let text = format!("Blockade: Kampfwert fehlt seit {} Ticks (Soll {}, eigener {}, mobil {}/{}), kein Kampffahrzeug -- {}",
                t - z.combat_demand_since, z.target_count_army, z.own_army, z.own_mobile, ms, reason);
            notify(world, z, "diagnose", if veh != 0 { veh } else { mapLynx }, z.bx, z.by, &text);
        }
    }
    // 3. Hohe Bau-Dringlichkeit, aber seit langem kein Bau
    {
        let d = urgency(world, z, l);
        let mut m = d.colony;
        let mut b = "Kolonie";
        if d.economy > m { m = d.economy; b = "Wirtschaft"; }
        if d.defense > m { m = d.defense; b = "Verteidigung"; }
        if m >= 60 { if z.build_urge_since == 0 { z.build_urge_since = t; } } else { z.build_urge_since = 0; }
        let since = if z.last_build > z.build_urge_since { z.last_build } else { z.build_urge_since };
        if z.build_urge_since != 0 && t - since > 5000 {
            let w = build_choice(world, z, l);
            let text = format!("Blockade: {} hat Dringlichkeit {} seit {} Ticks, nichts gebaut -- {}",
                b, m, t - z.build_urge_since, if !w.why.is_empty() { w.why.as_str() } else { "kein baubarer Kandidat" });
            notify(world, z, "diagnose", w.typ, z.bx, z.by, &text);
        }
    }
    // 4. Wichtige Gebaeude (Rang >= 60), die stillstehen
    for &ty in BUILDING.iter() {
        if ty == mapGuardPost { continue; }
        let r = rank(world, z, l, ty);
        if r < 60 { continue; }
        for u in world.PlayerBuildingEnum(z.player, ty) {
            let g = standstill_reason(world, u);
            if !g.is_empty() && g != "im Bau" {
                let lo = world.Location(u);
                let x = ed_x(world, z, lo);
                let y = ed_y(world, z, lo);
                let nm = name(world, ty);
                notify(world, z, "diagnose", ty, x, y, &format!("Stillstand: {} (Rang {}) {}", nm, r, g));
            }
        }
    }
}

/// C++: void vorhersageMelden(Zustand& z, const Lage& l)  (op2_ki.hpp:5743)
// Spur: die besten Vorhersagen je Bereich (alle 10000 Ticks)
pub fn forecast_notify(world: &mut dyn World, z: &mut State, l: &Situation) {
    let t = world.Tick();
    if t < z.next_forecast { return; }
    z.next_forecast = t + 10000;
    for b in 0..=2i32 {
        let mut v = [Forecast::default(); 4];
        let n = area_targets(world, z, l, b, &mut v, 4);
        // char text[400]; pos = Laenge (snprintf-Rueckgabe), am Ende auf 399 Bytes gekuerzt
        let mut text = format!("Vorhersage {}:", tb::AREA_NAME[b as usize]);
        let mut pos = text.len();
        let mut i = 0usize;
        while (i as i32) < n && pos < 330 {
            let idx = tech_index(world, v[i].id);
            let nm: &str = if idx >= 0 { tech_name(world, idx).unwrap_or("?") } else { "?" };
            let nm24: String = nm.chars().take(24).collect();
            let s = format!(" {} {} +{:.1} fuer {};", v[i].id, nm24, v[i].benefit, v[i].cost);
            pos += s.len();
            text.push_str(&s);
            i += 1;
        }
        if n == 0 { text.push_str(" nichts mit Nutzen"); }
        let text = short(text, 400);
        notify(world, z, "vorhersage", mapNone, z.bx, z.by, &text);
    }
}

/// Abgleich der eingebetteten Tabellen (tb.rs) mit denen der Welt (Bufke, GitHub #4): Forschungskosten, Labortyp,
/// Erz-/Seltenerzkosten und Trefferpunkte der Einheiten. Leer = gleich. Nur Diagnose (OP2KI_TB_ABGLEICH=1 beim
/// ersten Schritt, Meldungen "tb-Abgleich"); die KI liest Kosten und Labor ohnehin aus der Welt. HP weichen ab, wenn die
/// Partie schon mit erforschten Verbesserungen beginnt.
pub fn tb_deviations(world: &mut dyn World, p: i32) -> Vec<String> {
    let mut v = Vec::new();
    for t in tb::TECH.iter() {
        let i = tech_index(world, t.id);
        if i < 0 { v.push(format!("Tech {} fehlt in der Welt", t.id)); continue; }
        let ti = tech_info(world, i);
        if ti.eden_cost != t.eden || ti.plymouth_cost != t.ply { v.push(format!("Tech {} Kosten Eden/Plymouth {}/{}, tb {}/{}", t.id, ti.eden_cost, ti.plymouth_cost, t.eden, t.ply)); }
        if ti.lab > 0 && ti.lab != t.lab { v.push(format!("Tech {} Labor {}, tb {}", t.id, ti.lab, t.lab)); }
    }
    for e in tb::UNIT.iter() {
        let (ore, rare_cost) = (world.GetOreCost(e.typ, p), world.GetRareOreCost(e.typ, p));
        if ore != e.ore || rare_cost != e.rare { v.push(format!("Typ {} Erz/Seltenerz {}/{}, tb {}/{}", e.typ, ore, rare_cost, e.ore, e.rare)); }
        // Trefferpunkte (tb-Panzer ist die Panzerklasse, nicht der Wert von GetArmor -- nicht vergleichbar); Roehren und Mauern
        // haben in op2-sim keine Einheitenwerte
        if e.hp > 0 && !(mapTube..=mapMicrobeWall).contains(&e.typ) {
            let hp = world.GetHitPoints(e.typ, p);
            if hp != e.hp { v.push(format!("Typ {} HP {}, tb {}", e.typ, hp, e.hp)); }
        }
    }
    v
}
