//! Techbaum-Vorhersage: Nutzen je Technik (Kampf, Wirtschaft, Kolonie, Raum), Einheitswerte, Ziele je Bereich, Laborbedarf.
use super::*;
use super::super::*;
use super::{TECH_SPACEFLIGHT, VALUE_WT, VALUE_LYNX, EMP_TECH, BUILDING};

/// C++: bool istWaffe(int typ)  (op2_ki.hpp:5350)
pub fn is_weapon(world: &mut dyn World, typ: i32) -> bool {
    matches!(typ, mapLaser | mapMicrowave | mapStickyfoam | mapRailGun | mapEMP | mapRPG | mapStarflare
        | mapStarflare2 | mapESG | mapSupernova | mapSupernova2 | mapAcidCloud | mapThorsHammer | mapEnergyCannon)
}

/// C++: bool istFahrgestell(int typ)  (op2_ki.hpp:5358)
pub fn is_chassis(world: &mut dyn World, typ: i32) -> bool {
    typ == mapLynx || typ == mapPanther || typ == mapTiger || typ == mapScorpion
}

/// C++: int sdkWert(int traeger, int waffe)  (op2_ki.hpp:5361)
// SDK-Wert fuer Fahrgestell/Turm + Waffe (wie kampfWert, aber ohne Einheit)
pub fn sdk_value(world: &mut dyn World, carrier: i32, weapon: i32) -> i32 {
    let stage = if weapon == mapThorsHammer { 2 } else if weapon == mapLaser || weapon == mapMicrowave || weapon == mapNone { 0 } else { 1 };
    match carrier {
        mapSpider | mapScorpion => 4,
        mapLynx => 5 + stage,
        mapPanther => 7 + stage,
        mapTiger => 8 + stage,
        mapGuardPost => if stage == 2 { 7 } else { 4 + stage },
        _ => 0,
    }
}

/// Rust (kampfModell): Wert einer Einheit fuer die Forschungsbewertung -- neu aus dem Arena-8-Modell (gegenwert mit den
/// SDK-Werten des Spielers, also mit Erforschtem), sonst die alte Punkttabelle.
pub fn unit_value_f(world: &mut dyn World, z: &State, carrier: i32, weapon: i32) -> f64 {
    if carrier == 0 { return sdk_value(world, carrier, weapon) as f64; }
    if carrier == mapSpider { return 1.0; }
    let w = if weapon == mapNone || weapon <= 0 { if carrier == mapScorpion { mapEnergyCannon } else { mapLaser } } else { weapon };
    equivalent(world, z.player, carrier, w, 1.0) * super::pairing::pair_factor(world, z, carrier, w)   // Rust (PAR paarung)
}

/// Rust (kampfModell): Staerke je Erz der besten EMP-Beimischung relativ zur reinen Truppe (>= 1), wie in kampfFuehrung.
pub fn emp_mix_factor(world: &mut dyn World, z: &State, carrier: i32, weapon: i32) -> f64 {
    let s = z.player;
    let cost = |world: &mut dyn World, f: i32, w: i32| (world.GetOreCost(f, s) + world.GetOreCost(w, s) + 2 * (world.GetRareOreCost(f, s) + world.GetRareOreCost(w, s))).max(1) as f64;
    let unit_val = unit_value_f(world, z, carrier, weapon); let unit_cost = cost(world, carrier, weapon);
    if unit_val <= 0.0 { return 1.0; }
    let a = emp_reinforcement(weapon);
    let mut best = 1.0;
    for ec in [mapLynx, carrier] {
        let equiv_emp = equivalent(world, s, ec, mapEMP, 1.0); let cost_emp = cost(world, ec, mapEMP);
        for i in 1..=5 {
            let q = i as f64 / 10.0;
            let v = ((1.0 - q) * unit_val * (1.0 + a * q) + q * equiv_emp) / ((1.0 - q) * unit_cost + q * cost_emp) / (unit_val / unit_cost);
            if v > best { best = v; }
        }
    }
    best
}

