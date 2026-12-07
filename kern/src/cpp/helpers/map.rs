//! Karte und Koordinaten: engine/edX/edY, Zellen, Abstand, Technik vorhanden, Bausatz moeglich.
use super::*;
use super::super::*;

/// C++: LOCATION engine(const Zustand& z, int x, int y)  (op2_ki.hpp:471)
pub fn engine(world: &mut dyn World, z: &State, x: i32, y: i32) -> Loc { Loc::new(x + z.ux, y + z.uy) }

/// C++: int edX(const Zustand& z, const LOCATION& l)  (op2_ki.hpp:472)
pub fn ed_x(world: &mut dyn World, z: &State, l: Loc) -> i32 { wrap_x(l.x - z.ux) }

/// C++: int edY(const Zustand& z, const LOCATION& l)  (op2_ki.hpp:473)
pub fn ed_y(world: &mut dyn World, z: &State, l: Loc) -> i32 { l.y - z.uy }

/// C++: bool aufKarte(const Zustand& z, int x, int y, int rand = 2)  (op2_ki.hpp:474)
pub fn on_map(world: &mut dyn World, z: &State, x: i32, y: i32, rand: i32) -> bool {
    x >= rand && y >= rand && x < z.width - rand && y < z.height - rand
}

/// Groesste Kartenseite, fuer die die KI Raster anlegt (Generator-Karten bis 1024x512; Schluessel wie bx*1024+by setzen
/// y < 1024 voraus). Frueher feste 256 (Wegsuche, Netz, Bebauungsplan) bzw. 512 (Wegeraster) -- ab 512x512 Absturz (op2-ki#48).
pub const MAP_MAX: i32 = 1024;

/// Rastergroesse (Breite, Hoehe) aller Kachelraster der KI: Index y*Breite+x, ganze Karte (op2-ki#48)
pub fn grid_size(z: &State) -> (i32, i32) { (z.width.clamp(0, MAP_MAX), z.height.clamp(0, MAP_MAX)) }

/// C++: int zelle(const Zustand& z, int x, int y)  (op2_ki.hpp:477)
pub fn cell(world: &mut dyn World, z: &State, x: i32, y: i32) -> i32 { let l = engine(world, z, wrap_x(x), y); world.GetCellType(l) }

/// C++: int abstand2(int ax, int ay, int bx, int by)  (op2_ki.hpp:478)
pub fn distance2(world: &mut dyn World, ax: i32, ay: i32, bx: i32, by: i32) -> i32 { let dx = wrap_dx(ax - bx); dx * dx + (ay - by) * (ay - by) }

// Weltkarten (op2-ki#50): Karten ab 512 Kacheln Breite haben im Original keinen x-Rand und laufen in x um (rechts raus =
// links rein; op2-sim terrain.rs internal_width/wrap_x/wrap_tile_dx). Die Umlaufbreite gilt je Thread (eine Karte je Partie,
// gesetzt in start()); 0 = keine Weltkarte, dann sind alle Funktionen hier die Identitaet (bitgleich wie vorher).
thread_local! { static WRAP_WIDTH: std::cell::Cell<i32> = const { std::cell::Cell::new(0) }; }

/// Kartenbreite ab der die Karte in x umlaeuft (wie op2-sim internal_width)
pub const WORLD_MAP_WIDTH: i32 = 512;

/// Umlauf fuer diese Karte setzen (Editor-Breite in Kacheln)
pub fn set_wrap(width: i32) { WRAP_WIDTH.with(|w| w.set(if width >= WORLD_MAP_WIDTH { width } else { 0 })); }

/// Umlaufbreite (0 = keine Weltkarte)
pub fn wrap_width() -> i32 { WRAP_WIDTH.with(|w| w.get()) }

/// Kuerzester x-Abstand: auf Weltkarten ueber die Naht, wenn das kuerzer ist (wie op2-sim wrap_tile_dx)
#[inline]
pub fn wrap_dx(dx: i32) -> i32 { let w = wrap_width(); if w > 0 && dx.abs() > w / 2 { dx - w * dx.signum() } else { dx } }

/// Wie wrap_dx fuer Gleitkomma-Abstaende
#[inline]
pub fn wrap_dxf(dx: f64) -> f64 { let w = wrap_width() as f64; if w > 0.0 && dx.abs() > w / 2.0 { dx - w * dx.signum() } else { dx } }

/// Editor-x auf die Karte holen (Weltkarte: rem_euclid, sonst unveraendert)
#[inline]
pub fn wrap_x(x: i32) -> i32 { let w = wrap_width(); if w > 0 { x.rem_euclid(w) } else { x } }

/// Engine-Ort mit x auf der Karte (Weltkarte: ueber die Naht zurueckgeholt; sonst unveraendert)
pub fn wrap_loc(z: &State, l: Loc) -> Loc { if wrap_width() > 0 { Loc::new(wrap_x(l.x - z.ux) + z.ux, l.y) } else { l } }

/// Nachbar-x auf einem Kachelraster der Breite b: auf Weltkarten (Raster = ganze Kartenbreite) ueber die Naht, sonst nur
/// innerhalb 0..b. None = ausserhalb.
#[inline]
pub fn grid_x(x: i32, b: i32) -> Option<i32> {
    let w = wrap_width();
    if w > 0 && w == b { Some(x.rem_euclid(b)) } else if x >= 0 && x < b { Some(x) } else { None }
}

// Forschungsstand: HasTechnology mit unbekannter Nummer stuerzt im Spiel ab -- darum erst techIndex pruefen.
/// C++: bool hatTech(const Zustand& z, int techID)  (op2_ki.hpp:485)
pub fn has_tech(world: &mut dyn World, z: &State, tech_id: i32) -> bool {
    tech_id > 0 && tech_index(world, tech_id) >= 0 && super::research::has_technology(world, z.player, tech_id)
}

// Technik je Gebaeude, Spalte "Research Topic" aus sheets/building.txt (BuildingGroup prueft sie nicht).
/// C++: int techFuer(int typ)  (op2_ki.hpp:490)
pub fn tech_for(world: &mut dyn World, typ: i32) -> i32 {
    match typ {
        mapCommandCenter => 2103, mapTokamak => 2112,
        mapStructureFactory => 2104, mapCommonOreSmelter => 2110,
        mapCommonStorage => 2111, mapAgridome => 2101,
        mapResidence => 2109, mapBasicLab => 2106,
        mapLightTower => 2107, mapCommonOreMine => 2108,
        mapStandardLab => 3101, mapAdvancedLab => 5104,
        mapVehicleFactory => 3502, mapRobotCommand => 3501,
        mapUniversity => 3305, mapNursery => 3304,
        mapMedicalCenter => 3303, mapRecreationFacility => 3306,
        mapDIRT => 3301, mapGORF => 3302,
        mapAdvancedResidence => 8104, mapReinforcedResidence => 8105,
        mapRareOreSmelter => 5501, mapRareStorage => 5502,
        mapRareOreMine => 5110, mapSpaceport => 5405,
        mapGarage => 5102, mapConsumerFactory => 5101,
        mapForum => 5108, mapGeothermalPlant => 5115,
        mapMHDGenerator => 5107, mapGuardPost => 3801,
        _ => 0,
    }
}

// Kann die Strukturfabrik den Bausatz herstellen (Technik erforscht)?
/// C++: bool kitMoeglich(const Zustand& z, int typ)  (op2_ki.hpp:515)
pub fn kit_possible(world: &mut dyn World, z: &State, typ: i32) -> bool {
    let topic = tech_for(world, typ);
    topic <= 0 || has_tech(world, z, topic)
}
