//! Gruendungsplaner (op2-ki#7, Mehrbasen 1, PAR gruendung): wann, wo und aus welchem Anlass die KI eine neue Basis gruendet.
//! Keine festen Regeln -- je Kandidat (Ort + Anlass) Nutzwert im Planungshorizont gegen Kosten und Risiko, gerechnet in
//! **Erzwert im Horizont** (wie Bauwahl, Kampf und Zwecke, zwecke.rs). Der Anlass wird der erste Zweck der Basis (op2-ki#8).
//!
//! Je Kandidat:
//! - **Nutzwert** (Anlass Erz): Mehrertrag gegenueber Lastwagen von daheim (Rechnung wie bisher `zweitbasis::bakenfeld`,
//!   Seltenerz doppelt, nach Balken), mal Anteil der Arbeiter, die fuer die Basis frei sind, mal dem Anteil des Horizonts,
//!   der nach der Verzoegerung durch offene Bauplaetze daheim noch bleibt.
//! - **Kosten:** Gruendung und Betrieb (Kommandozentrale, Schmelze, Tuerme, Fabriken, Lastwagen, Robo-Miner).
//! - **Risiko:** Verlustchance x (Kosten + Nutzwert) x `gpRisiko`. Verlustchance aus der Bedrohung am Ort (Feindarmee im
//!   Umkreis gegen die eigene Kraft dort, Naehe der Feindbasis -- zwecke::bedrohungAn) und der sichtbaren Feindarmee,
//!   gewichtet mit der Lage zwischen uns und dem Feind (Wegabstaende aus der Gelaendeanalyse).
//! - **Entscheidung:** (Nutzwert - Risiko) / Kosten gegen die beste andere Verwendung des Erzes: `zbNutzen` (Ertrag deckt die
//!   Kosten), erhoeht um den Kampfwert je Erz, solange die Armee unter ihrem Soll ist (Mangel x (1 + Bedrohung daheim)).
//!   Gegruendet wird nur, wenn das Lager die Gruendung (Kommandozentrale + Schmelze) bezahlt, nach Abzug laufender Gruendungen.
//!
//! Die Sperren aus `zweitbasis::bereit()` (Armee-Anteil, Bedrohung, Feindarmee, offene Plaetze, Erzueberschuss, Erz,
//! Arbeiter) und die feste Zahl `zbAnzahl` gelten mit dem Planer nicht mehr; Obergrenze ist `gpAnzahl` (Tests) bzw.
//! MAX_BASEN. Takt alle 2000 Ticks je freiem Platz, dazu sofort bei Ereignissen (Basis verloren, Bakenfeld frei; `ereignis`).
//! Ein Missionsbefehl `basis=` (befehl.rs) geht vor. Mit PAR `gpAnlaesse` (op2-ki#23) dazu die Anlaesse Platzmangel (Bauwuensche
//! daheim scheitern an "kein Bauplatz"), Ausweichen (Zuflucht vor einer Belagerung) und Front/Vorposten (Engstelle zwischen
//! Feind und uns) -- siehe DOKU/gruendung.md, Stufen 2+3.
use std::cell::RefCell;

use super::terrain::Terrain;
use super::second_base::{zb, MAX_SB};
use super::*;

/// Takt des Planers je freiem Platz (Ticks)
pub const CYCLE: i32 = 2000;
/// Gelaendeanalyse (Wegabstaende eigen/Feind) so lange wiederverwenden (Ticks), solange Basis und Feindbasis gleich bleiben
const TERRAIN_VALID: i32 = 20000;
/// Bauzeit je offenem Bauplatz daheim (Ticks): so lange verzoegert er die Gruendung (ConVecs, Strukturfabrik belegt)
const BUILD_DELAY: f64 = 1500.0;
/// So lange belegt eine laufende Gruendung ConVecs und Baugruppe, bis ihre Kommandozentrale steht (Ticks; gemessen auf den
/// grossen Karten ~8000-11000): eine weitere Gruendung beginnt erst danach zu foerdern
const FOUNDING_DELAY: f64 = 10000.0;

/// Anlaesse (= erster Zweck der Basis, zwecke.rs)
pub const OCCASION_ORE: usize = super::purposes::PURPOSE_ORE;
pub const OCCASION_SITE: usize = super::purposes::PURPOSE_SITE;
pub const OCCASION_FRONT: usize = super::purposes::PURPOSE_FRONT;
pub const OCCASION_REFUGE: usize = super::purposes::PURPOSE_REFUGE;

/// Stau daheim (Anlass Platzmangel, op2-ki#23): so lange (Ticks) ohne neues Scheitern gilt er als vorbei
pub const JAM_END: i32 = 10000;
/// Ein Stau, der so lange (Ticks) anhaelt, gilt als dauerhaft (daheim wird kein Gebaeude abgerissen; frueher zaehlt er anteilig)
const JAM_NORM: f64 = 5000.0;
/// Gleitende Gefaehrdung der Startbasis (Belagerung statt eines einzelnen Ueberfalls): Zeitkonstante (Ticks)
const SIEGE_SMOOTHING: f64 = 10000.0;
/// Kandidaten-Orte fuer Kolonie-Basen (Platz, Zuflucht): Raster (Kacheln), Umkreis der Flaechenzaehlung, volle Flaeche
const PLACE_RASTER: i32 = 6;
const AREA_R: i32 = 9;
const AREA_FULL: f64 = 200.0;
/// So weit (Wegkacheln) liegen Kandidaten fuer Kolonie-Basen hoechstens von daheim (Belieferung mit Bausaetzen)
const PLACE_FAR: i32 = 120;
/// So weit (Kacheln) hinter dem Pass (zur eigenen Basis hin) liegt die Mitte eines Vorpostens
const FRONT_BEHIND: f64 = 6.0;

