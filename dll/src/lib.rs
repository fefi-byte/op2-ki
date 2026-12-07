//! C-Schnittstelle der KI fuer die Missions-DLL (LoadLibrary "op2ki.dll", cdecl). Die Mission gibt die OP2-API als
//! Funktionszeiger (extern_world::Api), setzt die Stellschrauben je Spieler, ruft einmal ki2_start und dann jeden Tick
//! ki2_schritt. Die Exportnamen (ki_*, ki2_*) bleiben deutsch: aeltere Missions-DLLs rufen sie so.
//! C interface of the AI for the mission DLL. Export names stay as they are so older mission DLLs keep working.
mod extern_world;
use op2ki::cpp::{self, state::State};

/// Version der C-Schnittstelle (die Mission schreibt sie ins Log).
#[no_mangle]
pub extern "C" fn ki_abi() -> i32 { op2ki::ABI }

/// Eine KI-Instanz: die OP2-API der Mission und je Spieler ein Zustand.
pub struct Ai2 { world: extern_world::ExternWorld, z: Vec<(i32, Box<State>)> }

#[no_mangle]
pub extern "C" fn ki2_neu(api: extern_world::Api) -> *mut Ai2 {
    cpp::globals::reset();
    Box::into_raw(Box::new(Ai2 { world: extern_world::ExternWorld::new(api), z: Vec::new() }))
}

/// Eingebaute Stellschrauben der Mission (ki::parameterText[spieler], "name=wert" je Zeile).
/// # Safety
/// `text` zeigt auf `n` Bytes.
#[no_mangle]
pub unsafe extern "C" fn ki2_parameter(_h: *mut Ai2, player: i32, text: *const u8, n: i32) {
    if text.is_null() || n < 0 || !(0..8).contains(&player) { return; }
    let t = String::from_utf8_lossy(std::slice::from_raw_parts(text, n as usize)).into_owned();
    cpp::globals::PARAMETER_TEXT.with(|p| p.borrow_mut()[player as usize] = Some(t));
}

/// ki::start fuer einen Spieler.
/// # Safety
/// `h` stammt aus `ki2_neu`.
#[no_mangle]
pub unsafe extern "C" fn ki2_start(h: *mut Ai2, player: i32, ux: i32, uy: i32, width: i32, height: i32, x: i32, y: i32,
    equipment: i32, target: i32, start_stage: i32, target_value: i32) {
    let Some(k) = h.as_mut() else { return };
    let mut z = State::null();
    k.world.new_entry();
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        cpp::start(&mut k.world, &mut z, player, cpp::world::Loc::new(ux, uy), width, height, x, y, equipment != 0, target, start_stage, target_value);
    }));
    if r.is_err() { op2ki::cpp::world::World::log_line(&mut k.world, &format!("Rust-KI 2: Absturz in start (Spieler {player})")); }
    k.z.retain(|(p, _)| *p != player);
    k.z.push((player, z));
}

/// ki::schritt fuer einen Spieler (jeden Tick aus AIProc).
/// # Safety
/// `h` stammt aus `ki2_neu`.
#[no_mangle]
pub unsafe extern "C" fn ki2_schritt(h: *mut Ai2, player: i32) {
    let Some(k) = h.as_mut() else { return };
    let Ai2 { world, z } = k;
    let Some((_, zs)) = z.iter_mut().find(|(p, _)| *p == player) else { return };
    cpp::globals::g_strength_player.with(|g| g.set(player));
    world.new_entry();
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cpp::step(world, zs)));
    if let Err(e) = r {
        let m = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
        op2ki::cpp::world::World::log_line(world, &format!("Rust-KI 2: Absturz in schritt (Spieler {player}): {m}"));
    }
}

/// Befehl der Mission waehrend des Spiels (op2ki::befehl, Text "name=wert" je Zeile): Drehbuch-Phase, Angriff,
/// Verteidigung, Rolle, Stellschrauben -- siehe kern/src/cpp/order.rs.
/// # Safety
/// `h` stammt aus `ki2_neu`; `text` hat `n` Bytes.
#[no_mangle]
pub unsafe extern "C" fn ki2_befehl(h: *mut Ai2, player: i32, text: *const u8, n: i32) {
    let Some(k) = h.as_mut() else { return };
    if text.is_null() || n < 0 { return; }
    let t = String::from_utf8_lossy(std::slice::from_raw_parts(text, n as usize)).into_owned();
    let Ai2 { world, z } = k;
    let Some((_, zs)) = z.iter_mut().find(|(p, _)| *p == player) else { return };
    cpp::globals::g_strength_player.with(|g| g.set(player));
    world.new_entry();
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cpp::order::order(world, zs, &t)));
    if r.is_err() { op2ki::cpp::world::World::log_line(world, &format!("Rust-KI 2: Absturz in befehl (Spieler {player})")); }
}

/// Rueckmeldung an die Mission (op2ki::status): Phase fertig, Angriffsstand, Angriff auf die Basis ... (order::status)
/// # Safety
/// `h` stammt aus `ki2_neu`.
#[no_mangle]
pub unsafe extern "C" fn ki2_status(h: *mut Ai2, player: i32, code: i32) -> i32 {
    let Some(k) = h.as_mut() else { return 0 };
    let Ai2 { world, z } = k;
    let Some((_, zs)) = z.iter_mut().find(|(p, _)| *p == player) else { return 0 };
    cpp::globals::g_strength_player.with(|g| g.set(player));
    world.new_entry();
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cpp::order::status(world, zs, code))).unwrap_or(0)
}

/// Partie-Ende: gibt die Instanz aus `ki2_neu` frei und setzt den Partie-Zustand des Threads zurueck. Danach ruft
/// op2ki.dll nichts mehr in der Mission auf. Die Mission ruft das beim Entladen (DLL_PROCESS_DETACH nach FreeLibrary)
/// und darf op2ki.dll danach per FreeLibrary entladen -- so bleibt die DLL nach dem Missionsende nicht bis zum
/// Spielende gesperrt. op2ki.dll startet keine Threads; beim Entladen laufen nur Destruktoren der Thread-Locals.
/// End of game: frees the instance from `ki2_neu` and resets the thread's game state. Afterwards op2ki.dll calls nothing
/// in the mission any more; the mission may then unload op2ki.dll with FreeLibrary (see op2ki::ende in op2ki.hpp).
/// # Safety
/// `h` stammt aus `ki2_neu` und wird danach nicht mehr benutzt (null wird ignoriert).
#[no_mangle]
pub unsafe extern "C" fn ki2_ende(h: *mut Ai2) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if !h.is_null() { drop(Box::from_raw(h)); }
        cpp::globals::reset();
    }));
}
