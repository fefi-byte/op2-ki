//! Kampfwerte und Waffen: kampfWert, Waffen-/Fahrgestellwahl, EMP-Rakete, Kraft je Erz, Seltenerz-Vorteil.
use super::*;
use super::super::*;

// Was als Naechstes gebaut wird: Notfaelle, Bau-Kuchen (Kolonie / Ziel / Wirtschaft), Lueckenfueller.
pub const B_COLONY: i32 = 0;
pub const B_TARGET: i32 = 1;
pub const B_ECONOMY: i32 = 2;
pub const B_DEFENSE: i32 = 3;
pub const B_COUNT: i32 = 4;
pub const AREA: [&str; B_COUNT as usize] = ["Kolonie", "Ziel", "Wirtschaft", "Verteidigung"];

// Kampf: Lagebild der Gegner (Kartenscan), Bedrohung, Soll-Staerke.
pub const SCAN_CYCLE: i32 = 200;
/// Ende der Wertung: PAR wertungTick (> 0, Nutzer 2026-11-18: lange Partien bis 1 Mio Ticks), sonst WERTUNG_TICK
pub fn score_tick(sp: i32) -> i32 { let w = par(sp).score_tick; if w > 0.0 { w as i32 } else { SCORE_TICK } }
pub const SCORE_TICK: i32 = 200000;   // Spieler 2026-11-05: lange Spiele, damit Raumhafen/EMP-Raketen zaehlen (vorher 80000)
pub const VALUE_WT: i32 = 4;     // Kampfwert eines Laser-Wachturms nach SDK (fuer Geplantes)
pub const VALUE_LYNX: i32 = 5;   // Laser-Lynx nach SDK
pub const MAX_WT: i32 = 8;
pub const OUTER_R: i32 = 12;   // Minen weiter weg von der Basismitte sind Aussenposten
pub const INTERCEPT_R: i32 = 90;   // so weit fahren Lynx einer anrueckenden Welle entgegen

// Kampfmodell aus der Arena: Gegenwert g = Waffenfaktor x Fahrgestellfaktor x Wurzel(HP x Schaden je Tick).
// static int g_kraftSpieler = 1 -> globale.rs
/// Faktoren des Arena-8-Modells (auswertung/kampf_fit.py, 14076 Kaempfe Stufe 9/12, Test 74,5 % statt 66,2 %). Waffen ohne
/// Messung (Railgun, Energiekanone): alter Faktor im Verhaeltnis Laser neu/alt.
pub fn weapons_factor_new(w: i32) -> f64 {
    match w {
        mapAcidCloud => 3.57, mapESG => 1.65, mapLaser => 0.49, mapMicrowave => 0.52, mapRPG => 0.66, mapThorsHammer => 0.85,
        mapRailGun => 0.62, mapEnergyCannon => 0.50, mapEMP => 1.20, _ => 0.49,
    }
}
/// Gestellfaktor des Arena-8-Modells (Skorpion und Wachturm ohne Messung: alter Faktor im Verhaeltnis Lynx neu/alt).
pub fn chassis_factor_new(f: i32) -> f64 {
    if f == mapLynx { 0.96 } else if f == mapPanther { 0.85 } else if f == mapTiger { 1.23 } else if f == mapScorpion { 0.62 } else { 0.90 }
}
/// Verstaerkung der Hauptgruppe durch einen EMP-Anteil q: Staerke x (1 + a x q) (Arena 8; ungemessene Waffen: Mittel 0,15).
pub fn emp_reinforcement(w: i32) -> f64 {
    match w {
        mapLaser => 0.37, mapMicrowave => 0.28, mapRPG => 0.10, mapAcidCloud => 0.09, mapThorsHammer => 0.06, mapESG => 0.0, _ => 0.15,
    }
}

/// C++: double waffenFaktor(int w)  (op2_ki.hpp:999)
pub fn weapons_factor(world: &mut dyn World, w: i32) -> f64 {
    weapons_factor_new(w)
}

