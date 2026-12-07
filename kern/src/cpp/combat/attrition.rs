//! Neuer Angriff: Truppe bemessen, Basisangriff, Zermuerben (Hand, Schwachstelle oder Truppnetz). Aufgeteilt aus
//! kampfFuehrungInnen (Rust 2026-11-18, Verhalten unveraendert).
use super::*;
use super::super::*;
use super::{GROUP_MAX, SCAN_CYCLE, VALUE_WT, VALUE_LYNX, EMP_RADIUS, EMP_FLIGHT, EMP_DEPLOYMENT, BUILDING};
use super::command::{Inventory, TargetCount};

/// Kein Angriff laeuft: lohnt sich einer (ganze Feindbasis oder Zermuerben)?
#[allow(clippy::too_many_arguments)]
pub(super) fn newer_attack(world: &mut dyn World, z: &mut State, l: &Situation, t: i32, target_count: &TargetCount, b: &mut Inventory, enemy_wt_value: i32, enemy_wt_base: i32) {
    let TargetCount { veh, gather_target, .. } = *target_count;
    // Missionsmodus: ein Angriffsauftrag der Mission (Trigger) geht vor -- auch bei eigenen Angriffen aus und in der Schonfrist
    if let Some(a) = super::super::mode::job(world, z) { job_attack(world, z, l, t, target_count, b, enemy_wt_base, a); return; }
    // Missionsmodus, Rolle defensiv: Gegenstoss nach einer abgewehrten Welle -- einmal je Welle, wenn die eigene Truppe mindestens
    // so stark ist wie die feindliche Armee, die uebrig ist
    if super::super::mode::counterattack_due(z, t) {
        // die Kraft der defensiven Rolle steckt in der Wache: drei Viertel davon ziehen mit, ein Viertel bleibt daheim
        let (mut sw, _, _) = troop_sized(world, z);
        let mut n_guard = 0; let guard_val = groups_value(world, z.guard, &mut n_guard);
        let over = guard_val * 3 / 4; let total = sw + over;
        let mut n_gather = b.n_gather;
        if total > 0 && total >= z.enemy_army && n_gather + n_guard * 3 / 4 >= 2 {
            let text = text160(format!("Gegenstoss nach abgewehrtem Angriff: Truppe {} gegen Feindarmee {}", total, z.enemy_army));
            strike(world, z, l, t, target_count.veh, over, &mut sw, &mut n_gather, 0, 0, &text);
            super::super::mode::counterattack_used(z);
            return;
        }
    }
    // Missionsmodus (Nutzer 2026-11-22): eigene Angriffe an/aus (Befehl der Mission, Rolle) und Schonfrist der Stufe
    if !super::super::mode::own_attacks(z, t) { return; }
    // PAR laserKeinAngriff (Nutzer 2026-11-20): Eden greift nicht an, solange es nur Laser hat (vor der Railgun) -- die Arena
    // braucht dafuer rund doppelt so viel Erz wie der Verteidiger; das Erz geht in Tuerme und Wirtschaft
    if par(z.player).laser_no_attack >= 0.5 && world.IsEden(z.player) && !has_tech_id(world, z, 5506) { return; }
    let mut n_gather = b.n_gather;
    let (mut sw, over, total) = troop_sized(world, z);
    // "bereit": Sammelgruppe voll, oder die Wache hat Ueberschuss -- und die Truppe ist staerker als beim letzten Angriff.
    let mut escalation = 0;
    if z.attack_start > 0 {
        let wait = t - z.last_attack_start;
        escalation = if wait > 2 * z.attrit_distance { 0 } else if wait > z.attrit_distance { z.attack_start } else { (z.attack_start as f64 * par(z.player).increase) as i32 };
    }
    let ready = (n_gather >= gather_target || over > 0) && total >= escalation;
    // Steht eine EMP-Rakete bereit, zaehlt die Abwehr, die sie laehmt, beim Kraftvergleich nicht mit
    let mut emp_withdrawal = 0;
    if z.emp_rocket != 0 { let (mut ex, mut ey) = (0, 0); emp_withdrawal = emp_target(world, z, &mut ex, &mut ey); }
    if z.enemy_en_route == 0 && z.enemy_bld != 0 && total > 0 && (n_gather + if over > 0 { 2 } else { 0 }) >= 2 {
        // a) ganze Feindbasis, wenn die Truppe Tuerme plus Armee mit Reserve schlaegt
        // Rust (kampfModell): zur Abwehr zaehlt nur die Feindarmee in ihrer Basis (15 Kacheln), nicht Wachen an fernen
        // Aussenposten oder Paessen.
        let enemy_defense_army = z.enemy_army_back;
        if base_attack(world, z, l, t, veh, over, &mut sw, &mut n_gather, total, ready, enemy_wt_base, enemy_defense_army, emp_withdrawal) { return; }
        attrition_hand(world, z, l, t, veh, over, &mut sw, &mut n_gather, total, gather_target, escalation, enemy_wt_value, enemy_defense_army, emp_withdrawal);
    }
}

