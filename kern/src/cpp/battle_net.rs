//! Lernbare Gefechtsfuehrung (Rust, PAR.gefecht >= 1.5): fuer jede eigene Einheit im Nahkampf werden alle Moeglichkeiten
//! bewertet -- jedes Ziel in Reichweite (Angriff) und jedes Feld bis 2 Kacheln (Stellung, das eigene Feld = halten) -- und
//! die beste ausgefuehrt. Die Bewertung ist ein kleines Netz: linearer Teil (Zwischenstufe "lernbare Formel") plus eine
//! versteckte Schicht (tanh). Gewichte lernt die Gefechts-Arena per Evolutionsstrategie (op2ki-sim --gefecht-lernen).
//! Learnable close-combat control: score every option (attack a target in range, move to a tile) with a small net.
use std::cell::RefCell;
use std::collections::HashMap;

use super::*;

/// Merkmale je (Einheit, Moeglichkeit). Reihenfolge = Bedeutung der Gewichte, nicht aendern ohne neues Training.
pub const M: usize = 24;
pub const FEATURES: [&str; M] = [
    "eins", "istEMP", "istSchaum", "istSchaden", "eigeneHP", "eigeneBedrohung", "istZug",
    "zielHP", "zielWert", "zielBetaeubt", "zielVerklebt", "zielAbstand", "zielVorne", "zielHaufen", "zielSchonBedient",
    "zielTurm", "zielTrifftMich", "feldBedrohung", "feldHaeltZiel", "feldWeg", "feldFeindAbstand",
    "EMPxHaufen", "SchaumxHinten", "SchadenxGelaehmt",
];

#[derive(Clone, Debug)]
pub struct Net {
    pub hidden: usize,
    /// linear: M; versteckt: H x M (Eingang), H (Ausgang)
    pub w: Vec<f32>,
}

impl Net {
    pub fn count(hidden: usize) -> usize { M + hidden * M + hidden }
    /// Startwerte: lineare Handformel (etwa wie die Handsteuerung), versteckte Schicht klein und Ausgang 0.
    pub fn start(hidden: usize, seed: u64) -> Net {
        let mut w = vec![0f32; Net::count(hidden)];
        let lin: [(usize, f32); 15] = [(6, -1.0), (7, -0.5), (8, 0.5), (11, -0.3), (12, -0.05), (13, 0.2), (14, -1.0), (15, -0.3),
            (17, -2.0), (18, 1.0), (19, -0.2), (20, 0.1), (21, 1.0), (22, 0.5), (23, 2.0)];
        for (i, v) in lin { w[i] = v; }
        let mut s = seed | 1;
        for k in M..M + hidden * M {
            s ^= s << 13; s ^= s >> 7; s ^= s << 17;
            w[k] = ((s % 2001) as f32 / 1000.0 - 1.0) * 0.3;
        }
        Net { hidden, w }
    }
    pub fn rate(&self, x: &[f32; M]) -> f32 {
        let mut y = 0.0f32;
        for i in 0..M { y += self.w[i] * x[i]; }
        let h = self.hidden;
        for j in 0..h {
            let mut a = 0.0f32;
            let o = M + j * M;
            for i in 0..M { a += self.w[o + i] * x[i]; }
            y += self.w[M + h * M + j] * libm::tanhf(a);
        }
        y
    }
    /// Hash fuer die Spur: versteckt + Gewichte (netzquelle::hashGewichte)
    pub fn hash(&self) -> u32 { let mut g = vec![self.hidden as f32]; g.extend_from_slice(&self.w); super::net_source::hash_weights(&g) }
    pub fn to_text(&self) -> String {
        let mut s = format!("versteckt={}\n", self.hidden);
        for v in &self.w { s.push_str(&format!("{:.6}\n", v)); }
        s
    }
    pub fn off_text(t: &str) -> Option<Net> {
        let mut z = t.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
        let h: usize = z.next()?.strip_prefix("versteckt=")?.trim().parse().ok()?;
        let w: Vec<f32> = z.filter_map(|l| l.trim().parse().ok()).collect();
        if w.len() != Net::count(h) { return None; }
        Some(Net { hidden: h, w })
    }
}