/// C++: int truppen(const Zustand& z, Trupp* tr, int max)  (op2_ki.hpp:5377)
// Eigene Kampfeinheiten nach Traeger+Waffe zusammengefasst (Bestand + was das Soll noch verlangt; mit
// bekanntem Feind mindestens 4 Tuerme und 4 Lynx).
pub fn troops(world: &mut dyn World, z: &State, tr: &mut [Troop], max: i32) -> i32 {
    let mut n: i32 = 0;
    fn in_addition(tr: &mut [Troop], n: &mut i32, max: i32, t: i32, w: i32, k: i32) {
        for i in 0..*n as usize { if tr[i].carrier == t && tr[i].weapon == w { tr[i].count += k; return; } }
        if *n < max { tr[*n as usize] = Troop { carrier: t, weapon: w, count: k }; *n += 1; }
    }
    for u in world.PlayerVehicleEnum(z.player) {
        if fighters(world, u) { let t = world.GetType(u); let w = world.GetWeapon(u); in_addition(tr, &mut n, max, t, w, 1); }
    }
    for b in world.PlayerBuildingEnum(z.player, mapGuardPost) {
        let w = if world.GetWeapon(b) == mapNone { own_weapon(world, z) } else { world.GetWeapon(b) };
        in_addition(tr, &mut n, max, mapGuardPost, w, 1);
    }
    if z.threat > 0 {
        let mut wt = 0;
        let mut ly = 0;
        for i in 0..n as usize { if tr[i].carrier == mapGuardPost { wt += tr[i].count; } else { ly += tr[i].count; } }
        if wt < 4 { let w = own_weapon(world, z); in_addition(tr, &mut n, max, mapGuardPost, w, 4 - wt); }
        let mut more = (z.target_count_army + mobile_target_count(world, z, true) - z.own_army) / VALUE_LYNX;
        if ly + more < 4 { more = 4 - ly; }
        if more > 0 { let w = own_weapon(world, z); in_addition(tr, &mut n, max, mapLynx, w, more); }
    }
    n
}

/// Grundtempo der Kampf-Fahrgestelle (Einheitentabelle; kleiner = schneller)
fn reason_tempo(typ: i32) -> i32 {
    if typ == mapLynx { 3 } else if typ == mapPanther { 4 } else if typ == mapTiger { 5 } else { 0 }
}

/// Zuschlag PAR panzerFrueh auf Panzerungs-Nutzen, faellt bis Tick PAR panzerBis linear auf 0 (1 = kein Zuschlag)
fn armor_early_factor(world: &mut dyn World, z: &State) -> f64 {
    let (pf, until) = (par(z.player).armor_early, par(z.player).armor_until);
    if pf <= 0.0 || until <= 0.0 { return 1.0; }
    1.0 + pf * (1.0 - world.Tick() as f64 / until).max(0.0)
}

/// C++: Kraftwerte werteJetzt(const Zustand& z, int traeger, int waffe)  (op2_ki.hpp:5396)
pub fn values_now(world: &mut dyn World, z: &State, carrier: i32, weapon: i32) -> StrengthValues {
    StrengthValues {
        hp: world.GetHitPoints(carrier, z.player),
        armor: world.GetArmor(carrier, z.player),
        pen: world.GetPenetrationDamage(weapon, z.player),
        con: world.GetConcussionDamage(weapon, z.player),
        reload: world.GetReloadTime(weapon, z.player),
    }
}