/// Ergebnis des Planers: Ort (Bakenfeld), Bake, Anlass und die Rechnung als Text
/// `nutzwert`: der erwartete Nutzwert (Erzwert im Horizont), mit dem die Basis rechnet, solange sie noch keinen gemessenen Wert
/// hat (zweitbasis::verlustSchritt, op2-ki#36)
pub struct Choice { pub x: i32, pub y: i32, pub beacon: Id, pub occasion: usize, pub text: String, pub utility: f64 }

/// Ein Kandidat mit seiner Rechnung (Erzwert im Horizont)
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Candidate {
    pub x: i32, pub y: i32, pub beacon: Id, pub occasion: usize,
    pub utility: f64, pub cost: f64, pub loss: f64, pub risk: f64,
}
impl Candidate {
    /// Netto-Nutzen je Erz Kosten
    pub fn per_ore(&self) -> f64 { (self.utility - self.risk) / self.cost.max(1.0) }
}

/// Verlustchance (0..1) einer Basis am Ort: Bedrohung dort, dazu die Feindarmee (Anteil an beiden Armeen) nach der Lage
/// zwischen uns und dem Feind (Weg zu uns / Weg zu beiden; Feind nicht erreichbar: 0)
pub fn loss_chance(place: f64, enemy_army: f64, own_army: f64, d_own: i32, d_enemy: i32) -> f64 {
    let over = enemy_army.max(0.0) / (enemy_army.max(0.0) + own_army.max(0.0) + 1.0);
    let situation = if d_enemy < 0 { 0.0 } else { d_own.max(0) as f64 / (d_own.max(0) + d_enemy.max(0)).max(1) as f64 };
    (1.0 - (1.0 - place.clamp(0.0, 1.0)) * (1.0 - over * situation)).clamp(0.0, 1.0)
}

/// Beste andere Verwendung des Erzes, als Schwelle fuer den Netto-Nutzen je Erz: `zbNutzen`, erhoeht um den Kampfwert je
/// Erz, solange die Armee unter ihrem Soll ist (Soll 0 = kein Mangel; Bedrohung daheim 0..100)
pub fn threshold(sb_benefit: f64, own_army: i32, target_count_army: i32, threat: i32) -> f64 {
    let shortage = if target_count_army > 0 { (1.0 - own_army as f64 / target_count_army as f64).clamp(0.0, 1.0) } else { 0.0 };
    sb_benefit * (1.0 + shortage * (1.0 + threat.clamp(0, 100) as f64 / 100.0))
}

/// Gelaende-Zwischenspeicher je Spieler: (Tick, Basismitte, Feindbasis, Wegabstaende eigen/Feind)
/// und (nur mit gpAnlaesse) bebaubare Kacheln und Engstellen
struct Geo { t: i32, middle: (i32, i32), enemy: (i32, i32), d_own: Vec<i32>, d_enemy: Vec<i32>, buildable: Vec<bool>, choke: Vec<Eng> }
thread_local! { static GEO: RefCell<[Option<Geo>; 8]> = RefCell::new(Default::default()); }
/// Engstelle fuer den Anlass Front (gelaende.rs): Abstand von daheim (Wegkacheln), Mitte des groessten Passes, Richtung zum
/// Feind, Anteil des groessten Passes am ganzen Querschnitt (mehrere Paesse: ein Vorposten deckt nur seinen)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eng { pub distance: i32, pub middle: (i32, i32), pub to_enemy: (f64, f64), pub share: f64 }
/// Ereignis-Takt je Spieler: (naechste Pruefung, Kommandozentralen, freie Baken) der letzten Pruefung
thread_local! { static EVENT: RefCell<[Option<(i32, i32, i32)>; 8]> = RefCell::new(Default::default()); }
/// Stau daheim je Spieler (Anlass Platzmangel): seit, zuletzt gescheitert, gescheiterte Bauwuensche (Typ, Erzwert)
#[derive(Clone, Default)]
struct Jam { since: i32, last: i32, wishes: Vec<(i32, f64)>, notified: bool }
thread_local! { static JAM: RefCell<[Option<Jam>; 8]> = RefCell::new(Default::default()); }
/// Nach dem Ereignis Platzmangel die Rechnung des Planers einmal ungedrosselt in die Spur (je Spieler)
thread_local! { static NOTIFY: RefCell<[bool; 8]> = RefCell::new([false; 8]); }
/// Soll die naechste Rechnung des Planers ungedrosselt gemeldet werden? (setzt zurueck)
pub fn notify_after_event(sp: i32) -> bool { NOTIFY.with(|m| std::mem::replace(&mut m.borrow_mut()[(sp & 7) as usize], false)) }
/// Gleitende Gefaehrdung der Startbasis je Spieler: (letzter Tick, Wert 0..1)
thread_local! { static SURFACE: RefCell<[(i32, f64); 8]> = RefCell::new([(0, 0.0); 8]); }
/// Gesperrte Kandidaten-Orte ohne Bake (kein Platz fuer die Kommandozentrale): (x, y, bis)
thread_local! { static PLACE_LOCK: RefCell<[Vec<(i32, i32, i32)>; 8]> = RefCell::new(Default::default()); }
pub fn reset_founding() {
    GEO.with(|g| *g.borrow_mut() = Default::default()); EVENT.with(|e| *e.borrow_mut() = Default::default());
    JAM.with(|s| *s.borrow_mut() = Default::default()); SURFACE.with(|b| *b.borrow_mut() = [(0, 0.0); 8]);
    PLACE_LOCK.with(|o| *o.borrow_mut() = Default::default()); NOTIFY.with(|m| *m.borrow_mut() = [false; 8]);
}

