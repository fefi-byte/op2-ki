//! Missionen lernen aus ihren Verlusten: aus geschickter Kampfkraft s und Verlust L die Abwehr zurueckrechnen, die
//! tatsaechlich da war (Lanchester rueckwaerts: L = s (1 - sqrt(1 - (dd/s)^2))  =>  dd = s sqrt(1 - (1 - L/s)^2)),
//! je Missionsart gegen die Schaetzung summieren. Korrektur = (Vorwissen + gemessen) / (Vorwissen + geschaetzt).
use super::*;

/// Gewicht des Vorwissens in Kampfkraft (so viel geschaetzte Abwehr, bis die Messung gleich viel zaehlt)
const PRIOR_KNOWLEDGE: f64 = 40.0;

fn prior_knowledge(sp: i32, kind: i32) -> f64 {
    let pm = par(sp);
    match kind { RAID => pm.mission_corr_raid, DECISION => pm.mission_corr_decision, DEFENSE => pm.mission_corr_defense, _ => pm.mission_corr_hold }
}

/// Faktor auf die geschaetzte Abwehr fuer eine Missionsart (1 ohne missionLernen)
pub fn correction(z: &State, kind: i32) -> f64 {
    if par(z.player).mission_learn <= 0.0 { return 1.0; }
    let a = kind.clamp(0, 7) as usize;
    let k = prior_knowledge(z.player, kind);
    ((k * PRIOR_KNOWLEDGE + z.miss_learn_is[a]) / (PRIOR_KNOWLEDGE + z.miss_learn_exp[a])).clamp(0.3, 5.0)
}

/// Abwehr, die zum Verlust L bei geschickter Kraft s passt; aufgerieben (L >= s): mindestens s
pub fn measured_defense(s: f64, l: f64) -> f64 {
    if s <= 0.0 { return 0.0; }
    if l >= s { return s; }
    let q = 1.0 - l.max(0.0) / s;
    s * (1.0 - q * q).max(0.0).sqrt()
}

/// Am Missionsende: Messung buchen und melden
pub fn book(world: &mut dyn World, z: &mut State, i: usize, kw_rest: i32) {
    let s = z.miss_kw_start[i] as f64;
    if s <= 0.0 { return; }
    let l = (s - kw_rest as f64).max(0.0);
    let is = measured_defense(s, l);
    let a = z.miss_kind[i].clamp(0, 7) as usize;
    z.miss_learn_is[a] += is; z.miss_learn_exp[a] += z.miss_dd[i];
    let f = correction(z, z.miss_kind[i]);
    let (x, y) = (z.miss_x[i], z.miss_y[i]);
    notify(world, z, "lernen", mapNone, x, y, &format!("Missionslernen {}: geschickt {:.0}, verloren {:.0} -> Abwehr gemessen {:.1}, geschaetzt {:.1}; Summe {:.0}/{:.0}, Faktor {:.2}",
          kind_name(z.miss_kind[i]), s, l, is, z.miss_dd[i], z.miss_learn_is[a], z.miss_learn_exp[a], f));
}
