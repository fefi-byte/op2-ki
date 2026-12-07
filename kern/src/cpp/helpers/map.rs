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
/// Waehrend eines Bebauungsplans liest jede Kachel im Rechenfenster hoechstens einmal ueber die Bruecke (`CellCache`).
pub fn cell(world: &mut dyn World, z: &State, x: i32, y: i32) -> i32 {
    let wx = wrap_x(x);
    let hit = CELL_CACHE.with(|c| c.borrow().as_ref().and_then(|c| c.index(z, wx, y).map(|i| c.cells[i])));
    match hit {
        Some(v) if v != CELL_UNREAD => v,
        Some(_) => {
            let l = engine(world, z, wx, y); let v = world.GetCellType(l);
            CELL_CACHE.with(|c| if let Some(c) = c.borrow_mut().as_mut() { if let Some(i) = c.index(z, wx, y) { c.cells[i] = v; } });
            v
        }
        None => { let l = engine(world, z, wx, y); world.GetCellType(l) }
    }
}

/// Zelltypen-Zwischenspeicher fuer ein Rechteck der Karte (op2-ki#57, Idee bufke, GitHub fefi-byte/op2-ki PR #6): der
/// Bebauungsplan fragte je Plan rund 60 000-mal GetCellType ueber die Bruecke (Kandidaten ~40 000, netzAbstand ~8 000,
/// Gelaende ~7 000, roehreGenau ~5 000), sein Fenster hat aber nur ~7 000 Kacheln. Die Karte aendert sich waehrend eines
/// Plans nicht (er gibt keine Befehle), darum liefert der Speicher dieselben Werte; gelesen wird erst bei der ersten Frage.
/// Gilt nur, solange der Waechter aus `cell_cache_begin` lebt (auch bei einem Absturz bleibt nichts Veraltetes liegen).
struct CellCache { x0: i32, y0: i32, w: i32, h: i32, ux: i32, uy: i32, cells: Vec<i32> }
const CELL_UNREAD: i32 = i32::MIN;
impl CellCache {
    #[inline]
    fn index(&self, z: &State, x: i32, y: i32) -> Option<usize> {
        if z.ux != self.ux || z.uy != self.uy || x < self.x0 || y < self.y0 || x >= self.x0 + self.w || y >= self.y0 + self.h { return None; }
        Some(((y - self.y0) * self.w + (x - self.x0)) as usize)
    }
}
thread_local! { static CELL_CACHE: std::cell::RefCell<Option<CellCache>> = const { std::cell::RefCell::new(None) }; }

/// Waechter des Zwischenspeichers: beim Fallenlassen ist er wieder aus.
pub struct CellCacheGuard(());
impl Drop for CellCacheGuard { fn drop(&mut self) { CELL_CACHE.with(|c| *c.borrow_mut() = None); } }

/// Zwischenspeicher fuer die Kacheln x0..x0+w, y0..y0+h (Editor-Koordinaten, auf der Karte) einschalten, bis der Waechter
/// faellt. Nur verwenden, solange die Karte sich nicht aendert (keine Befehle dazwischen).
#[must_use]
pub fn cell_cache_begin(z: &State, x0: i32, y0: i32, w: i32, h: i32) -> CellCacheGuard {
    let (w, h) = (w.max(0), h.max(0));
    CELL_CACHE.with(|c| *c.borrow_mut() = Some(CellCache { x0, y0, w, h, ux: z.ux, uy: z.uy, cells: vec![CELL_UNREAD; (w * h) as usize] }));
    CellCacheGuard(())
}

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