/// Anlaesse Platzmangel, Ausweichen und Front (op2-ki#23, PAR gpAnlaesse, nur mit dem Planer)?
pub fn occasions(sp: i32) -> bool { let p = par(sp); p.founding >= 0.5 && p.gp_occasions >= 0.5 }

/// Ein Bauwunsch der Startbasis scheiterte an "kein Bauplatz" (bau/gruppe.rs): in den Stau eintragen (Anlass Platzmangel)
pub fn site_shortage(world: &mut dyn World, z: &State, typ: i32) {
    if !occasions(z.player) { return; }
    let t = world.Tick(); let i = (z.player & 7) as usize;
    let value = (world.GetOreCost(typ, z.player) + 2 * world.GetRareOreCost(typ, z.player)) as f64;
    JAM.with(|s| {
        let mut s = s.borrow_mut();
        if s[i].as_ref().map_or(true, |st| t - st.last > JAM_END) { s[i] = Some(Jam { since: t, last: t, wishes: Vec::new(), notified: false }); }
        let st = s[i].as_mut().unwrap();
        st.last = t;
        if let Some(w) = st.wishes.iter_mut().find(|w| w.0 == typ) { w.1 = w.1.max(value); } else { st.wishes.push((typ, value)); }
    });
}

/// Laufender Stau daheim: (Dauer in Ticks vom ersten bis zum letzten Scheitern, Erzwert der gescheiterten Bauwuensche, je Typ
/// einmal) oder None. Die Dauer waechst nur, solange daheim weiter Bauten scheitern -- nimmt eine andere Basis sie auf
/// (basiswahl::ortFuerKolonie), steht sie still.
pub fn jam(sp: i32, t: i32) -> Option<(i32, f64)> {
    JAM.with(|s| s.borrow()[(sp & 7) as usize].as_ref().filter(|st| t - st.last <= JAM_END)
        .map(|st| (st.last - st.since, st.wishes.iter().map(|w| w.1).sum())))
}

/// Gefaehrdung der Startbasis (zwecke.rs, je Spur-Takt) gleitend mitfuehren: Belagerung statt eines einzelnen Ueberfalls
pub fn siege_measure(sp: i32, t: i32, threat: f64) {
    SURFACE.with(|b| {
        let mut b = b.borrow_mut(); let e = &mut b[(sp & 7) as usize];
        let a = if e.0 == 0 { 1.0 } else { ((t - e.0).max(0) as f64 / SIEGE_SMOOTHING).min(1.0) };
        e.1 += a * (threat.clamp(0.0, 1.0) - e.1); e.0 = t.max(1);
    });
}
/// Gleitende Gefaehrdung der Startbasis (0..1)
pub fn siege(sp: i32) -> f64 { SURFACE.with(|b| b.borrow()[(sp & 7) as usize].1) }

/// Kandidaten-Ort ohne Bake sperren (kein Platz fuer die Kommandozentrale)
pub fn place_lock(sp: i32, x: i32, y: i32, until: i32) { PLACE_LOCK.with(|o| o.borrow_mut()[(sp & 7) as usize].push((x, y, until))); }
fn place_locked(sp: i32, x: i32, y: i32, t: i32) -> bool {
    PLACE_LOCK.with(|o| o.borrow()[(sp & 7) as usize].iter().any(|&(a, b, until)| until > t && wrap_dx(a - x).pow(2) + (b - y).pow(2) <= PLACE_RASTER * PLACE_RASTER))
}

/// So oft (Ticks) prueft der Planer auf Ereignisse
pub const EVENT_CYCLE: i32 = 200;

/// Ereignis-Takt (Plan op2-ki#7: "selten, plus sofort bei Ereignissen"): Some(Grund), wenn seit der letzten Pruefung eine
/// Kommandozentrale verloren ging (Basis verloren, op2-ki#12) oder ein Bakenfeld frei wurde (Mine zerstoert, Bake neu) -- dann
/// rechnet der Planer gleich statt erst nach TAKT. Platzmangel und Ausweichen kommen mit ihren Anlaessen (Stufe 2).
pub fn event(world: &mut dyn World, z: &State) -> Option<String> {
    let i = (z.player & 7) as usize; let t = world.Tick();
    let old = EVENT.with(|e| e.borrow()[i]);
    if old.is_some_and(|a| t < a.0) { return None; }
    let cc = world.PlayerBuildingEnum(z.player, mapCommandCenter).into_iter().filter(|&u| world.IsLive(u)).count() as i32;
    let until = world.highest_unit();
    let mut free = 0;
    for id in 1..=until.max(0) {
        if !world.IsLive(id) || world.GetType(id) != mapMiningBeacon { continue; }
        let lo = world.Location(id);
        if !mine_on(world, lo) { free += 1; }
    }
    EVENT.with(|e| e.borrow_mut()[i] = Some((t + EVENT_CYCLE, cc, free)));
    let (_, cc0, free0) = old?;
    if cc < cc0 { return Some(format!("Kommandozentrale verloren ({} -> {})", cc0, cc)); }
    if free > free0 { return Some(format!("Bakenfeld frei geworden ({} -> {} freie Baken)", free0, free)); }
    // Platzmangel daheim (op2-ki#23): seit der letzten Pruefung hat ein Stau begonnen
    // (gemeldet, sobald er STAU_NORM anhaelt -- vorher zaehlt er nur anteilig)
    if let Some((duration, value)) = jam(z.player, t) {
        let new = duration as f64 >= JAM_NORM && JAM.with(|s| s.borrow_mut()[i].as_mut().is_some_and(|st| !std::mem::replace(&mut st.notified, true)));
        if new { NOTIFY.with(|m| m.borrow_mut()[i] = true); return Some(format!("Platzmangel daheim seit {} Ticks (Bauwuensche {:.0} Erz)", duration, value)); }
    }
    None
}