thread_local! {
    /// Netz je Spieler (die Arena setzt es direkt, sonst das eingebaute)
    pub static NETS: RefCell<[Option<Net>; 8]> = RefCell::new(Default::default());
    static TURN: RefCell<[HashMap<Id, i32>; 8]> = RefCell::new(Default::default());
    static TARGET: RefCell<[HashMap<Id, Id>; 8]> = RefCell::new(Default::default());
    static LOADED: RefCell<[bool; 8]> = const { RefCell::new([false; 8]) };
    static SOURCE: RefCell<[String; 8]> = RefCell::new(Default::default());
}
/// Netz direkt setzen (Arena, Simulator); None = ohne Netz (Handsteuerung), dann auch nichts nachladen
pub fn set(sp: i32, n: Option<Net>) {
    let i = (sp & 7) as usize;
    NETS.with(|x| x.borrow_mut()[i] = n);
    LOADED.with(|g| g.borrow_mut()[i] = true);
    SOURCE.with(|q| q.borrow_mut()[i] = "gesetzt".to_string());
}
pub fn reset() {
    NETS.with(|x| *x.borrow_mut() = Default::default());
    TURN.with(|x| *x.borrow_mut() = Default::default());
    TARGET.with(|x| *x.borrow_mut() = Default::default());
    LOADED.with(|x| *x.borrow_mut() = [false; 8]);
    SOURCE.with(|x| *x.borrow_mut() = Default::default());
}

/// Das gelernte Netz (orakel/gn_mlp16_best.txt, 16 versteckte Knoten), fest eingebaut (op2-ki#32, GitHub #3): eine Datei
/// KI-Gefecht-Netz.txt im Wissensordner aendert nichts mehr, sonst rechneten Rechner/Replays mit verschiedenen Netzen.
const BUILT_IN: &str = include_str!("gefecht_netz.txt");

/// Netz fuer den Spieler: von der Arena gesetzt, sonst einmal laden -- eingebaut, nur fuer Experimente aus der Datei in
/// OP2KI_GEFECHT_NETZ.
pub fn net(_world: &mut dyn World, sp: i32) -> Option<Net> {
    let i = (sp & 7) as usize;
    if let Some(n) = NETS.with(|x| x.borrow()[i].clone()) { return Some(n); }
    if !LOADED.with(|g| g.borrow()[i]) {
        let (n, q) = super::net_source::choose("OP2KI_GEFECHT_NETZ", BUILT_IN, Net::off_text);
        set(sp, n.clone());
        SOURCE.with(|x| x.borrow_mut()[i] = q);
        return n;
    }
    None
}
/// Herkunft des Netzes fuer die Spur (eingebaut, OP2KI_GEFECHT_NETZ=..., gesetzt)
pub fn source(sp: i32) -> String { SOURCE.with(|q| q.borrow()[(sp & 7) as usize].clone()) }

#[derive(Clone, Copy)]
struct F { u: Id, x: i32, y: i32, value: i32, hp: i32, hp_max: i32, emp: i32, foam: i32, reach: i32, tower: bool }

/// Eigene Einheit im Gefecht: Id, x, y, Waffe, Reichweite, Wert, HP-Anteil
type Own = (Id, i32, i32, i32, i32, i32, f32);
fn d2(ax: i32, ay: i32, bx: i32, by: i32) -> i32 { wrap_dx(ax - bx).pow(2) + (ay - by).pow(2) }
/// Bedrohung eines Feldes: Kampfwert der schussbereiten Feinde, die es erreichen (Reichweite + 1)
fn threat(protect: &[&F], x: i32, y: i32) -> f32 {
    let mut b = 0f32;
    for f in protect.iter() { let r = f.reach + 1; if d2(x, y, f.x, f.y) <= r * r { b += f.value.max(1) as f32; } }
    b
}
/// Feindliche Fahrzeuge im Umkreis von 2 Kacheln (Haufen, fuer EMP)
fn pile(enemies: &[F], x: i32, y: i32) -> f32 { enemies.iter().filter(|f| !f.tower && d2(x, y, f.x, f.y) <= 4).count() as f32 }