/// Angriffsauftrag der Mission: noetige Kraft = Staerke x verlangte Ueberlegenheit x Abwehr am Ziel (mindestens drei Lynx);
/// die Sollzahlen bauen die Truppe (modus::noetig), losgeschlagen wird, sobald sie steht -- spaetestens nach 12 000 Ticks.
#[allow(clippy::too_many_arguments)]
fn job_attack(world: &mut dyn World, z: &mut State, l: &Situation, t: i32, target_count: &TargetCount, b: &mut Inventory, enemy_wt_base: i32, a: super::super::mode::Job) {
    // Ohne bekanntes Feindgebaeude gibt es kein Ziel -- ausser beim Befehl "halten" (Original cm03: der Befehl verschwand still)
    if z.enemy_bld == 0 && !super::super::order::is_hold(z) {
        super::super::order::no_target(world, z);
        super::super::mode::job_done(z); return;
    }
    let (mut sw, over, total) = troop_sized(world, z);
    let enemy_defense_army = z.enemy_army_back;
    // Ziel: Feindbasis oder das Feindgebaeude naechst dem Ort
    let mut wish: Id = 0; let mut defense = enemy_wt_base + enemy_defense_army;
    if let Some((ox, oy)) = a.place {
        let mut best = i32::MAX;
        for p in 0..world.NoPlayers() {
            if p == z.player || world.IsAlliedTo(z.player, p) { continue; }
            for &ty in BUILDING.iter() {
                for u in world.PlayerBuildingEnum(p, ty) {
                    if !world.IsLive(u) { continue; }
                    let lo = world.Location(u); let (ux, uy) = (ed_x(world, z, lo), ed_y(world, z, lo)); let d = distance2(world, ux, uy, ox, oy);
                    if d < best { best = d; wish = u; }
                }
            }
        }
        defense = enemy_strength_at(world, z, ox, oy, 12);
    }
    let superior = par(z.player).superiority.max(par(z.player).superior_min);
    let needed = ((a.strength * superior * defense as f64) as i32).max(3 * VALUE_LYNX);
    super::super::mode::set_needed(z, needed);
    let mut n_gather = b.n_gather;
    let due = t - a.since > 12000;
    // Befehl der Mission (befehl.rs): Truppe nach Liste/Anzahl/"vorhanden", Frist; nur die Sammelgruppe oder alle
    let ready_order = super::super::order::ready(world, z, t, a.since);
    let over = if super::super::order::only_gather(z) { 0 } else if super::super::order::all_with(z) { let mut d = 0; groups_value(world, z.guard, &mut d) } else { over };
    let go = match ready_order { Some(b) => b && n_gather + if over > 0 { 1 } else { 0 } >= 1, None => (total >= needed || due) && n_gather + if over > 0 { 2 } else { 0 } >= 2 };
    // Befehl "halten": die Truppe faehrt zum Punkt und bewacht ihn (kein Ziel im Feindlager)
    if go && super::super::order::is_hold(z) && a.place.is_some() {
        let (ax, aa2, guard_g, gather_g) = (z.attack, z.attack2, z.guard, z.gather);
        if safe_all(world, z, ax, gather_g) > 0 { safe_all(world, z, aa2, gather_g); }
        if super::super::order::all_with(z) { if safe_all(world, z, ax, guard_g) > 0 { safe_all(world, z, aa2, guard_g); } }
        let (hx, hy) = a.place.unwrap_or((z.bx, z.by));
        let mut na = 0; let value = attack_value(world, z, &mut na);
        z.attack_start = value; z.combat_mode = 2; z.combat_mode_since = t; z.last_attack_start = t; z.attack_wish = 0; z.attack_kind = 2;
        z.attack_destroyed_start = z.destroyed_value; z.attack_lost_start = z.lost_value;
        let wait = Rect::new(engine(world, z, hx - 2, hy - 2), engine(world, z, hx + 2, hy + 2));
        let protection = Rect::new(engine(world, z, hx - 6, hy - 6), engine(world, z, hx + 6, hy + 6));
        for g in [z.attack, z.attack2] { if g != 0 { guards(world, g, wait, &[protection], 1); } }
        super::super::order::struck(z, a.place);
        super::super::mode::job_done(z);
        notify(world, z, "kampf", mapLynx, hx, hy, &format!("Befehl: {} Fahrzeuge (Wert {}) halten den Bereich um {},{}", na, value, hx, hy));
        return;
    }
    if go {
        let text = text160(format!("Mission: befohlener Angriff {} mit Kraft {} (noetig {}{})",
            if wish != 0 { "auf das Ziel am Ort" } else { "auf die Feindbasis" }, total, needed, if due && total < needed { ", Frist abgelaufen" } else { "" }));
        strike(world, z, l, t, target_count.veh, over, &mut sw, &mut n_gather, if wish != 0 { 2 } else { 0 }, wish, &text);
        super::super::order::struck(z, a.place);
        super::super::mode::job_done(z);
    }
}