/// C++: double kampfNutzen(const Zustand& z, const tb::Tech& t, const Trupp* tr, int nt)  (op2_ki.hpp:5402)
// Kampf-Nutzen einer Technik (ohne Voraussetzungen), in SDK-Kampfwert
pub fn combat_benefit(world: &mut dyn World, z: &State, t: &tb::Tech, tr: &[Troop], nt: i32) -> f64 {
    let mut g = 0.0f64;
    let nt_u = nt as usize;
    for i in 0..t.n_effects {
        let w = &tb::EFFECT[(t.w0 + i) as usize];
        for k in 0..nt_u {
            if w.typ != tr[k].carrier && w.typ != tr[k].weapon { continue; }
            if w.own == tb::E_MOVE_SPEED {
                // PAR tempoWert: schnellere Kampffahrzeuge (kleinerer Wert = schneller, z.B. Lynx 3 -> 2 = +50 %)
                let old = reason_tempo(tr[k].carrier);
                if w.typ == tr[k].carrier && w.value > 0 && old > w.value {
                    g += tr[k].count as f64 * unit_value_f(world, z, tr[k].carrier, tr[k].weapon) * (old as f64 / w.value as f64 - 1.0);   // tempoWert fest 1
                }
                continue;
            }
            let before = values_now(world, z, tr[k].carrier, tr[k].weapon);
            if w.typ == tr[k].carrier && w.own == tb::E_ARMOR {
                // PAR panzerKlasse: die Forschung setzt die Panzerklasse (0..5), die Welt meldet den Panzerwert (256..40) --
                // der alte Vergleich (2 gegen 180) hielt jede Panzerung fuer wertlos. Nutzen = laengeres Ueberleben gegen die
                // Waffen der Feinde (Schaden je Treffer = Panzerwert * Erschuetterung / 256 + Durchschlag), Kraft ~ Wurzel.
                let (new, old) = (armor_value(w.value), armor_now(world, tr[k].carrier, z.player));
                if new < old {
                    let (a, b) = (enemy_hits(world, z.player, old), enemy_hits(world, z.player, new));
                    if b > 0.0 && a > b {
                        let s = unit_value_f(world, z, tr[k].carrier, tr[k].weapon);
                        g += tr[k].count as f64 * s * ((a / b).sqrt() - 1.0) * armor_early_factor(world, z);
                    }
                }
                continue;
            }
            let mut after = before;
            if w.typ == tr[k].carrier && w.own == tb::E_HIT_POINTS { after.hp = w.value; }
            else if w.typ == tr[k].carrier && w.own == tb::E_ARMOR { after.armor = w.value; }
            else if w.typ == tr[k].weapon && w.own == tb::E_RATE_OF_FIRE { after.reload = w.value; }
            else if w.typ == tr[k].weapon && w.own == tb::E_PENETRATION_DAMAGE { after.pen = w.value; }
            else if w.typ == tr[k].weapon && w.own == tb::E_CONCUSSION_DAMAGE { after.con = w.value; }
            else { continue; }
            let a = strength(world, &before, tr[k].weapon);
            let b = strength(world, &after, tr[k].weapon);
            if a > 0.0 && b > a {
                let s = unit_value_f(world, z, tr[k].carrier, tr[k].weapon);
                // PAR panzerFrueh (Nutzer 2026-11-20): gegen die schwachen fruehen Waffen (Lynx mit Laser/Microwave) zaehlt eine
                // Panzerstufe deutlich mehr als im Kraftmodell -- Zuschlag faellt bis Tick PAR panzerBis linear auf 0.
                let f = if w.own == tb::E_ARMOR { armor_early_factor(world, z) } else { 1.0 };
                g += tr[k].count as f64 * s * (b / a - 1.0) * f;
            }
        }
    }
    let mut best_carrier = 0;
    let mut best_weapon = own_weapon(world, z);
    for k in 0..nt_u {
        if tr[k].carrier != mapGuardPost && unit_value_f(world, z, tr[k].carrier, tr[k].weapon) > unit_value_f(world, z, best_carrier, best_weapon) {
            best_carrier = tr[k].carrier; best_weapon = tr[k].weapon;
        }
    }
    let mut veh = 0;
    let mut wt = 0;
    for k in 0..nt_u { if tr[k].carrier == mapGuardPost { wt += tr[k].count; } else { veh += tr[k].count; } }
    for i in 0..t.n_free {
        let u = tb::FREE[(t.f0 + i) as usize];
        if u == mapStickyfoam && par(z.player).foam_share > 0.0 {
            // Rust: Stickyfoam haelt Nachruecker fest (Gefechtsfuehrung); Nutzen = Wert des Truppenanteils, den er besetzt
            // (Stellschraube schaumAnteil -- im Duell zu messen, Arena 8 hatte ihn ohne gezielte Fuehrung)
            for k in 0..nt_u {
                if tr[k].carrier == mapGuardPost { continue; }
                g += tr[k].count as f64 * unit_value_f(world, z, tr[k].carrier, tr[k].weapon) * par(z.player).foam_share;
            }
        } else if u == mapEMP {
            // Rust (kampfModell): EMP toetet nicht, es verstaerkt die Truppe -- Nutzen = Gewinn der besten Beimischung.
            for k in 0..nt_u {
                if tr[k].carrier == mapGuardPost { continue; }
                let unit_val = unit_value_f(world, z, tr[k].carrier, tr[k].weapon);
                let f = emp_mix_factor(world, z, tr[k].carrier, tr[k].weapon);
                g += tr[k].count as f64 * unit_val * (f - 1.0);
            }
        } else if is_weapon(world, u) {
            for k in 0..nt_u {
                let d = unit_value_f(world, z, tr[k].carrier, u) - unit_value_f(world, z, tr[k].carrier, tr[k].weapon);
                if d > 0.0 { g += d * tr[k].count as f64; }
            }
        } else if is_chassis(world, u) {
            // Ein besseres Fahrgestell ist nichts wert, solange es das erste (Lynx) noch nicht gibt.
            let d = unit_value_f(world, z, u, best_weapon) - if best_carrier != 0 { unit_value_f(world, z, best_carrier, best_weapon) } else { 0.0 };
            if d > 0.0 { g += d * if veh > 4 { veh } else { 4 } as f64; }
        } else if u == mapGuardPost && wt == 0 {
            g += (4 * VALUE_WT) as f64;
        } else if u == mapRepairVehicle && z.threat > 0 {
            g += 6.0; // haelt Tuerme und Fahrzeuge im Kampf
        } else if u == mapWall && z.threat > 0 {
            g += 2.0;
        }
    }
    g
}