/// C++: double gestellFaktor(int f)  (op2_ki.hpp:1006)
pub fn chassis_factor(world: &mut dyn World, f: i32) -> f64 {
    chassis_factor_new(f)
}

/// C++: double gegenwert(int spieler, int traeger, int waffe, double hpAnteil = 1.0)  (op2_ki.hpp:1007)
pub fn equivalent(world: &mut dyn World, player: i32, carrier: i32, weapon: i32, hp_share: f64) -> f64 {
    let mut weapon = weapon;
    // EMP mit seinen eigenen SDK-Werten (betaeubt ueber die Erschuetterung) und eigenem Faktor.
    if weapon == mapStickyfoam { weapon = mapLaser; }
    else if weapon == mapNone || weapon <= 0 || weapon >= 128 { weapon = if carrier == mapScorpion { mapEnergyCannon } else { mapLaser }; }
    let r = world.GetReloadTime(weapon, player);
    let dps = (0.9 * world.GetPenetrationDamage(weapon, player) as f64 + 0.33 * world.GetConcussionDamage(weapon, player) as f64 * 1.1)
        / (if r > 0 { r } else { 1 }) as f64;
    let mut hp = world.GetHitPoints(carrier, player) as f64 * (if hp_share > 0.05 { hp_share } else { 0.05 });
    // Massstab: neu so, dass ein Lynx mit Laser denselben Wert wie bisher hat (0,426 x 0,67 x 1,07 = 0,649 x 0,49 x 0,96).
    0.649 * weapons_factor(world, weapon) * chassis_factor(world, carrier) * (hp * dps).sqrt()
}

/// Panzerwert der Simulation je Panzerklasse 0..5 (op2-rs rules.rs: Anteil des Erschuetterungsschadens / 256)
pub const ARMOR_VALUE: [i32; 6] = [256, 180, 130, 90, 60, 40];
pub fn armor_value(class: i32) -> i32 { ARMOR_VALUE[class.clamp(0, 5) as usize] }
/// Panzer laut Welt als Panzerwert (liefert eine Welt die Klasse 0..5, wird sie umgerechnet)
pub fn armor_now(world: &mut dyn World, typ: i32, player: i32) -> i32 { let a = world.GetArmor(typ, player); if a <= 5 { armor_value(a) } else { a } }

thread_local! { static MIX: std::cell::RefCell<[(i32, f64, f64); 8]> = const { std::cell::RefCell::new([(-1, 0.0, 0.0); 8]) }; }
pub fn reset_strength() { MIX.with(|m| *m.borrow_mut() = [(-1, 0.0, 0.0); 8]); }

/// Mittlerer Erschuetterungs- und Durchschlagsschaden je Treffer der Kampfeinheiten und Wachtuerme aller Feinde von `spieler`
/// (Schaden = Panzerwert x Erschuetterung / 256 + Durchschlag); ohne Einheiten die Grundwaffe der Feind-Fraktion. Je Tick gemerkt.
pub fn enemy_mix(world: &mut dyn World, player: i32) -> (f64, f64) {
    let t = world.Tick();
    let sp = (player.clamp(0, 7)) as usize;
    if let Some(m) = MIX.with(|c| { let a = c.borrow()[sp]; if a.0 == t { Some((a.1, a.2)) } else { None } }) { return m; }
    let (mut k, mut pe, mut n) = (0.0f64, 0.0f64, 0);
    for p in 0..world.NoPlayers() {
        if p == player || world.IsAlliedTo(player, p) { continue; }
        let mut in_addition = |world: &mut dyn World, wpn: i32| {
            if wpn <= 0 || wpn >= 128 { return; }
            k += world.GetConcussionDamage(wpn, p) as f64; pe += world.GetPenetrationDamage(wpn, p) as f64; n += 1;
        };
        for u in world.PlayerVehicleEnum(p) {
            if !world.IsLive(u) { continue; }
            let ty = world.GetType(u);
            if ty != mapLynx && ty != mapPanther && ty != mapTiger && ty != mapScorpion { continue; }
            let wpn = world.GetWeapon(u); in_addition(world, wpn);
        }
        for u in world.PlayerBuildingEnum(p, mapGuardPost) { if world.IsLive(u) { let wpn = world.GetWeapon(u); in_addition(world, wpn); } }
    }
    if n == 0 {
        for p in 0..world.NoPlayers() {
            if p == player || world.IsAlliedTo(player, p) { continue; }
            let wpn = if world.IsEden(p) { mapLaser } else { mapMicrowave };
            k += world.GetConcussionDamage(wpn, p) as f64; pe += world.GetPenetrationDamage(wpn, p) as f64; n += 1;
        }
    }
    let m = if n > 0 { (k / n as f64, pe / n as f64) } else { (0.0, 0.0) };
    MIX.with(|c| c.borrow_mut()[sp] = (t, m.0, m.1));
    m
}

