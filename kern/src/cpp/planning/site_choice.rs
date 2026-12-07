//! Platzwahl der Kolonie (Rollen-Umbau Schritt 5, vorher hilfen/platz.rs): wohin ein Gebaeude kommt -- Drehbuch, Bezirke,
//! Bebauungsplan, am Roehrenstutzen, fern. Dazu die Hindernisse mit dem, was die Kolonie freihaelt.
use super::*;

/// Alle eigenen Gebaeude und geplanten Plaetze (hilfen::hindernisseBasis) und dazu, was die Kolonie freihaelt: den
/// reservierten Platz des Raumhafens samt Festungsrand (Missionsmodus) und die reservierten Plaetze des Bebauungsplans.
/// C++: int hindernisse(const Zustand& z, Rechteck* out, int max)  (op2_ki.hpp:764)
pub fn obstacles(world: &mut dyn World, z: &State, out: &mut [Rectangle], max: i32) -> i32 {
    let mut n = obstacles_base(world, z, out, max);
    // Missionsmodus: reservierter Platz des Raumhafens samt Festungsrand
    if n < max { if let Some(r) = super::super::districts::spaceport_reserve(world, z) { out[n as usize] = r; n += 1; } }
    // Bebauungsplan (Rust): reservierte Plaetze sind fuer andere Gebaeude belegt (ohne Stutzen -- dort steht noch nichts)
    for q in super::super::preplan::reserved(z) {
        if n >= max { break; }
        out[n as usize] = Rectangle { x0: q.x0, y0: q.y0, w: q.w, h: q.h, trim: false };
        n += 1;
    }
    n
}

thread_local! { static WITHOUT_PLAN: std::cell::Cell<bool> = std::cell::Cell::new(false); }
/// Aussenposten der Mission: Plaetze ohne den Bebauungsplan der Hauptbasis waehlen (sonst landet die Schmelze daheim)
pub fn without_plan(an: bool) { WITHOUT_PLAN.with(|c| c.set(an)); }
pub fn reset_site_choice() { WITHOUT_PLAN.with(|c| c.set(false)); }

/// Bauplatz fuer `typ` waehlen: Drehbuch, Bezirke, Bebauungsplan (grosse Gebaeude), am Roehrenstutzen, fern (PAR platzFern),
/// Plan als Rueckfall. Liefert den Platz-Eintrag in z.plaetze oder -1. Rust 2026-11-18 aufgeteilt (Verhalten gleich).
/// C++: int platzWaehlen(Zustand& z, int typ)  (op2_ki.hpp:882)
pub fn site_choose(world: &mut dyn World, z: &mut State, typ: i32) -> i32 {
    // Drehbuch der Mission: Gebaeude mit befohlenem Ort
    if let Some(i) = super::super::order::site_wish(world, z, typ) { return i; }
    let plan_allowed = !WITHOUT_PLAN.with(|c| c.get());
    // Missionsmodus (PAR bezirke): die Hauptbasis waechst in Bezirken (bezirke.rs); Kern, Tuerme und Minen wie bisher
    if par(z.player).districts >= 0.5 && typ != mapGuardPost && typ != mapCommonOreMine && typ != mapRareOreMine {
        if plan_allowed && typ == mapSpaceport { if let Some(i) = super::super::districts::spaceport_site(world, z, typ) { return i; } }
        if plan_allowed { if let Some(i) = super::super::districts::site(world, z, typ) { return i; } }
        // Kern (und die zweite Basis): luftig mit kurzen Roehren
        if par(z.player).core_air > 0.0 { if let Some(i) = super::super::districts::core_site(world, z, typ) { return i; } }
    }
    // Bebauungsplan (Rust): grosse Gebaeude zuerst auf ihren reservierten Platz; kleine nehmen weiter den besten
    // Stutzenplatz (kuerzeste Roehre, dicht an der Mitte) und weichen nur auf Planplaetze aus, wenn sonst nichts frei ist.
    let large = { let g = footprint(world, typ); g.w * g.h > 6 };
    if plan_allowed && large && typ != mapCommonOreMine && typ != mapRareOreMine && typ != mapGuardPost {
        if let Some((x0, y0)) = super::super::preplan::off_plan(world, z, typ) {
            let i = site_entry(world, z, typ, x0, y0);
            if i >= 0 { notify(world, z, "plan", typ, x0, y0, &format!("Platz aus dem Bebauungsplan ({},{})", x0, y0)); }
            return i;
        }
    }
    // static Rechteck hin[160] -> lokaler Puffer
    let mut there = [Rectangle::default(); 160];
    let n_obstacles = obstacles(world, z, &mut there, 160);
    let (mut found, mut best_x, mut best_y, rejected, reason) = site_at_trim(world, z, typ, &there, n_obstacles);
    // Erweiterung (Rust, PAR.platzFern): kein Platz am Stutzen -> naechster freier Platz im Umkreis; anschluss() legt die Roehre.
    // Enge Basis (mp2_05: Ecke zwischen Klippen) bekam sonst nie Grosslabor und Fahrzeugfabrik.
    if !found && par(z.player).site_far > 0.0 && has_trim(world, typ) && typ != mapCommandCenter {
        if let Some((x, y)) = site_far_search(world, z, typ, &there, n_obstacles) { found = true; best_x = x; best_y = y; }
    }
    if plan_allowed && !found && !large && super::super::preplan::an(z) && !super::super::preplan::paused() && typ != mapGuardPost {
        if let Some((x0, y0)) = super::super::preplan::off_plan(world, z, typ) {
            let i = site_entry(world, z, typ, x0, y0);
            if i >= 0 { notify(world, z, "plan", typ, x0, y0, &format!("Platz aus dem Bebauungsplan ({},{}) -- sonst keiner frei", x0, y0)); }
            return i;
        }
    }
    if plan_allowed && !found && super::super::preplan::an(z) && !super::super::preplan::paused() {
        // Bebauungsplan: die Reservierungen lenken nur um, sie sperren nie ganz -- ohne sie noch einmal suchen (der Plan
        // stellt sich beim naechsten Durchlauf um das neue Gebaeude herum neu auf).
        super::super::preplan::pause(true);
        let i = site_choose(world, z, typ);
        super::super::preplan::pause(false);
        if i >= 0 { super::super::preplan::new_plan(z); }
        return i;
    }
    if !found {
        if rare(world, z, 6, 1000) {
            let (bx, by) = (z.bx, z.by);
            notify(world, z, "fehler", typ, bx, by, &format!("kein Bauplatz mit Anschluss ({} verworfen, zuletzt: {})", rejected, reason));
        }
        return -1;
    }
    site_entry(world, z, typ, best_x, best_y)
}