/// C++: double wirtschaftNutzen(const Zustand& z, const Lage& l, const tb::Tech& t)  (op2_ki.hpp:5444)
// Wirtschafts-Nutzen in Punkten: Kapazitaet/Ertrag/Strombedarf/Tempo eigener Einheiten, nach Bedarf gewichtet
pub fn economy_benefit(world: &mut dyn World, z: &State, l: &Situation, t: &tb::Tech) -> f64 {
    let mut g = 0.0f64;
    let power_scarce = l.power_free < 150;
    let ore_scarce = l.ore < 3000;
    for i in 0..t.n_effects {
        let w = &tb::EFFECT[(t.w0 + i) as usize];
        if w.typ < 0 || w.typ >= 128 { continue; }
        let n = l.bld[w.typ as usize] + l.veh[w.typ as usize];
        if n == 0 { continue; }
        match w.own {
            tb::E_PRODUCTION_CAPACITY => {
                let old = world.GetProductionCapacity(w.typ, z.player);
                if old > 0 && w.value > old {
                    let power = w.typ == mapTokamak || w.typ == mapMHDGenerator || w.typ == mapSolarPowerArray || w.typ == mapGeothermalPlant;
                    g += n as f64 * 100.0 * (w.value - old) as f64 / old as f64 * if power { if power_scarce { 1.0 } else { 0.3 } } else { 0.5 };
                }
            }
            tb::E_IMPROVED => {
                if w.typ == mapCommonOreMine || w.typ == mapCommonOreSmelter { g += (n * if ore_scarce { 40 } else { 20 }) as f64; }
                else { g += (n * 10) as f64; }
            }
            tb::E_POWER_REQUIRED => {
                let old = world.GetPowerRequired(w.typ, z.player);
                if w.value < old { g += (n * (old - w.value)) as f64 * if power_scarce { 0.5 } else { 0.2 }; }
            }
            tb::E_PRODUCTION_RATE => { g += (n * 5) as f64; }
            tb::E_MOVE_SPEED => { if w.typ == mapCargoTruck || w.typ == mapConVec { g += (n * 4) as f64; } }
            tb::E_HIT_POINTS => { if w.typ == mapConVec || w.typ == mapCargoTruck { g += (n * 2) as f64; } }
            _ => {}
        }
    }
    g
}

