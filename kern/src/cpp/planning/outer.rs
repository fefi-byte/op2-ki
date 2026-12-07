//! Aussenposten: gefaehrdet?, Wachen dort (PAR aussenWache: aussenSchwach), Turm fehlt.
use super::*;
use super::super::*;
use super::{SCAN_CYCLE, SCORE_TICK, VALUE_WT, VALUE_LYNX, MAX_WT, OUTER_R, B_COLONY, B_TARGET, B_ECONOMY, B_DEFENSE, B_COUNT, AREA, TECH_RARE_ORE, BUILDING, snp, ix};

/// C++: bool aussenGefaehrdet(const Zustand& z, int i)  (op2_ki.hpp:1439)
pub fn outer_endangered(world: &mut dyn World, z: &State, i: i32) -> bool {

    let i = i as usize;
    if z.outer_id[i] == 0 || z.threat == 0 { return false; }
    if z.outer_attack[i] != 0 && world.Tick() - z.outer_attack[i] < 10000 { return true; }
    z.enemy_bld != 0 && distance2(world, z.outer_x[i], z.outer_y[i], z.enemy_x, z.enemy_y) < distance2(world, z.bx, z.by, z.enemy_x, z.enemy_y)
}

/// C++: int aussenFahrzeuge(const Zustand& z, int i)  (op2_ki.hpp:1444)
pub fn outer_vehicles(world: &mut dyn World, z: &State, i: i32) -> i32 {
    if !outer_endangered(world, z, i) { return 0; }
    let iu = i as usize;
    if par(z.player).outer_guard >= 0.5 {
        let n = outer_weak(world, z, i);
        return if z.outer_attack[iu] != 0 && world.Tick() - z.outer_attack[iu] < 10000 { n.max(2) } else { n };
    }
    if z.outer_attack[iu] != 0 && world.Tick() - z.outer_attack[iu] < 10000 { return 2; }
    if z.threat >= 50 { 1 } else { 0 }
}

/// C++: int aussenTurmFehlt(const Zustand& z)  (op2_ki.hpp:1449)
pub fn outer_tower_missing(world: &mut dyn World, z: &State) -> i32 {
    for i in 0..6 {
        if outer_endangered(world, z, i) && towers_at(world, z, z.outer_x[i as usize], z.outer_y[i as usize], 6) == 0 { return i; }
    }
    -1
}


