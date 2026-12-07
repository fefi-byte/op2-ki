//! Missionen statt festem Basisangriff (Nutzer 2026-11-18, PAR missionen). Die KI waehlt ihre Ziele selbst: Ueberfall
//! (Hit-and-Run auf Wirtschaft), Gebiet halten (Erzfelder/Baken, Paesse/Zugaenge, Vorposten vor der Feindbasis),
//! Entscheidungsschlag (Zentrale/Strukturfabrik) und Abwehr. Jede Mission wird in derselben Waehrung bewertet -- Erz ueber
//! den Horizont (Zielwert, Erzfluss, Verluste) -- und bekommt die Kampfkraft, die sie vor Ort braucht. Es gibt keine
//! Reserve: alles, was die Fabrik baut, kommt in den Pool und von dort in Missionen ("an die Front").
use super::*;

mod execute;
mod candidates;
mod learn;
pub use execute::*;
pub use candidates::*;

pub const RAID: i32 = 1;
pub const HOLD_ORE: i32 = 2;
pub const HOLD_PASS: i32 = 3;
pub const OUTPOST: i32 = 4;
pub const DECISION: i32 = 5;
pub const DEFENSE: i32 = 6;
/// Erz je Kampfwert-Punkt (Laser-Lynx: Kampfwert 5, rund 750 Erz) -- rechnet Kampfkraft in die gemeinsame Waehrung um
pub const ORE_PER_KW: f64 = 150.0;
const CHOICE_CYCLE: i32 = 1000;

pub fn kind_name(a: i32) -> &'static str {
    match a { RAID => "Ueberfall", HOLD_ORE => "Erz halten", HOLD_PASS => "Pass halten", OUTPOST => "Vorposten",
              DECISION => "Entscheidungsschlag", DEFENSE => "Abwehr", _ => "?" }
}

pub fn an(z: &State) -> bool { par(z.player).missions >= 0.5 }

/// Kampfwert und Erzwert der lebenden Kaempfer einer Gruppe, dazu ihr Schwerpunkt (Kacheln) und die Anzahl
pub fn groups_situation(world: &mut dyn World, z: &State, g: Group) -> (i32, i32, (i32, i32), i32) {
    let (mut combat_val, mut ore, mut sx, mut sy, mut n) = (0, 0, 0, 0, 0);
    for u in world.GroupEnumerator(g) {
        if !world.IsLive(u) || !fighters(world, u) { continue; }
        combat_val += combat_value(world, u); ore += super::troop_plan::veh_value(world, u);
        let lo = world.Location(u); sx += ed_x(world, z, lo); sy += ed_y(world, z, lo); n += 1;
    }
    (combat_val, ore, if n > 0 { (sx / n, sy / n) } else { (z.bx, z.by) }, n)
}

/// Sammelpunkt des Pools: vor der eigenen Basis, zum Feind hin
pub fn pool_point(world: &mut dyn World, z: &State) -> (i32, i32) {
    let (mut ux, mut uy) = (0.0f64, 0.0f64);
    enemy_direction(world, z, z.bx, z.by, &mut ux, &mut uy);
    ((z.bx as f64 + ux * 8.0 + 0.5) as i32, (z.by as f64 + uy * 8.0 + 0.5) as i32)
}

/// Alle Kaempfer aus Wache, Sammelgruppe und Reserve in den Pool; der Pool wartet am Sammelpunkt
fn pool_fill(world: &mut dyn World, z: &mut State) {
    if z.miss_pool_at == 0 {
        z.miss_pool = world.CreateFightGroup(z.player); z.miss_pool_at = 1;
        let (px, py) = pool_point(world, z);
        let r = Rect::new(engine(world, z, px - 2, py - 2), engine(world, z, px + 2, py + 2));
        let g = Rect::new(engine(world, z, px - 8, py - 8), engine(world, z, px + 8, py + 8));
        let pool = z.miss_pool;
        guards(world, pool, r, &[g], 1);
    }
    for source in [z.guard, z.gather, z.intervene] {
        for u in world.GroupEnumerator(source) {
            if !world.IsLive(u) || !fighters(world, u) || world.GetCurAction(u) != moDone { continue; }
            if world.TotalUnitCount(z.miss_pool) >= 32 { return; }
            world.RemoveUnit(source, u); world.TakeUnit(z.miss_pool, u);
        }
    }
}

/// Je Kampftakt: Pool fuellen, laufende Missionen fuehren, alle WAHL_TAKT Ticks neue Missionen waehlen, Rest an die Front
pub fn lead(world: &mut dyn World, z: &mut State, l: &Situation, t: i32) {
    pool_fill(world, z);
    for i in 0..8 { if z.miss_kind[i] != 0 { mission_step(world, z, i, t); } }
    if t >= z.miss_next {
        z.miss_next = t + CHOICE_CYCLE;
        let cands = candidates(world, z, l, t);
        if data::an() {   // Datensammler, nur beobachten
            let cand_rows: Vec<(i32, i32, i32, f64, f64, f64, i32)> = cands.iter().map(|k| (k.kind, k.x, k.y, k.value, k.loss, k.net, k.target_count)).collect();
            data::candidates(world, z, l, &cand_rows);
        }
        allocate(world, z, t, &cands);
    }
    rest_at_the_front(world, z, t);
}

