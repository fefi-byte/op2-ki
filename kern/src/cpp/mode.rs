//! Missionsmodus (Nutzer 2026-11-22, DOKU/missionsmodus.md): neben dem Mehrspieler-Modus (alles wie bisher) gibt die Mission
//! Schwierigkeit, Rolle und eigene Angriffe vor. Die Mission setzt sie ueber Befehle (spaeter Bruecke/Codegen-Editor), Tests
//! ueber die Parameter missionsModus, stufe, rolle, eigeneAngriffe. `anwenden` rechnet Stufe und Rolle auf den geladenen
//! Parametersatz (die Basis bleibt erhalten, ein Wechsel rechnet neu). Schwierigkeit ohne Boni: nur Verhalten.
use super::*;
use std::cell::RefCell;

pub const LIGHT: i32 = 0;
pub const MEANS: i32 = 1;
pub const HEAVY: i32 = 2;

pub const ROLE_NO: i32 = 0;
pub const ROLE_AGGRESSIVE: i32 = 1;
pub const ROLE_DEFENSIVE: i32 = 2;
pub const ROLE_COLONY: i32 = 3;

/// Angriffsauftrag der Mission (Trigger "starte Angriff"): Ziel Feindbasis (ort None) oder ein Ort, Staerke als Faktor
#[derive(Clone, Copy, Default)]
pub struct Job { pub place: Option<(i32, i32)>, pub strength: f64, pub since: i32 }

/// Aussenposten-Auftrag der Mission: Ort, Groesse (1 Mine, 2 gesichert, 3 Basis, 4 unabhaengige Basis), Baken (leer = die im
/// Umkreis von 8 Kacheln), Zweck (Befehl basis=, op2-ki#7 Stufe 4; None = die KI entscheidet), Auftragsnummer N (1, 2, ...
/// in der Reihenfolge der Auftraege, fuer status 200+N)
#[derive(Clone, Debug, Default)]
pub struct Post { pub x: i32, pub y: i32, pub size: i32, pub beacons: Vec<(i32, i32)>, pub purpose: Option<usize>, pub job: i32 }

/// Befehle der Mission (None = nicht gesetzt, dann gilt der Parameter)
#[derive(Clone, Copy, Default)]
pub struct Orders { pub mission: Option<bool>, pub stage: Option<i32>, pub role: Option<i32>, pub attacks: Option<bool> }

/// Verhaltensmerkmale (Rollen-Umbau Schritt 1, DOKU/bereiche.md): was Missionsmodus und Rolle im Fachcode anders machen,
/// an EINER Stelle gesetzt (`anwenden`). Der Fachcode fragt nur `vh(z).merkmal`, nie `mission(z)` oder `rolle(z)`.
/// Spaeter setzt sie die Rolle (Trait), eine Rollen-Datei kann sie einzeln schalten.
#[derive(Clone, Copy, Default, Debug)]
pub struct Behavior {
    /// jede Basis verwaltet Wache, Fabrik, ConVecs, Lastwagen, Seltenerz-Mine und Reparatur selbst (Missionsmodus)
    pub bases_separate: bool,
    /// Zweitbasen nur auf Befehl der Mission (Aussenposten-Auftrag), nie von selbst (Missionsmodus)
    pub post_only_on_order: bool,
    /// Mauern an den Zugaengen statt Mauerstuecken an jedem Turm, eine Kachel Abstand Mauer-Turm (Missionsmodus)
    pub walls_at_accesses: bool,
    /// offene Roehren nach Wartezeit freigeben und neu planen (Missionsmodus)
    pub tubes_care: bool,
    /// volle Platzliste: alte Plaetze wiederverwenden (Missionsmodus)
    pub sites_reuse: bool,
    /// ferne Bauplaetze bekommen ihre Fahrzeit als Geduld dazu (Missionsmodus)
    pub distant_build_patience: bool,
    /// Fahrzeugfabrik geht vor, wenn die Armee unter einem Viertel des Solls liegt (Missionsmodus)
    pub army_not_rank: bool,
    /// Kolonie-Ausbau: Freizeit-Forschung erlaubt, Freizeit/Forum/Wohnmodule vorn in der Kolonie-Forschung (Missionsmodus)
    pub colony_expansion: bool,
    /// Kampf nach Befehlen: ohne erlaubte eigene Angriffe haelt die Truppe, EMP-Rakete nur mit Auftrag (Missionsmodus)
    pub order_combat: bool,
    /// ein zweiter Vermesser erkundet die Baken der Umgebung (Rolle Kolonie)
    pub scout: bool,
}