/// Rust (PAR schwachstelle, Nutzer 2026-11-17): Schwachstellen vorhersehen -- dieselbe Rechnung wie beim eigenen Angriff
/// (kampf.rs Zermuerben), aus Sicht des Gegners. Ein Aussenposten ist gefaehrdet, wenn er fuer den Gegner lohnender ist als
/// die eigene Basis (Wert / eigene Abwehr dort; Abwehr = Tuerme in 7 Kacheln + eigene Kampffahrzeuge nach Entfernung, voll bis
/// 10, nichts ab 40 Kacheln) und die Feindarmee dort mehr ausrichten kann als die Abwehr. Liefert die Wachen (Lynx), die ihn
/// wieder unter die Basis druecken, hoechstens ein Drittel der eigenen Armee; 0 = nicht gefaehrdet.
pub fn outer_weak(world: &mut dyn World, z: &State, i: i32) -> i32 {
    let iu = i as usize;
    if z.outer_id[iu] == 0 || z.enemy_army <= 0 { return 0; }
    let sp = z.player;
    let mut own: Vec<(i32, i32, i32)> = Vec::new();
    for u in world.PlayerVehicleEnum(sp) {
        if !world.IsLive(u) { continue; }
        let w = combat_value(world, u); if w <= 0 { continue; }
        let lo = world.Location(u); own.push((ed_x(world, z, lo), ed_y(world, z, lo), w));
    }
    let mut towers: Vec<(i32, i32, i32)> = Vec::new();
    for g in world.PlayerBuildingEnum(sp, mapGuardPost) {
        if !world.IsLive(g) { continue; }
        let lo = world.Location(g); let w = combat_value(world, g); towers.push((ed_x(world, z, lo), ed_y(world, z, lo), w));
    }
    let defense = |world: &mut dyn World, x: i32, y: i32| -> f64 {
        let mut a = 0.0;
        for &(tx, ty, w) in towers.iter() { if distance2(world, tx, ty, x, y) <= 7 * 7 { a += w as f64; } }
        for &(ex, ey, w) in own.iter() {
            let d = (distance2(world, ex, ey, x, y) as f64).sqrt();
            a += w as f64 * (1.0 - (d - 10.0) / 30.0).clamp(0.0, 1.0);
        }
        a
    };
    let off: Id = z.outer_id[iu];
    if !world.IsLive(off) { return 0; }
    let typ_off = world.GetType(off);
    let w_out = super::combat::weak_target_value(world, typ_off, sp) as f64;
    let w_base = super::combat::weak_target_value(world, mapCommandCenter, sp) as f64;
    let (ax, ay) = (z.outer_x[iu], z.outer_y[iu]);
    let a_out = defense(world, ax, ay);
    let a_base = defense(world, z.bx, z.by);
    if w_out / (1.0 + a_out) <= w_base / (1.0 + a_base) || (z.enemy_army as f64) <= a_out { return 0; }
    let needed = w_out * (1.0 + a_base) / w_base - 1.0 - a_out;
    let more = ((needed / VALUE_LYNX as f64).ceil() as i32).max(1);
    let limit = (z.own_mobile / VALUE_LYNX / 3).max(1);
    more.min(limit)
}


/// Umkreis (Kacheln) um die Mitte einer Basis: Tuerme darin zaehlen zu ihrer Abwehr
pub const BASE_GUARD_RADIUS: i32 = 16;

/// Kommt die Basis k fuer eine Wache in Frage? Gegruendete automatische Zweitbasis oder der stehende Aussenposten der Mission
/// (zweitbasis::postenSteht; Plan 01.12.: dieselbe Rechnung fuer alle Basen). Die eigene Wache des Postens aus seiner Fabrik
/// (zweitbasis::postenSchritt) zaehlt dort als Abwehr; Fahrzeuge aus der Wache kommen nur dazu, wenn er dann noch schwaecher ist.
pub fn base_guardable(z: &State, k: usize) -> bool {
    if k == 0 || k >= count_bases(z) { return false; }
    let b = &z.bases[k];
    (b.founding == 1 && b.kind == BASE_SECOND) || (b.kind == BASE_POST && super::super::second_base::post_stands(z.player, b.second))
}

