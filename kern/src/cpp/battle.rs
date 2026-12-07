//! Erweiterung der Rust-Fassung (nicht in der C++-KI), zuschaltbar mit PAR.gefecht (nur mit kampfModell): Gefechtsfuehrung
//! im Nahbereich, bei jedem AIProc-Aufruf (alle 4 Ticks), solange gekaempft wird. Nach dem Vorbild menschlicher Spieler
//! (Nutzer, Video Leviathan/xamlit 2016): EMP betaeubt die vorderen Feinde, Stickyfoam haelt die nachrueckenden fest, damit
//! sie die Betaeubten nicht freikaempfen; die Schadenswaffen zerstoeren gezielt die Betaeubten und Festgeklebten.
//! Kein Einheitentyp bricht dafuer durch die feindlichen Reihen: Ziele nur in Reichweite plus wenig Spiel.
//! Close combat control every AIProc while fighting: EMP the front, foam the followers, focus fire on the disabled.
use std::cell::RefCell;
use std::collections::HashMap;

use super::*;

#[derive(Clone, Default)]
struct Status {
    /// letzter eigener Zielbefehl je Einheit: (Ziel, Tick)
    target: HashMap<Id, (Id, i32)>,
    /// Tick der letzten Feindberuehrung (Gefecht laeuft)
    battle: i32,
    /// letzter Ausweichzug je Einheit (Tick) -- Sperrzeit gegen Pendeln
    turn: HashMap<Id, i32>,
}

thread_local! {
    static STATUS: RefCell<[Status; 8]> = RefCell::new(Default::default());
}
pub fn reset_battle() { STATUS.with(|s| *s.borrow_mut() = Default::default()); super::battle_net::reset(); }

/// Zugziel (Engine-Kachel) mindestens 2 Kacheln vom Kartenrand -- ein Fahrbefehl ueber den Rand laesst das Original haengen.
/// Ohne bekannte Karte (Zustand ohne breite) keine Pruefung.
fn in_field(world: &mut dyn World, z: &State, x: i32, y: i32) -> bool {
    z.width <= 0 || on_map(world, z, x - z.ux, y - z.uy, 2)
}

pub fn an(z: &State) -> bool { par(z.player).battle >= 0.5 }

#[derive(Clone, Copy)]
struct Enemy { u: Id, x: i32, y: i32, value: i32, hp: i32, emp: i32, foam: i32, reach: i32 }

/// Je AIProc: Ziele im Nahkampf verteilen.
/// Eigene Kampfeinheit nahe am Feind: Id, x, y, Waffe, Reichweite
type Own = (Id, i32, i32, i32, i32);
fn d2(ax: i32, ay: i32, bx: i32, by: i32) -> i32 { wrap_dx(ax - bx).pow(2) + (ay - by).pow(2) }

/// Gefechtsfuehrung eines Spielers (Handsteuerung oder Netz). Rust 2026-11-18 in Schritte aufgeteilt (Verhalten gleich).
pub fn lead(world: &mut dyn World, z: &State) {
    if !an(z) { return; }
    // gefecht >= 1.5: gelerntes Netz (gefecht_netz.rs); ohne Netz die Handsteuerung
    if net_lead(world, z) { return; }
    let t = world.Tick();
    let sp = (z.player & 7) as usize;
    // Ohne laufendes Gefecht nur alle 20 Ticks pruefen
    let last = STATUS.with(|s| s.borrow()[sp].battle);
    if t - last > 40 && (t - step_offset(z.player)).rem_euclid(20) >= 4 { return; }   // im eigenen AIProc (op2-ki#47)
    let r = par(z.player).battle_radius as i32;
    let (enemies, towers) = enemies_capture(world, z);
    if enemies.is_empty() && towers.is_empty() { return; }
    let own = own_near(world, z, &enemies, &towers, r);
    if own.is_empty() { return; }
    STATUS.with(|s| s.borrow_mut()[sp].battle = t);
    // Schwerpunkt der eigenen Truppe: "vorne" = nah an ihr, "hinten" = weiter weg
    let (mx, my) = {
        let n = own.len() as i32;
        (own.iter().map(|e| e.1).sum::<i32>() / n, own.iter().map(|e| e.2).sum::<i32>() / n)
    };
    let game = par(z.player).battle_game as i32;   // so weit darf eine Einheit fuer ihr Ziel vorruecken
    let mut orders = targets_distribute(world, z, &own, &enemies, &towers, mx, my, game);
    let mut turns = position(world, z, t, sp, &own, &enemies, &towers, &orders);
    distance_hold(world, z, t, sp, &own, &enemies, &mut turns);
    let pull: Vec<Id> = turns.iter().map(|z| z.0).collect();
    orders.retain(|b| !pull.contains(&b.0));
    // Befehle nur bei neuem Ziel (sonst setzt die Engine den Angriff jedes Mal neu an)
    STATUS.with(|s| {
        let mut s = s.borrow_mut();
        let st = &mut s[sp];
        st.target.retain(|_, v| t - v.1 < 400);
        st.turn.retain(|_, v| t - *v < 2000);
        for &(u, x, y) in turns.iter() {
            st.turn.insert(u, t);
            world.DoMove(u, Loc::new(x, y));
            st.target.remove(&u);   // naechste Runde greift sie von dort wieder an
        }
        for (u, target) in orders {
            if st.target.get(&u).is_some_and(|v| v.0 == target) { continue; }
            world.DoAttack(u, target);
            st.target.insert(u, (target, t));
        }
    });
}

