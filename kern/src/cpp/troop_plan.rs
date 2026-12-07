//! Rust (Nutzer 2026-11-18, Truppnetz): ein gelerntes Netz sagt fuer einen Angriffsplan (Ziel, Rueckzugsschwelle, danach
//! weiter oder heim) vorher, was er beim Gegner kaputt macht und was er selbst kostet -- beides je Startwert des Trupps.
//! Gelernt in der Truppen-Arena des Simulators (sim/src/trupp_arena.rs: jede Uebungslage mit allen Plaenen durchgespielt).
//! Die Merkmale hier muessen genau denen der Arena (plan_merkmale) entsprechen.
//!  - Angriff (PAR truppPlan): Zermuerben waehlt Ziel und Plan nach Schaden - truppRisiko x Verlust.
//!  - Abwehr (PAR truppAbwehr): dasselbe Netz aus Sicht des Gegners auf die eigenen Aussenposten -- wo lohnt sich ein
//!    Ueberfall fuer ihn? Dort so viele Wachen hin, bis es sich nicht mehr lohnt als gegen die Basis.
use std::cell::RefCell;

use super::api::*;
use super::helpers::*;
use super::world::{Id, World};
use super::state::State;
use super::routes::RoutesInfo;

pub const D: usize = 26;
const PH: usize = 32;
/// wie die Arena: Mineneinkommen ueber den Horizont als Zielwert
const MINE_INCOME: i32 = 12600;