/// Schaden je Treffer der Feinde von `spieler` gegen Panzerwert `pw`
pub fn enemy_hits(world: &mut dyn World, player: i32, pw: i32) -> f64 {
    let (k, p) = enemy_mix(world, player);
    pw as f64 * k / 256.0 + p
}

/// Ueberlebens-Faktor eines Fahrgestells/Turms durch Panzer-Ausbau: Schaden bei Grundpanzerung / Schaden jetzt (1 ohne Ausbau)
pub fn armor_factor(world: &mut dyn World, player: i32, carrier: i32) -> f64 {
    let reason = match tb::unit(carrier) { Some(e) => armor_value(e.armor), None => return 1.0 };
    let now = armor_now(world, carrier, player);
    if now >= reason { return 1.0; }
    let (a, b) = (enemy_hits(world, player, reason), enemy_hits(world, player, now));
    if b > 0.0 && a > b { a / b } else { 1.0 }
}

/// C++: int kampfWert(UnitEx u)  (op2_ki.hpp:1018)
pub fn combat_value(world: &mut dyn World, u: Id) -> i32 {
    let t = world.GetType(u); let w = world.GetWeapon(u);
    if t == mapSpider { return 1; }                                  // repariert nur
    if t != mapLynx && t != mapPanther && t != mapTiger && t != mapScorpion && t != mapGuardPost { return 0; }
    // Rust (PAR turmNetz der bewertenden KI): ein Wachturm ohne Roehrenverbindung zur Kommandozentrale hat keinen Strom und
    // macht nur einen Teil des Schadens (im Original gemessen 2026-11-17: ~230 statt ~425 Schaden an Lynx, kein Abschuss) --
    // er zaehlt mit PAR turmOhneNetz (0,55).
    let without_net = if t == mapGuardPost && !tower_connected(world, u) {
        par(g_strength_player.with(|c| c.get())).tower_without_net } else { 1.0 };
    let hp = world.GetHitPoints(t, world.OwnerID(u));
    let share = if hp > 0 { 1.0 - world.GetDamage(u) as f64 / hp as f64 } else { 1.0 };
    let o = world.OwnerID(u);
    let g = (equivalent(world, o, t, w, share) * without_net + 0.5) as i32;
    if g > 0 { g } else { 1 }
}

// Kampffahrzeug fuer die eigenen Gruppen (der Spider zaehlt im SDK, repariert aber nur)
/// C++: bool kaempfer(UnitEx u)  (op2_ki.hpp:1028)
pub fn fighters(world: &mut dyn World, u: Id) -> bool { world.IsVehicle(u) && world.GetType(u) != mapSpider && combat_value(world, u) > 0 }

// EMP-Rakete (nur Plymouth): Einschlag 200-300 Ticks nach dem Start, Radius ~6-7 Kacheln, laehmt ~700-750 Ticks.
pub const EMP_TECH: i32 = 12201;
pub const EMP_RADIUS: i32 = 6;
pub const EMP_FLIGHT: i32 = 300;
pub const EMP_DEPLOYMENT: i32 = 4;