thread_local! { static BEHAVIOR: RefCell<[Behavior; 8]> = RefCell::new(Default::default()); }

/// Wirksame Verhaltensmerkmale des Spielers (gesetzt von `anwenden`)
pub fn behavior_of(z: &State) -> Behavior { BEHAVIOR.with(|v| v.borrow()[(z.player & 7) as usize]) }

thread_local! {
    static ORDER: RefCell<[Orders; 8]> = RefCell::new(Default::default());
    static JOB: RefCell<[Option<Job>; 8]> = RefCell::new(Default::default());
    static TEST_SET: RefCell<[bool; 8]> = RefCell::new(Default::default());
    /// Kampfwert, den der offene Auftrag braucht (die Sollzahlen der Sammelgruppe richten sich danach)
    static NEEDED: RefCell<[i32; 8]> = RefCell::new(Default::default());
    /// noch nicht begonnene Aussenposten-Auftraege
    static POST: RefCell<[Vec<Post>; 8]> = RefCell::new(Default::default());
    static TEST_POST: RefCell<[bool; 8]> = RefCell::new(Default::default());
    /// befohlene Basen (op2-ki#7 Stufe 4): Zahl der bisherigen Auftraege und die verworfenen (kein Platz frei)
    static JOBS: RefCell<[(i32, Vec<i32>); 8]> = RefCell::new(Default::default());
    /// letzter Tick, an dem Feinde die Kolonie bedrohten (Gegenstoss der Rolle defensiv)
    static THREAT: RefCell<[(i32, i32); 8]> = RefCell::new(Default::default());   // (Tick, Hoechstwert) der letzten Bedrohung
    /// Welle (Tick), fuer die der Gegenstoss schon lief
    static USED: RefCell<[i32; 8]> = RefCell::new(Default::default());
    /// geladener Parametersatz vor Stufe und Rolle
    static BASE: RefCell<[Option<crate::cpp::state::Parameter>; 8]> = RefCell::new(Default::default());
}

fn sp(z: &State) -> usize { (z.player & 7) as usize }

/// Neue Partie im selben Thread: alle Spieler (globale::zuruecksetzen)
pub fn reset_mode() {
    KINDERGARTEN.with(|k| *k.borrow_mut() = Default::default());
    BEHAVIOR.with(|v| *v.borrow_mut() = Default::default());
    ORDER.with(|b| *b.borrow_mut() = Default::default()); BASE.with(|b| *b.borrow_mut() = Default::default());
    JOB.with(|a| *a.borrow_mut() = Default::default()); TEST_SET.with(|g| *g.borrow_mut() = Default::default());
    NEEDED.with(|n| *n.borrow_mut() = Default::default());
    POST.with(|p| *p.borrow_mut() = Default::default()); TEST_POST.with(|g| *g.borrow_mut() = Default::default());
    JOBS.with(|a| *a.borrow_mut() = Default::default());
    THREAT.with(|d| *d.borrow_mut() = Default::default()); USED.with(|g| *g.borrow_mut() = Default::default());
}

/// Neues Spiel: Befehle vergessen
pub fn reset(z: &State) {
    KINDERGARTEN.with(|k| k.borrow_mut()[sp(z)] = None);
    BEHAVIOR.with(|v| v.borrow_mut()[sp(z)] = Behavior::default());
    ORDER.with(|b| b.borrow_mut()[sp(z)] = Orders::default()); BASE.with(|b| b.borrow_mut()[sp(z)] = None);
    JOB.with(|a| a.borrow_mut()[sp(z)] = None); TEST_SET.with(|g| g.borrow_mut()[sp(z)] = false);
    POST.with(|p| p.borrow_mut()[sp(z)].clear()); TEST_POST.with(|g| g.borrow_mut()[sp(z)] = false);
    JOBS.with(|a| a.borrow_mut()[sp(z)] = Default::default());
}