/// gefecht >= 1.5: gelerntes Netz (gefecht_netz.rs); true = das Netz hat gefuehrt (oder wartet auf seinen Takt)
fn net_lead(world: &mut dyn World, z: &State) -> bool {
    if par(z.player).battle >= 1.5 {
        if let Some(n) = super::battle_net::net(world, z.player) {
            let t = world.Tick();
            let sp = (z.player & 7) as usize;
            let last = STATUS.with(|s| s.borrow()[sp].battle);
            if t - last > 40 && (t - step_offset(z.player)).rem_euclid(20) >= 4 { return true; }
            STATUS.with(|s| s.borrow_mut()[sp].battle = t);
            let (r, lock) = (par(z.player).battle_radius as i32, par(z.player).battle_lock as i32);
            super::battle_net::lead(world, z, &n, r, lock);
            return true;
        }
    }
    false
}

/// Feinde: Kampffahrzeuge und Tuerme (Tuerme nur als Ziel der Schadenswaffen, nicht fuer EMP/Schaum)
fn enemies_capture(world: &mut dyn World, z: &State) -> (Vec<Enemy>, Vec<Enemy>) {
    let mut enemies: Vec<Enemy> = Vec::new();
    let mut towers: Vec<Enemy> = Vec::new();
    for p in 0..world.NoPlayers() {
        if p == z.player || world.IsAlliedTo(z.player, p) { continue; }
        for u in world.PlayerVehicleEnum(p) {
            if !world.IsLive(u) { continue; }
            let w = combat_value(world, u);
            if w <= 0 { continue; }
            let l = world.Location(u);
            let hp = (world.GetHitPoints(world.GetType(u), p) - world.GetDamage(u)).max(1);
            let reach = world.GetWeaponRange(world.GetWeapon(u), p).max(1);
            enemies.push(Enemy { u, x: l.x, y: l.y, value: w, hp, emp: world.time_emp(u), foam: world.time_foam(u), reach });
        }
        for u in world.PlayerBuildingEnum(p, mapGuardPost) {
            if !world.IsLive(u) { continue; }
            let l = world.Location(u);
            let hp = (world.GetHitPoints(mapGuardPost, p) - world.GetDamage(u)).max(1);
            let reach = world.GetWeaponRange(world.GetWeapon(u), p).max(1);
            towers.push(Enemy { u, x: l.x, y: l.y, value: combat_value(world, u), hp, emp: 0, foam: 0, reach });
        }
    }
    (enemies, towers)
}