/// Fuehrt das Gefecht eines Spielers mit dem Netz (ein Aufruf je AIProc): je eigene Einheit bewertet das Netz alle
/// Angriffsziele in Reichweite + 2 und alle Felder bis 2 Kacheln (halten/ausweichen) und nimmt das Beste.
/// Rust 2026-11-18 aufgeteilt (Verhalten gleich).
pub fn lead(world: &mut dyn World, z: &State, n: &Net, radius: i32, lock: i32) {
    let sp = z.player;
    let si = (sp & 7) as usize;
    let t = world.Tick();
    data::intent_set(z);   // Datensammler, nur beobachten
    let enemies = enemies_capture(world, sp);
    if enemies.is_empty() { return; }
    let own = own_capture(world, sp, &enemies, radius);
    if own.is_empty() { return; }
    let k = own.len() as i32;
    let (mx, my) = (own.iter().map(|e| e.1).sum::<i32>() / k, own.iter().map(|e| e.2).sum::<i32>() / k);
    let protect: Vec<&F> = enemies.iter().filter(|f| f.emp <= 2).collect();
    let mut served: HashMap<Id, f32> = HashMap::new();
    let mut occupied: Vec<(i32, i32)> = own.iter().map(|e| (e.1, e.2)).collect();
    let old: HashMap<Id, Id> = TARGET.with(|z| z.borrow()[si].clone());
    let locked: HashMap<Id, i32> = TURN.with(|z| z.borrow()[si].clone());
    let mut attacks: Vec<(Id, Id)> = Vec::new();
    let mut turns: Vec<(Id, i32, i32)> = Vec::new();
    for e in own.iter() {
        unit_decide(world, n, sp, t, lock, e, &enemies, &protect, (mx, my), &locked, &mut served, &mut occupied, &mut attacks, &mut turns);
    }
    TARGET.with(|zz| {
        let mut zz = zz.borrow_mut();
        let m = &mut zz[si];
        for &(u, target) in attacks.iter() {
            if old.get(&u) == Some(&target) { continue; }
            world.DoAttack(u, target);
            m.insert(u, target);
        }
        for &(u, _, _) in turns.iter() { m.remove(&u); }
    });
    TURN.with(|zg| {
        let mut zg = zg.borrow_mut();
        let m = &mut zg[si];
        m.retain(|_, v| t - *v < 2000);
        for &(u, x, y) in turns.iter() { world.DoMove(u, Loc::new(x, y)); m.insert(u, t); }
    });
}

/// Feinde: Kampffahrzeuge und Tuerme samt Trefferpunkten, EMP-/Schaumzeit und Reichweite
fn enemies_capture(world: &mut dyn World, sp: i32) -> Vec<F> {
    let mut enemies: Vec<F> = Vec::new();
    for p in 0..world.NoPlayers() {
        if p == sp || world.IsAlliedTo(sp, p) { continue; }
        for u in world.PlayerVehicleEnum(p) {
            if !world.IsLive(u) { continue; }
            let w = combat_value(world, u);
            if w <= 0 { continue; }
            let l = world.Location(u);
            let ty = world.GetType(u);
            let hp_max = world.GetHitPoints(ty, p).max(1);
            enemies.push(F { u, x: l.x, y: l.y, value: w, hp: (hp_max - world.GetDamage(u)).max(1), hp_max, emp: world.time_emp(u), foam: world.time_foam(u),
                            reach: world.GetWeaponRange(world.GetWeapon(u), p).max(1), tower: false });
        }
        for u in world.PlayerBuildingEnum(p, mapGuardPost) {
            if !world.IsLive(u) { continue; }
            let l = world.Location(u);
            let hp_max = world.GetHitPoints(mapGuardPost, p).max(1);
            enemies.push(F { u, x: l.x, y: l.y, value: combat_value(world, u), hp: (hp_max - world.GetDamage(u)).max(1), hp_max, emp: 0, foam: 0,
                            reach: world.GetWeaponRange(world.GetWeapon(u), p).max(1), tower: true });
        }
    }
    enemies
}

/// Eigene Kampfeinheiten (nicht betaeubt) im Gefechtsradius eines Feindes
fn own_capture(world: &mut dyn World, sp: i32, enemies: &[F], radius: i32) -> Vec<Own> {
    let mut own: Vec<(Id, i32, i32, i32, i32, i32, f32)> = Vec::new();   // u, x, y, Waffe, Reichweite, Wert, HP-Anteil
    for u in world.PlayerVehicleEnum(sp) {
        if !world.IsLive(u) || !fighters(world, u) || world.IsEMPed(u) { continue; }
        let l = world.Location(u);
        if !enemies.iter().any(|f| d2(f.x, f.y, l.x, l.y) <= radius * radius) { continue; }
        let w = world.GetWeapon(u);
        let ty = world.GetType(u);
        let hp_max = world.GetHitPoints(ty, sp).max(1);
        own.push((u, l.x, l.y, w, world.GetWeaponRange(w, sp).max(1), combat_value(world, u).max(1), (hp_max - world.GetDamage(u)) as f32 / hp_max as f32));
    }
    own
}