/// Trigger der Mission: Angriff mit dieser Staerke (Faktor auf die verlangte Ueberlegenheit der Stufe) auf die Feindbasis
/// (ort None) oder das Feindgebaeude naechst dem Ort. Die KI baut die Truppe, sammelt sie und schickt sie los.
pub fn set_attack(world: &mut dyn World, z: &mut State, place: Option<(i32, i32)>, strength: f64) {
    let t = world.Tick();
    JOB.with(|a| a.borrow_mut()[sp(z)] = Some(Job { place, strength: strength.max(0.1), since: t }));
    let where_txt = match place { Some((x, y)) => format!("Ziel bei {},{}", x, y), None => "Ziel Feindbasis".to_string() };
    notify(world, z, "modus", mapNone, z.bx, z.by, &format!("Mission: Angriff befohlen ({}, Staerke {:.1}) -- Truppe wird gebaut", where_txt, strength));
}

/// Offener Angriffsauftrag (PAR testAngriff/testStaerke loest im Simulator einmal einen aus)
pub fn job(world: &mut dyn World, z: &mut State) -> Option<Job> {
    let i = sp(z);
    let ta = par(z.player).test_attack;
    if ta > 0.0 && world.Tick() as f64 >= ta && !TEST_SET.with(|g| g.borrow()[i]) {
        TEST_SET.with(|g| g.borrow_mut()[i] = true);
        let st = par(z.player).test_strength;
        set_attack(world, z, None, if st > 0.0 { st } else { 1.0 });
    }
    JOB.with(|a| a.borrow()[i])
}

/// Trigger der Mission: Aussenposten (zweite Basis) an diesem Ort, mit dieser Groesse und optional diesen Baken
pub fn set_outpost(world: &mut dyn World, z: &mut State, x: i32, y: i32, size: i32, beacons: &[(i32, i32)]) {
    set_post(world, z, x, y, size, beacons, Some(super::purposes::PURPOSE_ORE));
}

/// Befohlene Basis (Befehl basis=, op2-ki#7 Stufe 4) bzw. Aussenposten: Auftrag N anlegen (N = Zahl der bisherigen Auftraege
/// + 1, Rueckgabe). Jede befohlene Basis ist eine volle Basis (intern Groesse 4), was sie baut, waehlt sie aus ihrer Lage
/// (op2-ki#21, basiswahl.rs); eine Groesse 1-3 alter Missionen (aussenposten=x,y,groesse) wird gelesen und ignoriert.
/// Der Zweck (None = die KI entscheidet) wird ihr erster Zweck.
pub fn set_post(world: &mut dyn World, z: &mut State, x: i32, y: i32, size: i32, beacons: &[(i32, i32)], purpose: Option<usize>) -> i32 {
    let n = JOBS.with(|a| { let mut a = a.borrow_mut(); a[sp(z)].0 += 1; a[sp(z)].0 });
    POST.with(|p| p.borrow_mut()[sp(z)].push(Post { x, y, size: 4, beacons: beacons.to_vec(), purpose, job: n }));
    let old = if (1..4).contains(&size) { format!(", Groesse {} ignoriert", size) } else { String::new() };
    notify(world, z, "modus", mapCommandCenter, x, y, &format!("Mission: Aussenposten bei {},{} befohlen ({} Baken vorgegeben{})", x, y, beacons.len(), old));
    n
}

/// Zahl der bisherigen Auftraege (status 12)
pub fn post_jobs(z: &State) -> i32 { JOBS.with(|a| a.borrow()[sp(z)].0) }

/// Auftrag N verworfen (kein Platz frei): fuer status 200+N
pub fn post_rejected(z: &State, n: i32) { JOBS.with(|a| a.borrow_mut()[sp(z)].1.push(n)); }

/// Stand des Auftrags N, soweit modus ihn kennt: Some(1) noch nicht begonnen, Some(4) verworfen, None sonst (dann
/// zweitbasis::befohleneBasis)
pub fn post_status(z: &State, n: i32) -> Option<i32> {
    if POST.with(|p| p.borrow()[sp(z)].iter().any(|q| q.job == n)) { return Some(1); }
    if JOBS.with(|a| a.borrow()[sp(z)].1.contains(&n)) { return Some(4); }
    None
}