/// Wachen je Basis (op2-ki#11, Plan 01.12.): dieselbe Schwachstellen-Rechnung wie beim Aussenposten (aussenSchwach), fuer
/// die Basen. Attraktivitaet fuer den Gegner = Wert / (1 + Abwehr dort). Wert = Basiswert (zwecke::basisWert, Erzwert im
/// Horizont) + die Kommandozentrale als Ziel (schwachZielWert; eine frisch gegruendete Basis hat noch keinen gemessenen
/// Wert, ihr Verlust kostet aber die Gruendung -- Pruefstand trupp:8: die Kommandozentrale fiel nach ~600 Ticks, bevor
/// irgendetwas kam). Abwehr = Tuerme im Umkreis BASIS_WACHE_UMKREIS + eigene Kampffahrzeuge nach Entfernung (voll bis 10,
/// nichts ab 40 Kacheln) -- ohne die Fahrzeuge der Wache und der Basis-Wachen, die hier verteilt werden (sonst schwankte die
/// Verteilung mit jedem Umzug). Die Wache steht an der Startbasis; Fahrzeug fuer Fahrzeug geht an die Basis mit der hoechsten
/// Attraktivitaet, solange diese ueber der der Startbasis liegt und die Feindarmee dort mehr ausrichten kann als die Abwehr.
/// Hoechstens ein Drittel der eigenen Armee (wie aussenSchwach), mindestens ein Fahrzeug bleibt daheim.
/// Ergebnis: Fahrzeuge je Basis (Index = Basis, 0 = Startbasis bleibt 0).
pub fn base_guards(world: &mut dyn World, z: &State) -> [i32; MAX_BASES] {
    let mut off = [0i32; MAX_BASES];
    let n = count_bases(z);
    if n <= 1 || z.enemy_army <= 0 || z.guard_at == 0 { return off; }
    let sp = z.player;
    let cand: Vec<usize> = (1..n).filter(|&k| base_guardable(z, k)).collect();
    if cand.is_empty() { return off; }
    // Pool: Wache + Basis-Wachen (die Gruppen der Basen kennt die Kampffuehrung)
    let mut pool: Vec<Id> = Vec::new();
    for g in std::iter::once(z.guard).chain(super::super::combat::base_guard_groups(sp).into_iter()) {
        for v in world.GroupEnumerator(g) { if world.IsLive(v) && fighters(world, v) && !pool.contains(&v) { pool.push(v); } }
    }
    if pool.len() < 2 { return off; }
    let mut v_sum = 0i64; for &v in &pool { v_sum += combat_value(world, v) as i64; }
    let v = (v_sum as f64 / pool.len() as f64).max(1.0);
    let mut own: Vec<(i32, i32, i32)> = Vec::new();
    for u in world.PlayerVehicleEnum(sp) {
        if !world.IsLive(u) || pool.contains(&u) { continue; }
        let w = combat_value(world, u); if w <= 0 { continue; }
        let lo = world.Location(u); own.push((ed_x(world, z, lo), ed_y(world, z, lo), w));
    }
    let mut towers: Vec<(i32, i32, i32)> = Vec::new();
    for g in world.PlayerBuildingEnum(sp, mapGuardPost) {
        if !world.IsLive(g) { continue; }
        let lo = world.Location(g); let w = combat_value(world, g); towers.push((ed_x(world, z, lo), ed_y(world, z, lo), w));
    }
    let defense = |world: &mut dyn World, x: i32, y: i32| -> f64 {
        let mut a = 0.0;
        for &(tx, ty, w) in towers.iter() { if distance2(world, tx, ty, x, y) <= BASE_GUARD_RADIUS * BASE_GUARD_RADIUS { a += w as f64; } }
        for &(ex, ey, w) in own.iter() {
            let d = (distance2(world, ex, ey, x, y) as f64).sqrt();
            a += w as f64 * (1.0 - (d - 10.0) / 30.0).clamp(0.0, 1.0);
        }
        a
    };
    let cc = super::combat::weak_target_value(world, mapCommandCenter, sp) as f64;
    let w0 = super::super::purposes::base_value(z, 0) + cc;
    let a0 = defense(world, z.bx, z.by) + v * pool.len() as f64;
    let mut targets: Vec<(usize, f64, f64)> = Vec::new();   // (Basis, Wert, Abwehr)
    for &k in &cand {
        let wk = super::super::purposes::base_value(z, k) + cc;
        let defense_v = defense(world, z.bases[k].bx, z.bases[k].by);
        targets.push((k, wk, defense_v));
    }
    let limit = ((z.own_mobile / VALUE_LYNX / 3).max(1) as usize).min(pool.len() - 1);
    let n = guards_distribute(w0, a0, &targets.iter().map(|&(_, w, a)| (w, a)).collect::<Vec<_>>(), v, limit, z.enemy_army as f64);
    for (i, &(k, _, _)) in targets.iter().enumerate() { off[k] = n[i]; }
    off
}