/// Am Stutzen eines vorhandenen/geplanten Gebaeudes (immer 1 Kachel Abstand); Kommandozentrale nah an der Mitte,
/// Kraftwerke im Ring um die Mitte (Tokamak feindabgewandt). Liefert (gefunden, x, y, verworfen, letzter Grund).
pub fn site_at_trim(world: &mut dyn World, z: &mut State, typ: i32, there: &[Rectangle; 160], n_obstacles: i32) -> (bool, i32, i32, i32, &'static str) {
    let g = footprint(world, typ);
    let mut reason: &'static str = "";
    let mut rejected = 0;
    let mut best_x = 0; let mut best_y = 0;
    let mut best_score: i32 = 1 << 30;
    let mut found = false;
    {
        let zr: &State = &*z;
        // Gebaeude fuer die Explosionsstrafe einmal statt je Ort holen (op2-ki#34)
        let expl_rr = explosions_rectangles(world, zr, typ);
        let mut check = |world: &mut dyn World, x0: i32, y0: i32, mut score: i32| {
            if score >= best_score { return; }
            if !site_free(world, zr, x0, y0, g.w, g.h, there, n_obstacles, &mut reason) { rejected += 1; return; }
            score += explosions_penalty_off(&expl_rr, x0, y0, g.w, g.h);
            if score >= best_score { return; }
            best_score = score; best_x = x0; best_y = y0; found = true;
        };
        let (mx, my) = (zr.bx, zr.by);
        // Kraftwerke auf die feindabgewandte Seite
        let (mut fux, mut fuy) = (0.0f64, 0.0f64);
        let behind = typ == mapTokamak && zr.enemy_notified != 0;
        if behind { enemy_direction(world, zr, mx, my, &mut fux, &mut fuy); }
        if !has_trim(world, typ) || typ == mapCommandCenter {
            // Kommandozentrale: so nah wie moeglich an die Basismitte. Kraftwerke: Ring um die Mitte.
            for dy in -12..=12 {
                for dx in -12..=12 {
                    let (x0, y0) = (mx + dx - g.w / 2, my + dy - g.h / 2);
                    let d2 = dx * dx + dy * dy;
                    let mut w: i32;
                    if typ == mapCommandCenter { w = d2; }
                    else { let d = if d2 > 0 { d2 } else { 0 }; w = (d - 49) * (d - 49) / 8 + d / 4; }  // Ring um ~7
                    if behind { w += (40.0 * (dx as f64 * fux + dy as f64 * fuy)) as i32; }             // zum Feind hin teurer
                    check(world, x0, y0, w);
                }
            }
        } else {
            // Gebaeude mit Anschluss: an einen Stutzen eines vorhandenen/geplanten Gebaeudes, oder mit dem
            // eigenen Stutzen an dessen Seite -- immer genau 1 Kachel Abstand.
            let value = |world: &mut dyn World, x0: i32, y0: i32, alignment: i32| -> i32 {
                let (cx, cy) = (x0 + g.w / 2, y0 + g.h / 2);
                distance2(world, cx, cy, mx, my) * 4 + alignment
            };
            for i in 0..n_obstacles as usize {
                let a = there[i];
                if !a.trim { continue; }
                let (acx, acy) = (a.x0 + a.w / 2, a.y0 + a.h / 2);
                // rechts von A (A's rechter Stutzen trifft unsere linke Seite)
                for y0 in (acy - g.h + 1)..=acy {
                    let v = value(world, a.x0 + a.w + 1, y0, (y0 - a.y0).abs());
                    check(world, a.x0 + a.w + 1, y0, v);
                }
                // unter A (A's unterer Stutzen trifft unsere Oberseite)
                for x0 in (acx - g.w + 1)..=acx {
                    let v = value(world, x0, a.y0 + a.h + 1, (x0 - a.x0).abs());
                    check(world, x0, a.y0 + a.h + 1, v);
                }
                // links von A (unser rechter Stutzen trifft A's linke Seite)
                for y0 in (a.y0 - g.h / 2)..=(a.y0 + a.h - 1 - g.h / 2) {
                    let v = value(world, a.x0 - 1 - g.w, y0, (y0 - a.y0).abs());
                    check(world, a.x0 - 1 - g.w, y0, v);
                }
                // ueber A (unser unterer Stutzen trifft A's Oberseite)
                for x0 in (a.x0 - g.w / 2)..=(a.x0 + a.w - 1 - g.w / 2) {
                    let v = value(world, x0, a.y0 - 1 - g.h, (x0 - a.x0).abs());
                    check(world, x0, a.y0 - 1 - g.h, v);
                }
            }
        }
    }
    (found, best_x, best_y, rejected, reason)
}