/// C++: double kolonieNutzen(const Zustand& z, const Lage& l, const tb::Tech& t)  (op2_ki.hpp:5483)
// Kolonie-Nutzen in "Bewohnern, denen etwas fehlt"; Katastrophenforschung ohne messbare Wirkung: 1.
pub fn colony_benefit(world: &mut dyn World, z: &State, l: &Situation, t: &tb::Tech) -> f64 {
    let mov = if l.people > 0 { l.people } else { 1 };
    let mut g = 0.0f64;
    for i in 0..t.n_free {
        let u = tb::FREE[(t.f0 + i) as usize];
        if u == mapNursery && l.bld[mapNursery as usize] == 0 { g += mov as f64; }
        else if u == mapUniversity && l.bld[mapUniversity as usize] == 0 { g += (world.Kids(z.player) + 10) as f64; }
        else if u == mapMedicalCenter && l.bld[mapMedicalCenter as usize] == 0 { g += mov as f64; }
        else if u == mapRecreationFacility && l.bld[mapRecreationFacility as usize] == 0 { g += mov as f64; }
        else if (u == mapAdvancedResidence || u == mapReinforcedResidence) && l.living_space > 0 && l.people * 100 / l.living_space > 85 { g += 10.0; }
        else if u == mapDIRT || u == mapGORF || u == mapMeteorDefense { g += 2.0; }
    }
    for i in 0..t.n_effects {
        let w = &tb::EFFECT[(t.w0 + i) as usize];
        if w.typ < 0 || w.typ >= 128 || w.own != tb::E_PRODUCTION_CAPACITY { continue; }
        let n = l.bld[w.typ as usize];
        if n == 0 { continue; }
        let plus = (w.value - world.GetProductionCapacity(w.typ, z.player)) * n;
        if plus <= 0 { continue; }
        if w.typ == mapResidence {
            let gap = l.people + 10 - l.living_space;
            g += if gap > 0 { (if plus < gap { plus } else { gap }) as f64 } else { plus as f64 * 0.2 };
        } else if w.typ == mapMedicalCenter {
            let gap = mov - l.med_cap;
            g += if gap > 0 { (if plus < gap { plus } else { gap }) as f64 } else { plus as f64 * 0.1 };
        } else if w.typ == mapRecreationFacility {
            let gap = mov - l.leisure_cap;
            g += if gap > 0 { (if plus < gap { plus } else { gap }) as f64 } else { plus as f64 * 0.1 };
        } else if w.typ == mapAgridome {
            g += if l.food_net < 20 { plus as f64 } else { plus as f64 * 0.1 };
        } else {
            g += plus as f64 * 0.1;
        }
    }
    // Neues Modell: Warntechs heben Summe und Teiler der Engine-Moral um je 2 -- Gewinn aus dem Moralmodell
    if WARN_TECHS.contains(&t.id) {
        let (ms, mt) = morale_sum_divider(world, z, l);
        let fac = if world.IsEden(z.player) { 0.92 } else { 1.0 };   // morale.txt DIFF_MED / DIFF_MED_PLY
        let before = (100.0 * ms as f64 / mt as f64 * fac).clamp(0.0, 99.0);   // die Engine haelt die Moral in 0..99
        let after = (100.0 * (ms + 2) as f64 / (mt + 2) as f64 * fac).clamp(0.0, 99.0);
        g += morale_benefit(z, l, before, after).max(0.0);
    }
    if g == 0.0 && t.cat == 10 { g = 1.0; } // Katastrophen: Wirkung nicht messbar
    g
}

/// C++: double spaceNutzen(const Zustand& z, const Lage& l, const tb::Tech& t)  (op2_ki.hpp:5513)
// Space-Nutzen: was das Ziel noch freischalten muss (Spaceport, SULV, EDWARD)
pub fn space_benefit(world: &mut dyn World, z: &State, l: &Situation, t: &tb::Tech) -> f64 {
    if z.target != 1 || z.target_reached != 0 { return 0.0; }
    let mut g = 0.0f64;
    for i in 0..t.n_free {
        let u = tb::FREE[(t.f0 + i) as usize];
        if (u == mapSpaceport && l.bld[mapSpaceport as usize] == 0) || u == mapSULV || u == mapEDWARDSatellite { g += 100.0; }
    }
    g
}