/// Naechster offener Aussenposten-Auftrag (wird damit entnommen); PAR testPosten loest im Simulator einmal einen aus
pub fn post_take(world: &mut dyn World, z: &mut State) -> Option<Post> {
    let i = sp(z); let pm = par(z.player);
    if pm.test_post > 0.0 && world.Tick() as f64 >= pm.test_post && !TEST_POST.with(|g| g.borrow()[i]) {
        TEST_POST.with(|g| g.borrow_mut()[i] = true);
        let beacons: Vec<(i32, i32)> = if pm.test_beacon_x > 0.0 { vec![(pm.test_beacon_x as i32, pm.test_beacon_y as i32)] } else { Vec::new() };
        set_outpost(world, z, pm.test_post_x as i32, pm.test_post_y as i32, pm.test_post_size as i32, &beacons);
    }
    POST.with(|p| { let mut p = p.borrow_mut(); if p[i].is_empty() { None } else { Some(p[i].remove(0)) } })
}

pub fn job_done(z: &State) { JOB.with(|a| a.borrow_mut()[sp(z)] = None); NEEDED.with(|n| n.borrow_mut()[sp(z)] = 0); }
pub fn set_needed(z: &State, combat_val: i32) { NEEDED.with(|n| n.borrow_mut()[sp(z)] = combat_val); }
/// Kampfwert fuer den offenen Auftrag (0 = keiner)
pub fn needed(z: &State) -> i32 { NEEDED.with(|n| n.borrow()[sp(z)]) }

pub fn mission(z: &State) -> bool {
    ORDER.with(|b| b.borrow()[sp(z)].mission).unwrap_or_else(|| base(z).missions_mode >= 0.5)
}

fn base(z: &State) -> crate::cpp::state::Parameter { BASE.with(|b| b.borrow()[sp(z)]).unwrap_or_else(|| par(z.player)) }

/// Wirksame Stufe: Befehl, sonst Parameter stufe (0-2); im Missionsmodus ohne beides die Schwierigkeit des Spiels;
/// im Mehrspieler-Modus ohne beides schwer (= die bisherige KI)
pub fn stage(world: &mut dyn World, z: &State) -> i32 {
    if let Some(s) = ORDER.with(|b| b.borrow()[sp(z)].stage) { return s.clamp(0, 2); }
    let p = base(z).stage;
    if p >= 0.0 { return (p as i32).clamp(0, 2); }
    if mission(z) { let s = world.Difficulty(z.player); if s >= 0 { return s.clamp(0, 2); } }
    HEAVY
}

pub fn role(z: &State) -> i32 { ORDER.with(|b| b.borrow()[sp(z)].role).unwrap_or(base(z).role as i32) }

/// Je Kampftakt: Bedrohung der Kolonie merken (fuer den Gegenstoss)
pub fn threat_remember(z: &State, t: i32) {
    THREAT.with(|d| {
        let mut d = d.borrow_mut(); let e = &mut d[sp(z)];
        // neue Welle (alte laenger als 6000 Ticks her) oder hoeherer Wert: Hoechstwert und Zeit merken
        if z.enemy_threat > 0 && (t - e.0 > 6000 || z.enemy_threat >= e.1) { *e = (t, z.enemy_threat); }
    });
}

/// Gegenstoss (Rolle defensiv): ein Angriff auf die Kolonie ist abgewehrt (keine Bedrohung mehr) und liegt hoechstens
/// 6000 Ticks zurueck -- dann darf die KI selbst angreifen (mit den normalen Schwellen)
pub fn counterattack(z: &State, t: i32) -> bool {
    // abgewehrt: die Bedrohung ist auf hoechstens ein Viertel ihres Hoechstwerts gefallen (ganz 0 wird sie selten)
    let (d, tip) = THREAT.with(|d| d.borrow()[sp(z)]);
    d > 0 && tip > 0 && z.enemy_threat * 4 <= tip && t - d <= 6000
}

/// Rolle defensiv: Gegenstoss faellig (abgewehrte Welle, fuer die noch keiner lief)?
pub fn counterattack_due(z: &State, t: i32) -> bool {
    crate::cpp::roles::active(z).counterattack() && counterattack(z, t) && USED.with(|g| g.borrow()[sp(z)]) != THREAT.with(|d| d.borrow()[sp(z)].0)
}
pub fn counterattack_used(z: &State) { let w = THREAT.with(|d| d.borrow()[sp(z)].0); USED.with(|g| g.borrow_mut()[sp(z)] = w); }

