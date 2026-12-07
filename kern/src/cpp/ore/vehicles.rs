//! Fahrzeugproduktion: was die Fahrzeugfabrik baut (fahrzeugWahl, fahrzeuge), weitere Fabriken, sichere Gruppenwechsel.
use super::*;
use super::super::*;
use super::{TECH_RARE_ORE, VALUE_LYNX, BUILDING, ix, exy, shortened_text};
use std::borrow::Cow;


pub(super) struct K { typ: i32, value: i32, why: Cow<'static, str> }

// Lambda `pruefe` aus fahrzeugWahl: was Seltenerz kostet, das gerade fehlt, kommt nicht in Frage.
pub(super) fn veh_check(world: &mut dyn World, z: &State, l: &Situation, best: &mut K, typ: i32, value: i32, w: impl Into<Cow<'static, str>>) {
    if value <= best.value { return; }
    if world.GetRareOreCost(typ, z.player) > l.rare { return; }
    *best = K { typ, value, why: w.into() };
}

/// C++: int fahrzeugWahl(const Zustand& z, const Lage& l, const char** warum)  (op2_ki.hpp:3714)
// Fahrzeuge nach Dringlichkeit: jeder Typ bekommt einen Wert aus offenen Aufgaben, gebaut wird der hoechste.
pub fn vehicle_choice(world: &mut dyn World, z: &State, l: &Situation, why: &mut Cow<'static, str>) -> i32 {
    let mut best = K { typ: mapNone, value: 0, why: Cow::Borrowed("") };
    let mut open = 0;
    for i in 0..z.count_sites as usize { if z.sites[i].state == P_TRIP || z.sites[i].state == P_BUILDS { open += 1; } }
    // ConVecs
    if l.veh[ix(mapConVec)] == 0 { veh_check(world, z, l, &mut best, mapConVec, 100, "kein ConVec -- ohne ihn wird nichts gebaut"); }
    else if l.veh[ix(mapConVec)] < 2 { veh_check(world, z, l, &mut best, mapConVec, 60, "zweiter ConVec: einer holt Bausaetze, einer baut"); }
    else if l.veh[ix(mapConVec)] < 3 && open > 0 && z.ore_surplus != 0 { veh_check(world, z, l, &mut best, mapConVec, 20, "dritter ConVec: Bauten stehen an, Erz reicht"); }
    // Earthworker: Roehren (BuildingGroup) und Mauern
    if l.veh[ix(mapEarthworker)] == 0 { veh_check(world, z, l, &mut best, mapEarthworker, 70, "Roehren und Mauern brauchen einen Earthworker"); }
    // Lastwagen: zwei je Erz- und Seltenerz-Route; dringender, je groesser der Engpass
    {
        let bal = balance(world, z, l);
        let common_smelters = l.bld[ix(mapCommonOreSmelter)];
        let common_mines = l.bld[ix(mapCommonOreMine)];
        let routes = (if common_smelters < 2 * common_mines { common_smelters } else { 2 * common_mines })
            + (if l.bld[ix(mapRareOreSmelter)] > 0 { l.bld[ix(mapRareOreMine)] } else { 0 });
        // Soll je angelegter Erzroute nach Entfernung, sonst zwei
        let mut target_count = 0;
        let mut created = 0;
        for i in 0..MAX_MINES { if z.mines_id[i] != 0 { target_count += truck_target_count(world, z, i as i32); created += 1; } }
        target_count += 2 * (if routes > created { routes - created } else { 0 });
        let missing = target_count - l.veh[ix(mapCargoTruck)];
        if missing > 0 {
            let mut bottleneck = 0;
            if bal.demand_ore > 0 && bal.bottleneck_ore > 0 { bottleneck = bal.bottleneck_ore * 100 / bal.demand_ore; }
            if bal.demand_rare > 0 && bal.bottleneck_rare > 0 && bal.bottleneck_rare * 100 / bal.demand_rare > bottleneck { bottleneck = bal.bottleneck_rare * 100 / bal.demand_rare; }
            // Ohne Engpass reicht ein Lastwagen je Route -- weitere erst, wenn Erz fehlt
            if bottleneck > 0 || l.veh[ix(mapCargoTruck)] < routes {
                veh_check(world, z, l, &mut best, mapCargoTruck, 40 + (if bottleneck > 100 { 100 } else { bottleneck }) / 2, "Lastwagen fehlen auf den Erzrouten");
            }
        }
        // Neue gewoehnliche Mine: Schmelzen-Kapazitaet der Minen voll und Erz fehlt
        if l.veh[ix(mapRoboMiner)] == 0 && common_mines < MAX_MINES as i32 && (common_smelters as f64) >= par(z.player).smelters_per_mine * common_mines as f64
            && bal.bottleneck_ore > 0 && bal.demand_ore > 0 {
            let q = bal.bottleneck_ore * 100 / bal.demand_ore;
            // Mehrspieler-Start (Startbausaetze): zweite Mine vor weiteren Lastwagen.
            let mv = if z.stock_start == 1 { 40.0 } else { 0.0 };
            let priority = if l.veh[ix(mapCargoTruck)] >= 2 * common_mines.max(1) { mv as i32 } else { 0 };
            veh_check(world, z, l, &mut best, mapRoboMiner, 30 + (if q > 100 { 100 } else { q }) / 2 + priority,
                     "neue Mine -- Bilanz: Erz fehlt, Minen ausgelastet");
        }
        // Seltenerz-Mine, sobald die Seltenerz-Schmelze steht
        if l.bld[ix(mapRareOreSmelter)] > 0 && l.bld[ix(mapRareOreMine)] == 0 && l.veh[ix(mapRoboMiner)] == 0 {
            let w = 50 + ((rare_advantage(world, z) * 50.0) as i32).clamp(0, 45);
            veh_check(world, z, l, &mut best, mapRoboMiner, w, "Seltenerz-Mine fuer die Seltenerz-Schmelze");
        }
    }
    // Basis ohne eigene Fabrik (automatische Zweitbasis): Lastwagen fuer ihre Routen, Robo-Miner fuer ihre Mine
    if let Some(ty) = super::super::registration::vehicle_wish(world, z) {
        veh_check(world, z, l, &mut best, ty, 45, match ty {
            t if t == mapCargoTruck => "Lastwagen fuer die Routen der Zweitbasis",
            t if t == mapRoboMiner => "Robo-Miner fuer die Mine der Zweitbasis",
            t if t == mapConVec => "ConVec fuer die eigene Gruppe der Zweitbasis",
            _ => "Earthworker fuer die eigene Gruppe der Zweitbasis",
        });
    }
    if l.veh[ix(mapRoboSurveyor)] == 0 && l.bld[ix(mapCommonOreMine)] < MAX_MINES as i32 { veh_check(world, z, l, &mut best, mapRoboSurveyor, 15, "Baken vermessen"); }
    // Missionsmodus, Rolle Kolonie: ein zweiter Vermesser erkundet die Baken der Umgebung
    else if l.veh[ix(mapRoboSurveyor)] < 2 && super::super::mode::behavior_of(z).scout { veh_check(world, z, l, &mut best, mapRoboSurveyor, 30, "Kolonie: zweiter Vermesser erkundet die Baken"); }
    // Kampffahrzeuge: so dringend wie die Verteidigung (oder die Aussenposten/Angriffstruppe)
    {
        let veh = chassis_choice(world, z, l.rare);
        let number = l.veh[ix(mapLynx)] + l.veh[ix(mapPanther)] + l.veh[ix(mapTiger)];
        let missing = combat_missing(world, z, l);
        let cveh = if is_combat_veh(world, z.veh_typ) { VALUE_LYNX } else { 0 };
        let mob = mobile_target_count(world, z, true) - z.own_mobile - cveh;
        let _ = number;
        if veh != 0 && (missing > 0 || mob > 0) {
            let mut value = 0;
            if missing > 0 {
                let s = if z.target_count_army > 0 { z.target_count_army } else { missing };
                let q = missing * 100 / s;
                value = z.threat * (if q > 100 { 100 } else { q }) / 100;
            }
            if mob > 0 && value < 25 { value = 25; }
            let ms = mobile_target_count(world, z, true);
            let t = shortened_text(format!("Kampffahrzeug: Feind Wert {} (+{:.1} je 1000 Ticks), eigener {}, Soll {}, mobil {}/{}",
                                            z.enemy_army, z.enemy_growth, z.own_army, z.target_count_army, z.own_mobile, ms));
            veh_check(world, z, l, &mut best, veh, value, t);
        }
    }
    // Reparatur nach Erwartung: gebraucht, sobald ein Feind bekannt ist oder etwas beschaedigt ist;
    // ein weiteres je 15 Kampffahrzeuge.
    if has_tech(world, z, 5051) {
        let mut damage = 0;
        let mut combat_veh = 0;
        for &ty in BUILDING {
            for b in world.PlayerBuildingEnum(z.player, ty) {
                let a2 = world.GetCurAction(b);
                if a2 != moObjWait && a2 != moDevelop && world.GetDamage(b) > 0 { damage += 1; }
            }
        }
        {
            for v in world.PlayerVehicleEnum(z.player) {
                if world.IsLive(v) && fighters(world, v) && world.GetType(v) != mapScorpion {
                    combat_veh += 1;
                    let hp = world.GetHitPoints(world.GetType(v), z.player);
                    if hp > 0 && world.GetDamage(v) * 100 / hp > 50 { damage += 1; }
                }
            }
        }
        let rep = l.veh[ix(mapRepairVehicle)] + l.veh[ix(mapSpider)];
        // Diese Wahl gilt der Fahrzeugfabrik -- Spinnen baut nur die Arachnid-Fabrik (Spielregel; die Engine prueft es nicht
        // und baut sie sonst in der Fahrzeugfabrik). Plymouth repariert dann ueber ConVec und Garage.
        let rt_ok = repair_typ(world, z) != mapSpider;
        if rt_ok && rep == 0 && (damage > 0 || z.enemy_notified != 0 || z.threat > 0) {
            let rt = repair_typ(world, z);
            veh_check(world, z, l, &mut best, rt, 50, "Reparaturfahrzeug: Feind bekannt oder etwas beschaedigt");
        } else if rt_ok && rep > 0 && rep < 1 + combat_veh / 15 {
            let rt = repair_typ(world, z);
            veh_check(world, z, l, &mut best, rt, 30, "weiteres Reparaturfahrzeug: je 15 Kampffahrzeuge eins");
        }
    }
    *why = best.why;
    best.typ
}

/// C++: int fahrzeugBedarf(const Zustand& z, const Lage& l, const char** warum)  (op2_ki.hpp:3807)
pub fn vehicle_demand(world: &mut dyn World, z: &State, l: &Situation, why: &mut Cow<'static, str>) -> i32 {
    // Dringlichkeit des wichtigsten Fahrzeugs (fuer die Wirtschafts-Dringlichkeit, wenn die Fabrik fehlt)
    let mut w: Cow<'static, str> = Cow::Borrowed("");
    let typ = vehicle_choice(world, z, l, &mut w);
    *why = w;
    if typ == mapNone { return 0; }
    if typ == mapConVec && l.veh[ix(mapConVec)] == 0 { return 100; }
    if typ == mapCargoTruck || typ == mapRoboMiner { 60 } else if is_combat_veh(world, typ) { z.threat } else { 40 }
}

/// C++: void weitereFabriken(Zustand& z, const Lage& l)  (op2_ki.hpp:3820)
// Weitere Fahrzeugfabriken bauen nur Kampffahrzeuge: ohne Kampfbedarf stilllegen, mit Bedarf wieder einschalten.
pub fn further_factories(world: &mut dyn World, z: &mut State, l: &Situation) {
    for j in 1..l.vf_count as usize {
        let v: Id = l.vfs[j];
        if !world.IsLive(v) || world.GetCurAction(v) != moDone { continue; }
        let mut still: i32 = -1;
        for i in 0..MAX_VF { if z.factory_still_w[i] == v { still = i as i32; } }
        if still < 0 && !super::super::registration::combat_demand(z) && !standard_people(world, l) && !world.IsBusy(v) && world.HasWorkers(v) {
            for i in 0..MAX_VF {
                let old: Id = z.factory_still_w[i];
                if z.factory_still_w[i] != 0 && world.IsLive(old) && world.GetType(old) == mapVehicleFactory { continue; }
                world.DoIdle(v);
                z.factory_still_w[i] = v;
                let vl = world.Location(v);
                let (vx, vy) = exy(world, z, vl);
                notify(world, z, "arbeit", mapVehicleFactory, vx, vy, "weitere Fahrzeugfabrik stillgelegt -- Kampfgruppen voll");
                break;
            }
        } else if still >= 0 && super::super::registration::combat_demand(z) {
            if !world.IsBusy(v) { z.factory_still_w[still as usize] = 0; continue; }   // laeuft schon wieder
            if l.wrk_free < world.GetWorkersRequired(mapVehicleFactory, z.player) { continue; }   // Arbeiter fehlen
            world.DoUnIdle(v);
            z.factory_still_w[still as usize] = 0;
            let vl = world.Location(v);
            let (vx, vy) = exy(world, z, vl);
            notify(world, z, "arbeit", mapVehicleFactory, vx, vy, "weitere Fahrzeugfabrik eingeschaltet -- Kampfgruppen brauchen Fahrzeuge");
        }
    }
}

/// C++: void fahrzeuge(Zustand& z, const Lage& l)  (op2_ki.hpp:3846)
pub fn vehicles(world: &mut dyn World, z: &mut State, l: &Situation) {
    if l.vf == 0 { return; }
    // Die erste Fabrik der Liste, als "weitere" stillgelegt (die Reihenfolge der Fabriken hat sich geaendert -- Nutzer-Partie
    // cm03: die Fabrik der zweiten Basis stand kurz vorn, die Hauptfabrik wurde als weitere stillgelegt und nie mehr geweckt,
    // denn weitereFabriken weckt nur ab der zweiten und fahrzeuge nur fabrikStill): an fabrikStill uebergeben
    let own = &l.vfs[..l.vf_count.max(0) as usize];
    if z.factory_still != 0 && !own.contains(&z.factory_still) { z.factory_still = 0; }   // gehoert nicht mehr dazu (zweite Basis, zerstoert)
    for i in 0..MAX_VF {
        if z.factory_still_w[i] != 0 && z.factory_still_w[i] == l.vfs[0] {
            z.factory_still_w[i] = 0;
            if z.factory_still == 0 { z.factory_still = l.vfs[0]; }
        }
    }
    further_factories(world, z, l);
    let vf: Id = factory_choice(world, z, l);
    let t = world.Tick();
    let vl = world.Location(vf);
    let (vx, vy) = exy(world, z, vl);
    if z.veh_typ != 0 {
        if t - z.veh_since > 100 && t - z.veh_since < 100 + CYCLE + 1 && world.GetCurAction(vf) == moDone && !world.IsBusy(vf) {
            let txt = format!("Fahrzeugfabrik nimmt den Auftrag nicht an (Strom {}, Arbeiter {}) -- in 500 Ticks erneut",
                              world.HasPower(vf) as i32, world.HasWorkers(vf) as i32);
            notify(world, z, "warte", z.veh_typ, vx, vy, &txt);
            z.veh_typ = 0; z.veh_pause_until = t + 500;
            return;
        }
        if world.GetCurAction(vf) == moDevelop || world.IsBusy(vf) {
            if t - z.veh_since > PATIENCE_KIT { notify(world, z, "fehler", z.veh_typ, vx, vy, "Fahrzeug dauert zu lange"); z.veh_typ = 0; }
            return;
        }
        z.veh_typ = 0;
    }
    let mut why: Cow<'static, str> = Cow::Borrowed("");
    let mut typ = vehicle_choice(world, z, l, &mut why);
    // Kampffahrzeuge baut die Fabrikgruppe fuer Wache und Sammelgruppe -- hier nur die Wirtschaftsfahrzeuge.
    if is_combat_veh(world, typ) { typ = mapNone; }
    // Missionsmodus: die zweite Basis wartet auf ConVecs (zweitbasis::kitLaden bestellt sie selbst) -- Fabrik nicht stilllegen
    // Drehbuch: die Phase verlangt noch Fahrzeuge (befehl::schritt gibt sie in Auftrag) -- Fabrik wach halten
    let fw = super::super::registration::factory_wishes(world, z);
    let (sb_waits, ordered) = (fw.second_base, fw.order);
    // Keine neuen Fahrzeuge noetig: Fabrik stilllegen (gibt 3 Arbeiter frei), bei Bedarf wieder einschalten.
    if z.factory_still == vf {
        if typ == mapNone && !super::super::registration::combat_demand(z) && !sb_waits && !ordered { return; }
        if typ == mapNone && sb_waits { typ = mapConVec; why = "ConVecs fuer die zweite Basis".into(); }   // nur zum Wecken
        if typ == mapNone && ordered && !super::super::registration::combat_demand(z) { typ = mapLynx; why = "Drehbuch: befohlene Fahrzeuge".into(); }   // nur zum Wecken
        if typ == mapNone { typ = mapLynx; why = "Kampfgruppen brauchen Fahrzeuge (Fabrikgruppe)".into(); }   // nur zum Wecken
        if !world.IsBusy(vf) { z.factory_still = 0; return; }           // laeuft wieder -- naechster Schritt produziert
        let needs = world.GetWorkersRequired(mapVehicleFactory, z.player);
        if l.wrk_free < needs {
            // DoUnIdle wirkt nur mit genug freien Arbeitern -> Wunsch an die Rangliste
            let r = rank(world, z, l, mapVehicleFactory) + (if rare_active(world, z) { 10 } else { 0 });
            super::super::registration::workers_request(world, z, needs, r);
            if rare(world, z, 25, 2000) {
                let txt = format!("Fahrzeugfabrik gebraucht ({}), aber nur {} von {} Arbeitern frei", why, l.wrk_free, needs);
                notify(world, z, "warte", mapVehicleFactory, vx, vy, &txt);
            }
            return;
        }
        world.DoUnIdle(vf);
        super::super::registration::workers_wish_done(z);
        let txt = format!("Fahrzeugfabrik wird eingeschaltet: {}", why);
        notify(world, z, "arbeit", mapVehicleFactory, vx, vy, &txt);
        return;
    }
    // Fahrzeugfabrik-Pool (op2-ki#9 Stufe 2, Plan 01.12.): jede Bestellung hat eine Zielbasis -- die wuenschende Basis bei
    // einem offenen Wunsch dieses Typs, sonst die Startbasis; es baut die laufende Fabrik mit der kuerzesten Lieferzeit
    // (Warteschlange + Fahrweg) dorthin
    let vf = if typ != mapNone {
        let (target_x, target_y) = match super::super::registration::vehicle_wish_target(world, z) { Some((wt, x, y)) if wt == typ => (x, y), _ => (z.bx, z.by) };
        super::super::registration::factory_for(world, z, typ, target_x, target_y).map(|(v, _)| v).unwrap_or(vf)
    } else { vf };
    let vl = world.Location(vf);
    let (vx, vy) = exy(world, z, vl);
    economy_priority(world, z, vf, typ, &why, t);
    if world.IsBusy(vf) || t < z.veh_pause_until { return; }
    if typ == mapNone {
        if super::super::registration::combat_demand(z) || sb_waits || ordered { return; }              // Fabrikgruppe soll Kampffahrzeuge bauen / zweite Basis
        // Nutzer 2026-11-20: nicht stilllegen, solange die mobile Armee unter ihrem Soll liegt -- auch bevor ein
        // Kampffahrzeug erforscht ist: stillgelegt gab sie ihre Arbeiter ab und bekam sie lange nicht zurueck
        if !standard_people(world, l) && world.GetCurAction(vf) == moDone && world.HasWorkers(vf) && z.own_mobile >= mobile_target_count(world, z, true) {
            world.DoIdle(vf);
            z.factory_still = vf;
            notify(world, z, "arbeit", mapVehicleFactory, vx, vy, "Fahrzeugfabrik stillgelegt -- keine neuen Fahrzeuge noetig");
        }
        return;
    }
    let weapon = if is_combat_veh(world, typ) {
        let s = l.rare - world.GetRareOreCost(typ, z.player);
        weapon_choice(world, z, typ, s)
    } else { mapNone };
    let mut cost = world.GetOreCost(typ, z.player);
    let mut cost_rare = world.GetRareOreCost(typ, z.player);
    if weapon != mapNone { cost += world.GetOreCost(weapon, z.player); cost_rare += world.GetRareOreCost(weapon, z.player); }
    let ore_free = l.ore;
    if cost > ore_free || cost_rare > l.rare {
        if rare(world, z, 2, 1500) {
            let n = name(world, typ);
            let txt = format!("Erz {}/{}, Seltenerz {}/{} fuer {}", ore_free, cost, l.rare, cost_rare, n);
            notify(world, z, "warte", typ, vx, vy, &txt);
        }
        return;
    }
    // Fabrik ohne Strom oder Arbeiter nimmt keinen Auftrag an: nicht jeden Takt neu bestellen (op2-ki#15 Nebenbefund, mp4_08
    // Seed 1, P2 ab Tick ~100000: "Robo-Miner fuer die Mine der Zweitbasis" alle 20 Ticks), sondern in 500 Ticks erneut
    if !world.HasPower(vf) || !world.HasWorkers(vf) {
        if rare(world, z, 29, 2000) {
            let nm = name(world, typ);
            let txt = format!("Fahrzeugfabrik ohne {} -- {} wartet ({})", if world.HasPower(vf) { "Arbeiter" } else { "Strom" }, nm, why);
            notify(world, z, "warte", typ, vx, vy, &txt);
        }
        z.veh_pause_until = t + 500;
        return;
    }
    world.DoProduce(vf, typ, weapon);
    data::vehicle(world, z, l, typ, weapon, "ki");   // Datensammler, nur beobachten
    super::super::registration::vehicle_wish_fulfilled(z, typ);
    z.veh_vf = vf;
    if !is_combat_veh(world, typ) { z.econ_priority = 0; }
    z.veh_typ = typ; z.veh_since = t;
    if is_combat_veh(world, typ) { super::super::registration::combat_veh_seen(z, t); }
    if weapon != mapNone {
        let nt = name(world, typ);
        let weapon_name = name(world, weapon);
        let sw = sdk_value_t(world, typ, weapon);
        let txt = format!("{} mit {} (SDK-Wert {}): {}", nt, weapon_name, sw, why);
        notify(world, z, "fahrzeug", typ, vx, vy, &txt);
    } else {
        let txt = format!("{}", why);
        notify(world, z, "fahrzeug", typ, vx, vy, &txt);
    }
}

/// C++: bool sicherNehmen(const Zustand& z, ScGroup& g, Unit u)  (op2_ki.hpp:3935)
// Eine Gruppe fasst hoechstens 32 Einheiten; TakeUnit in eine volle Gruppe loescht den Ueberschuss aus dem Spiel.
pub fn safe_take(world: &mut dyn World, z: &State, g: Group, u: Id) -> bool {
    if world.TotalUnitCount(g) >= GROUP_MAX { return false; }
    world.TakeUnit(g, u);
    true
}

// FEHLT: ScGroup::TakeAllUnits(quelle) gibt es in welt.rs nicht. Ueberbrueckt: jede Einheit der Quelle aus ihr nehmen
// und ins Ziel geben (Reihenfolge des GroupEnumerator).
pub(super) fn take_all_units(world: &mut dyn World, target: Group, source: Group) {
    for u in world.GroupEnumerator(source) {
        world.RemoveUnit(source, u);
        world.TakeUnit(target, u);
    }
}

/// C++: int sicherAlle(const Zustand& z, ScGroup& ziel, ScGroup& quelle)  (op2_ki.hpp:3941)
// Alles aus quelle, soweit Platz ist; der Rest bleibt in quelle. Liefert, wie viele dort bleiben.
pub fn safe_all(world: &mut dyn World, z: &State, target: Group, source: Group) -> i32 {
    if world.TotalUnitCount(target) + world.TotalUnitCount(source) <= GROUP_MAX { take_all_units(world, target, source); return 0; }
    let mut v: Vec<Id> = Vec::new();
    for u in world.GroupEnumerator(source) {
        if v.len() >= GROUP_MAX as usize { break; }
        if world.IsLive(u) { v.push(u); }
    }
    let n = v.len();
    let mut i = 0;
    while i < n && world.TotalUnitCount(target) < GROUP_MAX { world.RemoveUnit(source, v[i]); world.TakeUnit(target, v[i]); i += 1; }
    world.TotalUnitCount(source)
}

/// fabrikWirtschaft: die Fabrikgruppe baut laufend Kampffahrzeuge, die Wahl sagt, ein Wirtschaftsfahrzeug ist dringender
/// -> Kampf-Sollzahlen ruhen lassen (kampfFuehrung), bis die Fabrik frei ist und es baut; nach 4000 Ticks oder ohne
/// Bedarf wieder normal
pub(super) fn economy_priority(world: &mut dyn World, z: &mut State, vf: Id, typ: i32, why: &str, t: i32) {
    if typ == mapNone { z.econ_priority = 0; return; }
    if z.econ_priority != 0 && t - z.econ_priority > 4000 { z.econ_priority = 0; z.veh_pause_until = t + 4000; return; }   // nicht dauernd
    if z.econ_priority == 0 && world.IsBusy(vf) && t >= z.veh_pause_until {
        z.econ_priority = t;
        let vl = world.Location(vf); let (vx, vy) = exy(world, z, vl);
        let nm = name(world, typ);
        notify(world, z, "fahrzeug", typ, vx, vy, &format!("Fabrik nach dem laufenden Kampffahrzeug fuer {}: {} (Kampf-Sollzahlen ruhen)", nm, why));
    }
}

/// fabrikLaeuft: Fahrzeugfabrik fuer Wirtschaftsfahrzeuge -- die des laufenden Auftrags; sonst eine, die laeuft (Strom und
/// Arbeiter), lieber eine freie; sonst die stillgelegte (zum Wiedereinschalten); sonst die erste
pub(super) fn factory_choice(world: &mut dyn World, z: &State, l: &Situation) -> Id {
    if z.veh_typ != 0 && z.veh_vf != 0 && world.IsLive(z.veh_vf) { return z.veh_vf; }
    let all: Vec<Id> = (0..l.vf_count.max(0) as usize).map(|i| l.vfs[i]).filter(|&v| v != 0 && world.IsLive(v)).collect();
    let running = |world: &mut dyn World, v: Id| world.HasPower(v) && world.HasWorkers(v);
    if let Some(&v) = all.iter().find(|&&v| running(world, v) && !world.IsBusy(v)) { return v; }
    if let Some(&v) = all.iter().find(|&&v| running(world, v)) { return v; }
    if z.factory_still != 0 && all.contains(&z.factory_still) { return z.factory_still; }
    l.vf
}
