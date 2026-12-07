//! Kampf: Gruppen und Sollzahlen (fuehrung), Angriff starten, laufender Angriff, Zermuerben (Hand/Netz), Bilanz, Reserve, Kamera.
//! C++-KI op2_ki.hpp Zeilen 3950-4989, uebertragen nach Rust (siehe UEBERSETZUNG.md).
use super::*;

mod balance;
mod situation;
mod target;
mod reserve;
mod start;
mod camera;
pub use balance::*;
pub use situation::*;
pub use target::*;
pub use reserve::*;
pub use start::*;
pub use camera::*;

mod command;
mod attrition;
mod march;
mod plunder;
pub use plunder::{plunder, turn_continue};
/// Neue Partie im selben Thread (globale::zuruecksetzen): Marsch, Patrouille, Kamera
pub fn reset_combat() { march::reset_march(); command::reset_command(); camera::reset_camera(); }

const GROUP_MAX: i32 = 32; // FREMD aus Zeile 3934
const SCAN_CYCLE: i32 = 200; // FREMD aus Zeile 979
const VALUE_WT: i32 = 4; // FREMD aus Zeile 981
const VALUE_LYNX: i32 = 5; // FREMD aus Zeile 982
const EMP_RADIUS: i32 = 6; // FREMD aus Zeile 1037
const EMP_FLIGHT: i32 = 300; // FREMD aus Zeile 1037
const EMP_DEPLOYMENT: i32 = 4; // FREMD aus Zeile 1037
// FREMD aus Zeile 577
const BUILDING: [i32; 38] = [
    mapCommandCenter, mapStructureFactory, mapVehicleFactory, mapTokamak, mapMHDGenerator, mapSolarPowerArray,
    mapCommonOreSmelter, mapRareOreSmelter, mapCommonOreMine, mapRareOreMine, mapCommonStorage, mapRareStorage,
    mapAgridome, mapResidence, mapReinforcedResidence, mapAdvancedResidence, mapBasicLab, mapStandardLab,
    mapAdvancedLab, mapMedicalCenter, mapNursery, mapUniversity, mapRecreationFacility, mapForum, mapDIRT,
    mapGarage, mapConsumerFactory, mapGuardPost, mapLightTower, mapGORF, mapRobotCommand, mapObservatory,
    mapMeteorDefense, mapTradeCenter, mapArachnidFactory, mapSpaceport, mapGeothermalPlant, mapMagmaWell,
];

/// Zielstufen von angriffZielWaehlen (C++: static const int STUFE[][4] in der Funktion).
pub const STAGE: [[i32; 4]; 4] = [
    [mapCommandCenter, mapNone, mapNone, mapNone],
    [mapStructureFactory, mapNone, mapNone, mapNone],
    [mapTokamak, mapMHDGenerator, mapSolarPowerArray, mapGeothermalPlant],
    [mapVehicleFactory, mapArachnidFactory, mapNone, mapNone],
];
/// Namen der Zielstufen (C++: static const char* const ART[] in angriffZielSetzen).
pub const KIND: [&str; 5] = ["Kommandozentrale", "Strukturfabrik", "Kraftwerk", "Fahrzeugfabrik", "sonstiges Gebaeude"];

/// snprintf(text, 160, ...): hoechstens 159 Zeichen.
fn text160(s: String) -> String {
    if s.len() <= 159 { return s; }
    let mut n = 159;
    while !s.is_char_boundary(n) { n -= 1; }
    s[..n].to_string()
}

fn site_read(player: i32, k: usize) -> i32 { g_site.with(|g| g.borrow()[(player & 7) as usize][k / 2][k % 2]) }
fn site_set(player: i32, k: usize, v: i32) { g_site.with(|g| g.borrow_mut()[(player & 7) as usize][k / 2][k % 2] = v) }

/// Alle Fahrzeuge des Angriffs, ueber beide Gruppen (C++ struct AngriffEnum).
pub fn attack_enum(world: &mut dyn World, z: &State) -> Vec<Id> {
    let mut v = world.GroupEnumerator(z.attack);
    if z.attack2_at != 0 { v.extend(world.GroupEnumerator(z.attack2)); }
    v
}

/// C++: int angriffWert(Zustand& z, int& n)  (op2_ki.hpp:3959)
pub fn attack_value(world: &mut dyn World, z: &mut State, n: &mut i32) -> i32 {
    let mut n1 = 0; let mut n2 = 0;
    let w = groups_value(world, z.attack, &mut n1) + if z.attack2_at != 0 { groups_value(world, z.attack2, &mut n2) } else { 0 };
    *n = n1 + n2;
    w
}