/// Eine Einheit: bestes Ziel oder bestes Feld nach dem Netz
#[allow(clippy::too_many_arguments)]
fn unit_decide(world: &mut dyn World, n: &Net, sp: i32, t: i32, lock: i32, e: &Own, enemies: &[F], protect: &[&F], (mx, my): (i32, i32),
                      locked: &HashMap<Id, i32>, served: &mut HashMap<Id, f32>, occupied: &mut Vec<(i32, i32)>,
                      attacks: &mut Vec<(Id, Id)>, turns: &mut Vec<(Id, i32, i32)>) {
    let &(u, x, y, w, reach, own_value, hp_a) = e;
    let (is_e, is_s) = (w == mapEMP, w == mapStickyfoam);
    let is_d = !is_e && !is_s;
    let b_now = (threat(protect, x, y) / own_value as f32).min(3.0);
    let mut base = [0f32; M];
    base[0] = 1.0; base[1] = is_e as i32 as f32; base[2] = is_s as i32 as f32; base[3] = is_d as i32 as f32;
    base[4] = hp_a; base[5] = b_now;
    let mut best: (f32, i32, Id, i32, i32) = (f32::MIN, 0, 0, x, y);   // Wertung, Art (1 Angriff, 2 Zug), Ziel, Feld
    // Datensammler (nur beobachten): alle Moeglichkeiten mit Merkmalen und die gewaehlte
    let gather = data::battle_at(t);
    let mut opt: Vec<(i32, [f32; M])> = Vec::new();
    let mut choice = usize::MAX;
    // Angriffe
    let reich = reach + 2;
    let mut best_target: Option<(i32, i32)> = None;
    for f in enemies.iter() {
        let d = d2(x, y, f.x, f.y);
        if d > reich * reich { continue; }
        if (is_e || is_s) && f.tower { continue; }
        let mut m = base;
        m[6] = 0.0;
        m[7] = f.hp as f32 / f.hp_max as f32;
        m[8] = (f.value as f32 / own_value as f32).min(3.0);
        m[9] = (f.emp > 2) as i32 as f32;
        m[10] = (f.foam > 2) as i32 as f32;
        m[11] = ((d as f32).sqrt() / reach as f32).min(2.0);
        m[12] = (d2(mx, my, f.x, f.y) as f32).sqrt() / 10.0;
        m[13] = pile(enemies, f.x, f.y) / 5.0;
        m[14] = (served.get(&f.u).copied().unwrap_or(0.0) / f.hp as f32).min(2.0);
        m[15] = f.tower as i32 as f32;
        m[16] = (d <= (f.reach + 1) * (f.reach + 1)) as i32 as f32;
        m[21] = m[1] * m[13]; m[22] = m[2] * m[12]; m[23] = m[3] * (m[9].max(m[10]));
        let v = n.rate(&m);
        if gather { opt.push((1, m)); }
        if v > best.0 { best = (v, 1, f.u, x, y); best_target = Some((f.x, f.y)); if gather { choice = opt.len() - 1; } }
    }
    // Felder (eigenes = halten); bei Sperre nur halten
    let may = locked.get(&u).map_or(true, |&tz| t - tz >= lock);
    let target_xy = best_target.or_else(|| enemies.iter().min_by_key(|f| d2(x, y, f.x, f.y)).map(|f| (f.x, f.y)));
    for dy in -2..=2i32 { for dx in -2..=2i32 {
        if (dx != 0 || dy != 0) && !may { continue; }
        let (nx, ny) = (x + dx, y + dy);
        if (dx != 0 || dy != 0) && occupied.contains(&(nx, ny)) { continue; }
        if dx != 0 || dy != 0 { let c = world.GetCellType(Loc::new(nx, ny)); if !cell_passable(world, c) { continue; } }
        let mut m = base;
        m[6] = 1.0;
        m[17] = (threat(protect, nx, ny) / own_value as f32).min(3.0);
        m[18] = target_xy.map_or(0.0, |(target_x, target_y)| (d2(nx, ny, target_x, target_y) <= reach * reach) as i32 as f32);
        m[19] = ((dx * dx + dy * dy) as f32).sqrt() / 2.0;
        let enemy_d2 = enemies.iter().map(|f| d2(nx, ny, f.x, f.y)).min().unwrap_or(10000);
        m[20] = ((enemy_d2 as f32).sqrt() / reach as f32).min(3.0);
        let v = n.rate(&m);
        if gather { opt.push((2, m)); }
        if v > best.0 { best = (v, 2, 0, nx, ny); if gather { choice = opt.len() - 1; } }
    }}
    if gather && choice != usize::MAX { let ty = world.GetType(u); data::battle(sp, t, u, ty, w, &opt, choice); }
    match best.1 {
        1 => {
            let f = enemies.iter().find(|f| f.u == best.2).unwrap();
            let damage = (world.GetPenetrationDamage(w, sp).max(1) + world.GetConcussionDamage(w, sp) / 2) as f32 * 8.0;
            *served.entry(f.u).or_insert(0.0) += damage;
            attacks.push((u, best.2));
        }
        2 if best.3 != x || best.4 != y => { occupied.push((best.3, best.4)); turns.push((u, best.3, best.4)); }
        _ => {}
    }
}