/// Eigene Kampfeinheiten (nicht betaeubt) im Gefechtsradius eines Feindes
fn own_near(world: &mut dyn World, z: &State, enemies: &[Enemy], towers: &[Enemy], r: i32) -> Vec<Own> {
    let mut own: Vec<(Id, i32, i32, i32, i32)> = Vec::new();   // u, x, y, Waffe, Reichweite
    for u in world.PlayerVehicleEnum(z.player) {
        if !world.IsLive(u) || !fighters(world, u) || world.IsEMPed(u) { continue; }
        let l = world.Location(u);
        let near = enemies.iter().chain(towers.iter()).any(|f| wrap_dx(f.x - l.x).pow(2) + (f.y - l.y).pow(2) <= r * r);
        if !near { continue; }
        let w = world.GetWeapon(u);
        let reach = world.GetWeaponRange(w, z.player).max(1);
        own.push((u, l.x, l.y, w, reach));
    }
    own
}

/// Ziele: 1. EMP auf die vordersten Starken, 2. Schaum auf die Nachrueckenden, 3. Schadenswaffen auf Gelaehmte und
/// Schwache, Feuer buendeln bis das Ziel sicher faellt. Liefert (Einheit, Ziel).
#[allow(clippy::too_many_arguments)]
fn targets_distribute(world: &mut dyn World, z: &State, own: &[Own], enemies: &[Enemy], towers: &[Enemy], mx: i32, my: i32, game: i32) -> Vec<(Id, Id)> {
    // Wer zielt schon auf wen (Schaden je Ziel, damit nicht alle auf einen schiessen)
    let mut allocated: HashMap<Id, i32> = HashMap::new();
    let mut emp_target: Vec<Id> = Vec::new();
    let mut foam_target: Vec<Id> = Vec::new();
    let mut orders: Vec<(Id, Id)> = Vec::new();
    // 1. EMP: vorderste nicht betaeubte Feinde, staerkste zuerst
    for &(u, x, y, w, reach) in own.iter().filter(|e| e.3 == mapEMP) {
        let reich = (reach + game).pow(2);
        let mut best: Option<(i64, Id)> = None;
        for f in enemies.iter() {
            if f.emp > 2 || emp_target.contains(&f.u) || d2(x, y, f.x, f.y) > reich { continue; }
            // vorne (nah am eigenen Schwerpunkt) und stark
            let score = f.value as i64 * 1000 - d2(mx, my, f.x, f.y) as i64;
            if best.map_or(true, |b| score > b.0) { best = Some((score, f.u)); }
        }
        if let Some((_, target)) = best { emp_target.push(target); orders.push((u, target)); }
        let _ = w;
    }
    // 2. Stickyfoam: die nachrueckenden -- weiter hinten als die Betaeubten, nicht betaeubt, nicht schon verklebt
    for &(u, x, y, _, reach) in own.iter().filter(|e| e.3 == mapStickyfoam) {
        let reich = (reach + game).pow(2);
        let mut best: Option<(i64, Id)> = None;
        for f in enemies.iter() {
            if f.foam > 2 || f.emp > 2 || emp_target.contains(&f.u) || foam_target.contains(&f.u) || d2(x, y, f.x, f.y) > reich { continue; }
            // hinten (weit vom eigenen Schwerpunkt), aber erreichbar; staerkere zuerst
            let score = d2(mx, my, f.x, f.y) as i64 * 10 + f.value as i64;
            if best.map_or(true, |b| score > b.0) { best = Some((score, f.u)); }
        }
        if let Some((_, target)) = best { foam_target.push(target); orders.push((u, target)); }
    }
    // 3. Schadenswaffen: Betaeubte und Festgeklebte zuerst, dann die schwaechsten; Feuer buendeln bis das Ziel sicher faellt
    let mut sort: Vec<&(Id, i32, i32, i32, i32)> = own.iter().filter(|e| e.3 != mapEMP && e.3 != mapStickyfoam).collect();
    sort.sort_by_key(|e| d2(e.1, e.2, mx, my));
    for &&(u, x, y, w, reach) in sort.iter() {
        let reich = (reach + game).pow(2);
        let damage = world.GetPenetrationDamage(w, z.player).max(1) + world.GetConcussionDamage(w, z.player) / 2;
        let mut best: Option<(i64, Id)> = None;
        for f in enemies.iter().chain(towers.iter()) {
            if d2(x, y, f.x, f.y) > reich { continue; }
            let already = *allocated.get(&f.u).unwrap_or(&0);
            if already >= f.hp * 2 { continue; }   // faellt schon sicher
            let paralyzed = f.emp > 2 || f.foam > 2 || emp_target.contains(&f.u) || foam_target.contains(&f.u);
            let score = (if paralyzed { 1_000_000 } else { 0 }) + (f.value as i64 * 1000) / (f.hp as i64).max(1) - d2(x, y, f.x, f.y) as i64;
            if best.map_or(true, |b| score > b.0) { best = Some((score, f.u)); }
        }
        if let Some((_, target)) = best {
            *allocated.entry(target).or_insert(0) += damage * 8;   // grob: Schaden einiger Schuesse
            orders.push((u, target));
        }
    }
    orders
}

