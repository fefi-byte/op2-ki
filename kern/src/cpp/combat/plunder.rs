//! Kampfplanung der Rolle Pluenderer (rollen.rs, Probe fuer eigene Bereichsmethoden): statt die Feindbasis zu stuermen,
//! ueberfaellt die Truppe die am schwaechsten bewachte Wirtschaft -- Minen und Schmelzen --, mit kleineren Gruppen und
//! oefter. Die Truppenfuehrung bleibt die des Standards. Gibt es kein Wirtschaftsziel mehr, oder kam lange kein Ueberfall
//! zustande, plant der Standard (damit die Partie zu Ende geht und die Truppe nicht ewig wartet).
//!
//! Raubzug (zugFortsetzen, vor der Truppenfuehrung): ist das Ziel zerstoert, waehlt die Truppe aus der Lage das naechste
//! Wirtschaftsziel von ihrem Standort aus, wenn sie dort noch ueberlegen ist; sonst kehrt sie heim, statt (wie der
//! Standard nach einem Zielangriff) in die Feindbasis weiterzuziehen und dort aufgerieben zu werden.
use super::*;
use super::command::TroopSituation;

const ECONOMY: [i32; 4] = [mapCommonOreMine, mapRareOreMine, mapCommonOreSmelter, mapRareOreSmelter];