fn terrain(world: &mut dyn World, z: &State, enemy: (i32, i32)) -> (Vec<i32>, Vec<i32>) { let g = geo(world, z, enemy); (g.0, g.1) }

/// Gelaende (zwischengespeichert): Wegabstaende eigen/Feind, bebaubare Kacheln und Engstellen (beide nur mit gpAnlaesse)
fn geo(world: &mut dyn World, z: &State, enemy: (i32, i32)) -> (Vec<i32>, Vec<i32>, Vec<bool>, Vec<Eng>) {
    let _prof = super::helpers::profile::scope("ki::raster/gruendung-geo");   // op2-ki#47
    let i = (z.player & 7) as usize; let t = world.Tick();
    if let Some(g) = GEO.with(|g| g.borrow()[i].as_ref().filter(|g| g.middle == (z.bx, z.by) && g.enemy == enemy && t - g.t < TERRAIN_VALID)
        .map(|g| (g.d_own.clone(), g.d_enemy.clone(), g.buildable.clone(), g.choke.clone()))) { return g; }
    // grosse Karte: lief in diesem Schritt schon eine Ganzkarten-Rechnung, gilt der abgelaufene Stand noch einen Takt (op2-ki#47)
    if !super::expansion::heavy_claim(world, z) {
        if let Some(g) = GEO.with(|g| g.borrow()[i].as_ref().filter(|g| g.middle == (z.bx, z.by) && g.enemy == enemy)
            .map(|g| (g.d_own.clone(), g.d_enemy.clone(), g.buildable.clone(), g.choke.clone()))) { return g; }
    }
    let (b, h) = (z.width, z.height);
    let mut cells = vec![0i32; (b * h) as usize];
    for y in 0..h { for x in 0..b { let lo = engine(world, z, x, y); cells[(y * b + x) as usize] = world.GetCellType(lo); } }
    let with = occasions(z.player);
    // Engstellen (Anlass Front): ausserhalb der Startbasis bis vor die Feindbasis (Breite hoechstens engBreite wie die Engstellen
    // der Verteidigung)
    let (rmin, rmax, wide) = if with { (super::second_base::BASE_RADIUS, z.width.max(z.height) * 2, par(z.player).eng_width.max(1.0) as i32) } else { (1, 0, 0) };
    let g = Terrain::new(&cells, b, h, (z.bx, z.by), enemy, 0.4, rmin, rmax, wide);
    let buildable: Vec<bool> = if with { cells.iter().map(|&c| cell_buildable(world, c)).collect() } else { Vec::new() };
    // (ganzer Weg ausserhalb beider Basen; feindnahe Engstellen wertet das Risiko ab)
    let choke: Vec<Eng> = g.chokepoints.iter().filter(|e| e.distance + super::second_base::BASE_RADIUS <= g.path).filter_map(|e| {
        let p = e.passes.first()?;
        Some(Eng { distance: e.distance, middle: p.middle, to_enemy: p.to_enemy, share: p.tiles.len() as f64 / e.width.max(1) as f64 })
    }).collect();
    if with && enemy != (z.bx, z.by) {
        let txt: Vec<String> = choke.iter().map(|e| format!("{},{} (Abstand {}, Pass {:.0} %)", e.middle.0, e.middle.1, e.distance, 100.0 * e.share)).collect();
        notify(world, z, "zweitbasis", mapNone, z.bx, z.by, &format!("Gruendungsplaner: Engstellen fuer Vorposten (Weg zum Feind {}): {}", g.path, if txt.is_empty() { "keine".to_string() } else { txt.join("; ") }));
    }
    GEO.with(|x| x.borrow_mut()[i] = Some(Geo { t, middle: (z.bx, z.by), enemy, d_own: g.d_own.clone(), d_enemy: g.d_enemy.clone(), buildable: buildable.clone(), choke: choke.clone() }));
    (g.d_own, g.d_enemy, buildable, choke)
}

/// Belegte Kacheln (Gebaeude aller Spieler samt 1 Kachel Rand) als Raster
fn occupied(world: &mut dyn World, z: &State) -> Vec<bool> {
    let (b, h) = (z.width, z.height);
    let mut v = vec![false; (b * h).max(0) as usize];
    for p in 0..world.NoPlayers() {
        for &typ in BUILDING.iter() {
            let g = footprint(world, typ);
            for u in world.PlayerBuildingEnum(p, typ) {
                if !world.IsLive(u) { continue; }
                let lo = world.Location(u); let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
                for yy in (y - g.h / 2 - 1)..=(y + g.h / 2 + 1) { for xx in (x - g.w / 2 - 1)..=(x + g.w / 2 + 1) {
                    if xx >= 0 && yy >= 0 && xx < b && yy < h { v[(yy * b + xx) as usize] = true; }
                } }
            }
        }
    }
    v
}

