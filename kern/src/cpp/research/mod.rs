//! Forschung: Labore (Themenwahl), Techbaum-Vorhersage, Ausbildung, Garage und Reparatur, Raumfahrt, Selbstpruefung.
//! C++-KI op2_ki.hpp Zeilen 4990-6329, uebertragen nach Rust (siehe UEBERSETZUNG.md).
use super::*;

mod garage;
mod forecast;
mod check;
mod labs;
mod training;
mod spaceflight;
pub use garage::*;
pub use forecast::*;
pub use check::*;
pub use labs::*;
pub use training::*;
pub use spaceflight::*;
use std::cell::RefCell;

// ---------------------------------------------------------------- fremde Konstanten (Dubletten beim Zusammenfuegen entfernen)
const TECH_SPACEFLIGHT: i32 = 5405; // FREMD aus Zeile 521
const VALUE_WT: i32 = 4; // FREMD aus Zeile 981
const VALUE_LYNX: i32 = 5; // FREMD aus Zeile 982
const EMP_TECH: i32 = 12201; // FREMD aus Zeile 1037
// FREMD aus Zeile 577
const BUILDING: [i32; 38] = [
    mapCommandCenter, mapStructureFactory, mapVehicleFactory, mapTokamak, mapMHDGenerator, mapSolarPowerArray,
    mapCommonOreSmelter, mapRareOreSmelter, mapCommonOreMine, mapRareOreMine, mapCommonStorage, mapRareStorage,
    mapAgridome, mapResidence, mapReinforcedResidence, mapAdvancedResidence, mapBasicLab, mapStandardLab,
    mapAdvancedLab, mapMedicalCenter, mapNursery, mapUniversity, mapRecreationFacility, mapForum, mapDIRT,
    mapGarage, mapConsumerFactory, mapGuardPost, mapLightTower, mapGORF, mapRobotCommand, mapObservatory,
    mapMeteorDefense, mapTradeCenter, mapArachnidFactory, mapSpaceport, mapGeothermalPlant, mapMagmaWell,
];

// ---------------------------------------------------------------- Hilfen dieses Moduls

/// std::snprintf(buf, n, "%s", s): hoechstens n-1 Bytes (an einer Zeichengrenze).
fn short(s: String, n: usize) -> String {
    if n == 0 { return String::new(); }
    if s.len() <= n - 1 { return s; }
    let mut e = n - 1;
    while e > 0 && !s.is_char_boundary(e) { e -= 1; }
    s[..e].to_string()
}

/// FEHLT: TechInfo::GetTechName() -- welt.rs/TechInfo liefern keinen Technamen. Bis dahin: kein Name (C++ setzt dann "?").
fn tech_name(_world: &mut dyn World, _idx: i32) -> Option<&'static str> { None }

thread_local! {
    /// techIndex: static int ids[512], anzahl = -1 (Cache techID -> Tabellenindex; die Daten aendern sich nicht)
    static TECH_IDS: RefCell<(Vec<i32>, i32)> = RefCell::new((vec![0; 512], -1));
}

/// Zustandsbehaftete statics dieses Moduls zuruecksetzen. Der techIndex-Cache bleibt (Techtabelle ist fest),
/// artText in forschung() ist nur ein Puffer -- es gibt hier nichts zurueckzusetzen.
pub fn reset_research() {
    TECH_IDS.with(|c| *c.borrow_mut() = (vec![0; 512], -1));
    TECH_INFO.with(|c| c.borrow_mut().clear());
    TECH_NUM.with(|c| c.borrow_mut().clear());
    HAS_TECH.with(|c| *c.borrow_mut() = Default::default());
    MINE.with(|c| c.set((-1, -1, false)));
}
// techVerteuert: "steht eine Seltenerz-Mine" je (Tick, Spieler) gemerkt
thread_local! { static MINE: std::cell::Cell<(i32, i32, bool)> = const { std::cell::Cell::new((-1, -1, false)) }; }