/// 4. Stellung (Nutzer): ausserhalb der feindlichen Feuerreichweite bleiben, wo es geht -- nicht um jeden Preis.
/// Bedrohung eines Feldes = Summe der Kampfwerte feindlicher Schuetzen (nicht betaeubt), die es erreichen. Eine Einheit
/// weicht nur aus, wenn ein befahrbares Feld bis 2 Kacheln weit deutlich weniger bedroht ist. Liefert Zuege (Einheit, x, y).
#[allow(clippy::too_many_arguments)]
fn position(world: &mut dyn World, z: &State, t: i32, sp: usize, own: &[Own], enemies: &[Enemy], towers: &[Enemy], orders: &[(Id, Id)]) -> Vec<(Id, i32, i32)> {
    let mut turns: Vec<(Id, i32, i32)> = Vec::new();
    if par(z.player).battle_position >= 0.5 {
        let pg = par(z.player);
        let plus = pg.battle_range_plus;
        let threat_w = pg.battle_threat_value.clamp(0.0, 1.0);
        let tower_ids: Vec<Id> = towers.iter().map(|f| f.u).collect();
        let protect: Vec<&Enemy> = enemies.iter().chain(towers.iter()).filter(|f| f.emp <= 2).collect();
        // Bedrohung eines Feldes: je erreichender Schuetze (1 - gw) + gw x Kampfwert, Tuerme mal gefechtTurmGewicht
        let threat = |x: i32, y: i32| -> i32 {
            let mut b = 0.0f64;
            for f in protect.iter() {
                let r = f.reach as f64 + plus;
                if (d2(x, y, f.x, f.y) as f64) <= r * r {
                    let e = (1.0 - threat_w) + threat_w * f.value.max(1) as f64;
                    b += if tower_ids.contains(&f.u) { e * pg.battle_tower_weight } else { e };
                }
            }
            (b * 10.0).round() as i32
        };
        let targets: HashMap<Id, Id> = orders.iter().cloned().collect();
        let mut occupied: Vec<(i32, i32)> = own.iter().map(|e| (e.1, e.2)).collect();
        let locked: HashMap<Id, i32> = STATUS.with(|s| s.borrow()[sp].turn.clone());
        let lock = par(z.player).battle_lock as i32;
        for &(u, x, y, w, reach) in own.iter() {
            if locked.get(&u).is_some_and(|&tz| t - tz < lock) { continue; }
            let now = threat(x, y);
            if now == 0 { continue; }
            let typ = world.GetType(u);
            let hp_max = world.GetHitPoints(typ, z.player).max(1);
            let damaged = world.GetDamage(u) as f64 > hp_max as f64 * pg.battle_retreat_damage;
            let support = w == mapEMP || w == mapStickyfoam;
            let target = targets.get(&u).and_then(|&zz| enemies.iter().chain(towers.iter()).find(|f| f.u == zz)).map(|f| (f.x, f.y));
            // Wertung eines Feldes: Bedrohung, Verlust des Ziels, Weg
            let value = |bx: i32, by: i32, b: i32| -> i32 {
                let mut v = b as f64;
                if let Some((target_x, target_y)) = target { if !damaged && d2(bx, by, target_x, target_y) > reach * reach { v += if support { pg.battle_support_penalty } else { pg.battle_target_penalty }; } }
                (v + pg.battle_path * d2(bx, by, x, y) as f64) as i32
            };
            let start = value(x, y, now);
            let mut best = (start, x, y);
            let evade = pg.battle_evade.max(1.0) as i32;
            for dy in -evade..=evade { for dx in -evade..=evade {
                if dx == 0 && dy == 0 { continue; }
                let (nx, ny) = (x + dx, y + dy);
                if occupied.contains(&(nx, ny)) { continue; }
                if !in_field(world, z, nx, ny) { continue; }
                let c = world.GetCellType(Loc::new(nx, ny));
                if !cell_passable(world, c) { continue; }
                let v = value(nx, ny, threat(nx, ny));
                if v < best.0 { best = (v, nx, ny); }
            } }
            // nur bei deutlicher Verbesserung (ein Viertel der jetzigen Bedrohung) -- sonst bleibt sie und kaempft
            if best.1 != x || best.2 != y {
                if (start - best.0) as f64 >= (now as f64 * pg.battle_better).max(10.0) {
                    occupied.push((best.1, best.2));
                    turns.push((u, best.1, best.2));
                }
            }
        }
    }
    turns
}