fn free(z: &State) -> Option<usize> { (0..8).find(|&i| z.miss_kind[i] == 0) }

fn active(z: &State) -> usize { (0..8).filter(|&i| z.miss_kind[i] != 0).count() }

/// Kandidaten nach Wertung je verlangter Kraft; starten, solange der Pool die verlangte Kraft hat. Abwehr verdraengt
/// die schwaechste Halten-Mission, wenn kein Platz ist.
fn allocate(world: &mut dyn World, z: &mut State, t: i32, cands: &[Candidate]) {
    let max = par(z.player).mission_max.max(1.0) as usize;
    let mut row: Vec<&Candidate> = cands.iter().filter(|k| k.net > 0.0).collect();
    row.sort_by(|a, b| (b.net / b.target_count.max(5) as f64).partial_cmp(&(a.net / a.target_count.max(5) as f64)).unwrap_or(std::cmp::Ordering::Equal));
    // einmal je Thread lesen (wie OP2KI_PROFIL/OP2KI_KAMERA), nicht je Schritt -- Bufke, GitHub fefi-byte/op2-ki#2
    thread_local! { static AT: bool = std::env::var("OP2KI_MISSION_SPUR").is_ok(); }
    if AT.with(|a| *a) {
        let pool = z.miss_pool; let (car, _, _, pn) = groups_situation(world, z, pool);
        let txt: Vec<String> = row.iter().take(6).map(|k| format!("{} {},{} netto {:.0} soll {}", kind_name(k.kind), k.x, k.y, k.net, k.target_count)).collect();
        notify(world, z, "diagnose", mapNone, 0, 0, &format!("Missionswahl: {} Kandidaten ({} insgesamt), Pool {} Fahrzeuge / Kampfkraft {}, aktiv {}: {}", row.len(), cands.len(), pn, car, active(z), txt.join(" | ")));
    }
    for k in row {
        // schon eine Mission an diesem Ort?
        if (0..8).any(|i| z.miss_kind[i] != 0 && wrap_dx(z.miss_x[i] - k.x).pow(2) + (z.miss_y[i] - k.y).pow(2) <= 36) { continue; }
        // hoechstens 2 Halten-Missionen: lieber stark an wenigen Orten
        let hold = |a: i32| matches!(a, HOLD_ORE | HOLD_PASS | OUTPOST);
        if hold(k.kind) && (0..8).filter(|&i| hold(z.miss_kind[i])).count() >= 2 { continue; }
        let pool = z.miss_pool;
        let (car, _, _, pn) = groups_situation(world, z, pool);
        if pn == 0 { break; }
        if car < k.target_count { continue; }
        if active(z) >= max && !(car >= 2 * k.target_count && active(z) < 8) {
            // kein Platz: Abwehr oder eine klar bessere Mission (1,5-fache Wertung) verdraengt die schwaechste Halten-Mission
            let value = (k.net * 1000.0 / k.target_count.max(5) as f64) as i32;
            // Hysterese: nur Missionen, die schon 4000 Ticks laufen, und nur fuer die doppelte Wertung (Abwehr: immer)
            let victim = (0..8).filter(|&i| matches!(z.miss_kind[i], HOLD_ORE | HOLD_PASS | OUTPOST) && z.miss_phase[i] < 2 && t - z.miss_since[i] > 4000).min_by_key(|&i| z.miss_value[i]);
            match victim {
                Some(i) if k.kind == DEFENSE || value as f64 > 2.0 * z.miss_value[i] as f64 => {
                    let reason = format!("verdraengt von {} (Wertung {} gegen {})", kind_name(k.kind), value, z.miss_value[i]);
                    finish(world, z, i, t, &reason, false)
                }
                _ => continue,
            }
        }
        let Some(i) = free(z) else { break };
        start(world, z, i, t, k);
    }
}

