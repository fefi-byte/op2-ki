//! Angriff starten (losschlagen): Wach-Ueberschuss, Aufmarsch mit/ohne EMP, Heim- und Sammelplatz, Wellen.
use super::*;
use super::super::*;
use super::{GROUP_MAX, SCAN_CYCLE, VALUE_WT, VALUE_LYNX, EMP_RADIUS, EMP_FLIGHT, EMP_DEPLOYMENT, BUILDING};

/// Lambda heim in kampfFuehrung: Warteplatz der Wache zum Feind hin.
pub(super) fn home(world: &mut dyn World, z: &mut State, wx: i32, wy: i32, base: Rect, why: Option<&str>) {
    let mut hx = wx; let mut hy = wy;
    freer_waiting_site(world, z, &mut hx, &mut hy, 3, true);
    site_set(z.player, 0, hx); site_set(z.player, 1, hy);
    // PAR wacheVorBasis: groesseres Warterechteck (30 Fahrzeuge passten nicht auf 7x7 Kacheln und liefen in die Basis)
    let r = if par(z.player).guard_before_base >= 0.5 { 5 } else { 3 };
    let wait = Rect::new(engine(world, z, hx - r, hy - r), engine(world, z, hx + r, hy + r));
    guards(world, z.guard, wait, &[base], 1);
    if let Some(w) = why { notify(world, z, "kampf", mapLynx, hx, hy, &format!("Wache an der Kolonie (Warteplatz {},{}): {}", hx, hy, w)); }
}

/// Lambda sammelPlatz in kampfFuehrung: Sammelplatz hinter der Kolonie.
pub(super) fn gather_site(world: &mut dyn World, z: &mut State, sx: i32, sy: i32, base: Rect) {
    let mut qx = sx; let mut qy = sy;
    freer_waiting_site_far_without(world, z, &mut qx, &mut qy, 2, false, super::command::gather_avoid(z));
    site_set(z.player, 2, qx); site_set(z.player, 3, qy);
    let s = Rect::new(engine(world, z, qx - 2, qy - 2), engine(world, z, qx + 2, qy + 2));
    guards(world, z.gather, s, &[base], 1);
}

/// Lambda losschlagen in kampfFuehrung.
#[allow(clippy::too_many_arguments)]
/// Rust (PAR welle): Angriff auf hoechstens `welle` Fahrzeuge kappen, der Rest geht zurueck in die Sammelgruppe.
pub(super) fn wave_cap(world: &mut dyn World, z: &mut State, wave: i32) {
    let mut n = 0;
    for v in attack_enum(world, z) {
        if !world.IsLive(v) { continue; }
        n += 1;
        if n > wave && world.TotalUnitCount(z.gather) < GROUP_MAX {
            world.RemoveUnit(z.attack, v); if z.attack2_at != 0 { world.RemoveUnit(z.attack2, v); }
            world.TakeUnit(z.gather, v);
        }
    }
}

/// Rust (PAR welle): waehrend des Angriffs die naechste Welle aus der Sammelgruppe nachschicken, sobald vorne
/// mindestens eine halbe Welle fehlt. Die neuen Fahrzeuge bekommen ihre Befehle ueber angriffZielSetzen.
pub(super) fn wave_supply(world: &mut dyn World, z: &mut State, wave: i32) {
    let mut na = 0; attack_value(world, z, &mut na);
    let free = wave - na;
    if free < (wave / 2).max(1) { return; }
    let mut n = 0;
    for v in world.GroupEnumerator(z.gather) {
        if n >= free { break; }
        if !world.IsLive(v) || !fighters(world, v) { continue; }
        let first_full = world.TotalUnitCount(z.attack) >= GROUP_MAX;
        if first_full && world.TotalUnitCount(z.attack2) >= GROUP_MAX { break; }
        world.RemoveUnit(z.gather, v);
        world.TakeUnit(if first_full { z.attack2 } else { z.attack }, v);
        n += 1;
    }
    if n > 0 { notify(world, z, "kampf", mapLynx, z.bx, z.by, &format!("Nachschub: naechste Welle mit {} Fahrzeugen (vorne noch {})", n, na)); }
}

