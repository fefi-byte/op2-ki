//! Befehle der Mission waehrend des Spiels (Nutzer 2026-11-22: "Man sagt ihr, was sie tun soll, und sie macht es").
//! Die Mission (Codegen-Editor, Aktion "op2-ki") schickt Text, "name=wert" je Zeile (";" geht auch):
//!
//!   phase=2  bauen=Tokamak:2,Agridome:1,GuardPost:3@150,140,8  forschen=3401,5201  fahrzeuge=CargoTruck:2,Lynx/Microwave:4
//!            grundversorgung=1  reihenfolge=1                 -> Drehbuch: die KI baut und forscht nur das
//!   drehbuch=0                                                 -> Drehbuch aus, die KI entscheidet wieder selbst
//!   angriff=1  ziel=basis|basis:0|punkt:x,y|schwaechste  art=basis|ziel|ueberfall|halten  parallel=1  emp=1
//!            einheiten=Lynx/Microwave:6,Panther/RPG:4|beste:8|vorhanden  rueckzug=50  frist=20000
//!   verteidigung=1  wache=6  einheiten=Tiger/ESG:4  bereich=x1,y1,x2,y2  turm=ESG  patrouille=0
//!   basis=x,y[,zweck][,bakeX,bakeY]                           -> neue Basis am Ort (zweck erz|platz|front|zuflucht, ohne:
//!                                                                 die KI entscheidet), wie weit sie ausgebaut wird, entscheidet
//!                                                                 die KI; alt: aussenposten=x,y,groesse[,bakeX,bakeY] (Groesse
//!                                                                 wird ignoriert, Zweck Erz)
//!   rolle=2  stufe=1  eigeneAngriffe=0  gruendung=0  und jede Stellschraube (zbWache=6 ...)
//!
//! Rueckmeldungen liest die Mission mit status(): Phasen, Angriffe, Angriffe auf die Basis, Satelliten, Gebaeude, Armee.
//! Mission commands during the game: script phases (build/research/vehicle lists), attack and defence orders, settings.
use std::cell::RefCell;

use super::*;

/// Ein Bau der Phase: Typ, Anzahl, optional Ort (x, y, Umkreis)
#[derive(Clone, Debug, Default)]
pub struct BuildPost { pub typ: i32, pub n: i32, pub place: Option<(i32, i32, i32)> }

/// Fahrzeug/Einheit: Fahrgestell, Waffe (mapNone ohne), Anzahl
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Unit { pub typ: i32, pub weapon: i32, pub n: i32 }

/// Drehbuch-Phase
#[derive(Clone, Debug, Default)]
pub struct Phase { pub id: i32, pub build: Vec<BuildPost>, pub research: Vec<i32>, pub vehicles: Vec<Unit>, pub reason: bool, pub row: bool, pub since: i32 }

