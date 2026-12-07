//! Zuschauer-Kamera (OP2KI_KAMERA=1): Ansicht auf den heftigsten Kampf, ohne Spielzustand.
use super::*;
use super::super::*;
use super::{GROUP_MAX, SCAN_CYCLE, VALUE_WT, VALUE_LYNX, EMP_RADIUS, EMP_FLIGHT, EMP_DEPLOYMENT, BUILDING};

// Zuschauer-Kamera (Rust, nur mit Umgebungsvariable OP2KI_KAMERA): der lokale Spieler blickt auf den heftigsten Kampf.
// Kein Spielzustand -- CenterViewOn verschiebt nur die Ansicht, keine Zufallszahl, kein Befehl.
thread_local! {
    static CAMERA: std::cell::Cell<(i32, i32, i32, i32)> = const { std::cell::Cell::new((0, 0, 0, 0)) };   // x, y, Wertung, seit
}
pub fn reset_camera() { CAMERA.with(|k| k.set((0, 0, 0, 0))); }
pub fn camera(world: &mut dyn World, z: &State) {
    thread_local! { static AT: bool = std::env::var("OP2KI_KAMERA").is_ok_and(|v| v == "1"); }
    if !AT.with(|a| *a) { return; }
    let lp = world.LocalPlayer();
    if z.player != lp { return; }
    let t = world.Tick();
    if t % 40 >= CYCLE { return; }
    // Kampfeinheiten aller Spieler: Ort (Engine-Kacheln), Besitzer, Wert
    let mut e: Vec<(i32, i32, i32, i32)> = Vec::new();
    for p in 0..world.NoPlayers() {
        for u in world.PlayerVehicleEnum(p) {
            if !world.IsLive(u) { continue; }
            let w = combat_value(world, u);
            if w > 0 { let l = world.Location(u); e.push((l.x, l.y, p, w)); }
        }
        for u in world.PlayerBuildingEnum(p, mapGuardPost) {
            if world.IsLive(u) { let l = world.Location(u); e.push((l.x, l.y, p, combat_value(world, u).max(1))); }
        }
    }
    const R2: i32 = 9 * 9;
    // Wertung eines Punktes: die schwaechere Seite der zwei staerksten Gegner im Umkreis (umkaempft = beide da)
    let score = |x: i32, y: i32| -> (i32, i32, i32) {
        let mut per_player = [0i32; 8]; let (mut sx, mut sy, mut n) = (0, 0, 0);
        for &(ux, uy, p, w) in e.iter() {
            if (ux - x) * (ux - x) + (uy - y) * (uy - y) <= R2 { per_player[(p & 7) as usize] += w; sx += ux; sy += uy; n += 1; }
        }
        let mut s = per_player; s.sort_unstable_by(|a, b| b.cmp(a));
        if n == 0 { (0, x, y) } else { (s[1], sx / n, sy / n) }
    };
    let mut best = (0, 0, 0);
    for &(ux, uy, _, _) in e.iter() {
        let w = score(ux, uy);
        if w.0 > best.0 { best = w; }
    }
    let (kx, ky, combat_val, since) = CAMERA.with(|k| k.get());
    // beim laufenden Kampf bleiben, solange er nicht deutlich kleiner ist als der staerkste
    if combat_val > 0 {
        let now = score(kx, ky);
        if now.0 > 0 && (now.0 * 10 >= best.0 * 6 || t - since < 200) {
            CAMERA.with(|k| k.set((now.1, now.2, now.0, since)));
            world.CenterViewOn(lp, now.1, now.2);
            return;
        }
    }
    if best.0 > 0 {
        CAMERA.with(|k| k.set((best.1, best.2, best.0, t)));
        world.CenterViewOn(lp, best.1, best.2);
    } else if combat_val > 0 {
        // Kampf vorbei: zurueck zur eigenen Basis
        CAMERA.with(|k| k.set((0, 0, 0, t)));
        let b = engine(world, z, z.bx, z.by);
        world.CenterViewOn(lp, b.x, b.y);
    }
}