/// Lambda `nutzen` aus bereichZiele.
pub(super) fn area_benefit(world: &mut dyn World, z: &State, l: &Situation, area: i32, tt: &tb::Tech, tr: &[Troop], nt: i32) -> f64 {
    if area == 1 { combat_benefit(world, z, tt, tr, nt) }
    else if area == 2 { economy_benefit(world, z, l, tt) }
    else if area == 0 { colony_benefit(world, z, l, tt) }
    else { space_benefit(world, z, l, tt) }
}

/// C++: int bereichZiele(const Zustand& z, const Lage& l, int bereich, Vorhersage* out, int max)  (op2_ki.hpp:5526)
// Beste Ziele eines Bereichs nach Nutzen pro Wegkosten, absteigend. Liefert Anzahl.
/// Kann alles, was diese Technik freischaltet, nur mit Seltenerz gebaut werden? (Einheitentabelle, mindestens eine Einheit)
pub fn would_need_rare(id: i32) -> bool {
    let mut n = 0;
    for e in tb::UNIT.iter() { if e.tech == id { if e.rare <= 0 { return false; } n += 1; } }
    n > 0
}

pub fn area_targets(world: &mut dyn World, z: &State, l: &Situation, area: i32, out: &mut [Forecast], max: i32) -> i32 {
    let mut tr = [Troop::default(); 16];
    let nt = if area == 1 { troops(world, z, &mut tr, 16) } else { 0 };
    let mut n: i32 = 0;
    for i in 0..tb::CNT_TECH as usize {
        let t = &tb::TECH[i];
        if t.area != area || has_tech_id(world, z, t.id) { continue; }
        let own = own_cost(world, z, t);
        if own < 0 { continue; }
        if path_more_expensive(world, z, t.id, 0) { continue; } // wartet auf die Seltenerz-Mine
        // Nutzer 2026-11-20: was nur mit Seltenerz gebaut werden kann (alle Einheiten dieser Technik kosten Seltenerz, z.B.
        // Acid Weaponry, Panther, Thor's Hammer), zaehlt als eigenes Ziel nur mit PAR seltenOhne, solange kein Seltenerz da
        // ist (keine Schmelze, Lager leer) -- sonst bremsen es und sein Weg (Seismologie, Vulkanologie) Wichtigeres aus.
        // Nicht ausgeschlossen: als Voraussetzung (Panther fuer die Railgun) zieht es das eigentliche Ziel voll nach vorn.
        let rare_missing = would_need_rare(t.id) && l.rare <= 0 && l.bld[mapRareOreSmelter as usize] == 0;
        let mut v = area_benefit(world, z, l, area, t, &tr, nt);
        // Freie Folgetechniken (Kosten 0), die mit dieser fertig werden, zaehlen mit (z.B. 3407 -> Laser, Wachturm)
        for j in 0..tb::CNT_TECH as usize {
            let f = &tb::TECH[j];
            if own_cost(world, z, f) != 0 || has_tech_id(world, z, f.id) { continue; }
            let fi = tech_index(world, f.id);
            if fi < 0 { continue; }
            let ti = tech_info(world, fi);
            let mut needs = false;
            let mut rest = true;
            for r in 0..ti.required.len() {
                let rq = tech_info(world, ti.required[r]);
                let rid = rq.id;
                if rid == t.id { needs = true; }
                else if !has_tech_id(world, z, rid) {
                    match world_cost(world, z, rid) {
                        None => rest = false,
                        Some(k) => { if k != 0 { rest = false; } } // andere Kolonie-Variante (Kosten 0) zaehlt als da
                    }
                }
            }
            if needs && rest { v += area_benefit(world, z, l, area, f, &tr, nt); }
        }
        // Forschung fuer Forschung (Spieler): 30 % des Nutzens der Techniken, die diese direkt voraussetzen.
        let prebuild = 1.0;   // vorausBau fest
        let mut sequence = 0.0f64;
        for j in 0..tb::CNT_TECH as usize {
            let f = &tb::TECH[j];
            if f.id == t.id || has_tech_id(world, z, f.id) || own_cost(world, z, f) <= 0 || f.area != area { continue; }
            let fi = tech_index(world, f.id);
            if fi < 0 { continue; }
            let ti = tech_info(world, fi);
            for r in 0..ti.required.len() {
                if tech_info(world, ti.required[r]).id == t.id {
                    if prebuild > 0.0 {
                        // PAR vorausBau: was eine Einheit freischaltet (Railgun) zieht seine Voraussetzung (Panther) staerker
                        let gw = if f.n_free > 0 { prebuild } else { par(z.player).unlock_value };
                        sequence += gw * area_benefit(world, z, l, area, f, &tr, nt);
                    } else {
                        v += par(z.player).unlock_value * area_benefit(world, z, l, area, f, &tr, nt);
                    }
                    break;
                }
            }
        }
        v *= tech_factor(z.player, t.id);   // gelernter Faktor je Forschung (tf_<id>, Standard 1)
        if rare_missing { v *= par(z.player).rare_without; }
        v += sequence * tech_factor(z.player, t.id);   // (vorausBau) die Rolle als Voraussetzung ohne Seltenerz-Abschlag
        // PAR zielTreue: eine Linie halten -- das zuletzt beste Ziel des Bereichs bleibt vorn, bis ein anderes klar besser ist
        if t.id == line_target(z.player, area) { v *= 1.5; }   // zielTreue fest 1,5
        if v <= 0.5 { continue; }
        let k = path_cost(world, z, t.id);
        if k <= 0 { continue; }
        let new = Forecast { id: t.id, benefit: v, cost: k };
        // Volle Liste: nur besser als der letzte Eintrag kommt hinein (wie jetzt in C++; frueher las C++ beim Fuellen des
        // letzten Platzes einen nie geschriebenen Eintrag -- buildabhaengig).
        let full = n >= max;
        if full && out[(max - 1) as usize].benefit / out[(max - 1) as usize].cost as f64 >= v / k as f64 { continue; }
        let mut pos = (if full { max - 1 } else { n += 1; n - 1 }) as usize;
        out[pos] = new;
        while pos > 0 && out[pos].benefit / out[pos].cost as f64 > out[pos - 1].benefit / out[pos - 1].cost as f64 {
            out.swap(pos, pos - 1);
            pos -= 1;
        }
    }
    n
}