/// Einheiten eines Angriffs/der Wache
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Troop { #[default] Auto, List(Vec<Unit>), Best(i32), Present }

/// Angriffsbefehl
#[derive(Clone, Debug, Default)]
pub struct Attack { pub target: String, pub kind: String, pub parallel: bool, pub emp: Option<bool>, pub troop: Troop, pub retreat: i32, pub deadline: i32, pub hold: Option<(i32, i32)> }

/// Verteidigungsbefehl
#[derive(Clone, Debug, Default)]
pub struct Defense { pub troop: Troop, pub area: Option<(i32, i32, i32, i32)>, pub tower: i32 }

#[derive(Clone, Debug, Default)]
struct Status {
    phase: Option<Phase>,
    done: Vec<i32>,
    last: i32,
    attack: Option<Attack>,
    /// 0 keiner, 1 Truppe wird gebaut, 2 unterwegs, 3 zuletzt gewonnen, 4 zuletzt abgebrochen
    attack_status: i32,
    attacks_done: i32,
    defense: Option<Defense>,
    listen: (Vec<Unit>, Vec<Unit>),
    veh_since: i32,
    /// hoechste Staerke der laufenden Angriffstruppe (Vergleich fuer den Rueckzug)
    attack_max: i32,
    place_wish: Option<(i32, i32, i32, i32)>,
}

thread_local! { static STATUS: RefCell<[Status; 8]> = RefCell::new(Default::default()); }

fn sp(z: &State) -> usize { (z.player & 7) as usize }
fn with<R>(z: &State, f: impl FnOnce(&mut Status) -> R) -> R { STATUS.with(|s| f(&mut s.borrow_mut()[sp(z)])) }

/// Neues Spiel
pub fn reset(z: &State) { with(z, |s| *s = Status::default()); }
/// Neue Partie im selben Thread: alle Spieler (globale::zuruecksetzen)
pub fn reset_order() { STATUS.with(|s| *s.borrow_mut() = Default::default()); }

// ---------------------------------------------------------------------------------------------- Lesen der Befehle

/// Typ nach Namen ("Tokamak", "mapTokamak", "lynx"); None unbekannt
fn typ_after(world: &mut dyn World, s: &str) -> Option<i32> {
    let s = s.trim(); let s = s.strip_prefix("map").unwrap_or(s);
    if s.is_empty() { return None; }
    if s.eq_ignore_ascii_case("none") { return Some(mapNone); }
    (1..0x72).find(|&k| name(world, k).eq_ignore_ascii_case(s))
}

/// "Lynx/Microwave:6,Panther:2" -> Einheiten
fn units_read(world: &mut dyn World, s: &str) -> Vec<Unit> {
    let mut v = Vec::new();
    for part in s.split(',') {
        let (what, n) = match part.split_once(':') { Some((a, b)) => (a, b.trim().parse().unwrap_or(1)), None => (part, 1) };
        let (f, w) = match what.split_once('/') { Some((a, b)) => (a, Some(b)), None => (what, None) };
        let Some(typ) = typ_after(world, f) else { continue };
        let weapon = w.and_then(|w| typ_after(world, w)).unwrap_or(mapNone);
        if n > 0 { v.push(Unit { typ, weapon, n }); }
    }
    v
}

fn troop_read(world: &mut dyn World, s: &str) -> Troop {
    let s = s.trim();
    if s.eq_ignore_ascii_case("vorhanden") { return Troop::Present; }
    if let Some(n) = s.strip_prefix("beste:").or_else(|| s.strip_prefix("beste ")) { return Troop::Best(n.trim().parse().unwrap_or(6)); }
    if s.eq_ignore_ascii_case("beste") || s.eq_ignore_ascii_case("auto") || s.is_empty() { return Troop::Auto; }
    let v = units_read(world, s);
    if v.is_empty() { Troop::Auto } else { Troop::List(v) }
}

fn numbers(s: &str) -> Vec<i32> { s.split(|c: char| c == ',' || c == ' ').filter_map(|x| x.trim().parse().ok()).collect() }

/// Befehl der Mission ausfuehren (Text "name=wert" je Zeile oder durch ";" getrennt)
pub fn order(world: &mut dyn World, z: &mut State, text: &str) {
    let t = world.Tick();
    let pairs: Vec<(String, String)> = text.split(['\n', ';']).filter_map(|z| {
        let z = z.trim(); if z.is_empty() || z.starts_with('#') { return None; }
        z.split_once('=').map(|(a, b)| (a.trim().to_string(), b.trim().to_string()))
    }).collect();
    let value = |k: &str| pairs.iter().find(|(a, _)| a == k).map(|(_, b)| b.clone());
    // Drehbuch-Phase
    if let Some(id) = value("phase") {
        let mut cur_phase = Phase { id: id.parse().unwrap_or(1), since: t, reason: value("grundversorgung").map(|v| v != "0").unwrap_or(true),
                             row: value("reihenfolge").map(|v| v != "0").unwrap_or(false), ..Default::default() };
        // Orte stehen hinter "@" mit Kommas (Typ:Anzahl@x,y,Umkreis)
        cur_phase.build = build_new_read(world, z, value("bauen").as_deref().unwrap_or(""));
        if let Some(f) = value("forschen") { cur_phase.research = numbers(&f).into_iter().filter(|&x| x > 0).collect(); }
        if let Some(f) = value("fahrzeuge") { cur_phase.vehicles = units_read(world, &f); }
        let txt = format!("Befehl: Phase {} -- {} Bauten, {} Forschungen, {} Fahrzeuge{}{}", cur_phase.id, cur_phase.build.len(), cur_phase.research.len(),
                          cur_phase.vehicles.len(), if cur_phase.reason { ", Grundversorgung selbst" } else { ", ohne Grundversorgung" }, if cur_phase.row { ", der Reihe nach" } else { "" });
        with(z, |s| s.phase = Some(cur_phase));
        notify(world, z, "befehl", mapNone, z.bx, z.by, &txt);
    }
    if let Some(v) = value("drehbuch") {
        if v == "0" { with(z, |s| s.phase = None); notify(world, z, "befehl", mapNone, z.bx, z.by, "Befehl: Drehbuch aus -- die KI entscheidet wieder selbst"); }
    }
    // Angriff
    if value("angriff").is_some_and(|v| v != "0") {
        let a = Attack {
            target: value("ziel").unwrap_or_else(|| "basis".into()), kind: value("art").unwrap_or_else(|| "basis".into()),
            parallel: value("parallel").is_some_and(|v| v != "0"), emp: value("emp").map(|v| v != "0"),
            troop: troop_read(world, value("einheiten").as_deref().unwrap_or("")),
            retreat: value("rueckzug").and_then(|v| v.parse().ok()).unwrap_or(0).clamp(0, 95),
            deadline: value("frist").and_then(|v| v.parse().ok()).unwrap_or(20000), hold: None,
        };
        let strength = value("staerke").and_then(|v| v.parse().ok()).unwrap_or(1.0);
        let place = target_place(world, z, &a.target);
        let txt = format!("Befehl: Angriff ({}, Art {}{}{}, Einheiten {:?}, Rueckzug {} %)", a.target, a.kind,
                          if a.parallel { ", zwei Wege" } else { "" }, match a.emp { Some(true) => ", mit EMP", Some(false) => ", ohne EMP", None => "" }, a.troop, a.retreat);
        with(z, |s| { s.attack = Some(a); s.attack_status = 1; });
        super::mode::set_attack(world, z, place, strength);
        notify(world, z, "befehl", mapLynx, z.bx, z.by, &txt);
    }
    if value("angriff").as_deref() == Some("0") {
        with(z, |s| { s.attack = None; if s.attack_status == 1 { s.attack_status = 0; } });
        super::mode::job_done(z);
        notify(world, z, "befehl", mapLynx, z.bx, z.by, "Befehl: Angriffsauftrag zurueckgenommen");
    }
    // Verteidigung
    if let Some(v) = value("verteidigung") {
        if v == "0" { with(z, |s| s.defense = None); notify(world, z, "befehl", mapGuardPost, z.bx, z.by, "Befehl: Verteidigung wieder selbst"); }
        else {
            let mut d = Defense { troop: troop_read(world, value("einheiten").as_deref().unwrap_or("")), ..Default::default() };
            if let Some(n) = value("wache").and_then(|v| v.parse::<i32>().ok()) { if d.troop == Troop::Auto { d.troop = Troop::Best(n); } }
            if let Some(b) = value("bereich") { let v = numbers(&b); if v.len() >= 4 { d.area = Some((v[0].min(v[2]), v[1].min(v[3]), v[0].max(v[2]), v[1].max(v[3]))); } }
            if let Some(w) = value("turm") { d.tower = typ_after(world, &w).unwrap_or(0); }
            let txt = format!("Befehl: Verteidigung -- Wache {:?}{}{}", d.troop, d.area.map(|b| format!(", Bereich {},{}-{},{}", b.0, b.1, b.2, b.3)).unwrap_or_default(),
                              if d.tower != 0 { format!(", Tuerme mit {}", name(world, d.tower)) } else { String::new() });
            with(z, |s| s.defense = Some(d));
            notify(world, z, "befehl", mapGuardPost, z.bx, z.by, &txt);
        }
    }
    // Neue Basis (op2-ki#7 Stufe 4, editor#7): basis=x,y[,zweck][,bakeX,bakeY]; alt aussenposten=x,y,groesse[,bakeX,bakeY]
    // wird als neue Basis am Ort gelesen (Groesse ignoriert, Bake bleibt, Zweck Erz wie bisher). Jede Zeile ist ein Auftrag.
    for (k, v) in pairs.iter() {
        let new = match k.as_str() { "basis" => true, "aussenposten" => false, _ => continue };
        match base_read(v, new) {
            Ok((x, y, purpose, beacons)) => {
                let n = super::mode::set_post(world, z, x, y, 4, &beacons, purpose);
                let purpose_name = purpose.map(|i| super::purposes::PURPOSE_NAMES[i]).unwrap_or("die KI entscheidet");
                notify(world, z, "befehl", mapCommandCenter, x, y, &format!("Befehl: neue Basis {} bei {},{} (Zweck {}{}{})", n, x, y, purpose_name,
                      beacons.first().map(|b| format!(", Bake {},{}", b.0, b.1)).unwrap_or_default(), if new { "" } else { ", alter Befehl aussenposten=" }));
            }
            Err(e) => notify(world, z, "fehler", mapNone, z.bx, z.by, &format!("Befehl: '{}={}' -- {}", k, v, e)),
        }
    }
    // alles andere: Rolle, Stufe, eigene Angriffe, Stellschrauben
    for (k, v) in pairs.iter() {
        if matches!(k.as_str(), "phase" | "bauen" | "forschen" | "fahrzeuge" | "grundversorgung" | "reihenfolge" | "drehbuch" | "angriff" | "ziel" | "art"
                    | "parallel" | "emp" | "einheiten" | "rueckzug" | "frist" | "staerke" | "verteidigung" | "wache" | "bereich" | "turm" | "aussenposten" | "basis") { continue; }
        let Ok(w) = v.parse::<f64>() else { notify(world, z, "fehler", mapNone, z.bx, z.by, &format!("Befehl: '{}={}' ist keine Zahl", k, v)); continue };
        match k.as_str() {
            "rolle" => super::mode::set_role(world, z, w as i32),
            "stufe" => super::mode::set_stage(world, z, w as i32),
            "eigeneAngriffe" => super::mode::set_attacks(world, z, w >= 0.5),
            "missionsModus" => super::mode::set_mission(world, z, w >= 0.5),
            "patrouille" => { super::mode::parameter_change(world, z, "wachePatrouille", w); }
            _ => {
                if super::mode::parameter_change(world, z, k, w) { notify(world, z, "befehl", mapNone, z.bx, z.by, &format!("Befehl: {} = {}", k, w)); }
                else { notify(world, z, "fehler", mapNone, z.bx, z.by, &format!("Befehl: unbekannte Stellschraube '{}'", k)); }
            }
        }
    }
}

/// Ort, Zweck und Bake aus "x,y[,zweck][,bakeX,bakeY]" (neu = Befehl basis=) bzw. "x,y,groesse[,bakeX,bakeY]" (alt,
/// aussenposten=: Groesse ignoriert, Zweck Erz). Zweck: erz, platz, front, zuflucht; leer/ki/auto = die KI entscheidet.
pub fn base_read(s: &str, new: bool) -> Result<(i32, i32, Option<usize>, Vec<(i32, i32)>), String> {
    let parts: Vec<&str> = s.split(',').map(|t| t.trim()).collect();
    let number = |t: &str| t.parse::<i32>().ok();
    let (Some(x), Some(y)) = (parts.first().and_then(|t| number(t)), parts.get(1).and_then(|t| number(t))) else { return Err("Ort x,y fehlt".into()) };
    let mut rest = &parts[2..];
    let purpose = if !new {
        if !rest.is_empty() { rest = &rest[1..]; }   // Groesse
        Some(super::purposes::PURPOSE_ORE)
    } else if rest.first().is_some_and(|t| number(t).is_none()) {
        let w = rest[0].to_lowercase(); rest = &rest[1..];
        match w.as_str() {
            "" | "ki" | "auto" => None,
            _ => match super::purposes::PURPOSE_NAMES.iter().position(|n| *n == w) { Some(i) => Some(i), None => return Err(format!("unbekannter Zweck '{}' (erz, platz, front, zuflucht)", w)) },
        }
    } else { None };
    let b: Vec<i32> = rest.iter().filter_map(|t| number(t)).collect();
    if b.len() != rest.len() || (b.len() != 0 && b.len() != 2) { return Err("Bake als bakeX,bakeY erwartet".into()); }
    Ok((x, y, purpose, if b.len() == 2 { vec![(b[0], b[1])] } else { Vec::new() }))
}

/// "Tokamak:2,GuardPost:3@150,140,8,Agridome" -- ein "@" nimmt die folgenden Zahlen (x, y, Umkreis) mit
fn build_new_read(world: &mut dyn World, z: &State, s: &str) -> Vec<BuildPost> {
    let mut v: Vec<BuildPost> = Vec::new();
    for part in s.split(',') {
        let part = part.trim();
        if part.is_empty() { continue; }
        // eine reine Zahl gehoert zum Ort des vorigen Postens
        if let Ok(n) = part.parse::<i32>() {
            if let Some(b) = v.last_mut() { if let Some(o) = b.place.as_mut() { if o.1 == i32::MIN { o.1 = n; } else if o.2 == -1 { o.2 = n; } } }
            continue;
        }
        let (forward, place) = match part.split_once('@') { Some((a, b)) => (a, Some(b)), None => (part, None) };
        let (what, n) = match forward.split_once(':') { Some((a, b)) => (a, b.trim().parse().unwrap_or(1)), None => (forward, 1) };
        let Some(typ) = typ_after(world, what) else { let _ = z; continue };
        let place = place.and_then(|o| o.trim().parse::<i32>().ok()).map(|x| (x, i32::MIN, -1));
        v.push(BuildPost { typ, n, place });
    }
    for b in v.iter_mut() {
        if let Some(o) = b.place { b.place = if o.1 == i32::MIN { None } else { Some((o.0, o.1, if o.2 < 0 { 6 } else { o.2 })) }; }
    }
    v
}

/// Ziel eines Angriffs: basis (naechste Feindbasis), basis:P, punkt:x,y, schwaechste (das am schwaechsten bewachte Feindgebaeude)
fn target_place(world: &mut dyn World, z: &mut State, target: &str) -> Option<(i32, i32)> {
    let (kind, rest) = target.split_once(':').unwrap_or((target, ""));
    match kind.trim() {
        "punkt" | "ort" => { let v = numbers(rest); if v.len() >= 2 { Some((v[0], v[1])) } else { None } }
        "basis" if !rest.trim().is_empty() => {
            let p: i32 = rest.trim().parse().unwrap_or(-1);
            if p < 0 || p >= world.NoPlayers() { return None; }
            let cc = world.PlayerBuildingEnum(p, mapCommandCenter).into_iter().find(|&u| world.IsLive(u))?;
            let lo = world.Location(cc); Some((ed_x(world, z, lo), ed_y(world, z, lo)))
        }
        "schwaechste" => {
            let mut best: Option<(i32, (i32, i32))> = None;
            for p in 0..world.NoPlayers() {
                if p == z.player || world.IsAlliedTo(z.player, p) { continue; }
                for &ty in BUILDING.iter() {
                    for u in world.PlayerBuildingEnum(p, ty) {
                        if !world.IsLive(u) { continue; }
                        let lo = world.Location(u); let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
                        let towers = world.PlayerBuildingEnum(p, mapGuardPost).into_iter().filter(|&g| { let gl = world.Location(g);
                            (ed_x(world, z, gl) - x).pow(2) + (ed_y(world, z, gl) - y).pow(2) <= 100 }).count() as i32 * VALUE_WT;
                        let s = enemy_strength_at(world, z, x, y, 10) + towers;
                        if best.is_none_or(|b| s < b.0) { best = Some((s, (x, y))); }
                    }
                }
            }
            best.map(|b| b.1)
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------- Drehbuch

/// Laeuft ein Drehbuch? Dann baut, forscht und ruestet die KI nur nach Befehl.
pub fn script(z: &State) -> bool { with(z, |s| s.phase.is_some()) }

/// Mit Grundversorgung darf sie Notfaelle (Strom, Nahrung, Zentrale, Fabrik, Schmelze) und Wohnraum selbst bauen
pub fn basic_supply(z: &State) -> bool { with(z, |s| s.phase.as_ref().is_some_and(|p| p.reason)) }

fn present(world: &mut dyn World, z: &State, l: &Situation, b: &BuildPost, only_done: bool) -> i32 {
    match b.place {
        Some((x, y, r)) => world.PlayerBuildingEnum(z.player, b.typ).into_iter().filter(|&u| {
            let lo = world.Location(u); (ed_x(world, z, lo) - x).pow(2) + (ed_y(world, z, lo) - y).pow(2) <= (r + 2) * (r + 2)
                && (!only_done || world.GetCurAction(u) != moObjWait) }).count() as i32
            + if only_done { 0 } else { (0..z.count_sites.max(0) as usize).filter(|&i| { let q = z.sites[i];
                q.typ as i32 == b.typ && (q.state == P_TRIP || q.state == P_BUILDS) && wrap_dx(q.x0 as i32 - x).pow(2) + (q.y0 as i32 - y).pow(2) <= (r + 4) * (r + 4) }).count() as i32 },
        None => if only_done { l.bld[(b.typ & 127) as usize] - l.in_build[(b.typ & 127) as usize] } else { has_bld(world, z, l, b.typ) },
    }
}

/// Bauwahl im Drehbuch: der naechste Posten der Phase, der noch fehlt (der Reihe nach oder der erste baubare).
/// None = kein Drehbuch; Some(Wahl) sonst (typ mapNone = nichts zu bauen).
pub fn build_choice(world: &mut dyn World, z: &State, l: &Situation) -> Option<Choice> {
    let cur_phase = with(z, |s| s.phase.clone())?;
    let mut w = Choice { typ: mapNone, area: -1, why: String::new() };
    // Befohlene Fahrzeuge (Phase, Angriff, Wache) brauchen eine Fahrzeugfabrik; die Startbasis hat nicht immer eine
    // (Original cm03, Startstufe 3: Phase 1 wartete 120 000 Ticks auf "Lynx 0/4")
    let needs_veh = !cur_phase.vehicles.is_empty()
        || with(z, |s| s.attack.is_some() || s.defense.as_ref().is_some_and(|v| v.troop != Troop::Auto));
    let vf = BuildPost { typ: mapVehicleFactory, n: 1, place: None };
    if needs_veh && present(world, z, l, &vf, false) < 1 {
        with(z, |s| s.place_wish = None);
        if choose(world, z, l, mapVehicleFactory, B_COLONY, true, &mut w, &format!("Drehbuch Phase {}: Fahrzeugfabrik fuer die befohlenen Fahrzeuge", cur_phase.id)) { return Some(w); }
    }
    for b in cur_phase.build.iter() {
        if b.typ == mapCommonOreMine || b.typ == mapRareOreMine { continue; }   // Minen baut der Robo-Miner (Erzlogik)
        if present(world, z, l, b, false) >= b.n { continue; }
        let nm = name(world, b.typ);
        with(z, |s| s.place_wish = b.place.map(|o| (b.typ, o.0, o.1, o.2)));
        if choose(world, z, l, b.typ, B_COLONY, true, &mut w, &format!("Drehbuch Phase {}: {} ({} gewuenscht)", cur_phase.id, nm, b.n)) { return Some(w); }
        if cur_phase.row { break; }
    }
    with(z, |s| s.place_wish = None);
    if w.why.is_empty() { w.why = format!("Drehbuch Phase {}: nichts zu bauen", cur_phase.id); }
    w.typ = mapNone;
    Some(w)
}

/// Platzwunsch des Drehbuchs fuer diesen Typ: freier Platz naechst (x, y) im Umkreis
pub fn site_wish(world: &mut dyn World, z: &mut State, typ: i32) -> Option<i32> {
    let (t, x, y, r) = with(z, |s| s.place_wish)?;
    if t != typ { return None; }
    let g = footprint(world, typ);
    let mut there = [Rectangle::default(); 160];
    let n_obstacles = obstacles(world, z, &mut there, 160);
    let mut best: Option<(i32, i32, i32)> = None;
    for dy in -r..=r { for dx in -r..=r {
        let d2 = dx * dx + dy * dy;
        if d2 > r * r || best.is_some_and(|b| d2 >= b.0) { continue; }
        let (x0, y0) = (x + dx - g.w / 2, y + dy - g.h / 2);
        let mut cause: &'static str = "";
        if site_free(world, z, x0 - 1, y0 - 1, g.w + 2, g.h + 2, &there, n_obstacles, &mut cause) { best = Some((d2, x0, y0)); }
    } }
    let Some((_, x0, y0)) = best else {
        // am befohlenen Ort ist kein Platz: nicht woanders bauen (die Phase zaehlt nur Gebaeude dort)
        if world.Tick() % 2000 < CYCLE { let nm = name(world, typ); notify(world, z, "warte", typ, x, y, &format!("Drehbuch: kein freier Platz fuer {} bei {},{} (Umkreis {})", nm, x, y, r)); }
        return Some(-1);
    };
    let i = site_entry(world, z, typ, x0, y0);
    if i >= 0 { notify(world, z, "plan", typ, x0, y0, &format!("Drehbuch: Platz bei {},{} wie befohlen ({},{} Umkreis {})", x0, y0, x, y, r)); }
    Some(i)
}

/// Forschung im Drehbuch: nur ihre Liste (None = kein Drehbuch). Mit Grundversorgung zuerst, was Kindergarten,
/// Universitaet und Medizinzentrum brauchen -- ohne sie gibt es keine Geburten (Sim cm03: die Kolonie starb aus)
pub fn research(world: &mut dyn World, z: &State) -> Option<Vec<i32>> {
    let (mut list, reason) = with(z, |s| s.phase.as_ref().map(|p| (p.research.clone(), p.reason)))?;
    // Was die Befehle bauen lassen, muss erforscht sein (Original cm03: Lynx braucht 3851, der Angriff "beste:6" bekam
    // ohne erforschtes Fahrgestell kein Soll): Gebaeude, Fahrgestelle und Waffen der Phase, des Angriffs und der Wache
    let mut types: Vec<i32> = Vec::new();
    with(z, |s| {
        if let Some(p) = &s.phase { types.extend(p.build.iter().map(|b| b.typ)); for e in &p.vehicles { types.push(e.typ); types.push(e.weapon); } }
        for t in [s.attack.as_ref().map(|a| &a.troop), s.defense.as_ref().map(|v| &v.troop)].into_iter().flatten() {
            match t { Troop::List(v) => for e in v { types.push(e.typ); types.push(e.weapon); }, Troop::Best(_) => types.push(mapLynx), _ => {} }
        }
    });
    let mut needed: Vec<i32> = Vec::new();
    for t in types { if t == mapNone { continue; } let id = match tech_for(world, t) { 0 => super::tb::unit(t).map(|e| e.tech).unwrap_or(0), a => a }; if id > 0 && !has_tech_id(world, z, id) && !needed.contains(&id) { needed.push(id); } }
    needed.retain(|id| !list.contains(id));
    needed.extend(list); list = needed;
    if reason {
        let mut forward: Vec<i32> = Vec::new();
        for t in [mapNursery, mapUniversity, mapMedicalCenter] { let id = tech_for(world, t); if id > 0 && !has_tech_id(world, z, id) { forward.push(id); } }
        forward.retain(|id| !list.contains(id));
        forward.extend(list); list = forward;
    }
    Some(list)
}

fn veh_number(world: &mut dyn World, z: &State, e: &Unit) -> i32 {
    world.PlayerVehicleEnum(z.player).into_iter().filter(|&u| world.IsLive(u) && world.GetType(u) == e.typ
        && (e.weapon == mapNone || world.GetWeapon(u) == e.weapon)).count() as i32
}

/// Je Takt: Fahrzeuge der Phase bauen, fertige Phase melden, Angriffsstand fuehren
pub fn step(world: &mut dyn World, z: &mut State, l: &Situation) {
    let t = world.Tick();
    if t % 200 >= CYCLE { return; }
    // Angriffsstand
    let (status, a) = with(z, |s| (s.attack_status, s.attack.clone()));
    if status == 1 && z.combat_mode >= 2 { with(z, |s| s.attack_status = 2); }
    if status == 2 && z.combat_mode < 2 {
        let won = z.attack_wish == 0 && (z.enemy_bld == 0 || a.as_ref().is_some_and(|a| a.kind == "ziel" || a.kind == "ueberfall"));
        with(z, |s| { s.attack_status = if won || s.last == 3 { 3 } else { 4 }; s.attacks_done += 1; s.attack = None; });
    }
    let Some(cur_phase) = with(z, |s| s.phase.clone()) else { return };
    // Fahrzeuge der Phase
    if t - with(z, |s| s.veh_since) > 600 {
        for e in cur_phase.vehicles.iter() {
            if veh_number(world, z, e) >= e.n { continue; }
            let k = world.GetOreCost(e.typ, z.player) + if e.weapon != mapNone { world.GetOreCost(e.weapon, z.player) } else { 0 };
            if l.ore < k { break; }
            let vf = l.vfs.iter().copied().take(l.vf_count.max(0) as usize).find(|&v| v != 0 && !world.IsBusy(v) && world.HasPower(v) && world.HasWorkers(v) && world.GetCurAction(v) == moDone);
            let Some(vf) = vf else { break };
            world.DoProduce(vf, e.typ, e.weapon);
            super::data::vehicle(world, z, l, e.typ, e.weapon, "befehl");   // Datensammler, nur beobachten
            with(z, |s| s.veh_since = t);
            let nm = name(world, e.typ);
            notify(world, z, "befehl", e.typ, z.bx, z.by, &format!("Drehbuch Phase {}: {} in Auftrag", cur_phase.id, nm));
            break;
        }
    }
    // fertig?
    if with(z, |s| s.done.contains(&cur_phase.id)) { return; }
    let buildings = cur_phase.build.iter().all(|b| b.typ == mapCommonOreMine || b.typ == mapRareOreMine || present(world, z, l, b, true) >= b.n);
    let res = cur_phase.research.iter().all(|&id| has_tech_id(world, z, id));
    let veh = cur_phase.vehicles.iter().all(|e| veh_number(world, z, e) >= e.n);
    if !(buildings && res && veh) && t % 4000 < CYCLE {
        let mut missing: Vec<String> = Vec::new();
        for b in cur_phase.build.iter() {
            if b.typ == mapCommonOreMine || b.typ == mapRareOreMine { continue; }
            let n = present(world, z, l, b, true);
            if n < b.n { let nm = name(world, b.typ); missing.push(format!("{} {}/{}", nm, n, b.n)); }
        }
        for &id in cur_phase.research.iter() { if !has_tech_id(world, z, id) { missing.push(format!("Tech {}", id)); } }
        for e in cur_phase.vehicles.iter() { let n = veh_number(world, z, e); if n < e.n { let nm = name(world, e.typ); missing.push(format!("{} {}/{}", nm, n, e.n)); } }
        notify(world, z, "befehl", mapNone, z.bx, z.by, &format!("Drehbuch Phase {} wartet auf: {}", cur_phase.id, missing.join(", ")));
    }
    if buildings && res && veh {
        with(z, |s| { s.done.push(cur_phase.id); s.last = cur_phase.id; });
        notify(world, z, "befehl", mapNone, z.bx, z.by, &format!("Drehbuch: Phase {} fertig nach {} Ticks", cur_phase.id, t - cur_phase.since));
    }
}

/// Fehlen noch Fahrzeuge der laufenden Phase? Dann darf die Fahrzeugfabrik nicht stillgelegt werden (Original cm03:
/// "Fahrzeugfabrik stillgelegt -- keine neuen Fahrzeuge noetig", die befohlenen Lynx kamen nie)
pub fn vehicles_open(world: &mut dyn World, z: &State) -> bool {
    let Some(cur_phase) = with(z, |s| s.phase.clone()) else { return false };
    cur_phase.vehicles.iter().any(|e| veh_number(world, z, e) < e.n)
}

// ---------------------------------------------------------------------------------------------- Armee

/// Sollzahlen nach Befehl: (Wache, Sammelgruppe) als Listen; None = die KI bestimmt selbst
pub fn army(world: &mut dyn World, z: &State, veh: i32, weapon: i32, guard_target: i32, gather_target: i32) -> Option<(Vec<Unit>, Vec<Unit>)> {
    let (rotate, vert, atk) = with(z, |s| (s.phase.is_some(), s.defense.clone(), s.attack.clone()));
    let job = super::mode::needed(z) > 0 || atk.is_some();
    if !rotate && vert.is_none() && atk.as_ref().is_none_or(|a| a.troop == Troop::Auto || a.troop == Troop::Present) { return None; }
    let lynx_weapon = if veh == 0 { own_weapon(world, z) } else { weapon };
    let list = |t: &Troop, auto: i32| -> Vec<Unit> {
        match t {
            Troop::List(v) => v.clone(),
            // ohne erforschtes Fahrgestell: Lynx mit der eigenen Waffe (DoProduce prueft die Forschung nicht)
            Troop::Best(n) => if veh != 0 { vec![Unit { typ: veh, weapon, n: *n }] } else { vec![Unit { typ: mapLynx, weapon: lynx_weapon, n: *n }] },
            Troop::Present => Vec::new(),
            Troop::Auto => if veh != 0 && auto > 0 { vec![Unit { typ: veh, weapon, n: auto }] } else { Vec::new() },
        }
    };
    let guard = match &vert { Some(v) => list(&v.troop, guard_target), None => if rotate { Vec::new() } else { list(&Troop::Auto, guard_target) } };
    let gather = match &atk { Some(a) => list(&a.troop, gather_target), None => if rotate && !job { Vec::new() } else { list(&Troop::Auto, gather_target) } };
    Some((guard, gather))
}

/// Listen an die Gruppen geben, wenn sie sich geaendert haben
pub fn listen_set(world: &mut dyn World, z: &mut State, guard: &[Unit], gather: &[Unit]) {
    let new = (guard.to_vec(), gather.to_vec());
    if with(z, |s| s.listen == new) && z.guard_target == -3 { return; }
    world.ClearTargCount(z.guard); world.ClearTargCount(z.gather);
    for e in guard { world.SetTargCount(z.guard, e.typ, e.weapon, e.n); }
    for e in gather { world.SetTargCount(z.gather, e.typ, e.weapon, e.n); }
    let txt = |world: &mut dyn World, v: &[Unit]| -> String {
        if v.is_empty() { return "keine".into(); }
        v.iter().map(|e| format!("{} {}{}", e.n, name(world, e.typ), if e.weapon != mapNone { format!("/{}", name(world, e.weapon)) } else { String::new() })).collect::<Vec<_>>().join(", ")
    };
    let (tw, ts) = (txt(world, guard), txt(world, gather));
    notify(world, z, "befehl", mapLynx, z.bx, z.by, &format!("Sollzahlen nach Befehl: Wache {}; Sammelgruppe {}", tw, ts));
    with(z, |s| s.listen = new);
    z.guard_target = -3;   // zurueck zur eigenen Wahl setzt die Sollzahlen neu
}

/// Angriffsauftrag mit Befehl: ist die Truppe bereit? None = ohne Befehl (eigene Regel)
pub fn ready(world: &mut dyn World, z: &State, t: i32, since: i32) -> Option<bool> {
    let a = with(z, |s| s.attack.clone())?;
    if t - since > a.deadline { return Some(true); }
    Some(match &a.troop {
        Troop::Auto => return None,
        Troop::Present => true,
        Troop::Best(n) => { let mut n_gather = 0; super::combat::groups_value(world, z.gather, &mut n_gather); n_gather >= *n }
        Troop::List(v) => v.iter().all(|e| world.GroupEnumerator(z.gather).into_iter().filter(|&u| world.IsLive(u) && world.GetType(u) == e.typ
            && (e.weapon == mapNone || world.GetWeapon(u) == e.weapon)).count() as i32 >= e.n),
    })
}

/// Liegt ein Angriffsbefehl der Mission vor? Dann holt die Hilfe bei Angriff (op2-ki#11) weder Fahrzeuge aus der
/// Sammelgruppe noch bricht sie den Angriff ab -- der Befehl der Mission geht vor.
pub fn attack_ordered(z: &State) -> bool { with(z, |s| s.attack.is_some()) }
/// Angriffsbefehl: nur die Sammelgruppe zieht los (Liste/beste); "vorhanden" nimmt auch die Wache mit
pub fn only_gather(z: &State) -> bool { with(z, |s| s.attack.as_ref().is_some_and(|a| matches!(a.troop, Troop::List(_) | Troop::Best(_)))) }
pub fn all_with(z: &State) -> bool { with(z, |s| s.attack.as_ref().is_some_and(|a| a.troop == Troop::Present)) }
/// Zwei Wege per Befehl
pub fn parallel(z: &State) -> bool { with(z, |s| s.attack.as_ref().is_some_and(|a| a.parallel)) }
/// EMP per Befehl: Some(true) bauen und nutzen, Some(false) nicht
pub fn emp(z: &State) -> Option<bool> { with(z, |s| s.attack.as_ref().and_then(|a| a.emp)) }
/// Zielangriff (ziel/ueberfall/halten) statt der ganzen Basis
pub fn target_kind(z: &State) -> bool { with(z, |s| s.attack.as_ref().is_some_and(|a| matches!(a.kind.as_str(), "ziel" | "ueberfall" | "halten"))) }

/// Angriff gestartet: Haltepunkt merken
pub fn struck(z: &State, place: Option<(i32, i32)>) {
    with(z, |s| { if let Some(a) = s.attack.as_mut() { if a.kind == "halten" { a.hold = place; } } s.attack_status = 2; s.attack_max = 0; });
}

/// Angriffsbefehl ohne Ziel (kein Feindgebaeude bekannt): als abgebrochen melden
pub fn no_target(world: &mut dyn World, z: &State) {
    if !with(z, |s| s.attack.is_some()) { return; }
    with(z, |s| { s.attack_status = 4; s.attacks_done += 1; s.attack = None; });
    notify(world, z, "befehl", mapNone, z.bx, z.by, "Befehl: Angriff abgebrochen -- kein feindliches Gebaeude bekannt");
}

/// Angriffsbefehl "halten" (noch nicht losgeschlagen): Zielpunkt
pub fn is_hold(z: &State) -> bool { with(z, |s| s.attack.as_ref().is_some_and(|a| a.kind == "halten" && a.hold.is_none())) }

/// Haltepunkt eines laufenden Halte-Befehls
pub fn hold(z: &State) -> Option<(i32, i32)> { with(z, |s| s.attack.as_ref().and_then(|a| a.hold)) }

/// Abbruch nach Befehl: Rueckzug ab Verlustanteil, Ueberfall/Ziel: Ziel zerstoert -> heim
pub fn abort(world: &mut dyn World, z: &State, now: i32) -> Option<&'static str> {
    let a = with(z, |s| s.attack.clone())?;
    let max = with(z, |s| { s.attack_max = s.attack_max.max(now); s.attack_max });
    if a.retreat > 0 && now > 0 && max > 0 && (now as i64) * 100 < (100 - a.retreat) as i64 * max as i64 {
        with(z, |s| s.last = 4); return Some("Befehl: Verlustgrenze erreicht -- Rueckzug");
    }
    if (a.kind == "ueberfall" || a.kind == "ziel") && z.attack_wish != 0 {
        let u = z.attack_wish;
        if !world.IsLive(u) || world.OwnerID(u) == z.player { with(z, |s| s.last = 3); return Some("Befehl: Ziel zerstoert -- heim"); }
    }
    None
}

// ---------------------------------------------------------------------------------------------- Verteidigung

/// Wachgebiet nach Befehl (x0, y0, x1, y1)
pub fn guard_area(z: &State) -> Option<(i32, i32, i32, i32)> { with(z, |s| s.defense.as_ref().and_then(|v| v.area)) }
/// Warteplatz der Wache nach Befehl (Mitte des Bereichs)
pub fn guard_point(z: &State) -> Option<(i32, i32)> { with(z, |s| s.defense.as_ref().and_then(|v| v.area).map(|b| ((b.0 + b.2) / 2, (b.1 + b.3) / 2))) }
/// Waffe der Tuerme nach Befehl (0 = selbst)
pub fn tower_weapon(z: &State) -> i32 { with(z, |s| s.defense.as_ref().map(|v| v.tower).unwrap_or(0)) }

// ---------------------------------------------------------------------------------------------- Rueckmeldungen

/// Rueckmeldung an die Mission. Codes: 1 zuletzt fertige Phase, 2 laufende Phase (0 keine), 3 Angriff (0 keiner, 1 Truppe
/// wird gebaut, 2 unterwegs, 3 zuletzt gewonnen, 4 zuletzt abgebrochen), 4 beendete befohlene Angriffe, 5 Tick des letzten
/// Angriffs auf die Basis, 6 Satelliten im All, 7 Gebaeude, 8 Kampffahrzeuge, 9 Kampfwert der Armee, 10 befohlene Basen,
/// die stehen (selbststaendig, Kommandozentrale steht), 11 Zahl der stehenden Basen mit der Startbasis (fertige
/// Kommandozentralen, naeher als 30 Kacheln beieinander = eine), 12 Zahl der Befehle basis=/aussenposten= bisher;
/// 101..199: Phase id = code - 100 fertig (1/0); 200+N: befohlene Basis N (N = Reihenfolge der Befehle basis=/aussenposten=,
/// ab 1): 0 kein solcher Befehl, 1 unterwegs, 2 steht, 3 verloren, 4 verworfen
pub fn status(world: &mut dyn World, z: &State, code: i32) -> i32 {
    if code > 200 { return super::second_base::ordered_base(world, z, code - 200); }
    if code > 100 { return with(z, |s| s.done.contains(&(code - 100))) as i32; }
    match code {
        1 => with(z, |s| s.last),
        2 => with(z, |s| s.phase.as_ref().map(|p| p.id).unwrap_or(0)),
        3 => with(z, |s| s.attack_status),
        4 => with(z, |s| s.attacks_done),
        5 => z.last_attack,
        6 => world.GetSatelliteCount(z.player, mapEDWARDSatellite) + world.GetSatelliteCount(z.player, mapSolarSatellite),
        7 => BUILDING.iter().map(|&t| world.PlayerBuildingEnum(z.player, t).len() as i32).sum(),
        8 => world.PlayerVehicleEnum(z.player).into_iter().filter(|&u| world.IsLive(u) && fighters(world, u)).count() as i32,
        9 => z.own_army,
        10 => super::second_base::ordered_stand(world, z),
        11 => super::second_base::bases_number(world, z),
        12 => super::mode::post_jobs(z),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_order_read() {
        use super::super::purposes::{PURPOSE_ORE, PURPOSE_FRONT};
        assert_eq!(base_read("10,20", true), Ok((10, 20, None, vec![])));
        assert_eq!(base_read("10,20,front", true), Ok((10, 20, Some(PURPOSE_FRONT), vec![])));
        assert_eq!(base_read("10, 20, Erz, 26, 6", true), Ok((10, 20, Some(PURPOSE_ORE), vec![(26, 6)])));
        assert_eq!(base_read("10,20,26,6", true), Ok((10, 20, None, vec![(26, 6)])));
        assert_eq!(base_read("10,20,,26,6", true), Ok((10, 20, None, vec![(26, 6)])));
        assert_eq!(base_read("10,20,ki", true), Ok((10, 20, None, vec![])));
        assert!(base_read("10,20,burg", true).is_err());
        assert!(base_read("10", true).is_err());
        assert!(base_read("10,20,26", true).is_err());
        // alt: Groesse ignoriert, Zweck Erz, Bake bleibt
        assert_eq!(base_read("160,145,2", false), Ok((160, 145, Some(PURPOSE_ORE), vec![])));
        assert_eq!(base_read("160,145,4,182,164", false), Ok((160, 145, Some(PURPOSE_ORE), vec![(182, 164)])));
        assert_eq!(base_read("160,145", false), Ok((160, 145, Some(PURPOSE_ORE), vec![])));
    }
}
