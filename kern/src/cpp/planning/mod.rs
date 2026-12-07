//! Planung: Kartenscan (Feindbild), Bauwahl nach Bereichen, Dringlichkeit, Rang, Rohstoff-Bilanz, Aussenposten.
//! C++-KI op2_ki.hpp Zeilen 1206-2265, uebertragen nach Rust (siehe UEBERSETZUNG.md).
use super::*;

mod scan;
mod situation;
mod outer;
mod rank;
mod build_choice;
mod urgent;
mod site_choice;
pub use scan::*;
pub use situation::*;
pub use outer::*;
pub use rank::*;
pub use build_choice::*;
pub use urgent::*;
pub use site_choice::*;

// ---------------------------------------------------------------- fremde Konstanten (nur fuer die Einzelpruefung)
const SCAN_CYCLE: i32 = 200; // FREMD aus Zeile 979
const SCORE_TICK: i32 = 200000; // FREMD aus Zeile 980
const VALUE_WT: i32 = 4; // FREMD aus Zeile 981
const VALUE_LYNX: i32 = 5; // FREMD aus Zeile 982
const MAX_WT: i32 = 8; // FREMD aus Zeile 983
const OUTER_R: i32 = 12; // FREMD aus Zeile 984
const B_COLONY: i32 = 0; // FREMD aus Zeile 963
const B_TARGET: i32 = 1; // FREMD aus Zeile 963
const B_ECONOMY: i32 = 2; // FREMD aus Zeile 963
const B_DEFENSE: i32 = 3; // FREMD aus Zeile 963
const B_COUNT: i32 = 4; // FREMD aus Zeile 963
const AREA: [&str; 4] = ["Kolonie", "Ziel", "Wirtschaft", "Verteidigung"]; // FREMD aus Zeile 964
const TECH_RARE_ORE: i32 = 5110; // FREMD aus Zeile 522
const BUILDING: [i32; 38] = [ // FREMD aus Zeile 577
    mapCommandCenter, mapStructureFactory, mapVehicleFactory, mapTokamak, mapMHDGenerator, mapSolarPowerArray,
    mapCommonOreSmelter, mapRareOreSmelter, mapCommonOreMine, mapRareOreMine, mapCommonStorage, mapRareStorage,
    mapAgridome, mapResidence, mapReinforcedResidence, mapAdvancedResidence, mapBasicLab, mapStandardLab,
    mapAdvancedLab, mapMedicalCenter, mapNursery, mapUniversity, mapRecreationFacility, mapForum, mapDIRT,
    mapGarage, mapConsumerFactory, mapGuardPost, mapLightTower, mapGORF, mapRobotCommand, mapObservatory,
    mapMeteorDefense, mapTradeCenter, mapArachnidFactory, mapSpaceport, mapGeothermalPlant, mapMagmaWell,
];

// ---------------------------------------------------------------- eigene Konstanten dieses Abschnitts
/// grob: Bausatz, Fahrt und Aufbau einer Fahrzeugfabrik
pub const BUILD_FACTORY: i32 = 3000;
/// gemessen: ~500-600 Ticks je Fahrzeug bei Dauerproduktion einer Fabrik
pub const BUILD_VEH: i32 = 600;

/// snprintf(buf, n, ...): Text auf n-1 Bytes kuerzen (wie die festen char-Puffer in C++).
fn snp(s: String, n: usize) -> String {
    if n == 0 { return String::new(); }
    if s.len() < n { return s; }
    let mut k = n - 1;
    while k > 0 && !s.is_char_boundary(k) { k -= 1; }
    s[..k].to_string()
}

#[inline]
fn ix(t: i32) -> usize { t as usize }