/// Freie bebaubare Kacheln im Umkreis r um (x, y)
pub fn area(buildable: &[bool], occupied: &[bool], b: i32, h: i32, x: i32, y: i32, r: i32) -> i32 {
    let mut n = 0;
    for yy in (y - r).max(0)..=(y + r).min(h - 1) { for xx in (x - r).max(0)..=(x + r).min(b - 1) {
        if wrap_dx(xx - x).pow(2) + (yy - y).pow(2) > r * r { continue; }
        let i = (yy * b + xx) as usize;
        if buildable.get(i).copied().unwrap_or(false) && !occupied.get(i).copied().unwrap_or(true) { n += 1; }
    } }
    n
}

/// Kosten einer Basis am Bakenfeld (Gruendung und Betrieb, Erz)
pub fn cost_ore(world: &mut dyn World, z: &State) -> i32 {
    let p = par(z.player);
    world.GetOreCost(mapCommandCenter, z.player) + world.GetOreCost(mapCommonOreSmelter, z.player)
        + (p.sb_towers as i32) * (world.GetOreCost(mapGuardPost, z.player) + 450)
        + if p.sb_factory > 0.0 { world.GetOreCost(mapVehicleFactory, z.player) } else { 0 }
        // Strukturfabrik nur im alten Weg (zbStruktur=2); nach Nutzen (op2-ki#9) baut sie sie erst, wenn sie die Lieferungen
        // von daheim aufwiegt -- dann zahlt sie sich selbst
        + if p.sb_structure >= 1.5 { world.GetOreCost(mapStructureFactory, z.player) } else { 0 }
        + 2 * world.GetOreCost(mapCargoTruck, z.player) + world.GetOreCost(mapRoboMiner, z.player)
}

/// Kosten einer Basis ohne Bake (Anlaesse Platz, Zuflucht, Front): Kommandozentrale und ihre Tuerme
pub fn cost_without_beacon(world: &mut dyn World, z: &State) -> i32 {
    let p = par(z.player);
    world.GetOreCost(mapCommandCenter, z.player) + (p.sb_towers as i32) * (world.GetOreCost(mapGuardPost, z.player) + 450)
}

/// Nutzwert Platzmangel (Erzwert im Horizont): Wert der Bauwuensche, die daheim an "kein Bauplatz" scheitern, x Dauer des
/// Staus (ab STAU_NORM dauerhaft, vorher anteilig) x Anteil der vollen Flaeche am Ort
pub fn utility_site(wish_value: f64, duration: i32, area: i32) -> f64 {
    wish_value.max(0.0) * (duration.max(0) as f64 / JAM_NORM).min(1.0) * (area.max(0) as f64 / AREA_FULL).min(1.0)
}

/// Nutzwert Ausweichen (Zuflucht): Kolonie-Wert daheim x (Gefaehrdung daheim, gleitend - Gefaehrdung am Ort), dazu der
/// Platz am Ort (eine Zuflucht ohne Bauflaeche nimmt nichts auf)
pub fn utility_refuge(colony: f64, siege: f64, place: f64, area: i32) -> f64 {
    colony.max(0.0) * (siege - place).max(0.0) * (area.max(0) as f64 / AREA_FULL).min(1.0)
}

/// Nutzwert Front/Vorposten: geschuetzter Wert hinter der Engstelle x Bedrohung (gleitend daheim oder am Pass, das
/// Groessere) x Anteil des Passes am Querschnitt (mehrere Paesse: der Vorposten deckt nur seinen)
pub fn utility_front(protected: f64, threat: f64, share: f64) -> f64 {
    protected.max(0.0) * threat.clamp(0.0, 1.0) * share.clamp(0.0, 1.0)
}