// Beschleunigung (nur Rust, Entscheidungen unveraendert): der Techbaum steht waehrend der Partie fest -- GetTechInfo einmal je
// Index lesen; techID -> Index ueber eine Tabelle; "hat Spieler p Technik i" einmal je Tick und Spieler fragen.
thread_local! {
    static TECH_INFO: RefCell<Vec<TechInfo>> = const { RefCell::new(Vec::new()) };
    /// techID -> erster Tabellenindex (-1 = keiner), direkt ueber die ID
    static TECH_NUM: RefCell<Vec<i32>> = const { RefCell::new(Vec::new()) };
    /// je Spieler: (Tick, je ID 0 = noch nicht gefragt, 1 = nein, 2 = ja)
    static HAS_TECH: RefCell<[(i32, Vec<u8>); 8]> = RefCell::new(Default::default());
}
/// GetTechInfo aus dem Speicher.
pub fn tech_info(world: &mut dyn World, i: i32) -> TechInfo {
    if i < 0 { return world.GetTechInfo(i); }
    TECH_INFO.with(|c| {
        let mut c = c.borrow_mut();
        if c.is_empty() { let n = world.GetTechCount(); for k in 0..n { c.push(world.GetTechInfo(k)); } }
        c.get(i as usize).copied().unwrap_or_else(|| world.GetTechInfo(i))
    })
}
/// HasTechnology, je Tick einmal gefragt (Technik-Stand aendert sich nur im Spieltakt).
pub fn has_technology(world: &mut dyn World, p: i32, id: i32) -> bool {
    thread_local! { static OFF: bool = std::env::var("OP2KI_OHNE_CACHE").is_ok_and(|v| v == "1"); }
    if OFF.with(|a| *a) || !(0..8).contains(&p) || !(0..65536).contains(&id) { return world.HasTechnology(p, id); }
    let t = world.Tick();
    let old = HAS_TECH.with(|c| {
        let mut c = c.borrow_mut();
        let e = &mut c[p as usize];
        if e.0 != t { e.0 = t; e.1.iter_mut().for_each(|x| *x = 0); }
        e.1.get(id as usize).copied().unwrap_or(0)
    });
    if old != 0 { return old == 2; }
    let v = world.HasTechnology(p, id);
    HAS_TECH.with(|c| { let mut c = c.borrow_mut(); let e = &mut c[p as usize].1; if e.len() <= id as usize { e.resize(id as usize + 1, 0); } e[id as usize] = if v { 2 } else { 1 }; });
    v
}

// ---------------------------------------------------------------------------------------------------
// Forschung / research: freie Labore suchen sich ein Thema

/// C++: int laborTyp(int unitTyp)  (op2_ki.hpp:5161)
pub fn lab_typ(world: &mut dyn World, unit_typ: i32) -> i32 {
    if unit_typ == mapBasicLab { ltBasic } else if unit_typ == mapStandardLab { ltStandard } else if unit_typ == mapAdvancedLab { ltAdvanced } else { 0 }
}

/// C++: bool techVerteuert(const Zustand& z, int id)  (op2_ki.hpp:5170)
// Technik, die Einheiten ploetzlich Seltenerz kosten laesst (z.B. 5317), erst forschen, wenn eine Seltenerz-Mine steht.
pub fn tech_more_expensive(world: &mut dyn World, z: &State, id: i32) -> bool {
    // (Rust: "steht eine Seltenerz-Mine" einmal je Tick und Spieler -- die Vorhersage fragt das je Technik und Voraussetzung)
    let t = world.Tick();
    let (mt, ms, mv) = MINE.with(|c| c.get());
    let mine = if mt == t && ms == z.player { mv } else {
        let mut present = false;
        for m in world.PlayerBuildingEnum(z.player, mapRareOreMine) { if world.IsLive(m) { present = true; break; } }
        MINE.with(|c| c.set((t, z.player, present)));
        present
    };
    if mine { return false; }
    let t = match tb::tech(id) { Some(t) => t, None => return false };
    for i in 0..t.n_effects {
        let w = &tb::EFFECT[(t.w0 + i) as usize];
        if w.own != tb::E_RARE_REQUIRED || w.value <= 0 || w.typ <= 0 || w.typ >= 128 { continue; }
        if world.GetRareOreCost(w.typ, z.player) == 0 { return true; }
    }
    false
}

/// C++: bool wegVerteuert(const Zustand& z, int id, int tiefe = 0)  (op2_ki.hpp:5183)
// ... auch, wenn eine noch fehlende Voraussetzung so eine Technik ist (rekursiv).
pub fn path_more_expensive(world: &mut dyn World, z: &State, id: i32, depth: i32) -> bool {
    if depth > 12 || has_tech_id(world, z, id) { return false; }
    if tech_more_expensive(world, z, id) { return true; }
    let ti = tech_index(world, id);
    if ti < 0 { return false; }
    let info = tech_info(world, ti);
    for r in 0..info.required.len() {
        let rid = tech_info(world, info.required[r]).id;
        if path_more_expensive(world, z, rid, depth + 1) { return true; }
    }
    false
}