/// Gilt die Kampffuehrung in diesem Durchgang? Stufe mittel jeder zweite, leicht jeder dritte (langsamere Reaktion).
pub fn combat_cycle(world: &mut dyn World, z: &State, t: i32, scan: i32) -> bool {
    match stage(world, z) { LIGHT => (t / scan) % 3 == 0, MEANS => (t / scan) % 2 == 0, _ => true }
}

/// Darf die KI jetzt selbst einen Angriff beginnen? (Befehl/Parameter eigeneAngriffe, Rolle, Schonfrist der Stufe)
pub fn own_attacks(z: &State, t: i32) -> bool {
    let an = ORDER.with(|b| b.borrow()[sp(z)].attacks).unwrap_or_else(|| {
        let r = role(z);
        base(z).own_attacks >= 0.5 && crate::cpp::roles::after(r).own_attacks(z, t)
    });
    an && (t as f64) >= par(z.player).grace_period
}

pub fn set_mission(world: &mut dyn World, z: &mut State, an: bool) { ORDER.with(|b| b.borrow_mut()[sp(z)].mission = Some(an)); apply(world, z); }
pub fn set_stage(world: &mut dyn World, z: &mut State, s: i32) { ORDER.with(|b| b.borrow_mut()[sp(z)].stage = Some(s)); apply(world, z); }
pub fn set_role(world: &mut dyn World, z: &mut State, r: i32) { ORDER.with(|b| b.borrow_mut()[sp(z)].role = Some(r)); apply(world, z); }
pub fn set_attacks(world: &mut dyn World, z: &mut State, an: bool) {
    ORDER.with(|b| b.borrow_mut()[sp(z)].attacks = Some(an));
    notify(world, z, "modus", mapNone, z.bx, z.by, &format!("Mission: eigene Angriffe {}", if an { "an" } else { "aus" }));
}

/// Befehl der Mission (befehl.rs): eine Stellschraube waehrend des Spiels aendern -- im geladenen Satz (vor Stufe und
/// Rolle), dann neu anwenden. false = Name unbekannt.
pub fn parameter_change(world: &mut dyn World, z: &mut State, name: &str, value: f64) -> bool {
    let i = sp(z);
    let mut q = base(z);
    let ok = match crate::cpp::flow::field(&mut q, name) { Some(f) => { *f = value; true } None => false };
    if ok { BASE.with(|b| b.borrow_mut()[i] = Some(q)); apply(world, z); }
    ok
}

thread_local! {
    /// Befehl der Mission: Kindergarten-Schwellen (aus ueber, wieder an unter -- freie Arbeiter)
    static KINDERGARTEN: RefCell<[Option<(i32, i32)>; 8]> = RefCell::new(Default::default());
}

/// Mission (Codegen-Editor, Nutzer 2026-11-22: "Die Schwelle soll anpassbar sein im Game Editor"): Kindergarten aus, sobald
/// mehr als `aus` Arbeiter frei sind, wieder an unter `an`
pub fn set_kindergarten_thresholds(world: &mut dyn World, z: &mut State, off: i32, an: i32) {
    KINDERGARTEN.with(|k| k.borrow_mut()[sp(z)] = Some((off, an.min(off))));
    notify(world, z, "modus", mapNursery, z.bx, z.by, &format!("Mission: Kindergarten aus ueber {} freien Arbeitern, wieder an unter {}", off, an.min(off)));
}

/// Wirksame Kindergarten-Schwellen: Befehl der Mission, sonst die Parameter kigaAus / kigaAn
pub fn kindergarten_thresholds(z: &State) -> (i32, i32) {
    KINDERGARTEN.with(|k| k.borrow()[sp(z)]).unwrap_or_else(|| { let p = par(z.player); (p.kindergarten_off as i32, p.kindergarten_at as i32) })
}