/// Reine Rechnung von basisWachen: Startbasis (Wert w0, Abwehr a0 mit der ganzen Wache), Ziele (Wert, Abwehr ohne Wache),
/// Fahrzeug fuer Fahrzeug (Wert v) an das attraktivste Ziel, solange es attraktiver ist als die Startbasis und die Feindarmee
/// dort mehr ausrichten kann als die Abwehr; hoechstens `grenze` Fahrzeuge. Ergebnis: Fahrzeuge je Ziel.
pub fn guards_distribute(w0: f64, mut a0: f64, targets: &[(f64, f64)], v: f64, limit: usize, enemy_army: f64) -> Vec<i32> {
    let mut a: Vec<f64> = targets.iter().map(|z| z.1).collect();
    let mut n = vec![0i32; targets.len()];
    for _ in 0..limit {
        let attr0 = w0 / (1.0 + a0);
        let mut best: Option<(usize, f64)> = None;
        for (i, &(wk, _)) in targets.iter().enumerate() {
            if enemy_army <= a[i] { continue; }
            let attr = wk / (1.0 + a[i]);
            if attr > attr0 && best.map_or(true, |b| attr > b.1) { best = Some((i, attr)); }
        }
        let Some((i, _)) = best else { break };
        a[i] += v; a0 -= v; n[i] += 1;
    }
    n
}

/// Umkreis (Kacheln) um die Mitte einer Basis, in dem Feindfahrzeuge als Angriff auf sie zaehlen (op2-ki#11 Stufe 3)
pub const ATTACK_RADIUS: i32 = 20;
/// Zeit (Ticks x Lynx), bis ein Feindtrupp eine Basis ohne Abwehr nimmt: Pruefstand trupp:8 -- 8 Laser-Lynx nehmen die
/// Kommandozentrale einer Zweitbasis in ~600 Ticks. Mit Feindwert f faellt sie nach FALL_LYNX_TICKS x WERT_LYNX / f.
pub const FALL_LYNX_TICKS: f64 = 4800.0;
/// Fahrweg eines Kampffahrzeugs je Kachel Luftlinie (Ticks; Schaetzung, Umweg x 1,3 wie bei den ConVecs schon drin)
pub const COMBAT_TICKS_PER_TILE: f64 = 20.0;

/// Reine Rechnung der Hilfe bei Angriff (op2-ki#11 Stufe 3, Plan 01.12.): lohnt es, `helfer` (Kampfwert `helferKw`, Erzwert
/// `helferErz`) zur angegriffenen Basis zu schicken? Nutzen = geretteter Wert: Wert der Basis x Anteil, der bei Ankunft noch
/// steht (1 - Fahrzeit / Fallzeit) x Siegchance (eigene Kraft dort / alle Kraft dort). Kosten = Risiko fuer die Helfer
/// (Erzwert x Feind / alle Kraft dort) + was daheim offen bleibt (`offen`, Erzwert). Ohne Uebermacht des Feindes keine Hilfe.
pub fn help_pays_off(value: f64, enemy: f64, defense: f64, helper_kw: f64, helper_ore: f64, trip: f64, fall: f64, open: f64) -> (bool, f64, f64) {
    if enemy <= defense || helper_kw <= 0.0 { return (false, 0.0, 0.0); }
    let rescue = (1.0 - trip / fall.max(1.0)).clamp(0.0, 1.0);
    let all = enemy + defense + helper_kw;
    let benefit = value * rescue * (defense + helper_kw) / all;
    let cost = helper_ore * enemy / all + open;
    (benefit > cost, benefit, cost)
}