/// Wert der Angriffstruppe: Sammelgruppe (sw), Ueberschuss der Wache (ueber), was davon wirklich mitfaehrt (gesamt)
pub(super) fn troop_sized(world: &mut dyn World, z: &mut State) -> (i32, i32, i32) {
    // Sammelgruppe voll und kein Feind zu uns unterwegs: alle mit einem Befehl in die Angriffsgruppe
    let mut sw;
    { let mut dummy = 0; sw = groups_value(world, z.gather, &mut dummy); }
    // Umverteilung Wache -> Angriff aus der Lage: daheim bleibt nur, was der Feind neu aufstellen koennte, minus Tuerme.
    let mut over;
    {
        let mut dummy = 0;
        let guard_val = groups_value(world, z.guard, &mut dummy);
        let mut hold = ((z.enemy_potential - z.enemy_army) as f64 * par(z.player).home_hold) as i32 - z.own_wt_value;
        if hold < 0 { hold = 0; }
        over = guard_val - hold;
        // riskanter, mehr aus der Verteidigung greift mit an
        if (over as f64) < guard_val as f64 * par(z.player).risk_share { over = (guard_val as f64 * par(z.player).risk_share) as i32; }
        if over < 0 || z.enemy_en_route > 0 { over = 0; }
    }
    let mut total = sw + over;
    // Nur zaehlen, was wirklich mitfaehrt: Angriffsgruppe fasst 32.
    {
        let mut n_a = 0; let mut n_s = 0;
        let w_a = attack_value(world, z, &mut n_a); let w_s = groups_value(world, z.gather, &mut n_s);
        let sites = 2 * GROUP_MAX;
        let mut site = sites - n_a - n_s;
        if site <= 0 { total = if n_a + n_s > 0 { (w_a + w_s) * sites / (n_a + n_s) } else { 0 }; }
        else {
            total = w_a + w_s;
            let mut mov = 0;
            let mut seen = [0i32; 64]; let mut ns2 = 0usize;
            for v in world.GroupEnumerator(z.guard) {
                if !(site > 0 && mov < over) { break; }
                if !world.IsLive(v) || !fighters(world, v) { continue; }
                let mut already = false; for i in 0..ns2 { if seen[i] == v { already = true; } }
                if already { continue; }
                if ns2 < 64 { seen[ns2] = v; ns2 += 1; }
                let combat_val = combat_value(world, v);
                if mov > 0 && mov + combat_val > over + combat_val / 2 { continue; }
                mov += combat_val; site -= 1;
            }
            total += mov;
        }
    }
    (sw, over, total)
}