/// Angriff starten: Wach-Ueberschuss abgeben, Aufmarschpunkt (mit oder ohne EMP-Rakete), Bilanz beginnen, melden.
/// Rust 2026-11-18 aufgeteilt (Verhalten gleich).
pub(super) fn strike(world: &mut dyn World, z: &mut State, l: &Situation, t: i32, veh: i32, over: i32, sw: &mut i32, n_strike: &mut i32, kind: i32, wish: i32, text: &str) {
    if safe_all(world, z, z.attack, z.gather) > 0 { safe_all(world, z, z.attack2, z.gather); }
    let wave = par(z.player).wave as i32;
    if wave > 0 { wave_cap(world, z, wave); }
    let (moved, nb) = guard_hand_over(world, z, veh, over, wave);
    *sw += moved; *n_strike += nb;
    if par(z.player).march_heal > 0.0 { let (w, n) = damaged_home(world, z); *sw -= w; *n_strike -= n; }
    if wave > 0 { let mut na = 0; *sw = attack_value(world, z, &mut na); *n_strike = na; }
    if *n_strike <= 0 { z.attack_wish = 0; return; }        // nichts zum Losschicken
    z.attack_target = 0; z.attack_wish = wish; z.attack_kind = kind;
    // Mit EMP-Rakete: erst Aufmarsch knapp ausserhalb des EMP-Radius (Modus 3), dann Start (Modus 4).
    let mut with_emp = false;
    if !emp_ready(world, z) || super::super::order::emp(z) == Some(false) { deployment_without_emp(world, z, t, veh, kind, wish, *n_strike); with_emp = true; }
    else if emp_ready(world, z) { deployment_with_emp(world, z, t); with_emp = true; }
    else { attack_target_set(world, z, z.bx, z.by); }
    z.attack_start = *sw; z.combat_mode = if with_emp { 3 } else { 2 }; z.combat_mode_since = t; z.last_attack_start = t;
    z.attack_destroyed_start = z.destroyed_value; z.attack_lost_start = z.lost_value;
    hint(world, z, "ki::kampfFuehrung/bilanzStart"); balance_start(world, z);
    let (mut nz, mut nv) = (0.0f32, 0.0f32);
    if net_attack(world, z, l, kind, *n_strike, *sw, &mut nz, &mut nv) {
        notify(world, z, "kampf", if veh != 0 { veh } else { mapLynx }, z.enemy_x, z.enemy_y,
              &format!("{} ({} Fahrzeuge, Wert {}) [Netz: zerstoert ~{:.0}, verloren ~{:.0}]", text, *n_strike, *sw, nz, nv));
    } else {
        notify(world, z, "kampf", if veh != 0 { veh } else { mapLynx }, z.enemy_x, z.enemy_y, &format!("{} ({} Fahrzeuge, Wert {})", text, *n_strike, *sw));
    }
}

/// Feldherr (PAR marschHeil): beschaedigte Fahrzeuge bleiben daheim in der Wache (Garage und Reparatur holen sie dort),
/// statt die Truppe zu bremsen. Liefert (Wert, Anzahl) der Zurueckbehaltenen.
fn damaged_home(world: &mut dyn World, z: &mut State) -> (i32, i32) {
    let limit = par(z.player).march_heal;
    let (mut w, mut n) = (0, 0);
    for v in attack_enum(world, z) {
        if !world.IsLive(v) || !world.IsVehicle(v) { continue; }
        let hp = world.GetHitPoints(world.GetType(v), z.player).max(1);
        if (world.GetDamage(v) as f64) <= limit * hp as f64 { continue; }
        let combat_val = combat_value(world, v);
        let g = if in_group_g(world, z.attack, v) { z.attack } else { z.attack2 };
        world.RemoveUnit(g, v);
        let guard = z.guard;
        safe_take(world, z, guard, v);
        w += combat_val; n += 1;
    }
    if n > 0 { notify(world, z, "kampf", mapLynx, z.bx, z.by, &format!("Feldherr: {} beschaedigte Fahrzeuge (Wert {}) bleiben daheim -- sie wuerden die Truppe bremsen", n, w)); }
    (w, n)
}

