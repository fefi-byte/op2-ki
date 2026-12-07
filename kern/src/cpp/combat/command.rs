//! Kampffuehrung je SCAN_TAKT, aufgeteilt nach Schritten (Rust 2026-11-18; vorher eine Funktion kampfFuehrungInnen mit
//! 560 Zeilen, Verhalten unveraendert -- geprueft mit ki-test/gleich.sh). Reihenfolge der Schritte wie in der C++-KI.
use super::*;
use super::super::*;
use super::{GROUP_MAX, SCAN_CYCLE, VALUE_WT, VALUE_LYNX, EMP_RADIUS, EMP_FLIGHT, EMP_DEPLOYMENT, BUILDING};

/// Warteplatz der Wache (zum Feind hin, mit gelaende hinter dem Pass), Sammelplatz (hinter der Kolonie), Basisrechteck
#[derive(Clone, Copy)]
pub struct Sites { pub wx: i32, pub wy: i32, pub sx: i32, pub sy: i32, pub base: Rect }
/// Sollzahlen: Fahrgestell, Waffe, Wache und Sammelgruppe (Fahrzeuge)
#[derive(Clone, Copy)]
pub struct TargetCount { pub veh: i32, pub weapon: i32, pub guard_target: i32, pub gather_target: i32 }
/// Bestand nach dem Einsammeln: Fahrzeuge in Wache (nw), Sammelgruppe (ns), Angriff (na) und Angriffswert (wa)
#[derive(Clone, Copy)]
pub struct Inventory { pub n_guard: i32, pub n_gather: i32, pub na: i32, pub attack_val: i32 }

/// Ergebnis der Truppenfuehrung fuer die Kampfplanung
pub enum TroopSituation {
    /// Missionen fuehren den Kampf (missionen::fuehren plant)
    Mission,
    /// ein Angriff laeuft (Aufmarsch, Rakete oder Angriff) -- nichts Neues planen
    Running,
    /// frei: die Planung entscheidet ueber einen neuen Angriff
    Free { spots: Sites, target_count: TargetCount, b: Inventory },
}

/// Truppenfuehrung (Rollen-Umbau Schritt 3): Plaetze, Gruppen, Sollzahlen und Beimischung, Reserve, Aussenposten, Streuner,
/// Geleit, Verfolgen, Spinnen, Kontakt und Rueckzug; einen laufenden Angriff fortfuehren.
pub fn troop_command(world: &mut dyn World, z: &mut State, l: &Situation, t: i32) -> TroopSituation {
    let spots = sites_determine(world, z);
    groups_create(world, z, &spots);
    factory_group(world, z, l);
    let mut target_count = target_counts(world, z, l);
    // Missionen (Nutzer 2026-11-18): keine Wache, keine Reserve -- alles, was gebaut wird, kommt an die Front
    let missions = super::super::missions::an(z);
    if missions { target_count.gather_target = (target_count.gather_target + target_count.guard_target).max(4).min(GROUP_MAX); target_count.guard_target = 0; }
    // Befehle der Mission (befehl.rs): Wache und Sammelgruppe nach Liste; im Drehbuch ohne Befehl keine neuen Kampffahrzeuge
    if let Some((wl, sl)) = super::super::order::army(world, z, target_count.veh, target_count.weapon, target_count.guard_target, target_count.gather_target) {
        super::super::order::listen_set(world, z, &wl, &sl);
        target_count.guard_target = wl.iter().map(|e| e.n).sum(); target_count.gather_target = sl.iter().map(|e| e.n).sum();
    } else { admixture_set(world, z, l, &target_count); }
    if missions {
        if z.reserve_target != 0 { let g = z.intervene; world.ClearTargCount(g); z.reserve_target = 0; }
        let _ = stray_take_in(world, z, t, &spots, &target_count);
        return TroopSituation::Mission;
    }
    hint(world, z, "ki::kampfFuehrung/reserve"); reserve_lead(world, z);
    outpost_distribute(world, z, t, &spots);
    hint(world, z, "ki::kampfFuehrung/basen"); bases_distribute(world, z, &spots);
    let mut b = stray_take_in(world, z, t, &spots, &target_count);
    hint(world, z, "ki::kampfFuehrung/geleit"); escort_protection(world, z, t, &spots);
    hint(world, z, "ki::kampfFuehrung/verfolgen"); pursue(world, z);
    hint(world, z, "ki::kampfFuehrung/spinnen"); spiders_deployment(world, z);
    if z.combat_mode >= 2 {
        hint(world, z, "ki::kampfFuehrung/kontakt"); balance_contact(world, z);
        hint(world, z, "ki::kampfFuehrung/rueckzug"); let guard_grp = z.guard; retreat_check(world, z, guard_grp);
    }
    if z.combat_mode == 3 || z.combat_mode == 4 { deployment_and_rocket(world, z, t, &mut b); return TroopSituation::Running; }
    if z.combat_mode == 2 { attack_running(world, z, &spots, &mut b); return TroopSituation::Running; }
    TroopSituation::Free { spots, target_count, b }
}

/// Kampfplanung (Rollen-Umbau Schritt 3): Missionen, oder ob und wohin ein neuer Angriff geht (Auftrag, Basisangriff,
/// Zermuerben).
pub fn combat_planning(world: &mut dyn World, z: &mut State, l: &Situation, t: i32, troop_sit: &mut TroopSituation) {
    match troop_sit {
        TroopSituation::Mission => super::super::missions::lead(world, z, l, t),
        TroopSituation::Running => {}
        TroopSituation::Free { target_count, b, .. } => {
            hint(world, z, "ki::kampfFuehrung/angriff");
            let (enemy_wt_value, enemy_wt_base) = enemy_towers(world, z);
            super::attrition::newer_attack(world, z, l, t, target_count, b, enemy_wt_value, enemy_wt_base);
        }
    }
}

/// Platz fuer eine ganze Wache: mindestens 85 % befahrbar im 11x11-Feld um (x, y). Nutzer 2026-11-22 (Bild): die Wache stand
/// in der schmalen Felsluecke suedlich der Basis, verstopfte sie, die Lastwagen steckten fest, das Erz blieb aus.
fn far_field(world: &mut dyn World, z: &State, x: i32, y: i32) -> bool {
    // nicht auf dem reservierten Raumhafen-Platz warten (Nutzer-Spiel cm03 2026-11-22: die Armee stand dort, der Raumhafen wartete
    // auf den freien Platz, und mit ihm die ganze Bauliste)
    if let Some(r) = super::super::districts::spaceport_reserve(world, z) {
        if x + 5 >= r.x0 && x - 5 < r.x0 + r.w && y + 5 >= r.y0 && y - 5 < r.y0 + r.h { return false; }
    }
    let mut n = 0;
    for yy in (y - 5)..=(y + 5) { for xx in (x - 5)..=(x + 5) {
        if xx < 1 || yy < 1 || xx >= z.width - 1 || yy >= z.height - 1 { continue; }
        let c = cell(world, z, xx, yy); if cell_passable(world, c) { n += 1; }
    } }
    n * 100 >= 121 * 85
}

thread_local! {
    /// PAR wachePatrouille: aktueller Patrouillenpunkt (1-basiert) und Zahl der Punkte je Spieler
    static PATROL: std::cell::RefCell<[Option<(usize, usize)>; 8]> = const { std::cell::RefCell::new([None; 8]) };
}
thread_local! {
    /// Baustelle, die die Sammelgruppe gerade raeumt (op2-ki#39): Platznummer, x0, y0 und Grundflaeche samt Rand je Spieler
    static GATHER_CLEARS: std::cell::RefCell<[Option<(usize, i16, i16, (i32, i32, i32, i32))>; 8]> = const { std::cell::RefCell::new([None; 8]) };
}

/// Grundflaeche, die der Sammelplatz meiden soll (op2-ki#39): die geraeumte Baustelle, solange ihr Auftrag offen ist.
pub(super) fn gather_avoid(z: &State) -> Option<(i32, i32, i32, i32)> {
    let sp = (z.player & 7) as usize;
    let r = GATHER_CLEARS.with(|s| s.borrow()[sp]);
    let (i, x0, y0, rect) = r?;
    let q = z.sites[i];
    if q.x0 == x0 && q.y0 == y0 && (q.state == P_TRIP || q.state == P_BUILDS) { return Some(rect); }
    GATHER_CLEARS.with(|s| s.borrow_mut()[sp] = None);
    None
}

/// Steht die Sammelgruppe auf der Baustelle eines haengenden Auftrags (baustelleBelegt), merken: der Sammelplatz meidet sie,
/// bis der Auftrag steht oder abgebrochen ist (Nutzer/Koordinator op2-ki#38/#39: gezielt freiraeumen statt bei jeder Platzwahl
/// alle offenen Auftraege zu meiden -- das war im Mittel schlechter).
fn gather_clear(world: &mut dyn World, z: &State) {
    if z.gather_at == 0 || gather_avoid(z).is_some() { return; }
    if let Some((i, n, rect)) = build_site_occupied(world, z, z.gather) {
        let q = z.sites[i];
        let open = world.Tick() - q.since;
        GATHER_CLEARS.with(|s| s.borrow_mut()[(z.player & 7) as usize] = Some((i, q.x0, q.y0, rect)));
        notify(world, z, "kampf", q.typ as i32, q.x0 as i32, q.y0 as i32,
              &format!("Sammelgruppe raeumt die Baustelle ({} Fahrzeuge darauf, Auftrag seit {} Ticks offen)", n, open));
    }
}