thread_local! {
    static NET: RefCell<Option<Vec<f32>>> = const { RefCell::new(None) };
    static LOADED: RefCell<bool> = const { RefCell::new(false) };
    static SOURCE: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Standardnetz (orakel/trupp/truppnetz_routen.txt, gelernt 2026-11-18), fest eingebaut (op2-ki#32, GitHub #3): eine Datei
/// im Wissensordner aendert nichts mehr, sonst rechneten Rechner/Replays mit verschiedenen Netzen.
const BUILT_IN: &str = include_str!("trupp_netz.txt");

fn n_gew() -> usize { PH * D + PH + 2 * PH + 2 }

pub fn off_text(t: &str) -> Option<Vec<f32>> {
    let g: Vec<f32> = t.split_whitespace().filter_map(|s| s.parse().ok()).collect();
    if g.len() == n_gew() { Some(g) } else { None }
}
/// Fuer Simulator/Arena: Netz direkt setzen
pub fn set(n: Option<Vec<f32>>) { NET.with(|x| *x.borrow_mut() = n); LOADED.with(|g| *g.borrow_mut() = true); SOURCE.with(|q| *q.borrow_mut() = "gesetzt".to_string()); }
pub fn reset() { NET.with(|x| *x.borrow_mut() = None); LOADED.with(|g| *g.borrow_mut() = false); SOURCE.with(|q| q.borrow_mut().clear()); }

/// Netz laden: eingebaut (EINGEBAUT); nur fuer Experimente ersetzt die Umgebungsvariable OP2KI_TRUPP_NETZ (Datei) es.
pub fn loaded(_world: &mut dyn World) -> bool {
    if !LOADED.with(|g| *g.borrow()) {
        LOADED.with(|g| *g.borrow_mut() = true);
        let (n, q) = super::net_source::choose("OP2KI_TRUPP_NETZ", BUILT_IN, off_text);
        NET.with(|x| *x.borrow_mut() = n);
        SOURCE.with(|x| *x.borrow_mut() = q);
    }
    NET.with(|x| x.borrow().is_some())
}
/// Herkunft des geladenen Netzes (eingebaut, OP2KI_TRUPP_NETZ=..., gesetzt) fuer die Spur
pub fn source() -> String { SOURCE.with(|q| q.borrow().clone()) }
/// Hash der Gewichte (netzquelle::hashGewichte), None ohne Netz
pub fn hash() -> Option<u32> { NET.with(|n| n.borrow().as_ref().map(|g| super::net_source::hash_weights(g))) }

/// (Schaden beim Gegner, eigener Verlust) je Startwert des Trupps
pub fn forecast(x: &[f32; D]) -> Option<[f32; 2]> {
    NET.with(|nz| {
        let b = nz.borrow(); let g = b.as_ref()?;
        let o = PH * D + PH; let n = n_gew();
        let mut y = [g[n - 2], g[n - 1]];
        for h in 0..PH {
            let mut a = g[PH * D + h]; for i in 0..D { a += g[h * D + i] * x[i]; }
            let t = libm::tanhf(a); y[0] += g[o + h] * t; y[1] += g[o + PH + h] * t;
        }
        Some(y)
    })
}

/// Ein Fahrzeug, wie die Arena es zaehlt: Erzkosten (Fahrgestell + Waffe) x verbleibende Trefferpunkte
pub fn veh_value(world: &mut dyn World, u: Id) -> i32 {
    let p = world.OwnerID(u); let t = world.GetType(u);
    let k = world.GetOreCost(t, p) + world.GetOreCost(world.GetWeapon(u), p);
    let hp = world.GetHitPoints(t, p).max(1);
    k * (hp - world.GetDamage(u)).max(0) / hp
}

/// Platz im Zieltyp-Kodierung der Arena (Zentrale, Strukturfabrik, Kraftwerk, Schmelze, Wohnhaus, Mine, Lastwagen)
pub fn target_class(t: i32) -> Option<usize> {
    if t == mapCommandCenter { Some(0) }
    else if t == mapStructureFactory || t == mapVehicleFactory || t == mapArachnidFactory { Some(1) }
    else if t == mapTokamak || t == mapMHDGenerator || t == mapSolarPowerArray || t == mapGeothermalPlant { Some(2) }
    else if t == mapCommonOreSmelter || t == mapRareOreSmelter { Some(3) }
    else if t == mapResidence || t == mapAdvancedResidence || t == mapReinforcedResidence { Some(4) }
    else if t == mapCommonOreMine || t == mapRareOreMine || t == mapMagmaWell { Some(5) }
    else if t == mapCargoTruck { Some(6) }
    else { None }
}

/// Zielwert wie die Arena (ziel_wert): Erz + 2 x Seltenerz (mind. 100), Minen zusaetzlich ihr Einkommen, Lastwagen ihre Kosten
pub fn target_value(world: &mut dyn World, t: i32, p: i32) -> i32 {
    if t == mapCargoTruck { return world.GetOreCost(t, p); }
    let b = (world.GetOreCost(t, p) + 2 * world.GetRareOreCost(t, p)).max(100);
    if target_class(t) == Some(5) { b + MINE_INCOME } else { b }
}

/// Eine Seite der Lage in Kacheln: Fahrzeuge (x, y, Wert)
pub struct Side { pub veh: Vec<(i32, i32, i32)>, pub value: i32, pub mx: i32, pub my: i32, pub bld_share: f32 }

pub fn side(veh: Vec<(i32, i32, i32)>, bld_share: f32, replacement: (i32, i32)) -> Side {
    let value: i32 = veh.iter().map(|e| e.2).sum();
    let n = veh.len() as i32;
    let (mx, my) = if n > 0 { (veh.iter().map(|e| e.0).sum::<i32>() / n, veh.iter().map(|e| e.1).sum::<i32>() / n) } else { replacement };
    Side { veh, value, mx, my, bld_share }
}

fn dist(a: (i32, i32), b: (i32, i32)) -> f64 { ((wrap_dx(a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)) as f64).sqrt() }
fn stretch(a: (i32, i32), b: (i32, i32), q: (i32, i32)) -> f64 {
    // Weltkarte: b und q relativ zu a ueber die kuerzere Seite der Naht (op2-ki#50)
    let (dx, dy) = (wrap_dx(b.0 - a.0) as f64, (b.1 - a.1) as f64); let l2 = (dx * dx + dy * dy).max(1e-9);
    let qx = wrap_dx(q.0 - a.0) as f64;
    let t = ((qx * dx + (q.1 - a.1) as f64 * dy) / l2).clamp(0.0, 1.0);
    ((t * dx - qx).powi(2) + (a.1 as f64 + t * dy - q.1 as f64).powi(2)).sqrt()
}

/// Merkmale eines Plans -- dieselbe Funktion rechnet in der Arena und im Spiel. ang = Trupp, ver = Verteidiger-Armee,
/// tuerme = Verteidiger-Tuerme (x, y, Wert; in 7 Kacheln des Ziels Abwehr am Ziel). ziel None = kein Angriff.
/// route: Merkmale der gewaehlten Route (None: kein Weg gefunden, Luftlinie).
pub fn features(atk: &Side, ver: &Side, towers: &[(i32, i32, i32)], target: Option<((i32, i32), usize, i32)>, route: Option<&RoutesInfo>,
                base: (i32, i32), back: f32, further: bool) -> [f32; D] {
    let own = atk.value.max(1) as f64;
    let m = (atk.mx, atk.my);
    let mut f = [0f32; D];
    f[0] = 1.0; f[1] = (own / 3000.0).min(4.0) as f32; f[2] = atk.bld_share;
    f[3] = (ver.value as f64 / own).min(4.0) as f32;
    let Some((target_pos, class, value)) = target else { f[21] = 1.0; return f; };
    let mut dev: f64 = ver.veh.iter().map(|&(x, y, w)| w as f64 * (1.0 - (dist((x, y), target_pos) - 10.0) / 30.0).clamp(0.0, 1.0)).sum();
    dev += towers.iter().filter(|t| dist((t.0, t.1), target_pos) <= 7.0).map(|t| t.2 as f64).sum::<f64>();
    let vm = if ver.veh.is_empty() { None } else { Some((ver.mx, ver.my)) };
    f[4] = (dev / own).min(4.0) as f32;
    f[6] = vm.map_or(1.5, |v| (dist(v, target_pos) / 50.0).min(1.5)) as f32;
    f[7] = (value as f64 / 5000.0) as f32;
    f[8 + class] = 1.0;
    f[16] = back; f[17] = further as i32 as f32;
    f[18] = (dist(target_pos, base) / 50.0).min(3.0) as f32;
    match route {
        Some(r) => {
            f[5] = (r.length / 50.0).min(4.0); f[15] = r.detour.min(1.0); f[19] = r.count; f[20] = r.min_enemy;
            f[22] = r.danger_army; f[23] = r.danger_tower; f[24] = r.width;
        }
        None => {
            f[5] = (dist(m, target_pos) / 50.0).min(4.0) as f32; f[20] = vm.map_or(1.5, |v| (stretch(m, target_pos, v) / 50.0).min(1.5)) as f32;
            f[24] = 1.0; f[25] = 1.0;
        }
    }
    f
}

/// Kampffahrzeuge eines Spielers in Kacheln (Lastwagen, Bau- und Erkundungsfahrzeuge zaehlen nicht)
pub fn combat_veh(world: &mut dyn World, z: &State, p: i32) -> Vec<(i32, i32, i32)> {
    let mut v = Vec::new();
    for u in world.PlayerVehicleEnum(p) {
        if !world.IsLive(u) || combat_value(world, u) <= 0 { continue; }
        let lo = world.Location(u); let w = veh_value(world, u);
        v.push((ed_x(world, z, lo), ed_y(world, z, lo), w));
    }
    v
}

/// Anteil, der Gebaeuden ernsthaft schadet (Mikrowelle, EMP, Klebschaum kaum)
pub fn bld_share(world: &mut dyn World, us: &[Id]) -> f32 {
    if us.is_empty() { return 0.0; }
    let n = us.iter().filter(|&&u| { let w = world.GetWeapon(u); w != mapMicrowave && w != mapEMP && w != mapStickyfoam }).count();
    n as f32 / us.len() as f32
}

pub fn towers_from(world: &mut dyn World, z: &State, p: i32) -> Vec<(i32, i32, i32)> {
    let mut v = Vec::new();
    for g in world.PlayerBuildingEnum(p, mapGuardPost) {
        if !world.IsLive(g) { continue; }
        let lo = world.Location(g); let t = world.GetWeapon(g);
        let w = world.GetOreCost(mapGuardPost, p) + world.GetOreCost(t, p);
        v.push((ed_x(world, z, lo), ed_y(world, z, lo), w));
    }
    v
}

pub const BACK: [f32; 3] = [0.0, 0.4, 0.7];

/// Gewaehlter Plan gegen ein Ziel (route = Nummer in der Routenliste, None = Luftlinie)
#[derive(Clone, Copy, Debug)]
pub struct Choice { pub revenue: f32, pub damage: f32, pub loss: f32, pub route: Option<usize>, pub back: f32, pub further: bool }

/// Bester Plan gegen ein Ziel (Ertrag = Schaden - risiko x Verlust) ueber Route, Rueckzugsschwelle, weiter/heim
pub fn best_plan(atk: &Side, ver: &Side, towers: &[(i32, i32, i32)], target: ((i32, i32), usize, i32), routes: &[RoutesInfo],
                  base: (i32, i32), risk: f32) -> Option<Choice> {
    let mut best: Option<Choice> = None;
    let paths: Vec<Option<usize>> = if routes.is_empty() { vec![None] } else { (0..routes.len()).map(Some).collect() };
    for &k in paths.iter() { for &r in BACK.iter() { for further in [false, true] {
        let y = forecast(&features(atk, ver, towers, Some(target), k.map(|i| &routes[i]), base, r, further))?;
        let e = y[0] - risk * y[1];
        if best.map_or(true, |b| e > b.revenue) { best = Some(Choice { revenue: e, damage: y[0], loss: y[1], route: k, back: r, further }); }
    } } }
    best
}

/// Routen des Trupps zum Ziel samt Merkmalen (Gefahr durch Feindarmee/Tuerme aus Sicht des Trupps)
pub fn routes_with(world: &mut dyn World, z: &State, atk: &Side, ver: &Side, towers: &[(i32, i32, i32)], target_pos: (i32, i32))
    -> (std::rc::Rc<Vec<super::routes::Route>>, Vec<RoutesInfo>) {
    let rs = super::routes::routes(world, z, (atk.mx, atk.my), target_pos);
    let r = super::routes::raster(world, z);
    let info = (0..rs.len()).map(|k| super::routes::rate(&r, &rs, k, &ver.veh, towers, atk.value as f64)).collect();
    (rs, info)
}
