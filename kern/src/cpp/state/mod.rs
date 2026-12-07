//! Datenstrukturen der C++-KI (op2_ki.hpp), Feld fuer Feld uebertragen. Erzeugt von struktur.py, danach von Hand ergaenzt.
#![allow(non_camel_case_types, dead_code)]
use super::world::{Group, Id, Loc};

mod parameter;
mod player;
mod base;
pub use parameter::*;
pub use player::*;
pub use base::*;

pub const CYCLE: i32 = 20;
pub const TRACE_CYCLE: i32 = 200;
/// Versatz des KI-Takts je Spieler (op2-ki#47): AIProc laeuft alle 4 Ticks, die KI rechnet alle CYCLE = 20 Ticks, also jeden
/// 5. AIProc. Ohne Versatz rechneten alle KIs im selben AIProc (auch ihre 200/1000/2000-Tick-Aufgaben) -- bei 6 KIs die
/// Summe als Spitze in einem Frame. Mit Versatz 4 x (Spieler % 5) rechnet jede KI in einem anderen der 5 AIProcs.
/// Periodenaufgaben der Form `t % N < CYCLE` laufen damit weiter genau einmal je N Ticks, nur im eigenen AIProc.
/// Ab Spieler 5 teilen sich zwei KIs einen AIProc; deren erster Schritt kommt einen Takt spaeter (+CYCLE), so liegen
/// die Aufgaben, deren Frist am ersten Schritt haengt (Bebauungsplan, Gelaende, Engstellen), in verschiedenen Takten.
pub fn step_offset(player: i32) -> i32 { 4 * player.rem_euclid(5) + CYCLE * (player.rem_euclid(8) / 5) }
pub const MAX_SITES: usize = 48;
pub const MAX_TUBES: usize = 48;
pub const MAX_MINES: usize = 4;
pub const MAX_VF: usize = 4;
pub const PATIENCE_BUILD: i32 = 1500;
pub const PATIENCE_KIT: i32 = 2500;
pub const MAX_CLAIM: usize = 40;
pub const MAX_PROJECT: usize = 4;
pub const P_FREE: i16 = 0;
pub const P_TRIP: i16 = 1;
pub const P_BUILDS: i16 = 2;
pub const P_STANDS: i16 = 3;
pub const P_LOCKED: i16 = 9;
pub const M_WRK: usize = 0;
pub const M_SCI: usize = 1;
pub const M_ORE: usize = 2;
pub const M_RARE: usize = 3;