/// C++: bool empMoeglich(const Zustand& z)  (op2_ki.hpp:1038)
pub fn emp_possible(world: &mut dyn World, z: &State) -> bool { !world.IsEden(z.player) && has_tech(world, z, EMP_TECH) }

// Bestes Ziel: die Stelle, an der im EMP-Radius die meiste feindliche Abwehr steht. zx/zy in Editor-Kacheln.
/// C++: int empZiel(const Zustand& z, int& zx, int& zy)  (op2_ki.hpp:1041)
pub fn emp_target(world: &mut dyn World, z: &State, target_x: &mut i32, target_y: &mut i32) -> i32 {
    let mut px = [0i32; 128]; let mut py = [0i32; 128]; let mut w = [0i32; 128]; let mut n = 0usize;
    for p in 0..world.NoPlayers() {
        if p == z.player || world.IsAlliedTo(z.player, p) { continue; }
        for u in world.PlayerVehicleEnum(p) {
            if n >= 128 { break; }
            if world.IsLive(u) && fighters(world, u) { let l = world.Location(u); px[n] = ed_x(world, z, l); py[n] = ed_y(world, z, l); w[n] = combat_value(world, u); n += 1; }
        }
        for u in world.PlayerBuildingEnum(p, mapGuardPost) {
            if n >= 128 { break; }
            if world.IsLive(u) { let l = world.Location(u); px[n] = ed_x(world, z, l); py[n] = ed_y(world, z, l); w[n] = combat_value(world, u); n += 1; }
        }
    }
    let mut best = 0; *target_x = 0; *target_y = 0;
    for i in 0..n {
        let mut s = 0;
        for j in 0..n { if distance2(world, px[i], py[i], px[j], py[j]) <= EMP_RADIUS * EMP_RADIUS { s += w[j]; } }
        if s > best { best = s; *target_x = px[i]; *target_y = py[i]; }
    }
    best
}

// Kosten einer Rakete in Kampfwert: so viele beste Kampffahrzeuge haette man fuer dasselbe Erz (Seltenerz doppelt).
/// C++: int empKostenWert(const Zustand& z)  (op2_ki.hpp:1063)
pub fn emp_cost_value(world: &mut dyn World, z: &State) -> i32 {
    let r = mapEMPMissile;
    let mut veh = chassis_choice(world, z, 1 << 20); if veh == 0 { veh = mapLynx; }
    let wpn = weapon_choice(world, z, veh, 1 << 20);
    let s = z.player;
    let veh_cost = world.GetOreCost(veh, s) + world.GetOreCost(wpn, s) + 2 * (world.GetRareOreCost(veh, s) + world.GetRareOreCost(wpn, s));
    let r_cost = (if world.GetOreCost(r, s) > 0 { world.GetOreCost(r, s) } else { 3000 })
        + 2 * (if world.GetRareOreCost(r, s) > 0 { world.GetRareOreCost(r, s) } else { 1500 });
    if veh_cost > 0 { r_cost * sdk_value_t(world, veh, wpn) / veh_cost } else { 100 }
}

// Lohnt eine Rakete gegen die jetzige Abwehr?
/// C++: bool empLohnt(const Zustand& z, int* wert = nullptr)  (op2_ki.hpp:1073)
pub fn emp_pays_off(world: &mut dyn World, z: &State, value: Option<&mut i32>) -> bool {
    let (mut target_x, mut target_y) = (0, 0); let v = emp_target(world, z, &mut target_x, &mut target_y);
    if let Some(wp) = value { *wp = v; }
    v > 0 && v as f64 >= emp_cost_value(world, z) as f64 * par(z.player).emp_threshold
}

/// C++: bool istKampfFz(int typ)  (op2_ki.hpp:1079)
pub fn is_combat_veh(world: &mut dyn World, typ: i32) -> bool { typ == mapLynx || typ == mapPanther || typ == mapTiger }

/// C++: int reparaturTyp(const Zustand& z)  (op2_ki.hpp:1081)
pub fn repair_typ(world: &mut dyn World, z: &State) -> i32 { if world.IsEden(z.player) { mapRepairVehicle } else { mapSpider } }