/// C++: void angriffRaus(Zustand& z, Unit u)  (op2_ki.hpp:3967)
pub fn attack_out(world: &mut dyn World, z: &mut State, u: Id) {
    if in_group_g(world, z.attack, u) { world.RemoveUnit(z.attack, u); }
    else if z.attack2_at != 0 && in_group_g(world, z.attack2, u) { world.RemoveUnit(z.attack2, u); }
}

/// C++: void wachen(FightGroup& g, MAP_RECT warte, const MAP_RECT* bewacht, int n)  (op2_ki.hpp:3972)
pub fn guards(world: &mut dyn World, g: Group, wait: Rect, guarded: &[Rect], n: i32) {
    world.DoGuardRect(g);
    world.SetRect(g, wait);
    for i in 0..n as usize { let r = guarded[i]; world.AddGuardedRect(g, r); }
}

/// Rahmen der Kampffuehrung: einmal je SCAN_TAKT, Bedrohung merken, Takt der Stufe, Selbstheilung nach Absturz.
/// Some(Tick) = jetzt fuehren (kampfEnde danach aufrufen), None = nicht in diesem Durchgang.
/// C++: void kampfFuehrung(Zustand& z, const Lage& l)  (op2_ki.hpp:4458)
pub fn combat_start(world: &mut dyn World, z: &mut State) -> Option<i32> {
    let t = world.Tick();
    if t % SCAN_CYCLE >= CYCLE { return None; }               // einmal je SCAN_TAKT
    super::mode::threat_remember(z, t);
    // Missionsmodus: leichtere Stufen entscheiden seltener (schwer: jeder Durchgang)
    if !super::mode::combat_cycle(world, z, t, SCAN_CYCLE) { return None; }
    // Selbstheilung: ist der letzte Durchlauf abgestuerzt, alle Gruppen neu anlegen
    if z.combat_running != 0 {
        z.guard_at = 0; z.gather_at = 0; z.attack_at = 0; z.factory_at = 0; z.combat_mode = 0; z.guard_count = 0;
        z.attack2_at = 0; z.reserve_at = 0; z.reserve_target = 0; z.reserve_place = -2; z.reserve_since = 0;
        for i in 0..6 { z.outer_at[i] = 0; }
        command::base_guards_forget(z.player);
        notify(world, z, "diagnose", mapLynx, z.bx, z.by, "Kampffuehrung war abgestuerzt -- alle Kampfgruppen werden neu angelegt");
    }
    // KampfLaeuft (RAII): 1 beim Eintritt, 0 auf jedem Rueckweg (kampfEnde)
    z.combat_running = 1;
    Some(t)
}
pub fn combat_end(z: &mut State) { z.combat_running = 0; }

pub use command::{troop_command, combat_planning, TroopSituation, Sites, TargetCount, Inventory, base_guard_groups};

/// Standardablauf: Truppenfuehrung, dann Kampfplanung (die Rolle ruft beides einzeln, rollen.rs)
pub fn combat_command(world: &mut dyn World, z: &mut State, l: &Situation) {
    let Some(t) = combat_start(world, z) else { return };
    let mut troop_sit = troop_command(world, z, l, t);
    combat_planning(world, z, l, t, &mut troop_sit);
    combat_end(z);
}

/// Rust (PAR schwachstelle): was der Verlust eines Gebaeudes kostet -- Erz + 2 x Seltenerz; Zentrale und Strukturfabrik
/// doppelt (Siegbedingung); Minen und Schmelzen zusaetzlich ihr Einkommen ueber den Planungshorizont (~1400 Erz je 1000
/// Ticks je Route), Schmelzen dazu ihren Anteil am Erzlager (die Schmelze IST das Lager: faellt sie, ist ihr Vorrat weg).
pub fn weak_target_value(world: &mut dyn World, typ: i32, p: i32) -> i32 {
    let base = (world.GetOreCost(typ, p) + 2 * world.GetRareOreCost(typ, p)).max(100) as f64;
    let income = 1400.0 * par(g_strength_player.with(|c| c.get())).horizon / 1000.0;
    let w = match typ {
        mapCommandCenter | mapStructureFactory => base * 2.0,
        mapCommonOreMine | mapRareOreMine => base + income,
        mapCommonOreSmelter | mapRareOreSmelter => {
            let n = world.PlayerBuildingEnum(p, typ).len().max(1) as f64;
            let storage = if typ == mapCommonOreSmelter { world.Ore(p) } else { world.RareOre(p) } as f64;
            base + storage / n + income
        }
        mapTokamak => base * 1.5,
        _ => base,
    };
    w as i32
}