/// C++: int themaWaehlen(const Zustand& z, int lab, char* name, int n)  (op2_ki.hpp:5194)
pub fn topic_choose(world: &mut dyn World, z: &State, lab: i32, name: &mut String, n: i32) -> i32 {
    const priority: [i32; 11] = [tcFood, tcMetals, tcPower, tcPopulation, tcMorale, tcBasic, tcVehicles, tcDefense, tcDisaster, tcWeapons, tcSpace];
    let count = world.GetTechCount();
    let mut best_idx = -1;
    let mut best_rank = 99;
    let mut best_cost = 1 << 30;
    for i in 0..count {
        let ti = tech_info(world, i);
        if !ti.valid { continue; }
        if world.GetPlayerHasTech(i, z.player) { continue; }
        if ti.lab != lab { continue; }
        if tech_more_expensive(world, z, ti.id) { continue; } // wartet auf die Seltenerz-Mine (Lueckenfueller nahm 5317)
        { let id = ti.id; let free = crate::cpp::mode::behavior_of(z).colony_expansion && (id == 3306 || id == 3406);   // Missionsmodus: Freizeit erlaubt (Nutzer 2026-11-22)
          if !free && (id == 3301 || id == 3302 || id == 3306 || id == 3406) { continue; } } // Moraltest: kostet Moral
        let cost = if world.IsEden(z.player) { ti.eden_cost } else { ti.plymouth_cost };
        if cost <= 0 { continue; } // 0 = frei, -1 = nicht erforschbar
        let mut prerequisites = true;
        let mut r = 0;
        while r < ti.required.len() && prerequisites {
            let ri = ti.required[r];
            let req = tech_info(world, ri);
            if !req.valid || !world.GetPlayerHasTech(ri, z.player) { prerequisites = false; }
            r += 1;
        }
        if !prerequisites { continue; }
        let mut rank = 50;
        for k in 0..priority.len() { if priority[k] == ti.category { rank = k as i32; break; } }
        if rank < best_rank || (rank == best_rank && cost < best_cost) { best_idx = i; best_rank = rank; best_cost = cost; }
    }
    if best_idx >= 0 {
        let nm = tech_name(world, best_idx);
        *name = short(nm.unwrap_or("?").to_string(), n as usize);
    }
    best_idx
}

/// C++: bool hatIdx(const Zustand& z, int idx)  (op2_ki.hpp:5224)
pub fn has_idx(world: &mut dyn World, z: &State, idx: i32) -> bool {
    let ti = tech_info(world, idx);
    ti.valid && world.GetPlayerHasTech(idx, z.player)
}

/// C++: int techIndex(int techID)  (op2_ki.hpp:5229)
pub fn tech_index(world: &mut dyn World, tech_id: i32) -> i32 {
    // Zuordnung techID -> Tabellenindex einmal aufbauen (die Vorhersage fragt sehr oft)
    TECH_IDS.with(|c| {
        let mut c = c.borrow_mut();
        if c.1 < 0 {
            let mut count = world.GetTechCount();
            if count > 512 { count = 512; }
            TECH_NUM.with(|m| m.borrow_mut().clear());
            for i in 0..count {
                let ti = tech_info(world, i);
                c.0[i as usize] = if ti.valid { ti.id } else { -1 };
                // erster Index je ID, wie die lineare Suche
                if ti.valid && (0..65536).contains(&ti.id) {
                    TECH_NUM.with(|m| { let mut m = m.borrow_mut(); if m.len() <= ti.id as usize { m.resize(ti.id as usize + 1, -1); } if m[ti.id as usize] < 0 { m[ti.id as usize] = i; } });
                }
            }
            c.1 = count;
        }
        if tech_id < 0 { return -1; }
        TECH_NUM.with(|m| m.borrow().get(tech_id as usize).copied().unwrap_or(-1))
    })
}