/// C++: double kraft(const Kraftwerte& v, int waffe)  (op2_ki.hpp:1084)
pub fn strength(world: &mut dyn World, v: &StrengthValues, weapon: i32) -> f64 {
    if v.reload <= 0 || v.hp <= 0 { return 0.0; }
    let mut dps = (v.pen as f64 + 0.5 * v.con as f64) / v.reload as f64;
    if weapon == mapEMP { dps = 0.9; }                                  // betaeubt nur kurz: wie eine Laser-Klasse-Waffe
    (dps * v.hp as f64 * (1.0 + 0.15 * v.armor as f64)).sqrt()
}

/// C++: int sdkWertT(int traeger, int waffe)  (op2_ki.hpp:1091)
pub fn sdk_value_t(world: &mut dyn World, carrier: i32, weapon: i32) -> i32 {
    if carrier != mapLynx && carrier != mapPanther && carrier != mapTiger && carrier != mapScorpion && carrier != mapGuardPost {
        return if carrier == mapSpider { 1 } else { 0 };
    }
    let strength_pl = g_strength_player.with(|c| c.get());
    let g = (equivalent(world, strength_pl, carrier, weapon, 1.0) + 0.5) as i32;
    if g > 0 { g } else { 1 }
}

// Kampfkraft aus den aktuellen Werten (UnitInfo je Spieler, mit allem Erforschten)
/// C++: double kraftJetzt(int spieler, int traeger, int waffe)  (op2_ki.hpp:1098)
pub fn strength_now(world: &mut dyn World, player: i32, carrier: i32, weapon: i32) -> f64 {
    let v = StrengthValues {
        hp: world.GetHitPoints(carrier, player), armor: world.GetArmor(carrier, player),
        pen: world.GetPenetrationDamage(weapon, player), con: world.GetConcussionDamage(weapon, player),
        reload: world.GetReloadTime(weapon, player),
    };
    strength(world, &v, weapon)
}

/// C++: bool einheitErforscht(const Zustand& z, int typ)  (op2_ki.hpp:1104)
pub fn unit_researched(world: &mut dyn World, z: &State, typ: i32) -> bool {
    match tb::unit(typ) {
        Some(e) => e.tech > 0 && has_tech(world, z, e.tech),
        None => false,
    }
}

// Gesamtstaerke, die der Vorrat ergibt: Gegenwert x Anzahl, das knappere Erz begrenzt.
/// C++: double staerkeAusVorrat(const Zustand& z, int traeger, int waffe, int erzDa, int seltenDa)  (op2_ki.hpp:1115)
pub fn strength_off_stock(world: &mut dyn World, z: &State, carrier: i32, weapon: i32, ore_present: i32, rare_present: i32) -> f64 {
    let s = z.player;
    let ore_cost = world.GetOreCost(carrier, s) + world.GetOreCost(weapon, s);
    let rare_cost = world.GetRareOreCost(carrier, s) + world.GetRareOreCost(weapon, s);
    let mut n = if ore_cost > 0 { ore_present as f64 / ore_cost as f64 } else { 1e6 };
    if rare_cost > 0 && (rare_present as f64 / rare_cost as f64) < n { n = rare_present as f64 / rare_cost as f64; }
    n * equivalent(world, s, carrier, weapon, 1.0)
}

