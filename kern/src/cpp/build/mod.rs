//! Bauen: Personal (Arbeiter, Stilllegen), Bauplaetze, BuildingGroup, Roehrennetz und Anschluss.
//! C++-KI op2_ki.hpp Zeilen 2266-3228, uebertragen nach Rust (siehe UEBERSETZUNG.md).
use super::*;

mod work;
mod sites;
mod group;
mod net;
pub use work::*;
pub use sites::*;
pub use group::*;
pub use net::*;

// ---------------------------------------------------------------- Konstanten anderer Abschnitte
// Alle Gebaeudetypen, die die KI zaehlt (PlayerBuildingEnum braucht einen Typ).
const BUILDING: [i32; 38] = [ // FREMD aus Zeile 577
    mapCommandCenter, mapStructureFactory, mapVehicleFactory, mapTokamak, mapMHDGenerator, mapSolarPowerArray,
    mapCommonOreSmelter, mapRareOreSmelter, mapCommonOreMine, mapRareOreMine, mapCommonStorage, mapRareStorage,
    mapAgridome, mapResidence, mapReinforcedResidence, mapAdvancedResidence, mapBasicLab, mapStandardLab,
    mapAdvancedLab, mapMedicalCenter, mapNursery, mapUniversity, mapRecreationFacility, mapForum, mapDIRT,
    mapGarage, mapConsumerFactory, mapGuardPost, mapLightTower, mapGORF, mapRobotCommand, mapObservatory,
    mapMeteorDefense, mapTradeCenter, mapArachnidFactory, mapSpaceport, mapGeothermalPlant, mapMagmaWell,
];
const TECH_SPACEFLIGHT: i32 = 5405; // FREMD aus Zeile 521
const B_TARGET: i32 = 1; // FREMD aus Zeile 963

// ---------------------------------------------------------------- Konstanten dieses Abschnitts
/// Leerlauf: so lange untaetig, dann bei Personalmangel stilllegen.
pub const IDLE_TICKS: i32 = 1500;
/// so lange darf ein aufgezeichnetes Gebaeude dauern, bevor die Spur mahnt
pub const PATIENCE_GROUP: i32 = 6000;
/// so weit muss es vor einem Wachturm frei von Gebaeuden sein
pub const FIELD_OF_FIRE: i32 = 6;
pub const MAX_PATH: i32 = 400;