/// C++: int zielThema(const Zustand& z, int zielTech, int lab, const int* belegt, int nb, char* name, int n)  (op2_ki.hpp:5244)
// Naechstes erforschbares Thema auf dem Weg zu `zielTech` fuer diesen Labortyp. Billigstes zuerst. -1 = keins.
pub fn target_topic(world: &mut dyn World, z: &State, target_tech: i32, lab: i32, occupied: &[i32], nb: i32, name: &mut String, n: i32) -> i32 {
    let start = tech_index(world, target_tech);
    if start < 0 || has_idx(world, z, start) { return -1; }
    let mut stack = [0i32; 64];
    let mut seen = [0i32; 64];
    let mut ns = 0usize;
    let mut ng = 0usize;
    stack[ns] = start; ns += 1;
    let mut best = -1;
    let mut best_cost = 1 << 30;
    while ns != 0 {
        ns -= 1;
        let i = stack[ns];
        let mut already = false;
        for k in 0..ng { if seen[k] == i { already = true; break; } }
        if already { continue; }
        if ng < 64 { seen[ng] = i; ng += 1; }
        if has_idx(world, z, i) { continue; }
        let ti = tech_info(world, i);
        if !ti.valid { continue; }
        let mut all = true;
        for r in 0..ti.required.len() {
            let req = ti.required[r];
            if !has_idx(world, z, req) { all = false; if ns < 64 { stack[ns] = req; ns += 1; } }
        }
        if !all { continue; }
        let cost = if world.IsEden(z.player) { ti.eden_cost } else { ti.plymouth_cost };
        if cost <= 0 { continue; } // frei: kommt mit den Voraussetzungen
        if tech_more_expensive(world, z, ti.id) { continue; } // wartet auf die Seltenerz-Mine
        // GORF-Forschung raus (Spieler)
        { let id = ti.id; let free = crate::cpp::mode::behavior_of(z).colony_expansion && (id == 3306 || id == 3406);   // Missionsmodus: Freizeit erlaubt (Nutzer 2026-11-22)
          if !free && (id == 3301 || id == 3302 || id == 3306 || id == 3406) { continue; } } // Moraltest: kostet Moral
        if ti.lab != lab { continue; }
        let mut running = false;
        for k in 0..nb as usize { if occupied[k] == ti.id || occupied[k] == i { running = true; } }
        if running { continue; }
        if cost < best_cost { best = i; best_cost = cost; }
    }
    if best >= 0 {
        let nm = tech_name(world, best);
        *name = short(nm.unwrap_or("?").to_string(), n as usize);
    }
    best
}

/// C++: int themaGruppe(int techID)  (op2_ki.hpp:5286)
// Vorrang eines Forschungsthemas: 2 Ziel, 1 Kolonie, 0 Lueckenfueller/sonstiges
pub fn topic_group(world: &mut dyn World, tech_id: i32) -> i32 {
    match tech_id {
        3305 | 3401 | 3402 | 3405 | 5110 | 5405 | 3502 | 5104 => 2,
        3407 | 3851 | 5051 => 2, // Militaer (Laser/Wachturm, Lynx)
        3304 | 3303 | 3406 | 5307 | 3403 => 1,
        _ => 0,
    }
}

// ---------------------------------------------------------------------------------------------------
// Techbaum-Vorhersage / tech tree prediction (Nutzen pro Forschungskosten einschliesslich fehlender Voraussetzungen)

/// C++: int eigeneKosten(const Zustand& z, const tb::Tech& t)  (op2_ki.hpp:5316)
// Forschungskosten und Labortyp kommen aus dem Techbaum der Welt (GetTechInfo: die Datei, die das Spiel geladen hat, auch
// gemoddet -- Bufke, GitHub #4); tb.rs liefert nur noch, was die Welt nicht kennt (Bereich, Wirkungen, freigeschaltete
// Einheiten) und den Rueckfall fuer Nummern, die die Welt nicht hat.
pub fn own_cost(world: &mut dyn World, z: &State, t: &tb::Tech) -> i32 {
    match world_cost(world, z, t.id) { Some(k) => k, None => if world.IsEden(z.player) { t.eden } else { t.ply } }
}

/// Forschungskosten der eigenen Kolonie laut Welt (0 = frei, -1 = fuer diese Kolonie nicht erforschbar); None = die Welt
/// kennt die Nummer nicht.
pub fn world_cost(world: &mut dyn World, z: &State, id: i32) -> Option<i32> {
    let i = tech_index(world, id);
    if i < 0 { return None; }
    let ti = tech_info(world, i);
    if !ti.valid { return None; }
    Some(if world.IsEden(z.player) { ti.eden_cost } else { ti.plymouth_cost })
}