pub fn reset_command() {
    GATHER_CLEARS.with(|s| *s.borrow_mut() = [None; 8]);
    PATROL.with(|p| *p.borrow_mut() = [None; 8]);
    BASE_GUARD.with(|b| *b.borrow_mut() = [[(0, 0, 0); MAX_BASES]; 8]);
    HELP_NOTIFIED.with(|h| *h.borrow_mut() = [[0; MAX_BASES]; 8]);
    OFF_GATHER.with(|a| *a.borrow_mut() = Default::default());
    REROUTED.with(|u| *u.borrow_mut() = [(0, 0, 0); 8]);
}

thread_local! {
    /// Wachen je Basis (op2-ki#11): FightGroup (0 = keine) und Mitte der Basis, fuer die sie angelegt wurde, je Spieler und Basis
    static BASE_GUARD: std::cell::RefCell<[[(Group, i32, i32); MAX_BASES]; 8]> = const { std::cell::RefCell::new([[(0, 0, 0); MAX_BASES]; 8]) };
}
/// Hilfe bei Angriff (op2-ki#11): umgelenkte Angriffstruppe je Spieler -- (Basis, Fahrzeuge, bis Tick). Die Entscheidung
/// fiel mit der Fahrzeit von der Truppe aus und dem Ertrag des Angriffs als Kosten (angriffUmlenken); basisHilfe rechnet
/// danach von der Wache aus mit anderen Kosten und koennte die Hilfe verwerfen -- dann kehrte die Truppe umsonst um. Bis zum
/// Ablauf (Fahrzeit + Fallzeit) oder bis der Angriff dort vorbei ist, bekommt die Basis mindestens diese Fahrzeuge.
thread_local! { static REROUTED: std::cell::RefCell<[(usize, i32, i32); 8]> = const { std::cell::RefCell::new([(0, 0, 0); 8]) }; }
/// Hilfe bei Angriff (op2-ki#11): Helfer, die aus der Sammelgruppe an eine Basis-Wache gingen (gehen dorthin zurueck)
thread_local! { static OFF_GATHER: std::cell::RefCell<[Vec<Id>; 8]> = std::cell::RefCell::new(Default::default()); }
/// Hilfe bei Angriff (op2-ki#11 Stufe 3): Tick der letzten Meldung je Spieler und Basis
thread_local! { static HELP_NOTIFIED: std::cell::RefCell<[[i32; MAX_BASES]; 8]> = const { std::cell::RefCell::new([[0; MAX_BASES]; 8]) }; }
/// Gruppen der Basis-Wachen des Spielers (fuer die Verteilung in planung::basisWachen)
pub fn base_guard_groups(sp: i32) -> Vec<Group> {
    BASE_GUARD.with(|b| b.borrow()[(sp & 7) as usize].iter().filter(|e| e.0 != 0).map(|e| e.0).collect())
}
/// Nach einem Absturz der Kampffuehrung: Basis-Wachen neu anlegen (wie die anderen Gruppen)
pub fn base_guards_forget(sp: i32) {
    BASE_GUARD.with(|b| b.borrow_mut()[(sp & 7) as usize] = [(0, 0, 0); MAX_BASES]);
    OFF_GATHER.with(|a| a.borrow_mut()[(sp & 7) as usize].clear());
    REROUTED.with(|u| u.borrow_mut()[(sp & 7) as usize] = (0, 0, 0));
}

/// Plaetze von Wache und Sammelgruppe
fn sites_determine(world: &mut dyn World, z: &mut State) -> Sites {
    hint(world, z, "ki::kampfFuehrung/gruppen");
    let (mut eux, mut euy) = (0.0f64, 0.0f64);
    enemy_direction(world, z, z.bx, z.by, &mut eux, &mut euy);
    let (mut wx, mut wy) = ((z.bx as f64 + eux * 8.0 + 0.5) as i32, (z.by as f64 + euy * 8.0 + 0.5) as i32);   // Warteplatz der Wache zum Feind hin
    // Erweiterung Gelaende (Rust): Wache hinter dem Pass
    let mut pass = false;
    if par(z.player).terrain > 0.0 { if let Some((x, y)) = super::expansion::guard_point(world, z) { wx = x; wy = y; pass = true; } }
    let (mut sx, mut sy) = ((z.bx as f64 - eux * 6.0 + 0.5) as i32, (z.by as f64 - euy * 6.0 + 0.5) as i32);   // Sammelplatz hinter der Kolonie
    // PAR wacheVorBasis (Missionsmodus, Nutzer: Armee vor der Basis statt darin): auf offenem Feld lagen Warte- und
    // Sammelplatz in der gewachsenen Basis, 30 Lynx versperrten Dock, Lastwagen und ConVecs (cm03). Beide Plaetze vor den
    // bebauten Umkreis (weiteste Gebaeude bis wacheMax), die Wache zum Feind hin, die Sammelgruppe dahinter.
    if par(z.player).guard_before_base >= 0.5 {
        let far = par(z.player).guard_max as i32;
        let mut r2 = 0;
        for &typ in super::BUILDING.iter() { for u in world.PlayerBuildingEnum(z.player, typ) {
            if !world.IsLive(u) || typ == mapGuardPost { continue; }
            let lo = world.Location(u); let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
            let d2 = distance2(world, x, y, z.bx, z.by); if d2 <= far * far && d2 > r2 { r2 = d2; }
        } }
        let r = (r2 as f64).sqrt();
        if !pass {
            // vor die Bebauung zum Feind hin -- auf freies Feld (in einer Felsluecke verstopfte die Wache den Durchgang)
            let mut found = false;
            for extra in [6.0, 9.0, 4.0, 12.0] {
                let d = (r + extra).max(8.0);
                let (x, y) = ((z.bx as f64 + eux * d + 0.5) as i32, (z.by as f64 + euy * d + 0.5) as i32);
                if far_field(world, z, x, y) { wx = x; wy = y; found = true; break; }
            }
            if !found { let d = (r + 6.0).max(8.0); wx = (z.bx as f64 + eux * d + 0.5) as i32; wy = (z.by as f64 + euy * d + 0.5) as i32; }
        }
        let d = (r + 5.0).max(6.0); sx = (z.bx as f64 - eux * d + 0.5) as i32; sy = (z.by as f64 - euy * d + 0.5) as i32;
        // auch der Sammelplatz auf freies Feld (weiter hinaus oder seitlich versetzt)
        if !far_field(world, z, sx, sy) {
            'such: for extra in [3.0, 6.0, -2.0] { for since in [0.0, 6.0, -6.0] {
                let dd = d + extra;
                let (x, y) = ((z.bx as f64 - eux * dd - euy * since + 0.5) as i32, (z.by as f64 - euy * dd + eux * since + 0.5) as i32);
                if far_field(world, z, x, y) { sx = x; sy = y; break 'such; }
            } }
        }
        let (b, h) = (z.width, z.height);
        // PAR wachePatrouille (Missionsmodus, Nutzer 2026-11-22: "lass sie um die Basis patrouillieren"): ohne Angriff
        // wandert der Warteplatz alle wachePatrouilleTakt Ticks zum naechsten Punkt eines Rings um die Basis (8 Richtungen im
        // Abstand des Warteplatzes, nur befahrbare und auf kurzem Weg erreichbare Punkte, beginnend zum Feind hin). Die Wache
        // bewacht dabei weiter das ganze Wachgebiet; bei einem Angriff bleibt sie am Punkt zum Feind (bzw. hinter dem Pass).
        let pm = par(z.player);
        let t = world.Tick();
        let attack = z.last_attack != 0 && t - z.last_attack < 4000;
        if pm.guard_patrol >= 0.5 && !attack {
            let d = (r + 6.0).max(8.0);
            let limit = (2.5 * d) as i32 + 12;
            let start = libm::atan2(euy, eux);
            // Erzwege (Mine -> naechste Schmelze): dort parkt die Wache nicht, sie versperrte sonst die Lastwagen (cm03: das
            // Erz stand 18 000 Ticks still, zwei Punkte lagen an der Mine)
            let places = |world: &mut dyn World, types: &[i32]| -> Vec<(f64, f64)> { let mut v = Vec::new();
                for &ty in types { for u in world.PlayerBuildingEnum(z.player, ty) { let lo = world.Location(u); v.push((ed_x(world, z, lo) as f64, ed_y(world, z, lo) as f64)); } } v };
            let mines = places(world, &[mapCommonOreMine, mapRareOreMine]);
            let smelters = places(world, &[mapCommonOreSmelter, mapRareOreSmelter]);
            let paths: Vec<((f64, f64), (f64, f64))> = mines.iter().filter_map(|&m| smelters.iter().copied()
                .min_by(|a, c| (wrap_dxf(a.0 - m.0).powi(2) + (a.1 - m.1).powi(2)).total_cmp(&(wrap_dxf(c.0 - m.0).powi(2) + (c.1 - m.1).powi(2)))).map(|s| (m, s))).collect();
            let at_path = |px: f64, py: f64| paths.iter().any(|&((ax, ay), (bx2, by2))| {
                let (dx, dy) = (wrap_dxf(bx2 - ax), by2 - ay); let l2 = (dx * dx + dy * dy).max(1.0);
                let rx = wrap_dxf(px - ax);
                let u = ((rx * dx + (py - ay) * dy) / l2).clamp(0.0, 1.0);
                (rx - u * dx).powi(2) + (py - ay - u * dy).powi(2) < 36.0 });
            let mut points: Vec<(i32, i32)> = Vec::new();
            for k in 0..8 {
                let w = start + k as f64 * std::f64::consts::FRAC_PI_4;
                // nicht erreichbar (Fels, Wasser, hinter einer Wand): etwas naeher oder weiter versuchen
                for dd in [d, d - 3.0, d + 3.0, d - 6.0] {
                    let (px, py) = (((z.bx as f64 + libm::cos(w) * dd + 0.5) as i32).clamp(3, b - 4), ((z.by as f64 + libm::sin(w) * dd + 0.5) as i32).clamp(3, h - 4));
                    let a = super::super::helpers::path_distance(world, z, px, py);
                    if a >= 0 && a <= limit && !at_path(px as f64, py as f64) && far_field(world, z, px, py) { points.push((px, py)); break; }
                }
            }
            if points.len() >= 3 {
                let cycle = pm.guard_patrol_cycle.max(500.0) as i32;
                let i = ((t / cycle) as usize) % points.len();
                wx = points[i].0; wy = points[i].1;
                PATROL.with(|p| p.borrow_mut()[(z.player & 7) as usize] = Some((i + 1, points.len())));
            } else { PATROL.with(|p| p.borrow_mut()[(z.player & 7) as usize] = None); }
        } else { PATROL.with(|p| p.borrow_mut()[(z.player & 7) as usize] = None); }
        wx = wx.clamp(3, b - 4); wy = wy.clamp(3, h - 4); sx = sx.clamp(3, b - 4); sy = sy.clamp(3, h - 4);
    }
    // Wachgebiet (Nutzer 2026-11-19: Tuerme der Basis wurden angegriffen, die Fahrzeuge blieben drin): das Rechteck um alle
    // eigenen Gebaeude bis PAR wacheMax Kacheln von der Mitte -- Tuerme eingeschlossen -- plus PAR wacheRand, mindestens das
    // alte feste Rechteck (+-16 x +-14). Ferne Aussenposten bleiben draussen.
    let (mut x0, mut y0, mut x1, mut y1) = (z.bx - 16, z.by - 14, z.bx + 16, z.by + 14);
    let (rand, far) = (par(z.player).guard_rand as i32, par(z.player).guard_max as i32);
    for &typ in super::BUILDING.iter() {
        for u in world.PlayerBuildingEnum(z.player, typ) {
            if !world.IsLive(u) { continue; }
            let lo = world.Location(u);
            let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
            if distance2(world, x, y, z.bx, z.by) > far * far { continue; }
            x0 = x0.min(x - rand); y0 = y0.min(y - rand); x1 = x1.max(x + rand); y1 = y1.max(y + rand);
        }
    }
    let (x0, y0) = (x0.max(1), y0.max(1));
    let (x1, y1) = (x1.min(z.width - 2), y1.min(z.height - 2));
    z.guard_area = [x0, y0, x1, y1];
    let mut base = Rect::new(engine(world, z, x0, y0), engine(world, z, x1, y1));
    // Befehl der Mission: die Wache bewacht einen vorgegebenen Bereich
    if let Some((bx0, by0, bx1, by1)) = super::super::order::guard_area(z) {
        wx = (bx0 + bx1) / 2; wy = (by0 + by1) / 2;
        z.guard_area = [bx0, by0, bx1, by1];
        base = Rect::new(engine(world, z, bx0, by0), engine(world, z, bx1, by1));
    }
    Sites { wx, wy, sx, sy, base }
}