/// 5. Abstand halten (Nutzer 2026-11-17): wer weiter reicht als sein naechster schussbereiter Gegner, faehrt zurueck,
/// sobald der Gegner auf dessen Reichweite + 1 heran ist -- bis knapp innerhalb der eigenen Reichweite, hoechstens 3 Kacheln.
fn distance_hold(world: &mut dyn World, z: &State, t: i32, sp: usize, own: &[Own], enemies: &[Enemy], turns: &mut Vec<(Id, i32, i32)>) {
    if par(z.player).battle_distance >= 0.5 {
        let lock_a = par(z.player).battle_distance_lock as i32;
        let locked: HashMap<Id, i32> = STATUS.with(|s| s.borrow()[sp].turn.clone());
        let mut occupied: Vec<(i32, i32)> = own.iter().map(|e| (e.1, e.2)).chain(turns.iter().map(|z| (z.1, z.2))).collect();
        for &(u, x, y, w, reach) in own.iter() {
            if w == mapEMP || w == mapStickyfoam || turns.iter().any(|z| z.0 == u) { continue; }
            if locked.get(&u).is_some_and(|&tz| t - tz < lock_a) { continue; }
            // naechster Gegner, der schiessen kann (nicht betaeubt; festgeklebte schiessen weiter, fahren aber nicht)
            let Some(f) = enemies.iter().filter(|f| f.emp <= 2).min_by_key(|f| d2(x, y, f.x, f.y)) else { continue };
            if reach <= f.reach { continue; }
            let d = (d2(x, y, f.x, f.y) as f64).sqrt();
            if d > f.reach as f64 + 1.0 || d < 0.5 { continue; }
            // Zielabstand knapp innerhalb der eigenen Reichweite
            let target_count = (reach as f64 - 0.5).max(f.reach as f64 + 1.5);
            let step = (target_count - d).clamp(1.0, 3.0);
            let (ux, uy) = ((x - f.x) as f64 / d, (y - f.y) as f64 / d);
            // geradeaus zurueck, sonst schraeg links/rechts
            let mut chosen: Option<(i32, i32)> = None;
            for angle in [0.0f64, 0.5, -0.5, 1.0, -1.0] {
                let (c, s) = (libm::cos(angle), libm::sin(angle));
                let (rx, ry) = (ux * c - uy * s, ux * s + uy * c);
                let (nx, ny) = ((x as f64 + rx * step).round() as i32, (y as f64 + ry * step).round() as i32);
                if (nx, ny) == (x, y) || occupied.contains(&(nx, ny)) { continue; }
                if !in_field(world, z, nx, ny) { continue; }
                let c = world.GetCellType(Loc::new(nx, ny));
                if !cell_passable(world, c) { continue; }
                // nicht in die Reichweite eines anderen Gegners hinein
                if enemies.iter().any(|g| g.u != f.u && g.emp <= 2 && (d2(nx, ny, g.x, g.y) as f64) < ((g.reach as f64) + 0.5).powi(2)) { continue; }
                chosen = Some((nx, ny)); break;
            }
            if let Some((nx, ny)) = chosen { occupied.push((nx, ny)); turns.push((u, nx, ny)); }
        }
    }
}