/// Kandidaten fuer die Anlaesse Platzmangel, Ausweichen und Front (op2-ki#23, PAR gpAnlaesse). Platz und Zuflucht: grosse
/// freie Bauflaechen (Raster ORT_RASTER, Flaeche im Umkreis FLAECHE_R), erreichbar, abseits der bestehenden Basen; Front:
/// Engstellen zwischen Feind und uns (gelaende.rs), die Mitte FRONT_HINTER Kacheln hinter dem Pass. Ohne Anlass (kein Stau,
/// keine Gefaehrdung) gibt es keine Kandidaten -- die teure Flaechensuche laeuft nur dann.
/// `feind` = Feindbasis; None (keine mehr): nur Platzmangel, Wege von daheim.
fn candidates_occasions(world: &mut dyn World, z: &State, enemy: Option<(i32, i32)>) -> Vec<Candidate> {
    let mut v: Vec<Candidate> = Vec::new();
    if !occasions(z.player) { return v; }
    let sp = z.player; let t = world.Tick();
    let without_enemy = enemy.is_none();
    let enemy = enemy.unwrap_or((z.bx, z.by));
    let jam = jam(sp, t);
    let surface = siege(sp);
    let colony = z.bases[0].purpose[super::purposes::PURPOSE_SITE];
    // je Anlass Platz/Zuflucht eine Basis: steht oder entsteht schon eine, bringt eine weitere fuer denselben Stau bzw. dieselbe
    // Gefaehrdung nichts mehr (die Kolonie waechst dort weiter, auch an ihren Roehrenstutzen)
    let has = |a: usize| (0..MAX_SB).map(|k| zb(sp, k)).any(|s| s.phase > 0 && s.nr > 0 && s.nr < MAX_BASES && z.bases[s.nr].occasion == a as i32 + 1);
    let site_possible = jam.is_some_and(|s| s.1 > 0.0) && !has(OCCASION_SITE);
    let refuge_possible = !without_enemy && surface > 0.0 && colony > 0.0 && !has(OCCASION_REFUGE);
    let (d_own, _d_enemy, buildable, choke) = geo(world, z, enemy);
    let (b, h) = (z.width, z.height);
    let cost = cost_without_beacon(world, z) as f64;
    // Mitten der bestehenden Basen (Startbasis und Plaetze des Planers): neue Kolonie-Basen nicht in ihr Gebiet
    let mut centers: Vec<(i32, i32)> = vec![(z.bx, z.by)];
    for k in 0..MAX_SB { let s = zb(sp, k); if s.phase > 0 || s.size > 0 { centers.push((s.x, s.y)); } }
    let off = |x: i32, y: i32| centers.iter().all(|&(a, c)| wrap_dx(a - x).pow(2) + (c - y).pow(2) > (super::second_base::BASE_RADIUS + 10).pow(2));
    if (site_possible || refuge_possible) && !buildable.is_empty() {
        let taken = occupied(world, z);
        let mut places: Vec<(i32, i32, i32)> = Vec::new();
        let mut y = PLACE_RASTER / 2;
        while y < h {
            let mut x = PLACE_RASTER / 2;
            while x < b {
                let dist_own = d_own[(y * b + x) as usize];
                if dist_own > 0 && dist_own <= PLACE_FAR && off(x, y) && !place_locked(sp, x, y, t) {
                    let f = area(&buildable, &taken, b, h, x, y, AREA_R);
                    if f > 0 { places.push((x, y, f)); }
                }
                x += PLACE_RASTER;
            }
            y += PLACE_RASTER;
        }
        let threats: Vec<f64> = { let o: Vec<(i32, i32)> = places.iter().map(|o| (o.0, o.1)).collect(); super::purposes::threat_at(world, z, &o) };
        for (&(x, y, f), &o) in places.iter().zip(threats.iter()) {
            if let Some((duration, value)) = jam.filter(|_| site_possible) {
                let n = utility_site(value, duration, f);
                if n > 0.0 { v.push(Candidate { x, y, beacon: 0, occasion: OCCASION_SITE, utility: n, cost, loss: 0.0, risk: 0.0 }); }
            }
            if refuge_possible {
                let n = utility_refuge(colony, surface, o, f);
                if n > 0.0 { v.push(Candidate { x, y, beacon: 0, occasion: OCCASION_REFUGE, utility: n, cost, loss: 0.0, risk: 0.0 }); }
            }
        }
    }
    // Front: geschuetzt ist die Startbasis (gemessener Wert: Erz + Platz) und jede Basis, die naeher an daheim liegt als der Pass
    if !choke.is_empty() && !without_enemy {
        let base_value = |k: usize| z.bases[k].purpose[super::purposes::PURPOSE_ORE] + z.bases[k].purpose[super::purposes::PURPOSE_SITE];
        let middle_e: Vec<(i32, i32)> = choke.iter().map(|e| e.middle).collect();
        let bed_pass = super::purposes::threat_at(world, z, &middle_e);
        for (e, &o) in choke.iter().zip(bed_pass.iter()) {
            let (x, y) = ((e.middle.0 as f64 - e.to_enemy.0 * FRONT_BEHIND).round() as i32, (e.middle.1 as f64 - e.to_enemy.1 * FRONT_BEHIND).round() as i32);
            if x < 0 || y < 0 || x >= b || y >= h || !off(x, y) || place_locked(sp, x, y, t) { continue; }
            let mut protected = base_value(0);
            for k in 1..count_bases(z) {
                let (bx, by) = (z.bases[k].bx, z.bases[k].by);
                if bx < 0 || by < 0 || bx >= b || by >= h || z.bases[k].founding != 1 { continue; }
                let d = d_own[(by * b + bx) as usize];
                if d >= 0 && d < e.distance { protected += base_value(k); }
            }
            let n = utility_front(protected, surface.max(o), e.share);
            if n > 0.0 { v.push(Candidate { x, y, beacon: 0, occasion: OCCASION_FRONT, utility: n, cost, loss: 0.0, risk: 0.0 }); }
        }
    }
    v
}

/// Laufende Gruendungen des Planers (Kommandozentrale aufgezeichnet, steht noch nicht)
fn running_foundings(z: &State) -> i32 {
    (0..MAX_SB).filter(|&j| { let q = zb(z.player, j); q.size == 0 && q.phase == 1 }).count() as i32
}

