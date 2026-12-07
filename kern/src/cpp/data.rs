//! Datensammler fuer ein eigenes Netz (Nutzer 2026-11-29: "die ganze Logik mit drin -- Kolonie, Forschung, Bau,
//! Kampf, Gefecht"). Mit OP2KI_DATEN=<ordner> schreibt jede KI ihre Lage als Zahlenreihe und jede Entscheidung als
//! JSON-Zeile nach <ordner>/daten_<prozess>_p<n>.jsonl (eine Datei je Partie und Spieler):
//!   kopf     einmal: die Namen der Lage-Merkmale (Reihenfolge von "x")
//!   lage     je Spur-Takt: Lage "x"
//!   bau      ein Gebaeude wird aufgezeichnet: typ, bereich, x
//!   forschung  ein Labor beginnt ein Thema: tech (Tabellenindex), lab (Typ), wiss, x
//!   fahrzeug   eine Fahrzeugfabrik baut: typ, waffe, quelle, x
//!   raum     der Spaceport stellt her oder startet: typ, start, x
//!   kandidaten / mission  Missionswahl: alle Kandidaten mit Bewertung / die gestartete Mission, x
//!   gefecht  eine Einheit im Nahkampf: alle Moeglichkeiten (Merkmale des Gefechtsnetzes), die gewaehlte, Absicht
//! Nur beobachten: liest ueber die Welt, aendert keinen Zustand der KI und zieht keinen Zufall.
//! OP2KI_DATEN_GEFECHT=<n>: Gefechtsentscheidungen nur in jedem n-ten Missionstakt (Standard 5, 1 = alle).
//!
//! Data collector for an own net: the AI's situation as numbers and every decision as a JSON line. Observe only.
use std::cell::RefCell;
use std::io::Write;

use super::*;

/// Gebaeude und Fahrzeuge, deren Anzahl in die Lage eingeht (Reihenfolge fest).
const BLD: [i32; 35] = [
    mapCommandCenter, mapStructureFactory, mapVehicleFactory, mapTokamak, mapMHDGenerator, mapSolarPowerArray,
    mapCommonOreSmelter, mapRareOreSmelter, mapCommonOreMine, mapRareOreMine, mapCommonStorage, mapRareStorage,
    mapAgridome, mapResidence, mapReinforcedResidence, mapAdvancedResidence, mapBasicLab, mapStandardLab, mapAdvancedLab,
    mapMedicalCenter, mapNursery, mapUniversity, mapRecreationFacility, mapForum, mapDIRT, mapGarage, mapConsumerFactory,
    mapGuardPost, mapLightTower, mapGORF, mapRobotCommand, mapObservatory, mapMeteorDefense, mapTradeCenter, mapSpaceport,
];
const VEH: [i32; 15] = [
    mapConVec, mapCargoTruck, mapRoboMiner, mapRoboSurveyor, mapRoboDozer, mapEarthworker, mapRepairVehicle, mapScout,
    mapEvacuationTransport, mapLynx, mapPanther, mapTiger, mapSpider, mapScorpion, mapGeoCon,
];

struct Status {
    folder: Option<String>,
    battle_each: i32,
    files: [Option<std::fs::File>; 8],
    head: [bool; 8],
    intent: [[i32; 6]; 8],
}

thread_local! {
    static STATUS: RefCell<Option<Status>> = RefCell::new(None);
}

fn with_status<R>(f: impl FnOnce(&mut Status) -> R) -> R {
    STATUS.with(|s| {
        let mut s = s.borrow_mut();
        let st = s.get_or_insert_with(|| Status {
            folder: std::env::var("OP2KI_DATEN").ok().filter(|o| !o.is_empty()),
            battle_each: std::env::var("OP2KI_DATEN_GEFECHT").ok().and_then(|v| v.parse().ok()).unwrap_or(5).max(1),
            files: Default::default(),
            head: [false; 8],
            intent: [[0; 6]; 8],
        });
        f(st)
    })
}

/// Sammelt der Datensammler? (eine Umgebungsvariable, einmal gelesen)
pub fn an() -> bool { with_status(|s| s.folder.is_some()) }

/// Neue Partie: Dateien schliessen, Kopf neu schreiben (die Dateien werden dann fortgesetzt, nicht ueberschrieben).
pub fn reset() { STATUS.with(|s| *s.borrow_mut() = None); }

fn line(sp: i32, text: &str) {
    with_status(|s| {
        let Some(o) = s.folder.clone() else { return };
        let i = (sp & 7) as usize;
        if s.files[i].is_none() {
            s.files[i] = std::fs::OpenOptions::new().create(true).append(true)
                .open(std::path::Path::new(&o).join(format!("daten_{}_p{}.jsonl", std::process::id(), sp))).ok();
        }
        if let Some(f) = s.files[i].as_mut() {
            // eine Zeile in einem Schreibzugriff (ungepuffert: auch ohne geordnetes Ende vollstaendig)
            let _ = f.write_all(format!("{}\n", text).as_bytes());
        }
    });
}

