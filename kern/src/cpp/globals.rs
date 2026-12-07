//! Globale Variablen der C++-KI (inline/static auf Namensraum-Ebene), je Thread: im Simulator laufen mehrere
//! Partien parallel, jede in einem Thread, beide Spieler nacheinander -- wie im Original ein Prozess je Partie.
//! `zuruecksetzen()` vor jeder neuen Partie.
//! Globals of the C++ AI as thread locals (one game per thread, like one process per game in the original).
#![allow(non_upper_case_globals, dead_code)]
use std::cell::{Cell, RefCell};

use super::state::{Claim, Parameter, MAX_PROJECT};

thread_local! {
    /// inline Parameter par[8]
    pub static PAR_TABLE: RefCell<[Parameter; 8]> = RefCell::new([Parameter::default(); 8]);
    /// inline const char* parameterText[8] (in der Mission eingebaute Stellschrauben)
    pub static PARAMETER_TEXT: RefCell<[Option<String>; 8]> = RefCell::new(Default::default());
    /// inline Anspruch g_vorhaben[8][MAX_VORHABEN]; inline int g_nVorhaben[8], g_vorhabenTick[8]
    pub static g_project: RefCell<[[Claim; MAX_PROJECT]; 8]> = RefCell::new([[Claim::default(); MAX_PROJECT]; 8]);
    pub static g_n_project: RefCell<[i32; 8]> = const { RefCell::new([0; 8]) };
    pub static g_project_tick: RefCell<[i32; 8]> = const { RefCell::new([0; 8]) };
    /// static int g_kraftSpieler = 1
    pub static g_strength_player: Cell<i32> = const { Cell::new(1) };
    /// inline int g_waffeBegonnen[8]
    pub static g_weapon_started: RefCell<[i32; 8]> = const { RefCell::new([0; 8]) };
    /// inline int g_platz[8][5][2]
    pub static g_site: RefCell<[[[i32; 2]; 5]; 8]> = const { RefCell::new([[[0; 2]; 5]; 8]) };
}

/// PAR(z): Stellschrauben des Spielers.
pub fn par(player: i32) -> Parameter { PAR_TABLE.with(|p| p.borrow()[(player & 7) as usize]) }

thread_local! {
    /// Faktor je Forschung (Nutzer 2026-11-19, Schritt 2: was bringt jede Forschung wirklich): "tf_<id>=f" in den
    /// Stellschrauben, je Spieler; fehlt er, gilt 1.0. Gewichtet den Nutzen der Forschung als Ziel in der Vorhersage.
    pub static tech_factors: std::cell::RefCell<[std::collections::HashMap<i32, f64>; 8]> = std::cell::RefCell::new(Default::default());
}
thread_local! {
    /// Forschungslinie (PAR zielTreue): zuletzt bestes Ziel je Spieler und Bereich (0 Kolonie, 1 Kampf, 2 Wirtschaft, 3 Raum)
    pub static g_line: std::cell::RefCell<[[i32; 4]; 8]> = const { std::cell::RefCell::new([[0; 4]; 8]) };
}
pub fn line_target(player: i32, area: i32) -> i32 { g_line.with(|l| l.borrow()[(player & 7) as usize][(area & 3) as usize]) }
pub fn line_set(player: i32, area: i32, id: i32) { g_line.with(|l| l.borrow_mut()[(player & 7) as usize][(area & 3) as usize] = id) }
pub fn tech_factor(player: i32, id: i32) -> f64 { tech_factors.with(|t| t.borrow()[(player & 7) as usize].get(&id).copied().unwrap_or(1.0)) }

pub fn reset() {
    tech_factors.with(|t| *t.borrow_mut() = Default::default());
    g_line.with(|l| *l.borrow_mut() = [[0; 4]; 8]);
    super::flow::reset_flow();
    super::research::reset_research();
    super::expansion::reset_expansion();
    PAR_TABLE.with(|p| *p.borrow_mut() = [Parameter::default(); 8]);
    g_project.with(|v| *v.borrow_mut() = [[Claim::default(); MAX_PROJECT]; 8]);
    g_n_project.with(|v| *v.borrow_mut() = [0; 8]);
    g_project_tick.with(|v| *v.borrow_mut() = [0; 8]);
    g_strength_player.with(|v| v.set(1));
    g_weapon_started.with(|v| *v.borrow_mut() = [0; 8]);
    g_site.with(|v| *v.borrow_mut() = [[[0; 2]; 5]; 8]);
    // Alle uebrigen Thread-Locals der Partie (sonst erbt die naechste Partie im selben Thread Caches, Konvois, Mauer-
    // Warteschlangen und Befehle der vorigen). Reported-by: Bufke (GitHub fefi-byte/op2-ki#2).
    // Bleiben bewusst: Umgebungs-Schalter (einmal je Thread gelesen), feste Tabellen (tb.rs), Zeitmessung OP2KI_PROFIL
    // (summiert ueber alle Partien des Threads) und die offene Befehlsdatei OP2KI_BEFEHLE.
    PARAMETER_TEXT.with(|t| *t.borrow_mut() = Default::default());
    super::routes::reset();
    super::troop_plan::reset();
    super::net_source::reset();
    super::data::reset();
    super::mode::reset_mode();
    super::order::reset_order();
    super::registration::reset_registration();
    super::combat::reset_combat();
    super::build::reset_net();
    super::helpers::reset_paths();
    super::helpers::reset_strength();
    super::planning::reset_site_choice();
    super::base_world::reset_sight();
}