/// Hilfe fuer angegriffene Basen (op2-ki#11 Stufe 3): je gegruendeter Zweitbasis (basisWachbar) der Feind im Umkreis
/// ANGRIFF_UMKREIS gegen die Abwehr dort (Tuerme + eigene Fahrzeuge in BASIS_WACHE_UMKREIS). Bei Uebermacht so viele Fahrzeuge
/// aus Wache und Basis-Wachen, dass die Abwehr den Feind um ein Fuenftel uebertrifft (hoechstens die Wache ohne eines), wenn hilfeLohnt:
/// Wert wie bei den Wachen (Basiswert + Kommandozentrale), Fahrzeit von der Wache, offen daheim = Wert der Startbasis x
/// Bedrohung dort x Anteil der Helfer an der Wache. Ergebnis: Fahrzeuge je Basis und je Basis eine Begruendung (leer = kein Angriff).
/// `sammel`: Fahrzeuge der Sammelgruppe, die ebenfalls helfen duerfen (Plan 01.12.: Hilfe aus Wache, Sammelgruppe,
/// Angriffstruppe) -- sie stehen hinter der Wache im Pool, die Kampffuehrung nimmt zuerst aus der Wache.
pub fn base_help(world: &mut dyn World, z: &State, wx: i32, wy: i32, gather: &[Id]) -> ([i32; MAX_BASES], Vec<String>) {
    let mut off = [0i32; MAX_BASES];
    let mut why = vec![String::new(); MAX_BASES];
    let n = count_bases(z);
    if n <= 1 || z.guard_at == 0 { return (off, why); }
    let sp = z.player;
    let cand: Vec<usize> = (1..n).filter(|&k| base_guardable(z, k)).collect();
    if cand.is_empty() { return (off, why); }
    let enemies = enemy_vehicles(world, z);
    if enemies.is_empty() { return (off, why); }
    // Pool wie bei basisWachen: Wache + Basis-Wachen (die Helfer zaehlen nicht als Abwehr dort, sonst pendelten sie heim,
    // sobald sie angekommen sind)
    let mut guard: Vec<Id> = Vec::new();
    for g in std::iter::once(z.guard).chain(super::super::combat::base_guard_groups(sp).into_iter()) {
        for v in world.GroupEnumerator(g) { if world.IsLive(v) && fighters(world, v) && !guard.contains(&v) { guard.push(v); } }
    }
    for &v in gather { if world.IsLive(v) && fighters(world, v) && !guard.contains(&v) { guard.push(v); } }
    let own = own_defense(world, z, &guard);
    if guard.len() < 2 { return (off, why); }
    let mut w_kw = 0.0; let mut w_ore = 0.0;
    for &v in &guard {
        w_kw += combat_value(world, v) as f64;
        let (t, weapon) = (world.GetType(v), world.GetWeapon(v));
        w_ore += (world.GetOreCost(t, sp) + if weapon > 0 && weapon < 128 { world.GetOreCost(weapon, sp) } else { 0 }) as f64;
    }
    let (v_kw, v_ore) = (w_kw / guard.len() as f64, w_ore / guard.len() as f64);
    let cc = super::combat::weak_target_value(world, mapCommandCenter, sp) as f64;
    let open0 = (super::super::purposes::base_value(z, 0) + cc) * z.bases[0].threat.clamp(0.0, 1.0);
    let mut free = guard.len() - 1;
    for &k in &cand {
        let (bx, by) = (z.bases[k].bx, z.bases[k].by);
        let enemy: f64 = enemies.iter().filter(|&&(x, y, _)| wrap_dx(x - bx).pow(2) + (y - by).pow(2) <= ATTACK_RADIUS * ATTACK_RADIUS).map(|e| e.2 as f64).sum();
        if enemy <= 0.0 { continue; }
        let defense: f64 = own.iter().filter(|&&(x, y, _)| wrap_dx(x - bx).pow(2) + (y - by).pow(2) <= BASE_GUARD_RADIUS * BASE_GUARD_RADIUS).map(|e| e.2 as f64).sum();
        if enemy <= defense { continue; }
        let m = (((enemy * 1.2 - defense) / v_kw.max(1.0)).ceil() as usize).max(1).min(free);
        if m == 0 { why[k] = format!("Basis {} angegriffen (Feind {:.0}, Abwehr {:.0}) -- keine Fahrzeuge frei", k, enemy, defense.max(0.0)); continue; }
        let value = super::super::purposes::base_value(z, k) + cc;
        let trip = ((wrap_dx(bx - wx).pow(2) + (by - wy).pow(2)) as f64).sqrt() * 1.3 * COMBAT_TICKS_PER_TILE;
        let fall = FALL_LYNX_TICKS * VALUE_LYNX as f64 / enemy;
        let open = open0 * m as f64 / guard.len() as f64;
        let (ja, benefit, cost) = help_pays_off(value, enemy, defense, m as f64 * v_kw, m as f64 * v_ore, trip, fall, open);
        why[k] = format!("Basis {} angegriffen (Feind {:.0}, Abwehr {:.0}): Hilfe {} Fahrzeug(e) {} -- gerettet {:.0} {} Kosten {:.0} (Fahrt {:.0}, faellt in ~{:.0} Ticks)",
            k, enemy, defense.max(0.0), m, if ja { "lohnt" } else { "lohnt nicht" }, benefit, if ja { ">" } else { "<=" }, cost, trip, fall);
        if ja { off[k] = m as i32; free -= m; }
    }
    (off, why)
}