/// Lagebild eines Schritts (C++ struct Lage).
#[derive(Clone, Debug)]
pub struct Situation {
    pub bld: [i32; 128],   // Anzahl fertiger Gebaeude je map_id (map_id < 128)
    pub veh: [i32; 128],   // Anzahl Fahrzeuge je map_id
    pub kits_in_game: [i32; 128],   // Bausaetze in Fabrikbuchten und auf ConVecs
    pub in_build: [i32; 128],   // Gebaeude im Bau (Aktion moObjWait) -- wirken erst, wenn sie fertig sind
    pub cc: Id,   // erste Kommandozentrale / Strukturfabrik / Fahrzeugfabrik
    pub sf: Id,   // erste Kommandozentrale / Strukturfabrik / Fahrzeugfabrik
    pub vf: Id,   // erste Kommandozentrale / Strukturfabrik / Fahrzeugfabrik
    pub vfs: [Id; 4],   // alle Fahrzeugfabriken (vfs[0] == vf)
    pub vf_count: i32,
    pub vf_running: i32,
    pub ore: i32,
    pub ore_max: i32,
    pub food: i32,
    pub food_net: i32,
    pub power_free: i32,
    pub people: i32,
    pub living_space: i32,
    pub sci: i32,
    pub rare: i32,   // Seltenerz / rare ore
    pub rare_max: i32,   // Seltenerz / rare ore
    pub wrk_free: i32,   // freie Arbeiter / Wissenschaftler
    pub sci_free: i32,   // freie Arbeiter / Wissenschaftler
    pub wrk_idleable: [i32; 11],   // Arbeiter in laufenden Gebaeuden mit Rang < 10*i (koennten stillgelegt werden)
    pub before_ore: i32,   // vom Ziel vorgemerkt (vormerkungen())
    pub before_rare: i32,   // vom Ziel vorgemerkt (vormerkungen())
    pub before_for: &'static str,
    /// Erz einer Vormerkung, das ueber die Speichergrenze hinaus nicht vorgemerkt wurde (op2-ki#24) -- zaehlt nur fuer den Wunsch
    /// nach einem Lager, haelt aber nichts fest
    pub before_over: i32,
    pub wrk_missing: i32,   // Arbeiter / Wissenschaftler, die fertigen (nicht stillgelegten) Gebaeuden fehlen
    pub sci_missing: i32,   // Arbeiter / Wissenschaftler, die fertigen (nicht stillgelegten) Gebaeuden fehlen
    pub unoccupied: [i32; 128],   // fertige Gebaeude je Typ ohne Arbeiter -- davon nicht noch eins bauen
    pub med_cap: i32,   // Gesamtkapazitaeten (nur laufende Gebaeude, HFL)
    pub leisure_cap: i32,   // Gesamtkapazitaeten (nur laufende Gebaeude, HFL)
    pub forum_cap: i32,   // Gesamtkapazitaeten (nur laufende Gebaeude, HFL)
    pub dirt_coverage: i32,   // % der angeschlossenen Gebaeude, die laufende DIRTs abdecken (10 je DIRT); GORF in Betrieb
    pub gorf_running: i32,   // % der angeschlossenen Gebaeude, die laufende DIRTs abdecken (10 je DIRT); GORF in Betrieb
    pub connected: i32,   // % der angeschlossenen Gebaeude, die laufende DIRTs abdecken (10 je DIRT); GORF in Betrieb
    pub kits_factory: i32,   // fertige Bausaetze in der Strukturfabrik, die auf einen ConVec warten
    pub rare_saves: bool,   // die erwartete Seltenerz-Schmelze sammelt Erz: neue Kampffahrzeuge warten (ohne akute Bedrohung)
    pub ore_saves: bool,   // Rust (kampfModell): eine lohnende Erzschmelze sammelt Erz -- neue Kampffahrzeuge warten (ohne akute Bedrohung)
    pub claim: [Claim; 40],   // Ansprueche (arbeitErheben)
    pub n_claim: i32,   // Ansprueche (arbeitErheben)
}
impl Default for Situation {
    fn default() -> Self {
        Situation {
            bld: [0; 128],
            veh: [0; 128],
            kits_in_game: [0; 128],
            in_build: [0; 128],
            cc: 0,
            sf: 0,
            vf: 0,
            vfs: [0; 4],
            vf_count: 0,
            vf_running: 0,
            ore: 0,
            ore_max: 0,
            food: 0,
            food_net: 0,
            power_free: 0,
            people: 0,
            living_space: 0,
            sci: 0,
            rare: 0,
            rare_max: 0,
            wrk_free: 0,
            sci_free: 0,
            wrk_idleable: [0; 11],
            before_ore: 0,
            before_rare: 0,
            before_for: "-",
            before_over: 0,
            wrk_missing: 0,
            sci_missing: 0,
            unoccupied: [0; 128],
            med_cap: 0,
            leisure_cap: 0,
            forum_cap: 0,
            dirt_coverage: 0,
            gorf_running: 0,
            connected: 0,
            kits_factory: 0,
            rare_saves: false,
            ore_saves: false,
            claim: [Claim { typ: 0, rank: 0, amount: [0; 4], project: false }; 40],
            n_claim: 0,
        }
    }
}

// ---------------------------------------------------------------- weitere Strukturen der C++-KI
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Size { pub w: i32, pub h: i32 }

/// Rechteck (C++ struct Rechteck in op2_ki.hpp): Grundflaeche oben links, Groesse, Roehrenstutzen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rectangle { pub x0: i32, pub y0: i32, pub w: i32, pub h: i32, pub trim: bool }

#[derive(Clone, Copy, Debug, Default)]
pub struct StrengthValues { pub hp: i32, pub armor: i32, pub pen: i32, pub con: i32, pub reload: i32 }