/// Abstand des Punkts (px, py) von der Strecke (ax, ay)-(bx, by) in Kacheln
fn path_distance(px: i32, py: i32, ax: i32, ay: i32, bx: i32, by: i32) -> f64 {
    // Weltkarte: relativ zu a ueber die kuerzere Seite der Naht (op2-ki#50)
    let (dx, dy) = (wrap_dx(bx - ax) as f64, (by - ay) as f64);
    let l2 = dx * dx + dy * dy;
    let rx = wrap_dx(px - ax) as f64;
    let s = if l2 > 0.0 { ((rx * dx + (py - ay) as f64 * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    let (qx, qy) = (s * dx - rx, ay as f64 + s * dy - py as f64);
    (qx * qx + qy * qy).sqrt()
}

/// Lohnendstes Wirtschaftsziel von (vonX, vonY) aus: (Gebaeude, Abwehr, Wert, Weg). Abwehr = alles, was die Truppe auf
/// dem Weg und am Ziel treffen kann: Tuerme in 7 Kacheln der Strecke + feindliche Kampffahrzeuge nach ihrer Entfernung
/// von der Strecke (bis 40 Kacheln voll, ab 100 nichts -- die bewegliche Armee kommt zum Ueberfall, solange er dauert).
/// Wertung = Wert / Abwehr / Weg.
/// `staerke` > 0: nur Ziele, gegen deren Abwehr diese Staerke die verlangte Ueberlegenheit hat.
fn economy_target(world: &mut dyn World, z: &State, from_x: i32, from_y: i32, strength: i32) -> Option<(Id, i32, i32, i32)> {
    let mut enemy_veh: Vec<(i32, i32, i32)> = Vec::new();
    for q in 0..world.NoPlayers() {
        if q == z.player || world.IsAlliedTo(z.player, q) { continue; }
        for u in world.PlayerVehicleEnum(q) {
            if !world.IsLive(u) { continue; }
            let w = combat_value(world, u);
            if w <= 0 { continue; }
            let lo = world.Location(u);
            enemy_veh.push((ed_x(world, z, lo), ed_y(world, z, lo), w));
        }
    }
    let mut best: Option<(Id, i32, i32, i32)> = None;
    let mut best_score = -1.0f64;
    for p in 0..world.NoPlayers() {
        if p == z.player || world.IsAlliedTo(z.player, p) { continue; }
        let mut towers: Vec<(i32, i32, i32)> = Vec::new();
        for g in world.PlayerBuildingEnum(p, mapGuardPost) {
            if !world.IsLive(g) { continue; }
            let gl = world.Location(g);
            let w = combat_value(world, g);
            towers.push((ed_x(world, z, gl), ed_y(world, z, gl), w));
        }
        for &ty in ECONOMY.iter() {
            for b in world.PlayerBuildingEnum(p, ty) {
                if !world.IsLive(b) { continue; }
                let lo = world.Location(b);
                let (bx, by) = (ed_x(world, z, lo), ed_y(world, z, lo));
                // Abwehr auf dem ganzen Weg (gerade Linie vom Ausgangspunkt zum Ziel), nicht nur am Ziel: liegt die Mine
                // hinter der Feindbasis, trifft die Truppe unterwegs auf deren Tuerme und Armee
                let mut defense = 0;
                for &(gx, gy, w) in towers.iter() { if path_distance(gx, gy, from_x, from_y, bx, by) <= 7.0 { defense += w; } }
                for &(fx, fy, w) in enemy_veh.iter() {
                    let d = path_distance(fx, fy, from_x, from_y, bx, by);
                    defense += (w as f64 * (1.0 - (d - 40.0) / 60.0).clamp(0.0, 1.0)) as i32;
                }
                if strength > 0 && (strength as f64) < defense as f64 * par(z.player).superiority { continue; }
                let value = weak_target_value(world, ty, p);
                let path = (distance2(world, bx, by, from_x, from_y) as f64).sqrt();
                let score = value as f64 / (1.0 + defense as f64) / (1.0 + path / 60.0);
                if score > best_score { best_score = score; best = Some((b, defense, value, path as i32)); }
            }
        }
    }
    best
}

/// Kampfplanung des Pluenderers
pub fn plunder(world: &mut dyn World, z: &mut State, l: &Situation, t: i32, troop_sit: &mut TroopSituation) {
    if !matches!(troop_sit, TroopSituation::Free { .. }) { return super::command::combat_planning(world, z, l, t, troop_sit); }
    // Auftrag der Mission, keine Wirtschaft mehr oder lange kein Angriff (mindestens 20 000 Ticks): wie der Standard
    let target = economy_target(world, z, z.bx, z.by, 0);
    let long = t - z.last_attack_start > (3 * z.attrit_distance).max(20000);
    if target.is_none() || long || super::super::mode::job(world, z).is_some() {
        return super::command::combat_planning(world, z, l, t, troop_sit);
    }
    if !super::super::mode::own_attacks(z, t) { return; }
    let Some((target, defense, value, _)) = target else { return };
    let (mut sw, over, total) = super::attrition::troop_sized(world, z);
    let TroopSituation::Free { target_count, b, .. } = troop_sit else { return };
    let mut n_gather = b.n_gather;
    // kleinere Gruppen als der Standard (die halbe Sammelgruppe, mindestens 3), doppelt so oft, mit der verlangten
    // Ueberlegenheit gegen die oertliche Abwehr
    let small = (target_count.gather_target / 2).max(3);
    let superior = total as f64 >= defense as f64 * par(z.player).superiority;
    if z.enemy_en_route == 0 && total > 0 && (n_gather >= small || over > 0) && superior
        && t - z.last_attack_start > z.attrit_distance / 2 {
        let st = world.GetType(target);
        let nm = name(world, st);
        let text = text160(format!("Pluendern: Ueberfall auf {} (oertliche Abwehr {}, Wert {}, Truppe {})", nm, defense, value, total));
        super::start::strike(world, z, l, t, target_count.veh, over, &mut sw, &mut n_gather, 2, target, &text);
        if z.combat_mode != 0 { z.raid_target = target; }
    }
}

/// Raubzug fortsetzen (vor der Truppenfuehrung des Takts): Ziel zerstoert -> naechstes Wirtschaftsziel vom Standort
/// der Truppe aus, wenn sie dort ueberlegen ist, sonst heim (Abbruch ueber z.pluenderHeim in der Truppenfuehrung).
pub fn turn_continue(world: &mut dyn World, z: &mut State) {
    if z.raid_target == 0 { return; }
    if z.combat_mode == 0 { z.raid_target = 0; z.raid_home = 0; return; }
    if z.combat_mode != 2 { return; }   // Aufmarsch: das Ziel steht
    let target: Id = z.raid_target;
    if world.IsLive(target) && world.OwnerID(target) != z.player { return; }
    // Ziel erledigt: Staerke und Standort der Truppe
    let (mut mx, mut my, mut k) = (0, 0, 0);
    for v in attack_enum(world, z) { if world.IsLive(v) && world.IsVehicle(v) { let lo = world.Location(v); mx += ed_x(world, z, lo); my += ed_y(world, z, lo); k += 1; } }
    if k == 0 { z.raid_target = 0; return; }
    let (mx, my) = (mx / k, my / k);
    let mut n = 0; let strength = attack_value(world, z, &mut n);
    match economy_target(world, z, mx, my, strength) {
        Some((new, defense, value, path)) => {
            z.raid_target = new; z.attack_wish = new;
            let nt = world.GetType(new); let nm = name(world, nt);
            let lo = world.Location(new); let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
            notify(world, z, "kampf", mapLynx, x, y, &text160(format!("Pluendern: Ziel zerstoert, weiter zu {} ({} Kacheln, oertliche Abwehr {}, Wert {}, Truppe {})", nm, path, defense, value, strength)));
        }
        None => { z.raid_target = 0; z.raid_home = 1; }
    }
}