/// Erweiterung (Rust, PAR platzFern): kein Platz am Stutzen -> naechster freier Platz im Umkreis; anschluss() legt die
/// Roehre. Neues Modell: jeder Platz traegt die Laenge seines Anschlusses ans Netz.
pub(super) fn site_far_search(world: &mut dyn World, z: &mut State, typ: i32, there: &[Rectangle; 160], n_obstacles: i32) -> Option<(i32, i32)> {
    let g = footprint(world, typ);
    let r = par(z.player).site_far as i32;
    let (mx, my) = (z.bx, z.by);
    let mut best = (1i32 << 30, 0, 0);
    // Die Roehre kostet Zeit (der Earthworker legt sie Kachel fuer Kachel) -- jeder Platz traegt die Laenge seines
    // Anschlusses ans Netz, nicht nur den Abstand zur Mitte.
    // nur im Fenster um die Basis wie der Bebauungsplan (op2-ki#47: auf 1024x512 sonst bis 20 ms je Platzwahl)
    let _prof = super::helpers::profile::scope("ki::raster/platzFern");
    let win = super::super::preplan::Window::around(z, r + super::super::preplan::WINDOW_MARGIN);
    let dist = super::build::net_distance_in(world, z, there, n_obstacles, Some(win));
    let tile = par(z.player).tube_tile;
    let bb = grid_size(z).0;
    let expl_rr = explosions_rectangles(world, z, typ);   // einmal statt je Ort (op2-ki#34)
    for dy in -r..=r { for dx in -r..=r {
        let d2 = dx * dx + dy * dy;
        if d2 > r * r || d2 >= best.0 { continue; }
        let (x0, y0) = (mx + dx - g.w / 2, my + dy - g.h / 2);
        let a = &dist;
        // kuerzester Anschluss ueber eine Seitenkachel der Grundflaeche
        let rr = Rectangle { x0, y0, w: g.w, h: g.h, trim: true };
        let mut m = i32::MAX;
        for y in (y0 - 1)..=(y0 + g.h) { for x in (x0 - 1)..=(x0 + g.w) {
            if x < 0 || y < 0 || x >= bb || y * bb + x >= a.len() as i32 { continue; }
            if !super::build::at_footprint(world, &rr, x, y) { continue; }
            let v = a[(y * bb + x) as usize];
            if v >= 0 && v < m { m = v; }
        } }
        if m == i32::MAX { continue; } // vom Netz aus nicht zu erreichen
        let in_advance = d2 + (m as f64 * tile) as i32;
        if in_advance >= best.0 { continue; }
        let mut cause: &'static str = "";
        if !site_free(world, z, x0, y0, g.w, g.h, there, n_obstacles, &mut cause) { continue; }
        let w = in_advance + explosions_penalty_off(&expl_rr, x0, y0, g.w, g.h);
        if w < best.0 { best = (w, x0, y0); }
    } }
    if best.0 < (1 << 30) {
        let (best_x, best_y) = (best.1, best.2);
            notify(world, z, "bau", typ, best_x, best_y, &format!("kein Platz am Roehrenstutzen -- Platz {},{} ohne Anschluss, die Roehre folgt", best_x, best_y));
        return Some((best_x, best_y));
    }
    None
}