// Beste erforschte Waffe fuer einen Traeger (nicht EMP, Starflare/Supernova, Stickyfoam). Seltenerz muss reichen.
/// C++: int waffeWahl(const Zustand& z, int traeger, int seltenDa)  (op2_ki.hpp:1123)
pub fn weapon_choice(world: &mut dyn World, z: &State, carrier: i32, rare_present: i32) -> i32 {
    const CANDIDATES: [i32; 8] = [mapLaser, mapMicrowave, mapRailGun, mapRPG, mapAcidCloud, mapESG, mapThorsHammer, mapEnergyCannon];
    let mut best = if world.IsEden(z.player) { mapLaser } else { mapMicrowave };
    // Befehl der Mission: Waffe der Tuerme
    if carrier == mapGuardPost {
        let tw = super::super::order::tower_weapon(z);
        if tw != 0 && unit_researched(world, z, tw) && world.GetRareOreCost(tw, z.player) <= rare_present { return tw; }
    }
    // Missionsmodus (aufstieg, Nutzer 2026-11-22: "Tiger mit den richtigen Waffen aus den Arena-Tests"): die erforschte Waffe
    // mit der besten gemessenen Bilanz der Paarungs-Arena gegen die gesehene Feindmischung, Seltenerz muss reichen
    if carrier != mapGuardPost && par(z.player).rise >= 0.5 {
        let mut bw = super::pairing::pair_value(world, z, carrier, best);
        for &w in CANDIDATES.iter() {
            if w == best || !unit_researched(world, z, w) || world.GetRareOreCost(w, z.player) > rare_present { continue; }
            if !super::pairing::in_table(world, z, carrier, w) { continue; }
            let v = super::pairing::pair_value(world, z, carrier, w);
            if v > bw { bw = v; best = w; }
        }
        return best;
    }
    let ore_present = ore_for_combat(world, z);
    let mut best_value = strength_off_stock(world, z, carrier, best, ore_present, rare_present) * super::pairing::pair_factor(world, z, carrier, best);
    for &w in CANDIDATES.iter() {
        if w == best || !unit_researched(world, z, w) { continue; }
        if world.GetRareOreCost(w, z.player) > rare_present { continue; }
        let mut v = strength_off_stock(world, z, carrier, w, ore_present, rare_present) * super::pairing::pair_factor(world, z, carrier, w);
        // Turm (Stellschraube turmUeberMauer): Waffen, die ueber Mauern schiessen, gewichten
        if carrier == mapGuardPost && matches!(w, mapAcidCloud | mapESG | mapRPG | mapThorsHammer) { v *= par(z.player).tower_over_wall; }
        if v > best_value { best_value = v; best = w; }
    }
    best
}

// Bestes erforschtes Kampf-Fahrgestell (Tiger > Panther > Lynx), Seltenerz muss reichen. 0 = keins.
/// C++: int fahrgestellWahl(const Zustand& z, int seltenDa)  (op2_ki.hpp:1139)
pub fn chassis_choice(world: &mut dyn World, z: &State, rare_present: i32) -> i32 {
    const ROW: [i32; 3] = [mapTiger, mapPanther, mapLynx];
    // Missionsmodus (aufstieg, Nutzer 2026-11-22: "Fahrzeuge mit der Forschung besser werden"): das schwerste erforschte
    // Fahrgestell, fuer das das Seltenerz reicht -- nicht das mit der meisten Kraft je Erz (das war immer der Lynx)
    if par(z.player).rise >= 0.5 {
        for &f in ROW.iter() {
            if unit_researched(world, z, f) && world.GetRareOreCost(f, z.player) <= rare_present { return f; }
        }
        return 0;
    }
    let ore_present = ore_for_combat(world, z);
    let mut best = 0; let mut best_value = -1.0;
    for &f in ROW.iter() {
        if !unit_researched(world, z, f) { continue; }
        let rare_cost = world.GetRareOreCost(f, z.player);
        if rare_cost > rare_present { continue; }
        let w = weapon_choice(world, z, f, rare_present - rare_cost);
        let v = strength_off_stock(world, z, f, w, ore_present, rare_present) * super::pairing::pair_factor(world, z, f, w);
        if v > best_value { best_value = v; best = f; }
    }
    best
}

// Erz fuer die Fahrzeugwahl: Vorrat plus Zufluss im Planungshorizont, mindestens 1
/// C++: int erzFuerKampf(const Zustand& z)  (op2_ki.hpp:1155)
pub fn ore_for_combat(world: &mut dyn World, z: &State) -> i32 {
    let e = world.Ore(z.player) as f64 + (if z.inflow_ore > 0.0 { z.inflow_ore } else { 0.0 }) * par(z.player).horizon / 1000.0;
    if e > 1.0 { e as i32 } else { 1 }
}