/// Kraefte am Ort (x, y) (op2-ki#12, Risiko beim Neubau einer Kommandozentrale): Feind-Kampfwert im Umkreis ANGRIFF_UMKREIS
/// und eigene Abwehr (Kampffahrzeuge, fertige Tuerme) im Umkreis BASIS_WACHE_UMKREIS -- wie in basisHilfe
pub fn forces_at(world: &mut dyn World, z: &State, x: i32, y: i32) -> (f64, f64) {
    let enemy: f64 = enemy_vehicles(world, z).iter().filter(|&&(fx, fy, _)| wrap_dx(fx - x).pow(2) + (fy - y).pow(2) <= ATTACK_RADIUS * ATTACK_RADIUS).map(|e| e.2 as f64).sum();
    let defense: f64 = own_defense(world, z, &[]).iter().filter(|&&(ex, ey, _)| wrap_dx(ex - x).pow(2) + (ey - y).pow(2) <= BASE_GUARD_RADIUS * BASE_GUARD_RADIUS).map(|e| e.2 as f64).sum();
    (enemy, defense)
}

/// Kampffahrzeuge der Feinde: (x, y, Kampfwert)
fn enemy_vehicles(world: &mut dyn World, z: &State) -> Vec<(i32, i32, i32)> {
    let sp = z.player;
    let mut enemies: Vec<(i32, i32, i32)> = Vec::new();
    for p in 0..world.NoPlayers() {
        if p == sp || world.IsAlliedTo(sp, p) { continue; }
        for u in world.PlayerVehicleEnum(p) {
            if !world.IsLive(u) { continue; }
            let w = combat_value(world, u); if w <= 0 { continue; }
            let lo = world.Location(u); enemies.push((ed_x(world, z, lo), ed_y(world, z, lo), w));
        }
    }
    enemies
}

/// Eigene Abwehr (x, y, Kampfwert): Kampffahrzeuge ausser `ohne` (den moeglichen Helfern) und fertige Tuerme
fn own_defense(world: &mut dyn World, z: &State, without: &[Id]) -> Vec<(i32, i32, i32)> {
    let sp = z.player;
    let mut own: Vec<(i32, i32, i32)> = Vec::new();
    for u in world.PlayerVehicleEnum(sp) {
        if !world.IsLive(u) || without.contains(&u) { continue; }
        let w = combat_value(world, u); if w <= 0 { continue; }
        let lo = world.Location(u); own.push((ed_x(world, z, lo), ed_y(world, z, lo), w));
    }
    for g in world.PlayerBuildingEnum(sp, mapGuardPost) {
        if !world.IsLive(g) || world.GetCurAction(g) == moObjWait { continue; }
        let lo = world.Location(g); let w = combat_value(world, g); own.push((ed_x(world, z, lo), ed_y(world, z, lo), w));
    }
    own
}