/// Ueberschuss der Wache dazu: fertige, ruhige Kaempfer, bis der Wert erreicht ist. Liefert (Wert, Anzahl).
pub(super) fn guard_hand_over(world: &mut dyn World, z: &mut State, veh: i32, over: i32, wave: i32) -> (i32, i32) {
    let mut moved = 0; let mut nb = 0;
    if over > 0 {
        let mut out = [0 as Id; 64]; let mut nr = 0usize;
        for v in world.GroupEnumerator(z.guard) {
            if nr >= 64 { break; }
            if !world.IsLive(v) || !fighters(world, v) { continue; }
            let mut already = false; for i in 0..nr { if out[i] == v { already = true; } }
            if !already { out[nr] = v; nr += 1; }
        }
        let mut i = 0usize;
        while i < nr && moved < over {
            if wave > 0 { let mut na = 0; attack_value(world, z, &mut na); if na >= wave { break; } }
            let combat_val = combat_value(world, out[i]);
            if moved > 0 && moved + combat_val > over + combat_val / 2 { i += 1; continue; }
            let first_full = world.TotalUnitCount(z.attack) >= GROUP_MAX;
            if first_full && world.TotalUnitCount(z.attack2) >= GROUP_MAX { break; }
            world.RemoveUnit(z.guard, out[i]);
            world.TakeUnit(if first_full { z.attack2 } else { z.attack }, out[i]);
            moved += combat_val; nb += 1;
            i += 1;
        }
        if nb != 0 {
            notify(world, z, "kampf", if veh != 0 { veh } else { mapLynx }, z.bx, z.by,
                  &format!("Wache gibt {} Fahrzeuge (Wert {}) an den Angriff ab -- daheim bleibt, was der Feind neu aufstellen koennte", nb, moved));
        }
    }
    (moved, nb)
}

/// Steht eine EMP-Rakete bereit und lohnt ein Ziel? (Ziel wird dabei neu bestimmt)
pub(super) fn emp_ready(world: &mut dyn World, z: &mut State) -> bool {
    if z.emp_rocket == 0 { return false; }
    let (mut ex, mut ey) = (z.emp_target_x, z.emp_target_y);
    let w = emp_target(world, z, &mut ex, &mut ey);
    z.emp_target_x = ex; z.emp_target_y = ey;
    w > 0
}