/// Namen der Lage-Merkmale, gleiche Reihenfolge wie merkmale() (stehen einmal in der Kopfzeile).
pub fn names(world: &mut dyn World) -> Vec<String> {
    let mut n: Vec<String> = [
        "tick", "eden", "erz", "erzMax", "selten", "seltenMax", "nahrung", "nahrungNetto",
        "stromErzeugt", "stromVerbraucht", "stromFrei", "kinder", "arbeiter", "wiss", "menschen", "wohnraum", "moral",
        "arbFrei", "wissFrei", "arbFehlt", "wissFehlt", "medKap", "freizeitKap", "forumKap",
        "dirtAbdeckung", "gorfLaeuft", "angeschlossen", "vorErz", "vorSelten", "kitsFabrik",
        "seltenSpart", "erzSpart", "vfAnzahl", "vfLaeuft", "ziel", "zielErreicht", "raumSchritt", "satelliten",
        "bedrohung", "feindArmee", "feindNah", "feindGeb", "feindFabriken", "feindWT", "feindBestWert",
        "feindBestTyp", "feindBestWaffe", "feindAbstand", "angriffWunsch", "missionenAktiv",
    ].iter().map(|s| s.to_string()).collect();
    for &t in BLD.iter() { n.push(format!("geb:{}", name(world, t))); }
    for &t in BLD.iter() { n.push(format!("imBau:{}", name(world, t))); }
    for &t in VEH.iter() { n.push(format!("fz:{}", name(world, t))); }
    for t in super::tb::TECH.iter() { n.push(format!("tech:{}", t.id)); }
    n
}

/// Lage als Zahlenreihe (Rohwerte; das Normieren macht das Training). Reihenfolge wie namen().
pub fn features(world: &mut dyn World, z: &State, l: &Situation) -> Vec<i32> {
    let p = z.player;
    let mut v: Vec<i32> = Vec::with_capacity(260);
    let fd = if z.enemy_x > 0 || z.enemy_y > 0 { ((wrap_dx(z.enemy_x - z.bx).pow(2) + (z.enemy_y - z.by).pow(2)) as f64).sqrt() as i32 } else { -1 };
    v.extend_from_slice(&[
        world.Tick(), world.IsEden(p) as i32, l.ore, l.ore_max, l.rare, l.rare_max, l.food, l.food_net,
        world.GetAmountPowerGenerated(p), world.GetAmountPowerConsumed(p), l.power_free,
        world.Kids(p), world.Workers(p), world.Scientists(p), l.people, l.living_space, world.MoraleLevel(p),
        l.wrk_free, l.sci_free, l.wrk_missing, l.sci_missing, l.med_cap, l.leisure_cap, l.forum_cap,
        l.dirt_coverage, l.gorf_running, l.connected, l.before_ore, l.before_rare, l.kits_factory,
        l.rare_saves as i32, l.ore_saves as i32, l.vf_count, l.vf_running,
        z.target, (z.target_reached > 0) as i32, z.space_step, world.GetSatelliteCount(p, mapEDWARDSatellite),
        z.threat, z.enemy_army, z.enemy_near, z.enemy_bld, z.enemy_factories, z.enemy_wt, z.enemy_best_value,
        z.enemy_best_typ, z.enemy_best_weapon, fd, z.attack_wish, (0..8).filter(|&i| z.miss_kind[i] != 0).count() as i32,
    ]);
    for &t in BLD.iter() { v.push(l.bld[(t & 127) as usize]); }
    for &t in BLD.iter() { v.push(l.in_build[(t & 127) as usize]); }
    for &t in VEH.iter() { v.push(l.veh[(t & 127) as usize]); }
    for t in super::tb::TECH.iter() { v.push(super::research::has_tech_id(world, z, t.id) as i32); }
    v
}

fn list(v: &[i32]) -> String { v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",") }

/// Lage-Merkmale als JSON-Feld "x"; schreibt beim ersten Mal die Kopfzeile mit den Namen.
fn x(world: &mut dyn World, z: &State, l: &Situation) -> String {
    let sp = z.player;
    let i = (sp & 7) as usize;
    if with_status(|s| !s.head[i]) {
        let names = names(world).iter().map(|s| format!("\"{}\"", s)).collect::<Vec<_>>().join(",");
        line(sp, &format!("{{\"art\":\"kopf\",\"p\":{},\"version\":1,\"namen\":[{}]}}", sp, names));
        with_status(|s| s.head[i] = true);
    }
    format!("\"x\":[{}]", list(&features(world, z, l)))
}

// ------------------------------------------------------------------------------------------------ Eintraege

/// Lage je Spur-Takt (Zeitreihe fuer das Bewertungsnetz).
pub fn situation(world: &mut dyn World, z: &State, l: &Situation) {
    if !an() { return; }
    let xs = x(world, z, l);
    line(z.player, &format!("{{\"t\":{},\"art\":\"lage\",{}}}", world.Tick(), xs));
}