/// Gruppen anlegen; alle 2000 Ticks Plaetze pruefen und verlegen; Zugangswachen (PAR zugang)
fn groups_create(world: &mut dyn World, z: &mut State, spots: &Sites) {
    let Sites { wx, wy, sx, sy, base } = *spots;
    let sp = z.player;
    if z.guard_at == 0 { z.guard = world.CreateFightGroup(z.player); z.guard_at = 1; home(world, z, wx, wy, base, None); }
    if z.gather_at == 0 { z.gather = world.CreateFightGroup(z.player); z.gather_at = 1; gather_site(world, z, sx, sy, base); }
    // Die Basis waechst: alle 2000 Ticks pruefen, ob die Plaetze noch frei sind, sonst verlegen.
    if world.Tick() % 2000 < CYCLE && z.escort_since == 0 {   // im Geleitschutz nicht heimholen
        let mut hx = wx; let mut hy = wy; freer_waiting_site(world, z, &mut hx, &mut hy, 3, true);
        if hx != site_read(sp, 0) || hy != site_read(sp, 1) {
            match PATROL.with(|p| p.borrow()[(sp & 7) as usize]) {
                Some((i, n)) => home(world, z, wx, wy, base, Some(&format!("Patrouille um die Basis: Punkt {} von {}", i, n))),
                None => home(world, z, wx, wy, base, Some("Warteplatz verlegt (alter Platz belegt)")),
            }
        }
        else if z.guard_area != z.guard_area_alt {
            let g = z.guard_area;
            home(world, z, wx, wy, base, Some(&format!("Wachgebiet {},{} bis {},{} (alle Gebaeude der Basis, Tuerme eingeschlossen)", g[0], g[1], g[2], g[3])));
        }
        z.guard_area_alt = z.guard_area;
        gather_clear(world, z);
        let mut qx = sx; let mut qy = sy; freer_waiting_site_far_without(world, z, &mut qx, &mut qy, 2, false, gather_avoid(z));
        if qx != site_read(sp, 2) || qy != site_read(sp, 3) {
            gather_site(world, z, sx, sy, base);
            notify(world, z, "kampf", mapLynx, qx, qy, &format!("Sammelplatz verlegt nach {},{} (alter Platz belegt)", qx, qy));
        }
        if z.factory_at != 0 {
            let mut fx = z.bx; let mut fy = z.by + 7; freer_waiting_site(world, z, &mut fx, &mut fy, 2, false);
            if fx != site_read(sp, 8) || fy != site_read(sp, 9) {
                site_set(sp, 8, fx); site_set(sp, 9, fy);
                let r = Rect::new(engine(world, z, fx - 3, fy - 1), engine(world, z, fx + 3, fy + 2)); world.SetRect(z.factory, r);
            }
        }
    }
    if z.attack_at == 0 { z.attack = world.CreateFightGroup(z.player); z.attack_at = 1; }
    if z.attack2_at == 0 { z.attack2 = world.CreateFightGroup(z.player); z.attack2_at = 1; }
    if z.reserve_at == 0 { z.intervene = world.CreateFightGroup(z.player); z.reserve_at = 1; z.reserve_place = -2; }
    // Rust (PAR zugang): Wache auf die Zugaenge der Kolonie verteilen, Rueckzug bei Uebermacht
    if par(z.player).access >= 0.5 && par(z.player).terrain > 0.0 && par(z.player).access_groups >= 0.5 { super::expansion::access_guards(world, z, base); }
}

/// Geleitschutz (PAR geleit; Nutzer 2026-11-20: Transporter wurden angegriffen, die Kampfeinheiten blieben in der Basis):
/// Feinde an Lastwagen, Bergbau- und Bau-Fahrzeugen oder Minen ausserhalb des Wachgebiets (bis PAR geleitMax Kacheln von der
/// Basis) -- die Wache faehrt hin, wenn sie PAR geleitUeber-mal staerker ist, und kehrt 300 Ticks nach dem letzten Feind
/// dort heim, sofort, wenn die Basis selbst angegriffen wird oder der Feind zu stark wird.
fn escort_protection(world: &mut dyn World, z: &mut State, t: i32, spots: &Sites) {
    if par(z.player).escort < 0.5 || z.guard_at == 0 { return; }
    let (r, far, over) = (par(z.player).escort_radius as i32, par(z.player).escort_max as i32, par(z.player).escort_over);
    let g = z.guard_area;
    let outside = |x: i32, y: i32| x < g[0] || x > g[2] || y < g[1] || y > g[3];
    let mut points: Vec<(i32, i32)> = Vec::new();
    for u in world.PlayerVehicleEnum(z.player) {
        if !world.IsLive(u) { continue; }
        let typ = world.GetType(u);
        if typ != mapCargoTruck && typ != mapRoboMiner && typ != mapConVec && typ != mapRoboSurveyor { continue; }
        let lo = world.Location(u); points.push((ed_x(world, z, lo), ed_y(world, z, lo)));
    }
    for &typ in [mapCommonOreMine, mapRareOreMine].iter() {
        for u in world.PlayerBuildingEnum(z.player, typ) {
            if !world.IsLive(u) { continue; }
            let lo = world.Location(u); points.push((ed_x(world, z, lo), ed_y(world, z, lo)));
        }
    }
    let mut best: Option<(i32, i32, i32)> = None;
    for &(x, y) in points.iter() {
        if !outside(x, y) || distance2(world, x, y, z.bx, z.by) > far * far { continue; }
        let d = enemy_strength_at(world, z, x, y, r);
        if d > 0 && best.map_or(true, |b| d > b.2) { best = Some((x, y, d)); }
    }
    let base_enemy = enemy_strength_at(world, z, z.bx, z.by, 16);
    let mut n_guard = 0; let guard_val = groups_value(world, z.guard, &mut n_guard);
    match best {
        Some((x, y, d)) if base_enemy == 0 && n_guard > 0 && guard_val as f64 >= d as f64 * over => {
            if z.escort_since == 0 || distance2(world, x, y, z.escort_x, z.escort_y) > 36 {
                let wait = Rect::new(engine(world, z, x - 2, y - 2), engine(world, z, x + 2, y + 2));
                let protection = Rect::new(engine(world, z, x - r, y - r), engine(world, z, x + r, y + r));
                guards(world, z.guard, wait, &[protection], 1);
                let target_loc = engine(world, z, x, y);
                for v in world.GroupEnumerator(z.guard) { if world.IsLive(v) && world.IsVehicle(v) { world.DoMove(v, target_loc); } }
                notify(world, z, "kampf", mapLynx, x, y, &format!("Geleitschutz: Wache ({} Fahrzeuge, Wert {}) zu Feinden (Wert {}) bei {},{}", n_guard, guard_val, d, x, y));
                z.escort_x = x; z.escort_y = y; z.escort_since = t;
            }
            z.escort_rest = t;
        }
        _ => {
            if let Some((x, y, d)) = best {
                if z.escort_since == 0 && world.Tick() % 1000 < CYCLE {
                    notify(world, z, "kampf", mapLynx, x, y, &format!("Kein Geleitschutz: Feinde (Wert {}) bei {},{} -- Wache {} Fahrzeuge, Wert {}{}", d, x, y, n_guard, guard_val, if base_enemy > 0 { ", Basis angegriffen" } else { "" }));
                }
            }
            if z.escort_since == 0 { return; }
            let why = if base_enemy > 0 { "Basis wird angegriffen" } else if best.is_some() { "Feind zu stark" } else if t - z.escort_rest >= 300 { "kein Feind mehr" } else { return };
            home(world, z, spots.wx, spots.wy, spots.base, Some(&format!("Geleitschutz beendet ({})", why)));
            z.escort_since = 0;
        }
    }
}