/// Sammeln vor jedem Angriff: auf der Linie zur eigenen Basis, ausserhalb der Reichweite aller Tuerme (Truppplan: auf der
/// Route); mit PAR parallel ein zweiter Aufmarschpunkt ueber einen getrennten Weg
#[allow(clippy::too_many_arguments)]
pub(super) fn deployment_without_emp(world: &mut dyn World, z: &mut State, t: i32, veh: i32, kind: i32, wish: i32, n_strike: i32) {
    let mut target_x = z.enemy_x; let mut target_y = z.enemy_y;
    { let w: Id = wish; if wish != 0 && world.IsLive(w) { let l0 = world.Location(w); target_x = ed_x(world, z, l0); target_y = ed_y(world, z, l0); } }
    let rx = wrap_dx(z.bx - target_x) as f64; let ry = (z.by - target_y) as f64;
    let d = if (rx * rx + ry * ry).sqrt() > 1.0 { (rx * rx + ry * ry).sqrt() } else { 1.0 };
    z.deployment_x = z.bx; z.deployment_y = z.by;
    // Feldherr (PAR aufmarschFeind): feindliche Kampffahrzeuge, die der Aufmarschpunkt meiden soll
    let rf = par(z.player).deployment_enemy as i32;
    let mut enemy_veh: Vec<(i32, i32)> = Vec::new();
    if rf > 0 {
        for p in 0..world.NoPlayers() {
            if p == z.player || world.IsAlliedTo(z.player, p) { continue; }
            for u in world.PlayerVehicleEnum(p) {
                if !world.IsLive(u) || combat_value(world, u) <= 0 { continue; }
                let lo = world.Location(u); enemy_veh.push((ed_x(world, z, lo), ed_y(world, z, lo)));
            }
        }
    }
    let limit = if rf > 0 { 60 } else { 40 };
    let mut dist = 10;
    while dist <= limit && (dist as f64) < d {
        let ax = wrap_x((target_x as f64 + rx / d * dist as f64 + 0.5) as i32); let ay = (target_y as f64 + ry / d * dist as f64 + 0.5) as i32;
        let ok = on_map(world, z, ax - 2, ay - 2, 2) && on_map(world, z, ax + 2, ay + 2, 2) && { let c = cell(world, z, ax, ay); cell_passable(world, c) };
        if !ok { dist += 1; continue; }
        let mut free = true;
        let mut p = 0;
        while p < world.NoPlayers() && free {
            if p == z.player || world.IsAlliedTo(z.player, p) { p += 1; continue; }
            for g in world.PlayerBuildingEnum(p, mapGuardPost) {
                if !free { break; }
                if !world.IsLive(g) { continue; }
                let gl = world.Location(g); let (gx, gy) = (ed_x(world, z, gl), ed_y(world, z, gl));
                if distance2(world, gx, gy, ax, ay) <= 9 * 9 { free = false; }
            }
            p += 1;
        }
        if free && rf > 0 && enemy_veh.iter().any(|f| distance2(world, f.0, f.1, ax, ay) <= rf * rf) { free = false; }
        if free { z.deployment_x = ax; z.deployment_y = ay; break; }
        dist += 1;
    }
    if kind == 2 && z.plan_at != 0 && z.plan_on_x != 0 { z.deployment_x = z.plan_on_x; z.deployment_y = z.plan_on_y; }
    z.deployment_since = t;
    super::march::reset(z);
    let wait = Rect::new(engine(world, z, z.deployment_x - 2, z.deployment_y - 2), engine(world, z, z.deployment_x + 2, z.deployment_y + 2));
    let protection = Rect::new(engine(world, z, z.deployment_x - 5, z.deployment_y - 5), engine(world, z, z.deployment_x + 5, z.deployment_y + 5));
    // Rust (PAR parallel): zweite Haelfte ueber einen getrennten Weg, eigener Aufmarschpunkt
    z.deployment2_x = 0; z.deployment2_y = 0;
    let mut second: Option<(i32, i32)> = None;
    if super::super::order::parallel(z) && z.attack2_at != 0 && n_strike >= 4 {
        let mut width = 0;
        second = super::parallel::second_deployment(world, z, (target_x, target_y), (z.deployment_x, z.deployment_y), n_strike, &mut width);
        if second.is_none() {
            notify(world, z, "kampf", mapLynx, z.deployment_x, z.deployment_y, &format!("Ein Weg: {} Fahrzeuge, schmalste Stelle {} Kacheln", n_strike, width));
        } else { z.parallel_width = width; }
    }
    if let Some((ax, ay)) = second {
        let (n1, n2) = super::parallel::split(world, z);
        z.deployment2_x = ax; z.deployment2_y = ay;
        let wait2 = Rect::new(engine(world, z, ax - 2, ay - 2), engine(world, z, ax + 2, ay + 2));
        let protection2 = Rect::new(engine(world, z, ax - 5, ay - 5), engine(world, z, ax + 5, ay + 5));
        guards(world, z.attack, wait, &[protection], 1);
        guards(world, z.attack2, wait2, &[protection2], 1);
        notify(world, z, "kampf", if veh != 0 { veh } else { mapLynx }, ax, ay,
              &format!("Zwei Wege: {} Fahrzeuge sammeln bei {},{}, {} bei {},{} vor dem Angriff auf {},{} (schmalste Stelle des ersten Wegs {} Kacheln)", n1, z.deployment_x, z.deployment_y, n2, ax, ay, target_x, target_y, z.parallel_width));
    } else {
    guards(world, z.attack, wait, &[protection], 1);
    if z.attack2_at != 0 { guards(world, z.attack2, wait, &[protection], 1); }
    notify(world, z, "kampf", if veh != 0 { veh } else { mapLynx }, z.deployment_x, z.deployment_y,
          &format!("Sammeln bei {},{} vor dem Angriff auf {},{}", z.deployment_x, z.deployment_y, target_x, target_y));
    }
}