/// Kandidaten fuer den Anlass Erz: freie Bakenfelder (nicht gesperrt, nicht am Feld einer bestehenden Zweitbasis, mindestens
/// zbMinWeg Wegkacheln von daheim -- naeher holen die Lastwagen von daheim)
fn candidates_ore(world: &mut dyn World, z: &State, l: &Situation) -> Vec<Candidate> {
    let p = par(z.player);
    let Some(enemy) = super::expansion::enemy_base(world, z) else {
        // keine Feindbasis (mehr): Platzmangel braucht keinen Feind (op2-ki#23) -- Wege dann nur von daheim
        if !occasions(z.player) { return Vec::new(); }
        let mut v = candidates_occasions(world, z, None);
        let (d_own, _) = terrain(world, z, (z.bx, z.by));
        risk_compute(world, z, &mut v, &d_own, &vec![-1; d_own.len()]);
        return v;
    };
    let (d_own, d_enemy) = terrain(world, z, enemy);
    let b = z.width;
    let until = world.highest_unit();
    let mut beacons: Vec<(Id, i32, i32)> = Vec::new();
    for id in 1..=until.max(0) {
        if !world.IsLive(id) || world.GetType(id) != mapMiningBeacon { continue; }
        let lo = world.Location(id);
        if mine_on(world, lo) { continue; }
        beacons.push((id, ed_x(world, z, lo), ed_y(world, z, lo)));
    }
    let rare_ok = has_tech(world, z, TECH_RARE_ORE);
    let cost = cost_ore(world, z) as f64;
    // Arbeiter: ohne Arbeiter foerdert die Basis nicht -- Ertrag nach dem Anteil, der frei ist
    let workers = world.GetWorkersRequired(mapCommandCenter, z.player) + world.GetWorkersRequired(mapCommonOreSmelter, z.player)
        + if p.sb_factory > 0.0 { world.GetWorkersRequired(mapVehicleFactory, z.player) } else { 0 };
    let f_wrk = if workers > 0 { (l.wrk_free.max(0) as f64 / workers as f64).min(1.0) } else { 1.0 };
    // offene Bauplaetze daheim und laufende Gruendungen (gleiche ConVecs und Baugruppe) verzoegern die Gruendung: der Ertrag
    // dieser Zeit fehlt im Horizont
    let open = (0..z.count_sites.max(0) as usize).filter(|&i| z.sites[i].state == P_TRIP || z.sites[i].state == P_BUILDS).count();
    let f_time = (1.0 - (open as f64 * BUILD_DELAY + running_foundings(z) as f64 * FOUNDING_DELAY) / p.horizon.max(1.0)).max(0.0);
    let t = world.Tick();
    let mut v: Vec<Candidate> = Vec::new();
    for &(id, x, y) in &beacons {
        if world.GetOreType(id) == 1 && !rare_ok { continue; }
        if super::second_base::locked(z.player, id, t) { continue; }
        if (0..MAX_SB).any(|k| { let s = zb(z.player, k); s.phase > 0 && wrap_dx(s.x - x).pow(2) + (s.y - y).pow(2) <= 12 * 12 }) { continue; }
        let i = (y * b + x) as usize;
        let dist_own = d_own[i];
        if dist_own < 0 || (dist_own as f64) < p.sb_min_path { continue; }
        // Ertrag wie bisher (zweitbasis::bakenfeld): je Bake im Feld (hoechstens 2) eine gesaettigte Route gegen das, was die
        // Lastwagen von daheim braechten
        let mut revenue = 0.0; let mut n = 0;
        for &(id2, x2, y2) in &beacons {
            if n >= 2 || wrap_dx(x2 - x).abs() > 8 || (y2 - y).abs() > 8 { continue; }
            if world.GetOreType(id2) == 1 && !rare_ok { continue; }
            let d = d_own[(y2 * b + x2) as usize].max(1) as f64;
            let far = (500.0 * 1000.0 / (300.0 + 60.0 * d) * 2.0).min(1400.0);
            revenue += (1400.0 - far).max(0.0) * super::second_base::beacon_revenue(world, z, id2);
            n += 1;
        }
        let utility = revenue * p.horizon / 1000.0 * f_wrk * f_time;
        v.push(Candidate { x, y, beacon: id, occasion: OCCASION_ORE, utility, cost, loss: 0.0, risk: 0.0 });
    }
    // Anlaesse Platzmangel, Ausweichen, Front (op2-ki#23): dieselbe Verzoegerung durch offene Bauplaetze und laufende Gruendungen
    for mut k in candidates_occasions(world, z, Some(enemy)) { k.utility *= f_time; v.push(k); }
    risk_compute(world, z, &mut v, &d_own, &d_enemy);
    v
}

/// Risiko je Kandidat: Verlustchance (Bedrohung am Ort, Feindarmee nach der Lage) x (Kosten + Nutzwert) x gpRisiko
fn risk_compute(world: &mut dyn World, z: &State, v: &mut [Candidate], d_own: &[i32], d_enemy: &[i32]) {
    let p = par(z.player); let b = z.width;
    let places: Vec<(i32, i32)> = v.iter().map(|k| (k.x, k.y)).collect();
    let place = super::purposes::threat_at(world, z, &places);
    for (k, o) in v.iter_mut().zip(place) {
        let i = (k.y * b + k.x) as usize;
        k.loss = loss_chance(o, z.enemy_army as f64, z.own_army as f64, d_own[i], d_enemy[i]);
        k.risk = p.gp_risk.max(0.0) * k.loss * (k.cost + k.utility);
    }
}