/// Fabrikgruppe mit der ersten fertigen Fahrzeugfabrik, weitere Fabriken dazu
fn factory_group(world: &mut dyn World, z: &mut State, l: &Situation) {
    let sp = z.player;
    // Fabrikgruppe mit der (fertigen, ruhigen) Fahrzeugfabrik
    if l.vf != 0 && (z.factory_at == 0 || z.factory_vf != l.vf) && ready(world, l.vf) {
        hint(world, z, "ki::kampfFuehrung/fabrikgruppe");
        z.factory = world.CreateBuildingGroup(z.player);
        let mut fx = z.bx; let mut fy = z.by + 7; freer_waiting_site(world, z, &mut fx, &mut fy, 2, false);   // frei von Gebaeuden und Erzwegen
        site_set(sp, 8, fx); site_set(sp, 9, fy);
        let r = Rect::new(engine(world, z, fx - 3, fy - 1), engine(world, z, fx + 3, fy + 2));
        world.SetRect(z.factory, r);
        world.TakeUnit(z.factory, l.vf);
        world.RecordVehReinforceGroup(z.factory, z.guard, 3000);
        world.RecordVehReinforceGroup(z.factory, z.gather, 1000);
        world.RecordVehReinforceGroup(z.factory, z.intervene, 500);
        z.factory_at = 1; z.factory_vf = l.vf;
        for i in 0..MAX_VF { z.factory_inside[i] = 0; }
        z.factory_inside[0] = l.vf;
        let vl = world.Location(l.vf); let (ex, ey) = (ed_x(world, z, vl), ed_y(world, z, vl));
        notify(world, z, "kampf", mapVehicleFactory, ex, ey,
              "Fabrikgruppe angelegt: die Fahrzeugfabrik verstaerkt Wache (Prioritaet 3000) und Sammelgruppe (1000)");
    }
    // Weitere Fahrzeugfabriken (fertig, ruhig) in dieselbe Fabrikgruppe
    if z.factory_at != 0 {
        for j in 1..l.vf_count.max(0) as usize {
            let v: Id = l.vfs[j];
            if !ready(world, v) { continue; }
            let mut free: i32 = -1; let mut inside = false;
            for i in 0..MAX_VF {
                if z.factory_inside[i] == v { inside = true; }
                let old: Id = z.factory_inside[i];
                if free < 0 && (z.factory_inside[i] == 0 || !world.IsLive(old) || world.GetType(old) != mapVehicleFactory) { free = i as i32; }
            }
            if inside || free < 0 { continue; }
            hint(world, z, "ki::kampfFuehrung/fabrik-dazu");
            world.TakeUnit(z.factory, v);
            z.factory_inside[free as usize] = v;
            let vl = world.Location(v); let (ex, ey) = (ed_x(world, z, vl), ed_y(world, z, vl));
            notify(world, z, "kampf", mapVehicleFactory, ex, ey, &format!("Weitere Fahrzeugfabrik in die Fabrikgruppe ({} Fabriken)", l.vf_count));
        }
    }
}

/// Sollzahlen von Wache und Sammelgruppe aus Kampfwert-Bedarf, Erzvorrat und Zufluss; Reservegruppe
fn target_counts(world: &mut dyn World, z: &mut State, l: &Situation) -> TargetCount {
    // Sollzahlen: Wache deckt den fehlenden Kampfwert (ohne Tuerme) plus die Aussenposten, Sammelgruppe die Angriffstruppe
    hint(world, z, "ki::kampfFuehrung/soll");
    let veh = chassis_choice(world, z, l.rare);
    let mut guard_target = 0; let mut gather_target = 0; let mut weapon = mapNone;
    if veh != 0 {
        let fi_sel = world.GetRareOreCost(veh, z.player);
        weapon = weapon_choice(world, z, veh, l.rare - fi_sel);
        let value = if sdk_value_t(world, veh, weapon) > 0 { sdk_value_t(world, veh, weapon) } else { VALUE_LYNX };
        let tower = z.own_wt_value + (planned(world, z, mapGuardPost) + l.kits_in_game[mapGuardPost as usize] + l.in_build[mapGuardPost as usize]) * VALUE_WT;
        let missing = z.target_count_army - tower;
        guard_target = if missing > 0 { (missing + value - 1) / value } else { 0 };
        for i in 0..6 { guard_target += outer_vehicles(world, z, i); }
        guard_target += base_guards(world, z).iter().sum::<i32>();   // Wachen je Basis (op2-ki#11)
        let attack_target_count = mobile_target_count(world, z, true) - mobile_target_count(world, z, false);
        gather_target = if attack_target_count > 0 { (attack_target_count + value - 1) / value } else { 0 };
        // Rust (kampfModell): wehrloser Feind (keine Armee, keine Tuerme) -- daheim droht nichts, also kommt alles in die
        // Angriffstruppe. Sonst blieb sie bei 1 Lynx, alles Weitere ging in die Reserve, und der Angriff (braucht 2) kam nie.
        let holds = super::super::mode::behavior_of(z).order_combat && !super::super::mode::own_attacks(z, world.Tick());
        if par(z.player).defenseless >= 0.5 && z.enemy_bld > 0 && z.enemy_army == 0 && z.enemy_wt == 0 && !holds { gather_target = gather_target.max(GROUP_MAX); }
        // Keine feste Obergrenze: vorhandene Fahrzeuge plus was Vorrat und Zufluss in der Reaktionszeit hergeben.
        let guard_without = guard_target; let gather_without = gather_target;
        let ore_cost = world.GetOreCost(veh, z.player) + world.GetOreCost(weapon, z.player);
        let cost = if ore_cost > 0 { ore_cost } else { 1 };
        let bal = balance(world, z, l);
        let mut inflow = ore_routes(world, z) as f64 * bal.route_ore as f64 * 1000.0 / par(z.player).horizon;
        if z.inflow_ore > inflow { inflow = z.inflow_ore; }
        let new = ((l.ore as f64 + inflow * par(z.player).reaction / 1000.0) / cost as f64) as i32;
        let mut n_guard = 0; let mut n_gather = 0;
        groups_value(world, z.guard, &mut n_guard); groups_value(world, z.gather, &mut n_gather);
        if guard_target > n_guard + new { guard_target = n_guard + new; }
        let rest = new - if guard_target > n_guard { guard_target - n_guard } else { 0 };
        if gather_target > n_gather + if rest > 0 { rest } else { 0 } { gather_target = n_gather + if rest > 0 { rest } else { 0 }; }
        // Die Erz-Grenze bremst nur das Erhoehen: ein schon gesetztes Ziel faellt nicht.
        if guard_target < z.guard_target && guard_without >= z.guard_target { guard_target = z.guard_target; }
        if gather_target < z.gather_target && gather_without >= z.gather_target { gather_target = z.gather_target; }
        // Seltenerz-Schmelze geht vor neuen Kampffahrzeugen, solange keine akute Bedrohung besteht.
        // Missionsmodus: Vorrang des befohlenen Aussenpostens -- neue Kampffahrzeuge warten, solange die Bedrohung unter 50 liegt
        let tubes = par(z.player).tubes_priority > 0.0 && (0..z.count_tubes.max(0) as usize).any(|i| z.tubes[i].state == 1);
        let post = z.threat < 50 && (super::super::second_base::post_waits(world, z, l).is_some() || tubes);
        let save = ((l.rare_saves || l.ore_saves) && (z.threat as f64) < par(z.player).save_threat) || post;   // PAR sparBedrohung (50)
        if save { if guard_target > n_guard { guard_target = n_guard; } if gather_target > n_gather { gather_target = n_gather; } }
        // Fabrik laeuft durch (Nutzer 2026-11-20: Fahrzeuge ununterbrochen, vor allem am Anfang): liegt die mobile Armee
        // unter ihrem Soll (Tuerme zaehlen nicht), bekommt die Fabrikgruppe immer mindestens ein Fahrzeug Bedarf -- auch
        // beim Sparen und an der Erz-Grenze. Sonst legte die KI die Fabrik still und bekam die Arbeiter nicht zurueck.
        // Ausnahme (2026-11-20): spart die KI fuer eine lohnende Schmelze, wartet die Fabrik -- ausser im Fenster der fruehen
        // Wehr. Sonst kam die zweite Schmelze nie (Erz ging restlos in Fahrzeuge) und mit ihr nicht das Medical Center.
        let tk = world.Tick();
        let fw_window = z.fw_attack > 0 && tk >= z.fw_attack - par(z.player).fw_lead_time as i32 && tk <= z.fw_attack + par(z.player).fw_after as i32;
        // Missionsmodus ohne eigene Angriffe (Rolle defensiv): die Sammelgruppe zieht nie los -- nicht ueber ihr Soll wachsen
        // lassen, kein "wehrloser Feind"-Aufschlag auf 32 und keine Reserve (Mission cm03: 60 Lynx, das Erz fehlte der zweiten
        // Basis; ihre Groesse richtet sich nach der Feindarmee)
        if guard_target <= n_guard && gather_target <= n_gather && z.own_mobile < mobile_target_count(world, z, true) && (!save || fw_window) && !holds { gather_target = n_gather + 1; }
        // Reserve: erst wenn Wache und Sammelgruppe stehen, und nur so viel, wie Vorrat und Zufluss hergeben
        {
            let mut nr = 0; groups_value(world, z.intervene, &mut nr);
            // ohne eigene Angriffe (Missionsmodus) haelt die Reserve, was sie hat, und bestellt nichts nach (Aufstieg)
            let mut rz = if holds { 0 } else { nr };
            if !save && !holds && n_guard >= guard_target && n_gather >= gather_target { rz = nr + new; if rz > GROUP_MAX { rz = GROUP_MAX; } }
            if rz != z.reserve_target { world.ClearTargCount(z.intervene); if rz > 0 { world.SetTargCount(z.intervene, veh, weapon, rz); } z.reserve_target = rz; }
        }
        // Missionsmodus: ein Angriffsauftrag der Mission baut die Truppe, die er braucht (auch beim Sparen)
        let needed = super::super::mode::needed(z);
        if needed > 0 { let n = (needed + value - 1) / value; if gather_target < n { gather_target = n; } }
        // Eine Gruppe fasst 32, die Fabrik haelt dort an.
        { if guard_target > GROUP_MAX { guard_target = GROUP_MAX; } if gather_target > GROUP_MAX { gather_target = GROUP_MAX; } }
    }
    TargetCount { veh, weapon, guard_target, gather_target }
}