/// Mit EMP-Rakete: Aufmarsch knapp ausserhalb des EMP-Radius, ausserhalb der Reichweite nicht getroffener Tuerme
pub(super) fn deployment_with_emp(world: &mut dyn World, z: &mut State, t: i32) {
    let rx = wrap_dx(z.bx - z.emp_target_x) as f64; let ry = (z.by - z.emp_target_y) as f64;
    let d = if (rx * rx + ry * ry).sqrt() > 1.0 { (rx * rx + ry * ry).sqrt() } else { 1.0 };
    // so nah wie moeglich, aber ausserhalb der Reichweite feindlicher Tuerme, die die Rakete nicht trifft
    let mut dist = EMP_RADIUS + EMP_DEPLOYMENT;
    while dist <= EMP_RADIUS + EMP_DEPLOYMENT + 12 {
        z.deployment_x = wrap_x((z.emp_target_x as f64 + rx / d * dist as f64 + 0.5) as i32);
        z.deployment_y = (z.emp_target_y as f64 + ry / d * dist as f64 + 0.5) as i32;
        let mut free = true;
        let mut p = 0;
        while p < world.NoPlayers() && free {
            if p == z.player || world.IsAlliedTo(z.player, p) { p += 1; continue; }
            for g in world.PlayerBuildingEnum(p, mapGuardPost) {
                if !free { break; }
                if !world.IsLive(g) { continue; }
                let gl = world.Location(g); let gx = ed_x(world, z, gl); let gy = ed_y(world, z, gl);
                let hit = distance2(world, gx, gy, z.emp_target_x, z.emp_target_y) <= EMP_RADIUS * EMP_RADIUS;
                if !hit && distance2(world, gx, gy, z.deployment_x, z.deployment_y) <= 9 * 9 { free = false; }   // Turmreichweite + Rand
            }
            p += 1;
        }
        if free { break; }
        dist += 1;
    }
    z.deployment_since = t;
    // Wartezone der Angriffsgruppe = Aufmarschpunkt; bewacht wird der Aufmarschpunkt selbst
    let wait = Rect::new(engine(world, z, z.deployment_x - 2, z.deployment_y - 2), engine(world, z, z.deployment_x + 2, z.deployment_y + 2));
    let protection = Rect::new(engine(world, z, z.deployment_x - 5, z.deployment_y - 5), engine(world, z, z.deployment_x + 5, z.deployment_y + 5));
    guards(world, z.attack, wait, &[protection], 1);
    if z.attack2_at != 0 { guards(world, z.attack2, wait, &[protection], 1); }
    notify(world, z, "kampf", mapEMPMissile, z.deployment_x, z.deployment_y,
          &format!("Aufmarsch bei {},{} vor der Abwehr bei {},{} -- EMP-Rakete startet, wenn die Truppe steht",
                   z.deployment_x, z.deployment_y, z.emp_target_x, z.emp_target_y));
}
