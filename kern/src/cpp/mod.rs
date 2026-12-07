//! Die C++-KI (op2_ki.hpp) nach Rust uebertragen, Funktion fuer Funktion, gleiche Namen.
//! Alle Funktionen nehmen zuerst `w: &mut dyn Welt` (die OP2-API), dann die Parameter wie in C++.
//! The C++ AI translated function by function with the same names.
#![allow(non_upper_case_globals, dead_code, unused_variables, unused_mut, clippy::all)]
pub mod api;
pub mod globals;
pub mod tb;
pub mod world;
pub mod state;
pub mod helpers;
pub mod planning;
pub mod build;
pub mod ore;
pub mod combat;
pub mod research;
pub mod terrain;
pub mod expansion;
pub mod second_base;
pub mod founding;
pub mod districts;
pub mod wall;
pub mod preplan;
pub mod battle;
pub mod battle_net;
pub mod parallel;
pub mod pairing;
pub mod troop_plan;
pub mod net_source;
pub mod routes;
pub mod missions;
pub mod mode;
pub mod roles;
pub mod registration;
pub mod base_world;
pub mod purposes;
pub mod base_choice;
pub mod order;
pub mod data;
pub mod flow;

// Alle Module sehen einander (wie ein C++-Namensraum).
pub use api::*;
pub use globals::*;
pub use world::*;
pub use state::*;
pub use helpers::*;
pub use planning::*;
pub use build::*;
pub use ore::*;
pub use combat::*;
pub use research::*;
pub use flow::*;