/// EMP- und Stickyfoam-Beimischung der Angriffstruppe; Sollzahlen an die Gruppen geben, wenn sich etwas aendert
fn admixture_set(world: &mut dyn World, z: &mut State, l: &Situation, target_count: &TargetCount) {
    let TargetCount { veh, weapon, guard_target, gather_target } = *target_count;
    // EMP-Beimischung: 25 % der Angriffstruppe, wenn die gemessene Verstaerkung den Aufpreis uebersteigt.
    let mut emp_n = 0;
    let mut emp_veh = veh;
    // Rust (kampfModell): EMP-Anteil q und EMP-Traeger nach Staerke je Erz (Seltenerz doppelt) der ganzen Angriffstruppe:
    // ((1-q) g x (1 + a q) + q g_EMP) / ((1-q) Kosten + q Kosten_EMP), q in 0 .. 50 % (Arena 8: a je Hauptwaffe).
    if veh != 0 && gather_target >= 2 && weapon != mapEMP && unit_researched(world, z, mapEMP) {
        let s = z.player;
        let cost = |world: &mut dyn World, f: i32, w: i32| (world.GetOreCost(f, s) + world.GetOreCost(w, s) + 2 * (world.GetRareOreCost(f, s) + world.GetRareOreCost(w, s))).max(1) as f64;
        let equiv_main = equivalent(world, s, veh, weapon, 1.0); let cost_main = cost(world, veh, weapon);
        let a = emp_reinforcement(weapon);
        let mut best = equiv_main / cost_main; let mut best_q = 0.0;
        for ec in [mapLynx, veh] {
            if !unit_researched(world, z, ec) || world.GetRareOreCost(ec, s) + world.GetRareOreCost(mapEMP, s) > l.rare { continue; }
            let equiv_emp = equivalent(world, s, ec, mapEMP, 1.0); let cost_emp = cost(world, ec, mapEMP);
            for i in 1..=5 {
                let q = i as f64 / 10.0;
                let v = ((1.0 - q) * equiv_main * (1.0 + a * q) + q * equiv_emp) / ((1.0 - q) * cost_main + q * cost_emp);
                if v > best { best = v; best_q = q; emp_veh = ec; }
            }
        }
        emp_n = (best_q * gather_target as f64 + 0.5) as i32;
        if emp_n == 0 { emp_veh = veh; }
    }
    // Rust: Stickyfoam-Anteil der Angriffstruppe (Stellschraube schaumAnteil, Plymouth, Lynx-Traeger)
    let mut foam_n = 0;
    if par(z.player).foam_share > 0.0 && veh != 0 && gather_target >= 3 && !world.IsEden(z.player)
        && unit_researched(world, z, mapStickyfoam) && unit_researched(world, z, mapLynx) {
        foam_n = ((par(z.player).foam_share * gather_target as f64 + 0.5) as i32).min(gather_target - emp_n - 1).max(0);
    }
    if foam_n != z.target_foam { z.guard_target = -1; }   // erzwingt das Neusetzen
    if z.econ_priority != 0 {
        // fabrikWirtschaft: die Fabrik baut gleich ein Wirtschaftsfahrzeug -- keine Kampf-Auftraege; -2 erzwingt das Neusetzen danach
        if z.guard_target != -2 { world.ClearTargCount(z.guard); world.ClearTargCount(z.gather); z.guard_target = -2; }
    } else if veh != z.target_veh || weapon != z.target_weapon || guard_target != z.guard_target || gather_target != z.gather_target || emp_n != z.target_emp || (emp_n > 0 && emp_veh != z.target_emp_veh) {
        world.ClearTargCount(z.guard); world.ClearTargCount(z.gather);
        if veh != 0 && guard_target > 0 { world.SetTargCount(z.guard, veh, weapon, guard_target); }
        if veh != 0 && gather_target > 0 { world.SetTargCount(z.gather, veh, weapon, gather_target - emp_n - foam_n); }
        if veh != 0 && (foam_n > 0 || z.target_foam > 0) { world.SetTargCount(z.gather, mapLynx, mapStickyfoam, foam_n); }
        if foam_n != z.target_foam { notify(world, z, "kampf", mapLynx, z.bx, z.by, &format!("Stickyfoam-Beimischung: {} von {} Fahrzeugen der Angriffstruppe", foam_n, gather_target)); }
        z.target_foam = foam_n;
        if veh != 0 && (emp_n > 0 || z.target_emp > 0) { world.SetTargCount(z.gather, emp_veh, mapEMP, emp_n); }
        if emp_n != z.target_emp || (emp_n > 0 && emp_veh != z.target_emp_veh) {
            let ne = name(world, emp_veh);
            notify(world, z, "kampf", veh, z.bx, z.by, &format!("EMP-Beimischung: {} von {} Fahrzeugen der Angriffstruppe ({})", emp_n, gather_target, ne));
        }
        z.target_emp = emp_n; z.target_emp_veh = emp_veh;
        let (veh_name, nwf) = (name(world, veh), name(world, weapon));
        let ms = mobile_target_count(world, z, true) - mobile_target_count(world, z, false);
        notify(world, z, "kampf", if veh != 0 { veh } else { mapLynx }, z.bx, z.by,
              &format!("Sollzahlen: Wache {}, Sammelgruppe {} {} mit {} (Soll {}, Tuerme {}, Angriffstruppe {})",
                       guard_target, gather_target, veh_name, nwf, z.target_count_army, z.own_wt_value, ms));
        z.target_veh = veh; z.target_weapon = weapon; z.guard_target = guard_target; z.gather_target = gather_target;
    }
}

/// Aussenposten: Fahrzeuge aus der Wache abziehen bzw. zurueckgeben
fn outpost_distribute(world: &mut dyn World, z: &mut State, t: i32, spots: &Sites) {
    let Sites { wx, wy, base, .. } = *spots;
    // 1. Aussenposten: Fahrzeuge aus der Wache abziehen bzw. zurueckgeben (nur lebende)
    hint(world, z, "ki::kampfFuehrung/aussenposten");
    for i in 0..6usize {
        let target_count = outer_vehicles(world, z, i as i32);
        if z.outer_at[i] == 0 && target_count == 0 { continue; }
        if z.outer_at[i] == 0 { z.outer_group[i] = world.CreateFightGroup(z.player); z.outer_at[i] = 1; }
        let mut n = 0; let mut n_guard = 0;
        groups_value(world, z.outer_group[i], &mut n);
        groups_value(world, z.guard, &mut n_guard);
        let mut changed = false;
        while n > target_count {
            let mut v: Id = 0; let mut present = false;
            for u in world.GroupEnumerator(z.outer_group[i]) { v = u; if world.IsLive(u) && fighters(world, u) { present = true; break; } }
            if !present { break; }
            if world.TotalUnitCount(z.guard) >= GROUP_MAX { break; }
            world.RemoveUnit(z.outer_group[i], v); world.TakeUnit(z.guard, v); n -= 1; changed = true;
        }
        while n < target_count && n_guard > 1 {
            let mut v: Id = 0; let mut present = false;
            for u in world.GroupEnumerator(z.guard) { v = u; if world.IsLive(u) && fighters(world, u) { present = true; break; } }
            if !present { break; }
            if world.TotalUnitCount(z.outer_group[i]) >= GROUP_MAX { break; }
            world.RemoveUnit(z.guard, v); world.TakeUnit(z.outer_group[i], v); n += 1; n_guard -= 1; changed = true;
        }
        if changed {
            let r = Rect::new(engine(world, z, z.outer_x[i] - 2, z.outer_y[i] - 2), engine(world, z, z.outer_x[i] + 2, z.outer_y[i] + 2));
            let g = Rect::new(engine(world, z, z.outer_x[i] - 7, z.outer_y[i] - 7), engine(world, z, z.outer_x[i] + 7, z.outer_y[i] + 7));
            guards(world, z.outer_group[i], r, &[g], 1);
            home(world, z, wx, wy, base, None);
            let reason = if z.outer_attack[i] != 0 && t - z.outer_attack[i] < 10000 { "wurde angegriffen" } else if target_count != 0 { "naeher am Feind als die Basis" } else { "keine Gefahr mehr" };
            notify(world, z, "kampf", mapLynx, z.outer_x[i], z.outer_y[i],
                  &format!("Aussenposten bei {},{}: {} Fahrzeug(e) ({})", z.outer_x[i], z.outer_y[i], n, reason));
        }
        if z.outer_id[i] == 0 && n == 0 { z.outer_at[i] = 0; }
    }
}