/// Labortyp einer Technik (1 Basic, 2 Standard, 3 Advanced, 0 keiner) laut Welt, sonst aus tb.rs.
pub fn tech_lab(world: &mut dyn World, id: i32) -> i32 {
    let i = tech_index(world, id);
    let l = if i >= 0 { tech_info(world, i).lab } else { 0 };
    if l > 0 { l } else { tb::tech(id).map(|t| t.lab).unwrap_or(0) }
}

/// C++: bool hatTechId(const Zustand& z, int id)  (op2_ki.hpp:5321)
// Nummer 0 ist der Platzhalter "keine Voraussetzung": zaehlt als vorhanden.
pub fn has_tech_id(world: &mut dyn World, z: &State, id: i32) -> bool {
    id == 0 || has_tech(world, z, id)
}

/// C++: int wegKosten(const Zustand& z, int id)  (op2_ki.hpp:5324)
// Kosten aller noch fehlenden Techniken bis einschliesslich `id`; -1 = fuer diese Kolonie nicht erreichbar.
pub fn path_cost(world: &mut dyn World, z: &State, id: i32) -> i32 {
    let mut stack = [0i32; 64];
    let mut seen = [0i32; 96];
    let mut ns = 0usize;
    let mut ng = 0usize;
    let mut sum = 0;
    stack[ns] = id; ns += 1;
    while ns != 0 {
        ns -= 1;
        let t = stack[ns];
        let mut already = false;
        for k in 0..ng { if seen[k] == t { already = true; break; } }
        if already || has_tech_id(world, z, t) { continue; }
        if ng < 96 { seen[ng] = t; ng += 1; }
        let k = match world_cost(world, z, t) { Some(k) => k, None => match tb::tech(t) { Some(tt) => own_cost(world, z, tt), None => return -1 } };
        if k < 0 { return -1; }
        sum += k;
        let idx = tech_index(world, t);
        if idx < 0 { return -1; }
        let ti = tech_info(world, idx);
        for r in 0..ti.required.len() {
            let rq = tech_info(world, ti.required[r]);
            if ns < 64 { stack[ns] = rq.id; ns += 1; }
        }
    }
    sum
}

/// Neues Modell: nimmt das Labor einen Auftrag an? Die Engine verlangt Arbeiter und Schaden unter 3/4 der Trefferpunkte
/// (IsEnabled 0x483710) -- ein Gebaeude im Aufbau oder ohne Roehre steht so lange still.
/// Im Aufbau (Aktion ObjWait/Develop) nimmt es nichts an, und ein DoStop bricht den Aufbau ab: das Gebaeude steht dann mit
/// dem erreichten Rest-HP als "fertig" da, der ConVec haengt im Baubefehl (Sim on6_03 s1: Grosslabor 80 HP, Reparatur danach).
pub fn lab_ready(world: &mut dyn World, z: &State, lab: Id, typ: i32) -> bool {
    let act = world.GetCurAction(lab);
    act != moObjWait && act != moDevelop && act != moOperationalWait && !in_buildup(world, z, lab, typ)
        && world.HasPower(lab) && world.HasWorkers(lab) && world.GetDamage(lab) * 4 < world.GetHitPoints(typ, z.player) * 3
}