/// a) Angriff auf die ganze Feindbasis, wenn die Truppe Tuerme plus Armee mit der verlangten Ueberlegenheit schlaegt
/// (Rust kampfModell: die verlangte Ueberlegenheit sinkt, wenn Warten das Verhaeltnis verschlechtert). true = losgeschlagen.
#[allow(clippy::too_many_arguments)]
fn base_attack(world: &mut dyn World, z: &mut State, l: &Situation, t: i32, veh: i32, over: i32, sw: &mut i32, n_gather: &mut i32, total: i32, ready: bool,
                enemy_wt_base: i32, enemy_defense_army: i32, emp_withdrawal: i32) -> bool {
    // PAR ueberlegMin (Missionsmodus, Rolle aggressiv): Untergrenze der verlangten Ueberlegenheit (Standard 1)
    let umin = par(z.player).superior_min;
    let mut superior = if par(z.player).superiority < umin { umin } else { par(z.player).superiority };
    // Rust (kampfModell): Warten kostet. Verhaeltnis jetzt und nach der Reaktionszeit (eigener Zuwachs: Erzzufluss und
    // Fabrikleistung, der kleinere; Feind: gemessenes Wachstum). Wird das Verhaeltnis schlechter, faellt die verlangte
    // Ueberlegenheit stetig gegen 1: max(1, Ueberlegenheit x spaeter/jetzt).
    let d = (enemy_wt_base + enemy_defense_army - emp_withdrawal).max(1) as f64;
    let weapon = if z.target_weapon > 0 { z.target_weapon } else { mapLaser };
    let value = sdk_value_t(world, veh, weapon).max(1) as f64;
    let s = z.player;
    let cost = (world.GetOreCost(veh, s) + world.GetOreCost(weapon, s)).max(1) as f64;
    let ore_rate = z.inflow_ore.max(0.0) / cost;                                   // Fahrzeuge je 1000 Ticks
    let per_veh = (world.GetBuildTime(veh, s) as f64 * world.GetProductionCapacity(mapVehicleFactory, s) as f64 / 128.0).max(1.0);
    let fac_rate = l.vf_count as f64 * 1000.0 / per_veh;
    let own = ore_rate.min(fac_rate) * value;
    let h = par(s).reaction / 1000.0;
    let now = total as f64 / d;
    let later = (total as f64 + own * h) / (d + z.enemy_growth.max(0.0) * h);
    if later < now { superior = (superior * later / now).max(umin); }
    if ready && total as f64 >= (enemy_wt_base + enemy_defense_army - emp_withdrawal) as f64 * superior {
        let text = text160(format!("Angriff auf die Feindbasis bei {},{} gegen {} Wachtuerme und Armee {}", z.enemy_x, z.enemy_y, z.enemy_wt, z.enemy_army));
        strike(world, z, l, t, veh, over, sw, n_gather, 0, 0, &text);
        return true;
    }
    false
}

/// b) Zermuerben von Hand: schwaechstes Ziel, Angriff nur, wenn er sich laut Kampfmodell (Lanchester) lohnt
#[allow(clippy::too_many_arguments)]
fn attrition_hand(world: &mut dyn World, z: &mut State, l: &Situation, t: i32, veh: i32, over: i32, sw: &mut i32, n_gather: &mut i32, total: i32, gather_target: i32,
                  escalation: i32, enemy_wt_value: i32, enemy_defense_army: i32, emp_withdrawal: i32) {
    let (weakest, weak_defense, weak_value, weak) = weakest_target(world, z, enemy_defense_army);
    // Zermuerben nur, wenn sich der Angriff laut Kampfmodell lohnt (Lanchester, gewertet wie die Punkte).
    let mut attrit_gain = 1.0f64;
    if weakest != 0 {
        let e = total as f64;
        // alt: die ganze Abwehr (der Weg fuehrt durch die Tuerme); schwachstelle: die oertliche am Ziel
        let dd = if weak { weak_defense - emp_withdrawal } else { enemy_wt_value + enemy_defense_army - emp_withdrawal };
        let d = if dd > 0 { dd as f64 } else { 0.0 };
        let attr = if e >= d { d } else { d * (1.0 - (1.0 - (e / if d > 0.0 { d } else { 1.0 }) * (e / if d > 0.0 { d } else { 1.0 })).sqrt()) };
        let ver = if e >= d { e * (1.0 - (1.0 - (d / if e > 0.0 { e } else { 1.0 }) * (d / if e > 0.0 { e } else { 1.0 })).sqrt()) } else { e };
        attrit_gain = attr / 10.0 - ver / 20.0;
        // schwachstelle: faellt das Ziel, zaehlt sein Wert (Erzpunkte wie Zerstoerung /10, in Kampfwert-Einheiten /150)
        if weak && e > d { attrit_gain += weak_value as f64 / 150.0; }
    }
    let gain_min = par(z.player).attack_marge * total as f64;   // knapper Gewinn: nur die Streuung
    if weakest != 0 && total > 0 && attrit_gain > gain_min && (*n_gather >= gather_target || over > 0) && total >= escalation && t - z.last_attack_start > z.attrit_distance {
        let st = world.GetType(weakest); let nm = name(world, st);
        let text = text160(format!("Zermuerben: Angriff auf {} (oertliche Abwehr {}, Wert {}, gelernter Abstand {} Ticks)", nm, weak_defense, weak_value, z.attrit_distance));
        strike(world, z, l, t, veh, over, sw, n_gather, 2, weakest, &text);
        return;
    }
}