/// Wachen je Basis (op2-ki#11): Fahrzeuge aus der Wache an die Basen nach planung::basisWachen (Schwachstellen-Rechnung) bzw.
/// zurueck. Die Basis-Wache wartet vor der Basis zum Feind hin (keine Heimwache in der Basis) und bewacht ihr Gebiet
/// (Umkreis BASIS_WACHE_UMKREIS); eine aufgegebene oder neu belegte Basis gibt ihre Fahrzeuge an die Wache zurueck.
fn bases_distribute(world: &mut dyn World, z: &mut State, spots: &Sites) {
    let sp = z.player; let si = (sp & 7) as usize;
    // Missionsmodus (Plan 01.12.): ein Wachbereich im Befehl der Mission geht vor -- die Wache steht dort (plaetzeBestimmen),
    // keine Verteilung an die Basen; vorhandene Basis-Wachen kehren in die Wache zurueck
    let ordered = super::super::order::guard_area(z).is_some();
    let mut target_count = if ordered { [0i32; MAX_BASES] } else { base_guards(world, z) };
    // Hilfe bei Angriff nach Nutzen (op2-ki#11 Stufe 3): die angegriffene Basis bekommt mehr, wenn es sich lohnt; helfen
    // duerfen Wache und Sammelgruppe (diese nur, solange kein Angriff laeuft und keiner befohlen ist)
    let gather_free = z.combat_mode <= 1 && !super::super::order::attack_ordered(z);
    let gather: Vec<Id> = if gather_free { world.GroupEnumerator(z.gather) } else { Vec::new() };
    let (mut help, help_why) = if ordered { ([0i32; MAX_BASES], vec![String::new(); MAX_BASES]) } else { base_help(world, z, spots.wx, spots.wy, &gather) };
    // umgelenkte Angriffstruppe (abbruchGrund): die Basis behaelt ihre Helfer bis zum Ablauf, solange sie angegriffen wird
    let (uk, un, ubis) = REROUTED.with(|u| u.borrow()[si]);
    if un > 0 {
        let past = ordered || world.Tick() > ubis || !base_guardable(z, uk) || help_why[uk].is_empty();
        if past { REROUTED.with(|u| u.borrow_mut()[si] = (0, 0, 0)); }
        else {
            let mut n_guard = 0; groups_value(world, z.guard, &mut n_guard);
            let (g, _, _) = BASE_GUARD.with(|b| b.borrow()[si][uk]);
            let mut ng = 0; if g != 0 { groups_value(world, g, &mut ng); }
            help[uk] = help[uk].max(un.min(ng + n_guard - 1).max(0));
        }
    }
    for k in 1..MAX_BASES {
        target_count[k] = target_count[k].max(help[k]);
        // Entscheidung in die Spur, je Basis hoechstens alle 2000 Ticks
        if !help_why[k].is_empty() {
            let t = world.Tick();
            let should_notify = HELP_NOTIFIED.with(|h| { let mut h = h.borrow_mut(); let e = &mut h[(sp & 7) as usize][k]; if *e == 0 || t - *e >= 2000 { *e = t.max(1); true } else { false } });
            if should_notify { let (bx, by) = (z.bases[k].bx, z.bases[k].by); notify(world, z, "kampf", mapLynx, bx, by, &help_why[k]); }
        }
    }
    for k in 1..MAX_BASES {
        let (mut g, gx, gy) = BASE_GUARD.with(|b| b.borrow()[si][k]);
        let present = base_guardable(z, k);
        let (bx, by) = if present { (z.bases[k].bx, z.bases[k].by) } else { (gx, gy) };
        let sk = if present && g != 0 && (gx, gy) != (bx, by) { 0 } else if present { target_count[k] } else { 0 };   // andere Basis im Eintrag
        if g == 0 && sk == 0 { continue; }
        if g == 0 { g = world.CreateFightGroup(sp); BASE_GUARD.with(|b| b.borrow_mut()[si][k] = (g, bx, by)); }
        let mut n = 0; let mut n_guard = 0;
        groups_value(world, g, &mut n); groups_value(world, z.guard, &mut n_guard);
        // Daempfung: um ein einzelnes Fahrzeug nicht hin- und herfahren (die Verteilung schwankt mit Armeegroesse und
        // Mittelwert der Fahrzeuge um eins; gesehen ml4_05 Seed 1: 1-2-1-2 alle 400 Ticks) -- verkleinert wird erst ab zwei
        // weniger oder ganz
        let sk = if sk > 0 && sk == n - 1 { n } else { sk };
        let mut changed = false;
        while n > sk {
            let Some(v) = world.GroupEnumerator(g).into_iter().find(|&u| world.IsLive(u) && fighters(world, u)) else { break };
            // Helfer aus der Sammelgruppe gehen dorthin zurueck (solange sie frei ist), die uebrigen in die Wache
            let off_gather = OFF_GATHER.with(|a| a.borrow()[si].contains(&v));
            let back = if off_gather && gather_free && world.TotalUnitCount(z.gather) < GROUP_MAX { z.gather } else { z.guard };
            if world.TotalUnitCount(back) >= GROUP_MAX { break; }
            world.RemoveUnit(g, v); world.TakeUnit(back, v); n -= 1; changed = true;
            if off_gather { OFF_GATHER.with(|a| a.borrow_mut()[si].retain(|&x| x != v)); }
        }
        while n < sk && n_guard > 1 {
            let Some(v) = world.GroupEnumerator(z.guard).into_iter().find(|&u| world.IsLive(u) && fighters(world, u)) else { break };
            if world.TotalUnitCount(g) >= GROUP_MAX { break; }
            world.RemoveUnit(z.guard, v); world.TakeUnit(g, v); n += 1; n_guard -= 1; changed = true;
        }
        // Wache reicht nicht fuer die Hilfe: der Rest aus der Sammelgruppe (basisHilfe hat sie mitgezaehlt)
        while n < sk && n < help[k] && gather_free {
            let Some(v) = world.GroupEnumerator(z.gather).into_iter().find(|&u| world.IsLive(u) && fighters(world, u)) else { break };
            if world.TotalUnitCount(g) >= GROUP_MAX { break; }
            world.RemoveUnit(z.gather, v); world.TakeUnit(g, v); n += 1; changed = true;
            OFF_GATHER.with(|a| a.borrow_mut()[si].push(v));
        }
        if changed {
            // Warteplatz vor der Basis zum Feind hin, auf freiem Feld; bewacht wird das Gebiet der Basis
            let (mut ux, mut uy) = (0.0f64, 0.0f64);
            enemy_direction(world, z, bx, by, &mut ux, &mut uy);
            let (mut wx, mut wy) = ((bx as f64 + ux * 8.0 + 0.5) as i32, (by as f64 + uy * 8.0 + 0.5) as i32);
            for d in [8.0, 6.0, 11.0, 4.0] {
                let (x, y) = ((bx as f64 + ux * d + 0.5) as i32, (by as f64 + uy * d + 0.5) as i32);
                if far_field(world, z, x, y) { wx = x; wy = y; break; }
            }
            let (b, h) = (z.width, z.height);
            wx = wx.clamp(3, b - 4); wy = wy.clamp(3, h - 4);
            let r = BASE_GUARD_RADIUS;
            let wait = Rect::new(engine(world, z, wx - 2, wy - 2), engine(world, z, wx + 2, wy + 2));
            let area = Rect::new(engine(world, z, (bx - r).max(1), (by - r).max(1)), engine(world, z, (bx + r).min(b - 2), (by + r).min(h - 2)));
            guards(world, g, wait, &[area], 1);
            home(world, z, spots.wx, spots.wy, spots.base, None);
            let reason = if help[k] > 0 && help[k] >= sk { help_why[k].clone() } else if sk > 0 { "schwaecher als die Startbasis".to_string() } else { "keine Gefahr mehr".to_string() };
            notify(world, z, "kampf", mapLynx, bx, by, &format!("Wache der Basis {} bei {},{}: {} Fahrzeug(e) (Warteplatz {},{}, {})", k, bx, by, n, wx, wy, reason));
        }
        if n == 0 && sk == 0 { BASE_GUARD.with(|b| b.borrow_mut()[si][k] = (0, 0, 0)); }
    }
}

