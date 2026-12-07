//! Feldherr (Nutzer 2026-11-19, PAR marschSammeln): auf dem Marsch zum Aufmarschpunkt regelmaessig sammeln. Die Truppe
//! faehrt den Weg in Etappen von PAR marschEtappe Kacheln; am Etappenpunkt warten die Vorderen, bis PAR marschAnteil der
//! Gruppe in PAR marschRadius Kacheln steht (oder die Etappenfrist ablaeuft), dann geht es weiter. Ohne das zog sich die
//! Truppe ueber die Karte und wurde einzeln aufgerieben (gemessen 2026-11-21: ml4_05 48 Fahrzeuge los, 2 am Aufmarsch).
use super::*;
use std::cell::RefCell;

/// Marsch einer Angriffsgruppe: Etappenpunkte (Kacheln), naechster Punkt, seit wann er gilt
#[derive(Clone, Default)]
struct March { points: Vec<(i32, i32)>, i: usize, since: i32, target: (i32, i32) }

thread_local! { static MARCH: RefCell<[[Option<March>; 2]; 8]> = RefCell::new(Default::default()); }

pub fn an(_z: &State) -> bool { true }   // marschSammeln fest

/// Neuer Angriff: alte Marschwege vergessen
/// Neue Partie im selben Thread: alle Spieler (globale::zuruecksetzen)
pub fn reset_march() { MARCH.with(|m| *m.borrow_mut() = Default::default()); }
pub fn reset(z: &State) { MARCH.with(|m| m.borrow_mut()[(z.player & 7) as usize] = [None, None]); }

/// Lebende Fahrzeuge der Gruppe (Kacheln)
fn places(world: &mut dyn World, z: &State, g: Group) -> Vec<(i32, i32)> {
    let mut v = Vec::new();
    for u in world.GroupEnumerator(g) {
        if !world.IsLive(u) || !world.IsVehicle(u) { continue; }
        let lo = world.Location(u); v.push((ed_x(world, z, lo), ed_y(world, z, lo)));
    }
    v
}

fn order(world: &mut dyn World, z: &State, g: Group, p: (i32, i32)) {
    let wait = Rect::new(engine(world, z, p.0 - 2, p.1 - 2), engine(world, z, p.0 + 2, p.1 + 2));
    let protection = Rect::new(engine(world, z, p.0 - 5, p.1 - 5), engine(world, z, p.0 + 5, p.1 + 5));
    guards(world, g, wait, &[protection], 1);
}

/// Ein Takt fuer Gruppe k (0 = angriff, 1 = angriff2) auf dem Weg zum Aufmarschpunkt `ziel`. true = noch unterwegs.
fn step(world: &mut dyn World, z: &mut State, k: usize, g: Group, target: (i32, i32), t: i32) -> bool {
    let sp = (z.player & 7) as usize;
    let spots = places(world, z, g);
    if spots.is_empty() { return false; }
    let pm = par(z.player);
    let leg = pm.march_leg.max(4.0) as usize;
    let radius = pm.march_radius.max(2.0) as i32;
    let old = MARCH.with(|m| m.borrow()[sp][k].clone());
    let mut m = match old {
        Some(m) if m.target == target => m,
        _ => {
            // Weg vom Schwerpunkt der Gruppe zum Aufmarschpunkt, Etappenpunkte alle `etappe` Wegkacheln
            let n = spots.len() as i32;
            let s = (spots.iter().map(|o| o.0).sum::<i32>() / n, spots.iter().map(|o| o.1).sum::<i32>() / n);
            let rs = super::super::routes::routes(world, z, s, target);
            let mut points: Vec<(i32, i32)> = Vec::new();
            if let Some(r) = rs.first() {
                let mut j = leg;
                while j + leg / 2 < r.path.len() { points.push(r.path[j]); j += leg; }
            }
            if !points.is_empty() {
                notify(world, z, "kampf", mapLynx, target.0, target.1, &format!("Feldherr: Marsch zum Aufmarsch in {} Etappen zu {} Kacheln (sammeln an jedem Etappenpunkt)", points.len() + 1, leg));
            }
            let m = March { points, i: 0, since: t, target };
            if let Some(&p) = m.points.first() { order(world, z, g, p); }
            m
        }
    };
    if m.i >= m.points.len() { MARCH.with(|x| x.borrow_mut()[sp][k] = Some(m)); return false; }
    let p = m.points[m.i];
    let there = spots.iter().filter(|o| distance2(world, o.0, o.1, p.0, p.1) <= radius * radius).count();
    // Frist je Etappe: Lynx ~50 Ticks je Kachel, dazu Zeit fuer die Nachzuegler
    let deadline = 600 + 80 * leg as i32;
    let together = there as f64 >= pm.march_share * spots.len() as f64;
    if together || t - m.since > deadline {
        m.i += 1; m.since = t;
        if m.i < m.points.len() { let q = m.points[m.i]; order(world, z, g, q); }
        else {
            // letzte Etappe: wie bisher an den Aufmarschpunkt
            order(world, z, g, target);
            if !together { notify(world, z, "kampf", mapLynx, p.0, p.1, &format!("Feldherr: Etappe {} nach Frist ({} von {} beisammen)", m.i, there, spots.len())); }
        }
    }
    let en_route = m.i < m.points.len();
    MARCH.with(|x| x.borrow_mut()[sp][k] = Some(m));
    en_route
}

/// Beide Angriffsgruppen marschieren lassen; true = mindestens eine ist noch unterwegs (der Aufmarsch wartet)
pub fn march(world: &mut dyn World, z: &mut State, t: i32) -> bool {
    let mut en_route = false;
    let (a1, a2) = (z.attack, z.attack2);
    let z1 = (z.deployment_x, z.deployment_y);
    let z2 = if z.deployment2_x != 0 { (z.deployment2_x, z.deployment2_y) } else { z1 };
    if step(world, z, 0, a1, z1, t) { en_route = true; }
    if z.attack2_at != 0 && step(world, z, 1, a2, z2, t) { en_route = true; }
    en_route
}