/// C++: int laborImWeg(const Zustand& z, const Lage& l, int id)  (op2_ki.hpp:5585)
// Welcher Labortyp fehlt auf dem Weg zu `id`? 0 = keiner.
pub fn lab_in_path(world: &mut dyn World, z: &State, l: &Situation, id: i32) -> i32 {
    let mut stack = [0i32; 64];
    let mut seen = [0i32; 96];
    let mut ns = 0usize;
    let mut ng = 0usize;
    let mut missing = 0;
    stack[ns] = id; ns += 1;
    while ns != 0 {
        ns -= 1;
        let t = stack[ns];
        let mut already = false;
        for k in 0..ng { if seen[k] == t { already = true; break; } }
        if already || has_tech_id(world, z, t) { continue; }
        if ng < 96 { seen[ng] = t; ng += 1; }
        if world_cost(world, z, t).or_else(|| tb::tech(t).map(|tt| own_cost(world, z, tt))).is_some_and(|k| k > 0) {
            {
                let lab = tech_lab(world, t);
                let typ = if lab == 3 { mapAdvancedLab } else if lab == 2 { mapStandardLab } else if lab == 1 { mapBasicLab } else { 0 };
                if typ != 0 && l.bld[typ as usize] == 0 && planned(world, z, typ) == 0 && (missing == 0 || typ == mapStandardLab) { missing = typ; } // Standard zuerst
            }
        }
        let idx = tech_index(world, t);
        if idx < 0 { continue; }
        let ti = tech_info(world, idx);
        for r in 0..ti.required.len() {
            if ns < 64 { stack[ns] = tech_info(world, ti.required[r]).id; ns += 1; }
        }
    }
    if missing == mapBasicLab { missing = mapStandardLab; } // Basic Lab gibt es nicht (02106 "NOT AVAILABLE")
    missing
}