/// Kampffahrzeuge ohne Gruppe zur Wache; Bestand der Gruppen zaehlen
fn stray_take_in(world: &mut dyn World, z: &mut State, t: i32, spots: &Sites, target_count: &TargetCount) -> Inventory {
    let Sites { wx, wy, base, .. } = *spots;
    let TargetCount { veh, guard_target, gather_target, .. } = *target_count;
    // 2. Kampffahrzeuge ohne Gruppe (z.B. nach Neuanlage) zur Wache -- nur fertige, ruhige
    hint(world, z, "ki::kampfFuehrung/streuner");
    let mut new = 0; let mut all = 0;
    for u in world.PlayerVehicleEnum(z.player) {
        if !world.IsLive(u) || !fighters(world, u) { continue; }
        all += 1;
        if u == z.gar_on || u == z.gar_out { continue; }   // gehoert gerade der Garage
        if super::super::second_base::not_start(&*world, z, u) { continue; }   // Wache der zweiten Basis
        if in_group_g(world, z.guard, u) || in_group_g(world, z.gather, u) || in_group_g(world, z.attack, u) || in_group_g(world, z.attack2, u) || in_group_g(world, z.intervene, u) { continue; }
        let mut outer = base_guard_groups(z.player).into_iter().any(|g| in_group_g(world, g, u));
        for i in 0..6 { if outer { break; } if z.outer_at[i] != 0 && in_group_g(world, z.outer_group[i], u) { outer = true; } }
        if outer || world.GetCurAction(u) != moDone || world.IsBusy(u) { continue; }
        let mut on_building = false;
        for o in world.LocationEnumerator(world.Location(u)) { if world.IsBuilding(o) { on_building = true; break; } }
        if on_building { continue; }
        if safe_take(world, z, z.guard, u) || safe_take(world, z, z.intervene, u) { new += 1; }
    }
    if all > z.combat_veh_count { super::super::registration::combat_veh_seen(z, t); }                 // fuer die Selbstpruefung
    z.combat_veh_count = all;
    if new != 0 { home(world, z, wx, wy, base, Some("Kampffahrzeuge ohne Gruppe aufgenommen")); }
    // Missionsmodus (aufstieg, Nutzer 2026-11-22: "Fahrzeuge mit der Forschung besser werden"): leichtere Fahrgestelle als das
    // gewaehlte wechseln aus der Sammelgruppe in die Reserve (verteidigen weiter); die Fabrik fuellt die Luecke mit dem neuen
    // Fahrgestell. EMP- und Stickyfoam-Beimischung bleiben. Je Takt hoechstens zwei, damit die Truppe nie leer ist.
    if par(z.player).rise >= 0.5 && veh != 0 && t % 400 < CYCLE {
        let stage = |typ: i32| match typ { x if x == mapTiger => 3, x if x == mapPanther => 2, x if x == mapLynx => 1, _ => 0 };
        let mut n = 0;
        let old: Vec<Id> = world.GroupEnumerator(z.gather).into_iter().filter(|&v| world.IsLive(v) && stage(world.GetType(v)) > 0
            && stage(world.GetType(v)) < stage(veh) && !matches!(world.GetWeapon(v), w if w == mapEMP || w == mapStickyfoam)).collect();
        for v in old {
            if n >= 2 { break; }
            world.RemoveUnit(z.gather, v); world.TakeUnit(z.intervene, v); n += 1;
        }
        if n > 0 { let veh_name = name(world, veh); notify(world, z, "kampf", veh, z.bx, z.by, &format!("Aufstieg: {} aeltere Fahrzeuge in die Reserve, die Sammelgruppe bekommt {}", n, veh_name)); }
    }
    let mut n_guard = 0; let mut n_gather = 0; let mut na = 0;
    groups_value(world, z.guard, &mut n_guard);
    groups_value(world, z.gather, &mut n_gather);
    let attack_val = attack_value(world, z, &mut na);
    z.guard_count = n_guard;
    { let mut nr = 0; groups_value(world, z.intervene, &mut nr); super::super::registration::combat_demand_notify(z, veh != 0 && (n_guard < guard_target || n_gather < gather_target || nr < z.reserve_target)); }
    Inventory { n_guard, n_gather, na, attack_val }
}

/// Feindliche Tuerme: Wert aller und Wert der Tuerme, die die Feindbasis decken (15 Kacheln)
fn enemy_towers(world: &mut dyn World, z: &mut State) -> (i32, i32) {
    let mut enemy_wt_value = z.enemy_wt * VALUE_WT;
    let mut enemy_wt_base = 0;
    {                                                  // echte Turmwerte statt Schaetzung
        enemy_wt_value = 0;
        let mut p = 0;
        while p < world.NoPlayers() {
            if p == z.player || world.IsAlliedTo(z.player, p) { p += 1; continue; }
            for g in world.PlayerBuildingEnum(p, mapGuardPost) {
                if !world.IsLive(g) { continue; }
                let w = combat_value(world, g);
                enemy_wt_value += w;
                // Rust (kampfModell): fuer den Basisangriff zaehlen nur Tuerme, die die Basis decken (15 Kacheln um ihre
                // Mitte, wie feindArmeeHeim) -- Tuerme an fernen Aussenposten oder Paessen stehen nicht im Weg.
                let gl = world.Location(g);
                let (gx, gy) = (ed_x(world, z, gl), ed_y(world, z, gl));
                if distance2(world, gx, gy, z.enemy_x, z.enemy_y) <= 15 * 15 { enemy_wt_base += w; }
            }
            p += 1;
        }
    }
    (enemy_wt_value, enemy_wt_base)
}

/// Modus 3 (Aufmarsch) und 4 (EMP-Rakete im Flug)
fn deployment_and_rocket(world: &mut dyn World, z: &mut State, t: i32, b: &mut Inventory) {
    let na = b.na; let mut n_guard = b.n_guard;
    // Aufmarsch / Rakete im Flug. Bricht etwas weg, wird daraus ein normaler Angriff (Modus 2).
    let a = groups_value(world, z.guard, &mut n_guard); let b = groups_value(world, z.intervene, &mut n_guard);
    let colony_in_not = z.enemy_threat > z.own_wt_value + a + b;
    if na == 0 || z.enemy_bld == 0 || colony_in_not { z.combat_mode = 2; return; }
    if z.combat_mode == 3 {
        // Feldherr (PAR marschSammeln): erst in Etappen bis zum Aufmarschpunkt, die Aufmarschfrist zaehlt ab der letzten Etappe
        if super::march::an(z) && super::march::march(world, z, t) { z.deployment_since = t; return; }
        let mut there = 0;
        for v in attack_enum(world, z) {
            if world.IsLive(v) { let lo = world.Location(v); let (ex, ey) = (ed_x(world, z, lo), ed_y(world, z, lo)); if distance2(world, ex, ey, z.deployment_x, z.deployment_y) <= 5 * 5
                || (z.deployment2_x != 0 && distance2(world, ex, ey, z.deployment2_x, z.deployment2_y) <= 5 * 5) { there += 1; } }
        }
        // Frist nach der Entfernung (Lynx ~50 Ticks je Kachel im Pulk)
        let mut on_d = distance2(world, z.bx, z.by, z.deployment_x, z.deployment_y);
        if z.deployment2_x != 0 { on_d = on_d.max(distance2(world, z.bx, z.by, z.deployment2_x, z.deployment2_y)); }   // Rust (PAR parallel)
        let on_deadline = 1000 + (70.0 * (on_d as f64).sqrt()) as i32;
        if there * 10 >= na * 7 || t - z.deployment_since > on_deadline {
            let mut sp: Id = 0;
            for u in world.PlayerBuildingEnum(z.player, mapSpaceport) { if world.IsLive(u) { sp = u; break; } }
            if z.emp_rocket == 0 {                                            // ohne Rakete: die Truppe steht, geschlossen los
                notify(world, z, "kampf", mapLynx, z.deployment_x, z.deployment_y, &format!("Truppe steht ({} von {} nach {} Ticks) -- Angriff", there, na, t - z.deployment_since));
                z.combat_mode = 2; z.attack_target = 0; let (ax, ay) = (z.deployment_x, z.deployment_y); attack_target_set(world, z, ax, ay); return;
            }
            let value = { let (mut ex, mut ey) = (z.emp_target_x, z.emp_target_y); let w = emp_target(world, z, &mut ex, &mut ey); z.emp_target_x = ex; z.emp_target_y = ey; w };   // Ziel neu bestimmen
            // Start nur, wenn das Ziel die Rakete noch wert ist -- sonst ohne EMP angreifen
            if sp == 0 || z.emp_rocket == 0 || (value as f64) < emp_cost_value(world, z) as f64 * par(z.player).emp_threshold {
                notify(world, z, "kampf", mapLynx, z.deployment_x, z.deployment_y, &format!("Aufmarsch steht -- Ziel ist die Rakete nicht wert (Abwehr {}), Angriff ohne EMP", value));
                z.combat_mode = 2; let (ax, ay) = (z.deployment_x, z.deployment_y); attack_target_set(world, z, ax, ay); return;
            }
            let target = engine(world, z, z.emp_target_x, z.emp_target_y);
            world.DoLaunch(sp, target.x * 32 + 16, target.y * 32 + 16, true);
            z.emp_rocket = 0; z.emp_start = t; z.combat_mode = 4;
            notify(world, z, "kampf", mapEMPMissile, z.emp_target_x, z.emp_target_y,
                  &format!("EMP-Rakete gestartet auf {},{} (Abwehr Wert {}, {} von {} Fahrzeugen am Aufmarschpunkt)", z.emp_target_x, z.emp_target_y, value, there, na));
        }
        return;
    }
    // Modus 4: nach dem Einschlag angreifen, waehrend die Abwehr gelaehmt ist
    if t - z.emp_start >= EMP_FLIGHT {
        let mut paralyzed = 0;
        let mut p = 0;
        while p < world.NoPlayers() {
            if p == z.player || world.IsAlliedTo(z.player, p) { p += 1; continue; }
            for u in world.PlayerVehicleEnum(p) { if world.IsLive(u) && world.IsEMPed(u) { paralyzed += 1; } }
            p += 1;
        }
        notify(world, z, "kampf", mapLynx, z.emp_target_x, z.emp_target_y, &format!("EMP eingeschlagen ({} feindliche Fahrzeuge gelaehmt) -- Angriff", paralyzed));
        z.combat_mode = 2; z.attack_target = 0;
        let (ax, ay) = (z.deployment_x, z.deployment_y); attack_target_set(world, z, ax, ay);
    }
    return;
}