/// Einen Kandidaten waehlen (Ok) oder den Grund, warum (noch) nicht (Err). Laeuft fuer den naechsten freien Platz der
/// Zweitbasen (zweitbasis::platzSchritt, Phase 0), hoechstens alle TAKT Ticks.
pub fn plan(world: &mut dyn World, z: &State, l: &Situation) -> Result<Choice, String> {
    let p = par(z.player);
    // Voraussetzungen (keine Regeln: ohne sie kann die Basis nicht entstehen bzw. nicht foerdern)
    if l.bld[mapCommonOreSmelter as usize] < 1 || l.bld[mapCommonOreMine as usize] < 1 { return Err("daheim fehlt Mine oder Schmelze".into()); }
    if l.vf == 0 { return Err("noch keine Fahrzeugfabrik (Robo-Miner, Lastwagen)".into()); }
    // ein Befehl der Mission geht vor: solange ein befohlener Aussenposten auf sein Erz wartet, gruendet der Planer nicht
    if let Some(e) = super::second_base::post_waits(world, z, l) { return Err(format!("Aussenposten der Mission hat Vorrang ({} Erz vorgemerkt)", e)); }
    let mut v = candidates_ore(world, z, l);
    if v.is_empty() { return Err(if occasions(z.player) { "kein freies Bakenfeld, kein anderer Anlass".into() } else { "kein freies Bakenfeld".into() }); }
    v.sort_by(|a, b| b.per_ore().partial_cmp(&a.per_ore()).unwrap_or(std::cmp::Ordering::Equal));
    let k = v[0];
    let s = threshold(p.sb_benefit, z.own_army, z.target_count_army, z.threat);
    let place = if k.occasion == OCCASION_ORE { "Bakenfeld" } else if k.occasion == OCCASION_FRONT { "Engstelle, Mitte" } else { "Bauflaeche" };
    let computation = format!("{} {},{}: Nutzwert {:.0}, Kosten {:.0}, Verlustchance {:.0} %, Risiko {:.0} -> {:.2} je Erz, Schwelle {:.2} (Armee {}/{}, Bedrohung {})",
        place, k.x, k.y, k.utility, k.cost, 100.0 * k.loss, k.risk, k.per_ore(), s, z.own_army, z.target_count_army, z.threat);
    if k.per_ore() < s { return Err(format!("lohnt nicht: {}", computation)); }
    // bezahlbar? Lager minus laufende Gruendungen (Kommandozentrale + Schmelze noch nicht stehend)
    let cc = world.GetOreCost(mapCommandCenter, z.player) + if k.occasion == OCCASION_ORE { world.GetOreCost(mapCommonOreSmelter, z.player) } else { 0 };
    let running = running_foundings(z);
    if l.ore - running * cc < cc { return Err(format!("Erz {} reicht nicht (Gruendung {}, {} laufend) -- {}", l.ore, cc, running, computation)); }
    Ok(Choice { x: k.x, y: k.y, beacon: k.beacon, occasion: k.occasion, text: format!("Anlass {}: {}", super::purposes::PURPOSE_NAMES[k.occasion], computation), utility: k.utility })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loss_and_threshold() {
        // ohne Feind in der Naehe und ohne Feindarmee: kein Verlust
        assert_eq!(loss_chance(0.0, 0.0, 500.0, 40, 100), 0.0);
        // Feind nicht erreichbar: nur die Bedrohung am Ort
        assert!((loss_chance(0.3, 1000.0, 0.0, 40, -1) - 0.3).abs() < 1e-9);
        // naeher am Feind -> hoeher
        assert!(loss_chance(0.0, 500.0, 500.0, 80, 20) > loss_chance(0.0, 500.0, 500.0, 20, 80));
        // Soll 0 sperrt nicht (gross_1 Seed 1: Armee 507, Soll 0)
        assert_eq!(threshold(1.0, 507, 0, 0), 1.0);
        // halbe Armee, keine Bedrohung: 1,5; mit voller Bedrohung 2
        assert!((threshold(1.0, 50, 100, 0) - 1.5).abs() < 1e-9);
        assert!((threshold(1.0, 50, 100, 100) - 2.0).abs() < 1e-9);
        let k = Candidate { utility: 3000.0, cost: 1000.0, risk: 500.0, ..Default::default() };
        assert!((k.per_ore() - 2.5).abs() < 1e-9);
    }

    #[test]
    fn occasions_utilities() {
        // Platzmangel: ohne Stau oder ohne Flaeche nichts; Dauer STAU_NORM zaehlt halb; Flaeche ueber FLAECHE_VOLL nicht mehr
        assert_eq!(utility_site(3000.0, 0, 300), 0.0);
        assert_eq!(utility_site(3000.0, 8000, 0), 0.0);
        assert!((utility_site(3000.0, JAM_NORM as i32 / 2, 400) - 1500.0).abs() < 1e-6);
        assert!((utility_site(3000.0, 20000, 400) - 3000.0).abs() < 1e-6);
        assert!(utility_site(3000.0, 20000, 100) < utility_site(3000.0, 20000, 200));
        // Zuflucht: nur, wenn der Ort sicherer ist als daheim
        assert_eq!(utility_refuge(10000.0, 0.3, 0.5, 200), 0.0);
        assert!((utility_refuge(10000.0, 0.6, 0.1, 200) - 5000.0).abs() < 1e-6);
        // Front: geschuetzter Wert x Bedrohung x Anteil des Passes
        assert!((utility_front(20000.0, 0.5, 0.5) - 5000.0).abs() < 1e-6);
        assert_eq!(utility_front(20000.0, 0.0, 1.0), 0.0);
    }

    #[test]
    fn jam_and_siege() {
        reset_founding();
        assert!(jam(1, 0).is_none());
        // Belagerung gleitet: erste Messung direkt, dann mit BELAGERUNG_GLAETTUNG
        siege_measure(1, 100, 0.8);
        assert!((siege(1) - 0.8).abs() < 1e-9);
        siege_measure(1, 100 + SIEGE_SMOOTHING as i32 / 10, 0.0);
        assert!((siege(1) - 0.72).abs() < 1e-9);
        // Ortssperre im Raster-Umkreis
        place_lock(1, 50, 50, 1000);
        assert!(place_locked(1, 53, 52, 500));
        assert!(!place_locked(1, 53, 52, 1000));
        assert!(!place_locked(1, 70, 50, 500));
        reset_founding();
        assert_eq!(siege(1), 0.0);
    }
}