/// Stufe und Rolle auf den geladenen Parametersatz rechnen (nach parameterLaden und bei jedem Wechsel)
pub fn apply(world: &mut dyn World, z: &mut State) {
    let i = sp(z);
    if BASE.with(|b| b.borrow()[i].is_none()) { let p = par(z.player); BASE.with(|b| b.borrow_mut()[i] = Some(p)); }
    let mut q = base(z);
    let s = stage(world, z);
    let r = role(z);
    // Schwierigkeit: schwer = die bisherige KI. Leichter heisst: mehr Ueberlegenheit verlangt, kleinere Wellen, spaeter der
    // erste Angriff, einfachere Gefechtsfuehrung, weniger Ausbau der Fabriken -- nie Boni.
    match s {
        LIGHT => {
            q.superiority *= 1.6; q.wave = if q.wave >= 1.0 { q.wave.min(8.0) } else { 8.0 };
            q.grace_period = q.grace_period.max(40000.0); q.battle = 0.0; q.factory_ore = 0.0; q.attrit_distance *= 2.0;
        }
        MEANS => {
            q.superiority *= 1.3; q.wave = if q.wave >= 1.0 { q.wave.min(16.0) } else { 16.0 };
            q.grace_period = q.grace_period.max(20000.0); if q.battle >= 1.5 { q.battle = 1.0; } q.attrit_distance *= 1.5;
        }
        _ => {}
    }
    // Rolle (rollen.rs): ihre Werte auf den Satz
    let role = crate::cpp::roles::after(r);
    role.values(&mut q);
    // Missionsmodus (Nutzer 2026-11-22): Minen nur nahe einer Basis (35 Kacheln), eine je Sorte; Mauern an den Zugaengen
    // aus dem Gelaende (Fels zu Fels, mit Tor) statt Stuecken an jedem Turm
    if mission(z) {
        if q.mines_radius == 0.0 { q.mines_radius = 35.0; }
        if q.mines_per_sort == 0.0 { q.mines_per_sort = 1.0; }
        if q.access_wall == 0.0 { q.access_wall = 1.0; }
        if q.guard_before_base == 0.0 { q.guard_before_base = 1.0; }
        if q.guard_patrol == 0.0 { q.guard_patrol = 1.0; }
        // Bezirke statt des dichten Bebauungsplans
        if q.districts == 0.0 { q.districts = 1.0; }
        if q.districts >= 0.5 { q.preplan = 0.0; }
        if q.area_auto == 0.0 { q.area_auto = 1.0; }
        // kernLuft (luftiger Kern) bleibt aus: im Original blieben einzelne seiner Roehrenkacheln dauerhaft unbebaut, dahinter
        // stand jeder Ausbau still (cm03 ab ~195 000; im Simulator nicht nachzustellen). Mit kernLuft=1 einschaltbar.
        if q.tubes_priority == 0.0 { q.tubes_priority = 1.0; }
        if q.tube_at_net == 0.0 { q.tube_at_net = 1.0; }
        if q.kindergarten_brake == 0.0 { q.kindergarten_brake = 1.0; }
        if q.spaceport == 0.0 { q.spaceport = 1.0; }
        if q.spiders == 0.0 { q.spiders = 1.0; }
        if q.rise == 0.0 { q.rise = 1.0; }
        if q.mhd == 0.0 { q.mhd = 1.0; }
        if q.solar == 0.0 { q.solar = 1.0; }
    }
    // Verhaltensmerkmale: hier und nur hier aus Modus und Rolle
    let m = mission(z);
    let v = Behavior { bases_separate: m, post_only_on_order: m, walls_at_accesses: m, tubes_care: m, sites_reuse: m,
                        distant_build_patience: m, army_not_rank: m, colony_expansion: m, order_combat: m, scout: false };
    let mut v = v; role.behavior(&mut v);
    BEHAVIOR.with(|x| x.borrow_mut()[i] = v);
    crate::cpp::globals::PAR_TABLE.with(|p| p.borrow_mut()[i] = q);
    // Mehrspieler ohne Vorgaben: keine Meldung (die Spur bleibt gleich wie vor dem Missionsmodus)
    if !mission(z) && s == HEAVY && r == ROLE_NO && ORDER.with(|b| b.borrow()[i].attacks).is_none() && q.own_attacks >= 0.5 && q.grace_period <= 0.0 { return; }
    let sn = ["leicht", "mittel", "schwer"][s as usize];
    let rn = role.name();
    notify(world, z, "modus", mapNone, z.bx, z.by, &format!("{}: Stufe {}, Rolle {}, eigene Angriffe {}",
          if mission(z) { "Missionsmodus" } else { "Mehrspieler" }, sn, rn, if own_attacks(z, i32::MAX) { "an" } else { "aus" }));
}