/// Moral-Summe und -Teiler nach der Engine (MoraleManager::UpdatePlayerMorale 0x44E660; op2-sim colony.rs morale_target),
/// aus dem Lagebild geschaetzt. Werte aus morale.txt des Spiels (CROWDED_*, FOOD_*, DIS_BLD_*, *_UT_*, NURSERY_ON,
/// UNIV_ON, DIRT_*, UNOC_*, DIS_*_ON je 2). Moral = Ereignis + 100 x Summe / Teiler, mal Schwierigkeit.
pub fn morale_sum_divider(world: &mut dyn World, z: &State, l: &Situation) -> (i32, i32) {
    let sp = z.player;
    let mov = l.people.max(1);
    let mut s = 0;
    // Ueberbelegung
    if l.living_space > 0 {
        let c = mov * 100 / l.living_space;
        s += if c <= 100 { 2 } else { 0 };
        if c > 100 { s -= 1; } if c > 133 { s -= 1; } if c > 166 { s -= 2; } if c > 200 { s -= 2; }
    }
    // Nahrung: Ueberschuss +2, Mangel mit grossem Vorrat +1, Mangel -2
    s += if l.food_net > 0 { 2 } else if mov * 15 <= l.food { 1 } else { -2 };
    // Abgeschaltete Gebaeude (nicht stillgelegt, ohne Strom/Personal): keines +2, sonst -1
    let mut off = 0;
    for &typ in BUILDING.iter() {
        if typ == mapCommandCenter { continue; }
        let (a, w, st) = (world.GetWorkersRequired(typ, sp), world.GetScientistsRequired(typ, sp), world.GetPowerRequired(typ, sp));
        for u in world.PlayerBuildingEnum(sp, typ) {
            if !world.IsLive(u) || world.GetCurAction(u) != moDone || world.IsBusy(u) { continue; }
            if (st > 0 && !world.HasPower(u)) || (a > 0 && !world.HasWorkers(u)) || (w > 0 && !world.HasScientists(u)) { off += 1; }
        }
    }
    s += if off == 0 { 2 } else { -1 };
    // Auslastung Freizeit(+Forum) und Medizin: <=100 % drei Stufen, <=150 zwei, sonst eine
    let ut = |cap: i32| -> i32 { if cap <= 0 { 0 } else { let v = mov * 100 / cap; if v <= 100 { 3 } else if v <= 150 { 2 } else { 1 } } };
    s += ut(l.leisure_cap + l.forum_cap) + ut(l.med_cap);
    if l.bld[mapNursery as usize] > 0 { s += 2; }
    if l.bld[mapUniversity as usize] > 0 { s += 2; }
    if l.gorf_running > 0 { s += 2; }
    // DIRT: Abdeckung als Naeherung des Schutzwerts (Stufen 1, 625, 1250, 1775 von 2500)
    if l.dirt_coverage > 0 {
        let protection = 2500 * l.dirt_coverage.min(100) / 100;
        for lim in [1, 625, 1250, 1775] { if protection >= lim { s += 1; } }
    }
    // Arbeitslose Erwachsene
    let exp = (mov - world.Kids(sp)).max(1);
    let free = (l.wrk_free + l.sci_free).max(0) * 100 / exp;
    if free >= 10 { s -= 1; } if free >= 30 { s -= 2; } if free >= 50 { s -= 3; }
    // Teiler: Grund 6, erforschte Kolonie-Techs, Warntechs (je +2 auf Summe und Teiler)
    let mut t = 6;
    let tech = |world: &mut dyn World, typ: i32| -> bool { let id = tech_for(world, typ); id > 0 && has_tech(world, z, id) };
    if tech(world, mapMedicalCenter) { t += 4; }
    if tech(world, mapNursery) { t += 2; }
    if tech(world, mapUniversity) { t += 2; }
    if tech(world, mapGORF) { t += 2; }
    if tech(world, mapRecreationFacility) { t += 4; }
    if tech(world, mapDIRT) { t += 4; }
    for id in WARN_TECHS { if has_tech_id(world, z, id) { s += 2; t += 2; } }
    (s, t.max(1))
}

/// Katastrophen-Warntechs (weapons.txt, Research Topic der Katastrophen-Zeilen): Erdbeben, Ausbruch, Blitz, Wirbelsturm, Meteor.
pub const WARN_TECHS: [i32; 5] = [3201, 3202, 5302, 5303, 8317];

/// Nutzen einer Moralaenderung in "Bewohnern" (Waehrung von kolonieNutzen): Bewohner x PAR moralWert x Stufen-Gewinn.
/// Stufen nach morale.txt (M_PTS_TOT: 25, 45, 70, 90), dazwischen linear -- jede Stufe aendert Fabrik-Bauzeit (10 %),
/// Forschung (8) und Geburtenrate.
pub fn morale_benefit(z: &State, l: &Situation, before: f64, after: f64) -> f64 {
    fn stage(m: f64) -> f64 {
        const P: [(f64, f64); 5] = [(0.0, 0.0), (25.0, 1.0), (45.0, 2.0), (70.0, 3.0), (90.0, 4.0)];
        if m >= 90.0 { return 4.0; }
        for k in 1..5 { if m < P[k].0 { let (a, b) = (P[k - 1], P[k]); return a.1 + (m - a.0) / (b.0 - a.0); } }
        4.0
    }
    l.people.max(1) as f64 * par(z.player).morale_value * (stage(after) - stage(before))
}