/// Ein Gebaeude wurde aufgezeichnet.
pub fn build(world: &mut dyn World, z: &State, l: &Situation, typ: i32, area: i32) {
    if !an() { return; }
    let xs = x(world, z, l);
    line(z.player, &format!("{{\"t\":{},\"art\":\"bau\",\"typ\":{},\"bereich\":{},{}}}", world.Tick(), typ, area, xs));
}

/// Ein Labor beginnt ein Thema (tech = Tabellenindex wie DoResearch, lab = Labortyp).
pub fn research(world: &mut dyn World, z: &State, l: &Situation, tech: i32, lab: i32, sci: i32) {
    if !an() { return; }
    let xs = x(world, z, l);
    line(z.player, &format!("{{\"t\":{},\"art\":\"forschung\",\"tech\":{},\"lab\":{},\"wiss\":{},{}}}", world.Tick(), tech, lab, sci, xs));
}

/// Eine Fahrzeugfabrik baut (quelle: "ki", "befehl").
pub fn vehicle(world: &mut dyn World, z: &State, l: &Situation, typ: i32, weapon: i32, source: &str) {
    if !an() { return; }
    let xs = x(world, z, l);
    line(z.player, &format!("{{\"t\":{},\"art\":\"fahrzeug\",\"typ\":{},\"waffe\":{},\"quelle\":\"{}\",{}}}", world.Tick(), typ, weapon, source, xs));
}

/// Spaceport: herstellen (start 0) oder starten (start 1).
pub fn space(world: &mut dyn World, z: &State, l: Option<&Situation>, typ: i32, start: bool) {
    if !an() { return; }
    let xs = match l { Some(l) => format!(",{}", x(world, z, l)), None => String::new() };
    line(z.player, &format!("{{\"t\":{},\"art\":\"raum\",\"typ\":{},\"start\":{}{}}}", world.Tick(), typ, start as i32, xs));
}

/// Missionswahl: alle Kandidaten (art, x, y, wert, verlust, netto, soll).
pub fn candidates(world: &mut dyn World, z: &State, l: &Situation, cands: &[(i32, i32, i32, f64, f64, f64, i32)]) {
    if !an() || cands.is_empty() { return; }
    let xs = x(world, z, l);
    let k = cands.iter().map(|k| format!("[{},{},{},{:.1},{:.1},{:.1},{}]", k.0, k.1, k.2, k.3, k.4, k.5, k.6))
        .collect::<Vec<_>>().join(",");
    line(z.player, &format!("{{\"t\":{},\"art\":\"kandidaten\",\"k\":[{}],{}}}", world.Tick(), k, xs));
}

/// Eine Mission wurde gestartet.
pub fn mission(world: &mut dyn World, z: &State, kind: i32, x: i32, y: i32, target_count: i32, n: i32, combat_val: i32) {
    if !an() { return; }
    line(z.player, &format!("{{\"t\":{},\"art\":\"mission\",\"missionsart\":{},\"mx\":{},\"my\":{},\"soll\":{},\"n\":{},\"kw\":{}}}",
        world.Tick(), kind, x, y, target_count, n, combat_val));
}

/// Absicht fuer die Gefechtsdaten (je Missionstakt aus dem Zustand): missionsModus, angriffWunsch, Bedrohung,
/// aktive Missionen, Art der ersten aktiven Mission, Rolle.
pub fn intent_set(z: &State) {
    if !an() { return; }
    let first = (0..8).find(|&i| z.miss_kind[i] != 0).map(|i| z.miss_kind[i]).unwrap_or(0);
    let a = [super::mode::mission(z) as i32, z.attack_wish, z.threat, (0..8).filter(|&i| z.miss_kind[i] != 0).count() as i32,
             first, par(z.player).role as i32];
    with_status(|s| s.intent[(z.player & 7) as usize] = a);
}

/// Sammelt das Gefecht in diesem Takt? (nur jeder n-te Missionstakt)
pub fn battle_at(t: i32) -> bool { with_status(|s| s.folder.is_some() && (t / 4) % s.battle_each == 0) }

/// Eine Einheit im Nahkampf: alle Moeglichkeiten (art 1 Angriff, 2 Feld; Merkmale), die gewaehlte (Index).
pub fn battle(sp: i32, t: i32, unit: Id, typ: i32, weapon: i32, options: &[(i32, [f32; super::battle_net::M])], choice: usize) {
    let a = with_status(|s| s.intent[(sp & 7) as usize]);
    let o = options.iter().map(|(kind, m)| format!("[{},{}]", kind, m.iter().map(|v| format!("{:.3}", v)).collect::<Vec<_>>().join(",")))
        .collect::<Vec<_>>().join(",");
    line(sp, &format!("{{\"t\":{},\"art\":\"gefecht\",\"u\":{},\"typ\":{},\"waffe\":{},\"absicht\":[{}],\"wahl\":{},\"o\":[{}]}}",
        t, unit, typ, weapon, list(&a), choice, o));
}