#[derive(Clone, Copy, Debug)]
pub struct Balance {
    pub demand_ore: i32, pub demand_rare: i32,
    pub ore_stuck_at_rare: i32,
    pub bottleneck_ore: i32, pub bottleneck_rare: i32,
    pub route_ore: i32, pub route_rare: i32,
    pub driver: &'static str,
}
impl Default for Balance {
    fn default() -> Self { Balance { demand_ore: 0, demand_rare: 0, ore_stuck_at_rare: 0, bottleneck_ore: 0, bottleneck_rare: 0, route_ore: 0, route_rare: 0, driver: "-" } }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct OreChoice { pub typ: i32, pub benefit: f64 }

/// C++ struct Wahl { int typ; int bereich; char warum[200]; } -- warum als String.
#[derive(Clone, Debug, Default)]
pub struct Choice { pub typ: i32, pub area: i32, pub why: String }

#[derive(Clone, Copy, Debug)]
pub struct Urgency {
    pub colony: i32, pub target: i32, pub economy: i32, pub defense: i32, pub combat_research: i32,
    pub colony_reason: &'static str, pub economy_reason: &'static str,
}
impl Default for Urgency {
    fn default() -> Self { Urgency { colony: 0, target: 0, economy: 0, defense: 0, combat_research: 0, colony_reason: "-", economy_reason: "-" } }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BeaconsFind { pub best: Id, pub seen: i32, pub common: i32, pub free: i32, pub units: i32, pub bars: i32, pub value: f64, pub unsurveyed: Id }

#[derive(Clone, Copy, Debug, Default)]
pub struct Troop { pub carrier: i32, pub weapon: i32, pub count: i32 }

#[derive(Clone, Copy, Debug, Default)]
pub struct Forecast { pub id: i32, pub benefit: f64, pub cost: i32 }

/// Spur-Puffer (C++ struct Puffer): JSON-Zeile zusammensetzen, `schreiben` gibt sie an die Spur.
#[derive(Clone, Debug, Default)]
pub struct Buffer { pub b: String }
impl Buffer {
    /// p.roh(s)
    pub fn raw(&mut self, s: &str) { self.b.push_str(s); }
    /// p.f(fmt, ...) -- Aufrufer formatiert mit format!
    pub fn f(&mut self, s: &str) { self.b.push_str(s); }
    /// Text als JSON-String (Anfuehrungszeichen und Backslash maskiert)
    pub fn str(&mut self, s: &str) {
        self.b.push('"');
        for c in s.chars() { if c == '"' || c == '\\' { self.b.push('\\'); } self.b.push(c); }
        self.b.push('"');
    }
    pub fn write(&mut self, world: &mut dyn super::world::World) { world.ai_raw(&self.b); self.b.clear(); }
}

// netz:: (kleines Netz aus Datei), wie in C++
pub const FEATURE_VERSION: i32 = 1;
pub const MAX_A: usize = 96;
pub const MAX_WIDE: usize = 64;
pub const MAX_LAYER: usize = 4;
pub const MAX_OFF: usize = 4;
#[derive(Clone)]
pub struct Net {
    pub loaded: i32, pub tried: i32, pub a: i32, pub off: i32, pub layers: i32,
    pub lines: [i32; MAX_LAYER], pub columns: [i32; MAX_LAYER], pub tanh_: [i32; MAX_LAYER],
    pub mx: [f32; MAX_A], pub sx: [f32; MAX_A], pub my: [f32; MAX_OFF], pub sy: [f32; MAX_OFF],
    pub weights: Vec<[f32; MAX_A * MAX_WIDE]>,
    pub b: [[f32; MAX_WIDE]; MAX_LAYER],
}
impl Default for Net {
    fn default() -> Self {
        Net { loaded: 0, tried: 0, a: 0, off: 0, layers: 0, lines: [0; MAX_LAYER], columns: [0; MAX_LAYER], tanh_: [0; MAX_LAYER],
            mx: [0.0; MAX_A], sx: [0.0; MAX_A], my: [0.0; MAX_OFF], sy: [0.0; MAX_OFF], weights: vec![[0.0; MAX_A * MAX_WIDE]; MAX_LAYER], b: [[0.0; MAX_WIDE]; MAX_LAYER] }
    }
}