/// C++: int laborTypenImWeg(const Zustand& z, int id)  (op2_ki.hpp:5609)
// Labortypen (Bitmaske 1<<lab), die auf dem Weg zu `id` noch forschen muessen
pub fn lab_types_in_path(world: &mut dyn World, z: &State, id: i32) -> i32 {
    let mut stack = [0i32; 64];
    let mut seen = [0i32; 96];
    let mut ns = 0usize;
    let mut ng = 0usize;
    let mut mask = 0;
    stack[ns] = id; ns += 1;
    while ns != 0 {
        ns -= 1;
        let t = stack[ns];
        let mut already = false;
        for k in 0..ng { if seen[k] == t { already = true; break; } }
        if already || has_tech_id(world, z, t) { continue; }
        if ng < 96 { seen[ng] = t; ng += 1; }
        if world_cost(world, z, t).or_else(|| tb::tech(t).map(|tt| own_cost(world, z, tt))).is_some_and(|k| k > 0) {
            let lab = tech_lab(world, t);
            if (1..=3).contains(&lab) { mask |= 1 << lab; }
        }
        let idx = tech_index(world, t);
        if idx < 0 { continue; }
        let ti = tech_info(world, idx);
        for r in 0..ti.required.len() {
            if ns < 64 { stack[ns] = tech_info(world, ti.required[r]).id; ns += 1; }
        }
    }
    mask
}

/// C++: void laborBedarf(Zustand& z, const Lage& l)  (op2_ki.hpp:5630)
// Alle 1000 Ticks: fehlt ein Labor auf dem Weg der besten Ziele, bekommt dessen Bau die Dringlichkeit des Bereichs.
pub fn lab_demand(world: &mut dyn World, z: &mut State, l: &Situation) {
    let t = world.Tick();
    if t < z.next_lab_check { return; }
    z.next_lab_check = t + 1000;
    let d = urgency(world, z, l);
    let share: [i32; 4] = [d.colony, d.combat_research, d.economy, d.target];
    let mut wish = 0;
    let mut value = 0;
    let mut for_ = 0;
    let mut benefit: [i32; 4] = [0, 0, 0, 0];
    for b in 0..4usize {
        if share[b] <= 0 { continue; }
        let mut v = [Forecast::default(); 3];
        let n = area_targets(world, z, l, b as i32, &mut v, 3);
        for i in 0..n as usize {
            let mask = lab_types_in_path(world, z, v[i].id);
            for lt in 1..=3usize { if (mask & (1 << lt)) != 0 && share[b] > benefit[lt] { benefit[lt] = share[b]; } }
            if share[b] > value {
                let lab = lab_in_path(world, z, l, v[i].id);
                if lab != 0 { wish = lab; value = share[b]; for_ = v[i].id; }
            }
        }
    }
    // Eroeffnung: ein Labor, das eines ihrer offenen Themen braucht, geht vor -- vorausschauend, damit das Advanced Lab
    // fuer den Lynx steht, wenn seine Vorstufen fertig sind; Dringlichkeit PAR eroeffLabor
    for id in super::labs::opening_open(world, z) {
        let lab = lab_in_path(world, z, l, id);
        if lab != 0 {
            if par(z.player).open_lab as i32 > value { wish = lab; value = par(z.player).open_lab as i32; for_ = id; }
            break;
        }
    }
    for lt in 0..4 { z.lab_benefit[lt] = benefit[lt]; }
    if wish != z.lab_wish && wish != 0 {
        let nm = name(world, wish);
        notify(world, z, "info", wish, z.bx, z.by, &format!("Forschung braucht ein {} (Ziel {}, Dringlichkeit {})", nm, for_, value));
    }
    z.lab_wish = wish; z.lab_value = value; z.lab_for = for_;
}