/// Das Feindgebaeude mit der schwaechsten oertlichen Abwehr (Tuerme in 7 Kacheln plus Armee); mit PAR schwachstelle
/// nach Wert/Abwehr/Weg. Liefert (Ziel, Abwehr, Wert, schwachstelle an)
fn weakest_target(world: &mut dyn World, z: &mut State, enemy_defense_army: i32) -> (Id, i32, i32, bool) {
    // b) Zermuerben: das Feindgebaeude mit der schwaechsten oertlichen Abwehr (Tuerme in 7 Kacheln plus die ganze Feindarmee).
    let mut weakest: Id = 0; let mut weak_defense = 1 << 30;
    // Rust (PAR schwachstelle, Nutzer 2026-11-17: er gewann ueber die schwach bewachte Mine im Sueden): Wert/Abwehr je
    // Ziel; die Feindarmee zaehlt nur, soweit sie das Ziel rechtzeitig erreicht.
    let weak = par(z.player).weak_spot >= 0.5;
    let mut weak_value = 0;
    let mut best_score = -1.0f64;
    let mut enemy_veh: Vec<(i32, i32, i32)> = Vec::new();
    if weak {
        let mut q = 0;
        while q < world.NoPlayers() {
            if q == z.player || world.IsAlliedTo(z.player, q) { q += 1; continue; }
            for u in world.PlayerVehicleEnum(q) {
                if !world.IsLive(u) { continue; }
                let w = combat_value(world, u); if w <= 0 { continue; }
                let lo = world.Location(u); enemy_veh.push((ed_x(world, z, lo), ed_y(world, z, lo), w));
            }
            q += 1;
        }
    }
    let mut p = 0;
    while p < world.NoPlayers() {
        if p == z.player || world.IsAlliedTo(z.player, p) { p += 1; continue; }
        for &ty in BUILDING.iter() {
            if ty == mapGuardPost { continue; }
            for b in world.PlayerBuildingEnum(p, ty) {
                if !world.IsLive(b) { continue; }
                let lo = world.Location(b);
                let bx = ed_x(world, z, lo); let by = ed_y(world, z, lo);
                let mut defense = 0;
                for g in world.PlayerBuildingEnum(p, mapGuardPost) {
                    if world.IsLive(g) { let gl = world.Location(g); let (gx, gy) = (ed_x(world, z, gl), ed_y(world, z, gl)); if distance2(world, gx, gy, bx, by) <= 7 * 7 { defense += combat_value(world, g); } }
                }
                if weak {
                    // Armee nach Entfernung: bis 10 Kacheln voll, ab 40 Kacheln nichts (kommt zu spaet)
                    for &(fx, fy, w) in enemy_veh.iter() {
                        let d = (distance2(world, fx, fy, bx, by) as f64).sqrt();
                        defense += (w as f64 * (1.0 - (d - 10.0) / 30.0).clamp(0.0, 1.0)) as i32;
                    }
                    let value = weak_target_value(world, ty, p);
                    let path = (distance2(world, bx, by, z.bx, z.by) as f64).sqrt();
                    let score = value as f64 / (1.0 + defense as f64) / (1.0 + path / 60.0);
                    if score > best_score { best_score = score; weak_defense = defense; weakest = b; weak_value = value; }
                    continue;
                }
                // Die ganze Feindarmee zaehlt: sie steht in der Basis und ist in Sekunden da.
                defense += enemy_defense_army;
                if defense < weak_defense { weak_defense = defense; weakest = b; }
            }
        }
        p += 1;
    }
    (weakest, weak_defense, weak_value, weak)
}