/// Modus 2: laufender Angriff -- Abbruch pruefen, Route abfahren, Ziel setzen
fn attack_running(world: &mut dyn World, z: &mut State, spots: &Sites, b: &mut Inventory) {
    let Sites { wx, wy, base, .. } = *spots;
    let (attack_val, na) = (b.attack_val, b.na); let mut n_guard = b.n_guard;
    balance_arrival(world, z);
    // kein Abbruch bei halber Staerke -- gekaempft wird bis zum Ende
    let _ = attack_val;
    let abort = abort_reason(world, z, na, &mut n_guard);
    if let Some(abort) = abort { attack_finish(world, z, na, spots, abort); return; }
    if par(z.player).wave >= 1.0 { let w = par(z.player).wave as i32; wave_supply(world, z, w); }
    // Befehl "halten": die Truppe steht am Punkt und bewacht den Bereich (Warte- und Schutzrechteck wie beim Aufmarsch),
    // statt weiterzuziehen; alle 2000 Ticks neu gesetzt
    if let Some((hx, hy)) = super::super::order::hold(z) {
        if world.Tick() % 2000 < CYCLE {
            let wait = Rect::new(engine(world, z, hx - 2, hy - 2), engine(world, z, hx + 2, hy + 2));
            let protection = Rect::new(engine(world, z, hx - 6, hy - 6), engine(world, z, hx + 6, hy + 6));
            for g in [z.attack, z.attack2] { if g != 0 { guards(world, g, wait, &[protection], 1); } }
        }
        return;
    }
    if route_follow(world, z) { return; }
    let (mut mx, mut my, mut k) = (0, 0, 0);
    for v in attack_enum(world, z) { if world.IsLive(v) { let lo = world.Location(v); mx += ed_x(world, z, lo); my += ed_y(world, z, lo); k += 1; } }
    if k != 0 { attack_target_set(world, z, mx / k, my / k); }
    return;
}

/// Grund, den laufenden Angriff abzubrechen (Feindbasis weg, Gruppe aufgerieben, Kolonie in Not, Truppplan-Schwelle)
fn abort_reason(world: &mut dyn World, z: &mut State, na: i32, n_guard: &mut i32) -> Option<&'static str> {
    let mut abort: Option<&'static str> = None;
    // Befehl "halten": der Punkt bleibt besetzt, auch ohne Feindbasis (Original cm03: die Truppe kehrte sofort um)
    let holds = super::super::order::hold(z).is_some();
    if z.enemy_bld == 0 && !holds { abort = Some("Feindbasis vernichtet"); }
    else if na == 0 { abort = Some("Angriffsgruppe aufgerieben"); }
    else {
        let a = groups_value(world, z.guard, n_guard); let b = groups_value(world, z.intervene, n_guard);
        if z.enemy_threat > z.own_wt_value + a + b { abort = Some("Kolonie wird angegriffen, Wache und Tuerme zu schwach"); }
    }
    // Befehl der Mission: Rueckzug ab Verlustanteil, Ueberfall/Ziel -> nach dem Ziel heim
    if abort.is_none() { let mut n = 0; let now = attack_value(world, z, &mut n); abort = super::super::order::abort(world, z, now); }
    // Hilfe bei Angriff (op2-ki#11, Plan 01.12.): eine angegriffene Basis, der Wache und Tuerme nicht reichen -- die Truppe
    // kehrt um, wenn der gerettete Wert die Kosten (Risiko, Ertrag des Angriffs) uebersteigt; nicht gegen einen Befehl der
    // Mission. Je 400 Ticks geprueft. Danach verteilt basenVerteilen die Fahrzeuge aus der Wache an die Basis.
    if abort.is_none() && !holds && !super::super::order::attack_ordered(z) && world.Tick() % 400 < CYCLE {
        let troop = attack_enum(world, z);
        if let Some((k, duration, why)) = super::super::planning::attack_reroute(world, z, &troop) {
            let n = troop.iter().filter(|&&v| world.IsLive(v) && fighters(world, v)).count() as i32;
            let until = world.Tick() + duration;
            REROUTED.with(|u| u.borrow_mut()[(z.player & 7) as usize] = (k, n, until));
            notify(world, z, "kampf", mapLynx, z.bx, z.by, &why);
            abort = Some("Basis angegriffen: Hilfe durch die Angriffstruppe lohnt");
        }
    }
    // Rolle Pluenderer (kampf/pluendern.rs): Ziel zerstoert, kein lohnendes Folgeziel
    if abort.is_none() && z.raid_home != 0 { z.raid_home = 0; abort = Some("Pluendern: kein lohnendes Folgeziel -- heim"); }
    // Rust (Truppnetz): der gewaehlte Plan -- Rueckzug unter der Verlustschwelle, nach dem Ziel heim (wenn nicht weiter)
    if abort.is_none() && z.plan_at != 0 && z.attack_kind == 2 {
        let mut now = 0;
        for v in attack_enum(world, z) { if world.IsLive(v) && world.IsVehicle(v) { now += super::troop_plan::veh_value(world, v); } }
        let target_loc = z.plan_target;
        if z.plan_start == 0 {
            z.plan_start = now.max(1);
        }
        if z.plan_back > 0 && (now as i64) * 1000 < z.plan_back as i64 * z.plan_start as i64 { abort = Some("Truppplan: Verlustschwelle erreicht -- Rueckzug"); }
        else if z.plan_further == 0 && (!world.IsLive(target_loc) || world.OwnerID(target_loc) == z.player) { abort = Some("Truppplan: Ziel zerstoert -- heim"); }
    }
    abort
}

/// Angriff beenden: Bilanz lernen (Zermuerbungsabstand), Gruppe heim
fn attack_finish(world: &mut dyn World, z: &mut State, na: i32, spots: &Sites, abort: &'static str) {
    let Sites { wx, wy, base, .. } = *spots;
    z.plan_at = 0;
    // Lernen: was hat dieser Angriff gebracht und gekostet?
    let attr = z.destroyed_value - z.attack_destroyed_start; let ver = z.lost_value - z.attack_lost_start;
    let quote = attr as f64 / (if ver > 0 { ver } else { 1 }) as f64;
    let kind = z.attack_kind;
    let au = kind as usize;
    z.attack_quote[au] = z.attack_quote[au] * 0.7 + (if quote > 5.0 { 5.0 } else { quote }) * 0.3;
    if kind == 2 {
        let old = z.attrit_distance;
        z.attrit_distance = if z.attack_quote[2] < 0.7 { z.attrit_distance * 3 / 2 } else { z.attrit_distance * 4 / 5 };
        if z.attrit_distance < 4000 { z.attrit_distance = 4000; }
        if z.attrit_distance > 30000 { z.attrit_distance = 30000; }
        notify(world, z, "lernen", mapLynx, z.bx, z.by, &format!("Zermuerben: zerstoert {}, verloren {} (Quote {:.2}, gleitend {:.2}) -- Abstand {} -> {} Ticks",
              attr, ver, quote, z.attack_quote[2], old, z.attrit_distance));
    } else {
        notify(world, z, "lernen", mapLynx, z.bx, z.by, &format!("{}: zerstoert {}, verloren {} (Quote {:.2}, gleitend {:.2})",
              if kind == 1 { "Zielangriff" } else { "Angriff auf die Basis" }, attr, ver, quote, z.attack_quote[au]));
    }
    hint(world, z, "ki::kampfFuehrung/bilanzEnde"); balance_end(world, z, attr, ver, abort);
    z.next_save = 0;
    if na != 0 && { let a = safe_all(world, z, z.guard, z.attack); let b = safe_all(world, z, z.guard, z.attack2); a + b > 0 } {   // kein Platz in der Wache: heim
        let home = engine(world, z, z.bx, z.by + 4);
        for v in attack_enum(world, z) { if world.IsLive(v) && world.IsVehicle(v) { world.DoMove(v, home); } }
    }
    z.combat_mode = 0; z.attack_wish = 0;
    home(world, z, wx, wy, base, Some(abort));
}

/// Rust (Truppnetz, Route): vom Aufmarsch die Wegpunkte der gewaehlten Route ab (durch den gewaehlten Zugang);
/// erreicht (5 Kacheln) oder schon naeher am Ziel als er -> naechster, danach normal angreifen. true = noch unterwegs.
fn route_follow(world: &mut dyn World, z: &mut State) -> bool {
    if !(z.plan_at != 0 && z.plan_wp_i < z.plan_wp_n) { return false; }
    let (mut mx, mut my, mut k) = (0, 0, 0);
    let equiv_emp = attack_enum(world, z);
    for &v in equiv_emp.iter() { if world.IsLive(v) { let lo = world.Location(v); mx += ed_x(world, z, lo); my += ed_y(world, z, lo); k += 1; } }
    let target_loc = z.plan_target;
    if k > 0 && world.IsLive(target_loc) {
        let (mx, my) = (mx / k, my / k);
        let lo = world.Location(target_loc); let (target_x, target_y) = (ed_x(world, z, lo), ed_y(world, z, lo));
        while z.plan_wp_i < z.plan_wp_n {
            let i = z.plan_wp_i as usize; let (wx2, wy2) = (z.plan_wp_x[i], z.plan_wp_y[i]);
            if distance2(world, mx, my, wx2, wy2) <= 25 || distance2(world, mx, my, target_x, target_y) < distance2(world, wx2, wy2, target_x, target_y) { z.plan_wp_i += 1; } else { break; }
        }
        if z.plan_wp_i < z.plan_wp_n {
            let i = z.plan_wp_i as usize;
            let target = engine(world, z, z.plan_wp_x[i], z.plan_wp_y[i]);
            for v in equiv_emp { if world.IsLive(v) && world.IsVehicle(v) && (!world.IsBusy(v) || world.GetCurAction(v) == moMove) { world.DoMove(v, target); } }
            return true;
        }
        notify(world, z, "kampf", mapLynx, mx, my, "Truppplan: Route durchfahren -- Angriff");
    } else { z.plan_wp_n = 0; }
    false
}