/// Laufender Angriff (op2-ki#11, Plan 01.12.: "Ein laufender Angriff bricht nur ab, wenn sich das lohnt"): lohnt es, die
/// Angriffstruppe `truppe` zur angegriffenen Basis umzulenken? Dieselbe Rechnung wie basisHilfe (hilfeLohnt) mit der ganzen
/// Truppe als Helfer, Fahrzeit von ihrer Mitte; was offen bleibt, ist der Ertrag des Angriffs: Erzwert der Truppe x gelernte
/// Quote der Angriffsart (zerstoert / verloren, z.angriffQuote). Die Abwehr dort zaehlt Wache, Basis-Wachen und Tuerme mit --
/// hilft die Wache schon genug, bricht nichts ab. Ergebnis, wenn es sich lohnt: (Basis, Fahrzeit + Fallzeit in Ticks, Begruendung).
pub fn attack_reroute(world: &mut dyn World, z: &State, troop: &[Id]) -> Option<(usize, i32, String)> {
    let n = count_bases(z);
    if n <= 1 { return None; }
    let sp = z.player;
    let cand: Vec<usize> = (1..n).filter(|&k| base_guardable(z, k)).collect();
    let troop: Vec<Id> = troop.iter().copied().filter(|&v| world.IsLive(v) && fighters(world, v)).collect();
    if cand.is_empty() || troop.is_empty() { return None; }
    let enemies = enemy_vehicles(world, z);
    if enemies.is_empty() { return None; }
    let own = own_defense(world, z, &troop);
    let (mut combat_val, mut ore, mut mx, mut my) = (0.0f64, 0.0f64, 0i64, 0i64);
    for &v in &troop {
        combat_val += combat_value(world, v) as f64;
        let (t, weapon) = (world.GetType(v), world.GetWeapon(v));
        ore += (world.GetOreCost(t, sp) + if weapon > 0 && weapon < 128 { world.GetOreCost(weapon, sp) } else { 0 }) as f64;
        let lo = world.Location(v); mx += ed_x(world, z, lo) as i64; my += ed_y(world, z, lo) as i64;
    }
    let (mx, my) = ((mx / troop.len() as i64) as i32, (my / troop.len() as i64) as i32);
    let quote = z.attack_quote[z.attack_kind.clamp(0, 2) as usize].clamp(0.0, 5.0);
    let open = ore * quote;
    let cc = super::combat::weak_target_value(world, mapCommandCenter, sp) as f64;
    for &k in &cand {
        let (bx, by) = (z.bases[k].bx, z.bases[k].by);
        let enemy: f64 = enemies.iter().filter(|&&(x, y, _)| wrap_dx(x - bx).pow(2) + (y - by).pow(2) <= ATTACK_RADIUS * ATTACK_RADIUS).map(|e| e.2 as f64).sum();
        if enemy <= 0.0 { continue; }
        let defense: f64 = own.iter().filter(|&&(x, y, _)| wrap_dx(x - bx).pow(2) + (y - by).pow(2) <= BASE_GUARD_RADIUS * BASE_GUARD_RADIUS).map(|e| e.2 as f64).sum();
        if enemy <= defense { continue; }
        let value = super::super::purposes::base_value(z, k) + cc;
        let trip = ((wrap_dx(bx - mx).pow(2) + (by - my).pow(2)) as f64).sqrt() * 1.3 * COMBAT_TICKS_PER_TILE;
        let fall = FALL_LYNX_TICKS * VALUE_LYNX as f64 / enemy;
        let (ja, benefit, cost) = help_pays_off(value, enemy, defense, combat_val, ore, trip, fall, open);
        if ja {
            return Some((k, (trip + fall) as i32, format!("Basis {} angegriffen (Feind {:.0}, Abwehr {:.0}): Angriffstruppe ({} Fahrzeuge) kehrt um -- gerettet {:.0} > Kosten {:.0} (Ertrag des Angriffs {:.0}, Fahrt {:.0}, faellt in ~{:.0} Ticks)",
                k, enemy, defense.max(0.0), troop.len(), benefit, cost, open, trip, fall)));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::guards_distribute;
    #[test]
    fn guards_per_base() {
        // op2-ki#11: Startbasis Wert 1000 mit 10 Fahrzeugen (Wert 100) -- eine wertvolle ungeschuetzte Zweitbasis bekommt
        // Fahrzeuge, bis sie nicht mehr attraktiver ist als die Startbasis
        let n = guards_distribute(1000.0, 1000.0, &[(1000.0, 0.0)], 100.0, 9, 5000.0);
        assert_eq!(n, vec![5]);
        // wertlose Basis: nichts; Grenze greift; Feind zu schwach fuer die Abwehr dort: nichts
        assert_eq!(guards_distribute(1000.0, 1000.0, &[(50.0, 0.0)], 100.0, 9, 5000.0), vec![1]);
        assert_eq!(guards_distribute(1000.0, 1000.0, &[(1000.0, 0.0)], 100.0, 2, 5000.0), vec![2]);
        assert_eq!(guards_distribute(1000.0, 1000.0, &[(1000.0, 600.0)], 100.0, 9, 500.0), vec![0]);
        // zwei Basen: die wertvollere zuerst, beide bekommen etwas
        let n = guards_distribute(1000.0, 1000.0, &[(2000.0, 0.0), (500.0, 0.0)], 100.0, 9, 5000.0);
        assert!(n[0] > n[1] && n[1] >= 1, "{n:?}");
    }
    #[test]
    fn help_at_attack() {
        use super::help_pays_off;
        // wertvolle Basis, Hilfe nah: lohnt; zu weit (faellt vor der Ankunft): nicht; keine Uebermacht: nicht;
        // wertlose Basis gegen teure Helfer: nicht
        assert!(help_pays_off(5000.0, 40.0, 0.0, 50.0, 2000.0, 1000.0, 3000.0, 0.0).0);
        assert!(!help_pays_off(5000.0, 40.0, 0.0, 50.0, 2000.0, 4000.0, 3000.0, 0.0).0);
        assert!(!help_pays_off(5000.0, 40.0, 50.0, 50.0, 2000.0, 1000.0, 3000.0, 0.0).0);
        assert!(!help_pays_off(500.0, 40.0, 0.0, 50.0, 2000.0, 1000.0, 3000.0, 0.0).0);
        // was daheim offen bleibt, zaehlt mit
        assert!(!help_pays_off(5000.0, 40.0, 0.0, 50.0, 2000.0, 1000.0, 3000.0, 5000.0).0);        // laufender Angriff (angriffUmlenken): der Ertrag des Angriffs steht als offen -- ein ertragreicher Angriff (Quote 2 auf
        // 2000 Erz) bricht fuer eine Basis mit Wert 5000 nicht ab, ein ertragloser (Quote 0,2) schon
        assert!(!help_pays_off(5000.0, 40.0, 0.0, 80.0, 2000.0, 1000.0, 3000.0, 2000.0 * 2.0).0);
        assert!(help_pays_off(5000.0, 40.0, 0.0, 80.0, 2000.0, 1000.0, 3000.0, 2000.0 * 0.2).0);
    }
    #[test]
    fn tower_target_per_base() {
        // op2-ki#11 Stufe 2: Gewicht des Turmsolls gegen die Startbasis -- gleich wertvoll und bedroht: 1; halber Wert: 0,5;
        // bedrohter als daheim: mehr, aber hoechstens 1; wertlos: 0
        use super::super::build_choice::tower_weight;
        assert!((tower_weight(1000.0, 0.5, 1000.0, 0.5) - 1.0).abs() < 1e-9);
        assert!((tower_weight(1000.0, 0.5, 500.0, 0.5) - 0.5).abs() < 1e-9);
        let g = tower_weight(1000.0, 0.0, 500.0, 1.0);
        assert!((g - 1.0).abs() < 1e-9, "{g}");
        assert!(tower_weight(1000.0, 0.5, 500.0, 0.0) < 0.5);
        assert_eq!(tower_weight(1000.0, 0.5, 0.0, 1.0), 0.0);
    }
}