/// C++: int eigeneWaffe(const Zustand& z)  (op2_ki.hpp:1159)
pub fn own_weapon(world: &mut dyn World, z: &State) -> i32 { let s = world.RareOre(z.player); weapon_choice(world, z, mapGuardPost, s) }

// Kampfkraft je Erz (Seltenerz zaehlt wie Erz) der besten erforschten Kombination -- mit oder ohne Seltenerz.
/// C++: double kraftJeErz(const Zustand& z, bool mitSelten)  (op2_ki.hpp:1163)
pub fn strength_per_ore(world: &mut dyn World, z: &State, with_rare: bool) -> f64 {
    const CARRIER: [i32; 3] = [mapLynx, mapPanther, mapTiger];
    const WEAPONS: [i32; 8] = [mapLaser, mapMicrowave, mapRailGun, mapRPG, mapAcidCloud, mapESG, mapThorsHammer, mapEnergyCannon];
    let reason = if world.IsEden(z.player) { mapLaser } else { mapMicrowave };
    let mut best = 0.0;
    for &f in CARRIER.iter() {
        if !unit_researched(world, z, f) { continue; }
        for &w in WEAPONS.iter() {
            if w != reason && !unit_researched(world, z, w) { continue; }
            let rare_cost = world.GetRareOreCost(f, z.player) + world.GetRareOreCost(w, z.player);
            if !with_rare && rare_cost > 0 { continue; }
            let cost = world.GetOreCost(f, z.player) + world.GetOreCost(w, z.player) + rare_cost;
            if cost <= 0 { continue; }
            // Rust (PAR paarung): Kampfkraft gegen die gesehene Feindmischung, nicht nur absolut
            let k = equivalent(world, z.player, f, w, 1.0) * super::pairing::pair_factor(world, z, f, w) / cost as f64;
            if k > best { best = k; }
        }
    }
    best
}

// Vorteil der Seltenerz-Fahrzeuge (0.3 = 30 % mehr Kampfkraft je Erz); 0 ohne Kampffahrzeug.
/// C++: double seltenVorteil(const Zustand& z)  (op2_ki.hpp:1185)
pub fn rare_advantage(world: &mut dyn World, z: &State) -> f64 {
    let without = strength_per_ore(world, z, false);
    if without > 0.0 { strength_per_ore(world, z, true) / without - 1.0 } else { 0.0 }
}

// Seltenerz lohnt sich (Parameter seltenGewinn).
/// C++: bool seltenGewollt(const Zustand& z)  (op2_ki.hpp:1190)
pub fn rare_wanted(world: &mut dyn World, z: &State) -> bool {
    rare_advantage(world, z) >= par(z.player).rare_gain && rare_advantage(world, z) > 0.0
}

/// C++: bool l_kolonieLebt(const Zustand& z)  (op2_ki.hpp:1193)
pub fn l_colony_alive(world: &mut dyn World, z: &State) -> bool { !world.PlayerBuildingEnum(z.player, mapCommandCenter).is_empty() }

// Prognose der naechsten Welle: Trend der letzten beiden Wellen (nie kleiner als die letzte). Vor der ersten
// Welle: zwei Lynx je Feind-Fahrzeugfabrik, nach der ersten die Haelfte mehr.
/// C++: int welleProg(const Zustand& z)  (op2_ki.hpp:1198)
pub fn wave_prog(world: &mut dyn World, z: &State) -> i32 {
    if z.cnt_waves == 0 { return z.enemy_factories * 2 * VALUE_LYNX; }
    let last = z.waves[(z.cnt_waves - 1) as usize];
    if z.cnt_waves == 1 { return last + last / 2; }
    let trend = last - z.waves[(z.cnt_waves - 2) as usize];
    last + if trend > 0 { trend } else { 0 }
}