/// Mission auf Platz i beginnen: Gruppe, Kaempfer aus dem Pool (die naechsten zum Ziel, bis zur verlangten Kraft)
fn start(world: &mut dyn World, z: &mut State, i: usize, t: i32, k: &Candidate) {
    if z.miss_group_at[i] == 0 { z.miss_group[i] = world.CreateFightGroup(z.player); z.miss_group_at[i] = 1; }
    let g = z.miss_group[i]; let pool = z.miss_pool;
    let mut us: Vec<(i32, Id, i32)> = Vec::new();
    for u in world.GroupEnumerator(pool) {
        if !world.IsLive(u) || !fighters(world, u) { continue; }
        let lo = world.Location(u); let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
        us.push((wrap_dx(x - k.x).pow(2) + (y - k.y).pow(2), u, combat_value(world, u)));
    }
    us.sort();
    let (mut combat_val, mut n) = (0, 0);
    for &(_, u, w) in us.iter() {
        if combat_val >= k.target_count || n >= 32 { break; }
        world.RemoveUnit(pool, u); world.TakeUnit(g, u); combat_val += w; n += 1;
    }
    let (_, ore, _, _) = groups_situation(world, z, g);
    z.miss_kind[i] = k.kind; z.miss_x[i] = k.x; z.miss_y[i] = k.y; z.miss_target[i] = k.target; z.miss_phase[i] = 0; z.miss_since[i] = t;
    z.miss_start[i] = ore.max(1); z.miss_target_count[i] = k.target_count; z.miss_dd[i] = k.dd; z.miss_kw_start[i] = combat_val; z.miss_value[i] = (k.net * 1000.0 / k.target_count.max(5) as f64) as i32; z.miss_order[i] = 0;
    notify(world, z, "kampf", mapLynx, k.x, k.y, &format!("Mission {}: {} bei {},{} -- {} (Wert {:.0}, erwarteter Verlust {:.0} Erz, verlangt Kampfkraft {}, mit {} Fahrzeugen / Kampfkraft {})",
          i, kind_name(k.kind), k.x, k.y, k.why, k.value, k.loss, k.target_count, n, combat_val));
    data::mission(world, z, k.kind, k.x, k.y, k.target_count, n, combat_val);   // Datensammler, nur beobachten
}

/// Mission beenden: Kaempfer zurueck in den Pool; erfolglos -> Ort fuer 6000 Ticks sperren
pub fn finish(world: &mut dyn World, z: &mut State, i: usize, t: i32, why: &str, unsuccessful: bool) {
    let g = z.miss_group[i]; let pool = z.miss_pool;
    let (combat_val, ore, _, n) = groups_situation(world, z, g);
    for u in world.GroupEnumerator(g) { world.RemoveUnit(g, u); if world.IsLive(u) { world.TakeUnit(pool, u); } }
    if unsuccessful {
        let k = (0..16).min_by_key(|&j| z.miss_lock_until[j]).unwrap_or(0);
        z.miss_lock_x[k] = z.miss_x[i]; z.miss_lock_y[k] = z.miss_y[i]; z.miss_lock_until[k] = t + 6000;
    }
    let (x, y) = (z.miss_x[i], z.miss_y[i]);
    notify(world, z, "kampf", mapLynx, x, y, &format!("Mission {} ({}) beendet nach {} Ticks: {} -- zurueck {} Fahrzeuge, Erzwert {} von {}",
          i, kind_name(z.miss_kind[i]), t - z.miss_since[i], why, n, ore, z.miss_start[i]));
    learn::book(world, z, i, combat_val);
    z.miss_kind[i] = 0;
}

/// Alles an die Front: was im Pool steht, geht an die laufende Mission mit dem groessten Fehlbedarf (ausser Abwehr/
/// Ueberfall, die starten mit ihrer Kraft); ohne Mission bleibt es am Sammelpunkt vor der Basis.
fn rest_at_the_front(world: &mut dyn World, z: &mut State, t: i32) {
    let pool = z.miss_pool;
    let (car, _, _, pn) = groups_situation(world, z, pool);
    if pn == 0 { return; }
    let mut best: Option<(i32, usize)> = None;
    for i in 0..8 {
        if !matches!(z.miss_kind[i], HOLD_ORE | HOLD_PASS | OUTPOST | DECISION | DEFENSE) || z.miss_phase[i] >= 2 { continue; }
        let (combat_val, _, _, n) = groups_situation(world, z, z.miss_group[i]);
        if n >= 32 { continue; }
        let missing = z.miss_target_count[i] - combat_val;
        if best.map_or(true, |b| missing > b.0) { best = Some((missing, i)); }
    }
    let Some((missing, i)) = best else { return };
    // nur gebuendelt (mindestens 3 Fahrzeuge oder die ganze Luecke) -- einzeln quer ueber die Karte werden sie abgeschossen
    if missing <= 0 || (pn < 3 && car < missing) { return; }
    let g = z.miss_group[i];
    let (mut n, mut combat_val) = (0, 0);
    for u in world.GroupEnumerator(pool) {
        if !world.IsLive(u) || !fighters(world, u) { continue; }
        if world.TotalUnitCount(g) >= 32 || combat_val >= missing { break; }
        combat_val += combat_value(world, u); z.miss_start[i] += super::troop_plan::veh_value(world, u); z.miss_kw_start[i] += combat_value(world, u);
        world.RemoveUnit(pool, u); world.TakeUnit(g, u); n += 1;
    }
    if n > 0 {
        z.miss_order[i] = 0;   // neue Fahrzeuge brauchen Befehle
        if rare(world, z, 30, 2000) {
            let (x, y) = (z.miss_x[i], z.miss_y[i]);
            notify(world, z, "kampf", mapLynx, x, y, &format!("an die Front: {} Fahrzeuge (Kampfkraft {}) verstaerken Mission {} ({})", n, car, i, kind_name(z.miss_kind[i])));
        }
    }
    let _ = t;
}
