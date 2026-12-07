//! Kartenscan je SCAN_TAKT: Feind (Armee, Gebaeude, unterwegs, Drohung), eigene Staerke, Aussenposten, Gefechte lernen, Soll-Armee.
use super::*;
use super::super::*;
use super::{SCAN_CYCLE, SCORE_TICK, VALUE_WT, VALUE_LYNX, MAX_WT, OUTER_R, B_COLONY, B_TARGET, B_ECONOMY, B_DEFENSE, B_COUNT, AREA, TECH_RARE_ORE, BUILDING, snp, ix};

/// C++: void karteScannen(Zustand& z)  (op2_ki.hpp:1206)
/// Ergebnis des Feindscans: Armeewert, Wert/Anzahl im Nahradius, Gebaeude (Anzahl, Summe der Koordinaten), Fahrzeugfabriken,
/// Wachtuerme, staerkstes Fahrzeug (Wert, Typ, Waffe)
pub(super) struct EnemyScan { army: i32, near: i32, near_n: i32, bld: i32, gx: i32, gy: i32, factories: i32, wt: i32, best_w: i32, best_t: i32, best_wf: i32 }

/// C++: void karteScannen(Zustand& z). Je SCAN_TAKT: Feind, eigene Staerke, Aussenposten, Bedrohung, Soll-Armee.
/// Rust 2026-11-18 in Schritte aufgeteilt (Verhalten gleich).
pub fn map_scan(world: &mut dyn World, z: &mut State) {
    let t = world.Tick();
    if t < z.next_scan { return; }
    z.next_scan = t + SCAN_CYCLE;
    hint(world, z, "ki::karteScannen/feind");
    let EnemyScan { army, near, near_n, bld, gx, gy, factories, wt, best_w, best_t, best_wf } = enemy_scan(world, z);
    let own = own_count(world, z);
    outpost_capture(world, z, t);
    let known = bld > 0 || army > 0;
    if known && z.enemy_notified == 0 {
        let mx = if bld != 0 { gx / bld } else { z.bx };
        let my = if bld != 0 { gy / bld } else { z.by };
        notify(world, z, "kampf", mapNone, mx, my,
              &format!("Feind entdeckt (Kartenscan): {} Gebaeude, davon {} Fahrzeugfabrik(en) und {} Wachtuerme, Armee Wert {}", bld, factories, wt, army));
        z.enemy_notified = 1;
    }
    z.enemy_army = army; z.enemy_near = near; z.enemy_bld = bld; z.enemy_factories = factories; z.enemy_wt = wt;
    // Qualitaet merken (das staerkste je gesehene bleibt -- ein Tiger, der einmal da war, kommt wieder)
    if best_w > z.enemy_best_value {
        z.enemy_best_value = best_w; z.enemy_best_typ = best_t; z.enemy_best_weapon = best_wf;
        let veh = chassis_choice(world, z, 1 << 20);
        let n1 = name(world, best_t);
        let n2 = name(world, best_wf);
        let n3 = if veh != 0 { name(world, veh) } else { "-" };
        let w3 = if veh != 0 { let weapon = weapon_choice(world, z, veh, 1 << 20); sdk_value_t(world, veh, weapon) } else { 0 };
        notify(world, z, "kampf", best_t, z.enemy_x, z.enemy_y, &format!("Feind hat jetzt {} mit {} (Wert {}), unser bestes baubares: {} (Wert {})",
              n1, n2, best_w, n3, w3));
    }
    if bld != 0 { z.enemy_x = gx / bld; z.enemy_y = gy / bld; }
    en_route_measure(world, z, bld);
    z.own_army = own;
    if near > 0 {
        if t - z.last_attack > 3000 || z.last_attack == 0 {
            z.attacks += 1;
            notify(world, z, "kampf", mapNone, z.bx, z.by, &format!("Angriff {}: {} feindliche Kampfeinheiten (Wert {}) im Umkreis {} der Basis, eigener Wert {}",
                  z.attacks, near_n, near, par(z.player).near_radius as i32, own));
        }
        z.last_attack = t;
        if near > z.strongest_attack { z.strongest_attack = near; }
    }
    if army > z.strongest_attack { z.strongest_attack = army; }
    losses_notify(world, z, t);
    let mut threat_val = 0;
    if known {
        threat_val = 15;
        if factories != 0 { threat_val += 10; } // kann Nachschub bauen
        if army > own { threat_val += if (army - own) * 3 > 40 { 40 } else { (army - own) * 3 }; }
        if z.last_attack != 0 && t - z.last_attack < 6000 { threat_val += 40; }
    }
    z.threat = if threat_val > 100 { 100 } else { threat_val };
    // Wachstum der Feindarmee (Zuwachs je 1000 Ticks, gleitend)
    {
        let d = army - z.enemy_army_before;
        z.enemy_growth = z.enemy_growth * 0.9 + (if d > 0 { d } else { 0 }) as f64 * (1000.0 / SCAN_CYCLE as f64) * 0.1;
        z.enemy_army_before = army;
    }
    wave_learn(world, z, t, near, own);
    target_count_army(world, z, army, factories);
}

/// Feindliche Kampffahrzeuge (Wert, Nahradius, Sektoren, Positionen) und Gebaeude
pub(super) fn enemy_scan(world: &mut dyn World, z: &mut State) -> EnemyScan {
    let (mut army, mut near, mut near_n, mut bld, mut gx, mut gy, mut factories, mut wt) = (0i32, 0i32, 0i32, 0i32, 0i32, 0i32, 0i32, 0i32);
    let (mut best_w, mut best_t, mut best_wf) = (0i32, 0i32, 0i32);
    z.enemy_pos_n = 0; z.enemy_min_d2 = 1 << 30;
    let par_ = par(z.player);
    // je Gegner: Armee, Gebaeude (Anzahl, Koordinatensummen), Fabriken, Tuerme -- bei mehreren Gegnern zaehlt der Hauptfeind
    let mut je = [[0i32; 6]; 8];
    let mut p = 0;
    while p < world.NoPlayers() {
        if p == z.player || world.IsAlliedTo(z.player, p) { p += 1; continue; }
        for u in world.PlayerVehicleEnum(p) {
            if !world.IsLive(u) { continue; }
            let w = combat_value(world, u);
            if w == 0 { continue; }
            je[p as usize & 7][0] += w;
            if w > best_w { best_w = w; best_t = world.GetType(u); best_wf = world.GetWeapon(u); }
            let lo = world.Location(u);
            let ux = ed_x(world, z, lo);
            let uy = ed_y(world, z, lo);
            let d2 = distance2(world, ux, uy, z.bx, z.by);
            if (d2 as f64) < par_.near_radius * par_.near_radius {
                near += w; near_n += 1;
                let angle = libm::atan2((uy - z.by) as f64, wrap_dx(ux - z.bx) as f64);
                z.attack_sectors |= 1 << ((((angle / (3.14159265358979 / 4.0) + 0.5).floor() as i32) + 8) % 8);
            }
            if z.enemy_pos_n < 16 { z.enemy_pos_x[z.enemy_pos_n as usize] = ux; z.enemy_pos_y[z.enemy_pos_n as usize] = uy; z.enemy_pos_n += 1; }
            if d2 < z.enemy_min_d2 { z.enemy_min_d2 = d2; z.enemy_nx = ux; z.enemy_ny = uy; }
        }
        for &ty in BUILDING.iter() {
            for b in world.PlayerBuildingEnum(p, ty) {
                if !world.IsLive(b) { continue; }
                let lo = world.Location(b);
                let e = &mut je[p as usize & 7];
                e[1] += 1; e[2] += ed_x(world, z, lo); e[3] += ed_y(world, z, lo);
                if ty == mapVehicleFactory { e[4] += 1; }
                if ty == mapGuardPost { e[5] += 1; } // verteidigen nur -- kein Angriffswert
            }
        }
        p += 1;
    }
    // Hauptfeind (op2-ki#5): bei einem Gegner mit Gebaeuden genau der (Duell: alles wie bisher). Bei mehreren war das
    // Feindbild die Summe aller Gegner und feindX/Y ihr gemeinsamer Schwerpunkt -- ein Punkt im Niemandsland, gegen den
    // Aufmarsch, Wartezone und Turmfront gerichtet waren. Jetzt: der bisherige Hauptfeind, solange er Gebaeude hat,
    // sonst der Gegner, dessen Gebaeude-Schwerpunkt unserer Basis am naechsten ist.
    let with_bld: Vec<usize> = (0..8).filter(|&q| je[q][1] > 0).collect();
    if with_bld.len() > 1 {
        let old = z.main_enemy - 1;
        if !(old >= 0 && je[old as usize & 7][1] > 0) {
            let d = |q: usize| { let (x, y) = (je[q][2] / je[q][1], je[q][3] / je[q][1]); wrap_dx(x - z.bx).pow(2) + (y - z.by).pow(2) };
            let new = *with_bld.iter().min_by_key(|&&q| d(q)).unwrap();
            z.main_enemy = new as i32 + 1;
            let (x, y) = (je[new][2] / je[new][1], je[new][3] / je[new][1]);
            notify(world, z, "kampf", mapNone, x, y, &format!("Hauptfeind Spieler {} (Basis bei {},{}, {} Gebaeude, Armee {}) von {} Gegnern mit Gebaeuden",
                  new, x, y, je[new][1], je[new][0], with_bld.len()));
        }
        let e = je[(z.main_enemy - 1) as usize & 7];
        army = e[0]; bld = e[1]; gx = e[2]; gy = e[3]; factories = e[4]; wt = e[5];
    } else {
        z.main_enemy = 0;
        for e in je.iter() { army += e[0]; bld += e[1]; gx += e[2]; gy += e[3]; factories += e[4]; wt += e[5]; }
    }
    EnemyScan { army, near, near_n, bld, gx, gy, factories, wt, best_w, best_t, best_wf }
}

/// Eigene Staerke: Kampffahrzeuge (mobil) und fertige Tuerme
pub(super) fn own_count(world: &mut dyn World, z: &mut State) -> i32 {
    let (mut own, mut mobile, mut wt_value) = (0i32, 0i32, 0i32);
    {
        hint(world, z, "ki::karteScannen/eigene-fz");
        for u in world.PlayerVehicleEnum(z.player) { if world.IsLive(u) && fighters(world, u) { mobile += combat_value(world, u); } }
    }
    {
        for b in world.PlayerBuildingEnum(z.player, mapGuardPost) {
            if world.IsLive(b) && world.GetCurAction(b) != moObjWait { wt_value += combat_value(world, b); }
        }
    }
    own = mobile + wt_value;
    z.own_mobile = mobile; z.own_wt_value = wt_value;
    own
}

/// Aussenposten: eigene Minen weiter als AUSSEN_R von der Basismitte. Feind in 10 Kacheln = Angriff dort.
pub(super) fn outpost_capture(world: &mut dyn World, z: &mut State, t: i32) {
    {
        let mut seen = [0i32; 6];
        const MINES: [i32; 2] = [mapCommonOreMine, mapRareOreMine];
        for &mt in MINES.iter() {
            for b in world.PlayerBuildingEnum(z.player, mt) {
                let lo = world.Location(b);
                let mx = ed_x(world, z, lo);
                let my = ed_y(world, z, lo);
                if distance2(world, mx, my, z.bx, z.by) <= OUTER_R * OUTER_R { continue; }
                let mut k: i32 = -1;
                for i in 0..6 { if z.outer_id[i] == b { k = i as i32; } }
                if k < 0 { for i in 0..6 { if z.outer_id[i] == 0 && z.outer_at[i] == 0 { k = i as i32; break; } } }
                if k < 0 { continue; }
                let ku = k as usize;
                if z.outer_id[ku] != b {
                    z.outer_id[ku] = b; z.outer_x[ku] = mx; z.outer_y[ku] = my; z.outer_attack[ku] = 0;
                    let nm = name(world, mt);
                    let dist = (distance2(world, mx, my, z.bx, z.by) as f64).sqrt() as i32;
                    notify(world, z, "kampf", mt, mx, my, &format!("Aussenposten: {} {} Kacheln von der Basis", nm, dist));
                }
                seen[ku] = 1;
                for f in 0..z.enemy_pos_n as usize {
                    if distance2(world, z.enemy_pos_x[f], z.enemy_pos_y[f], mx, my) < 10 * 10 {
                        if z.outer_attack[ku] == 0 || t - z.outer_attack[ku] > 3000 {
                            let nm = name(world, mt);
                            notify(world, z, "kampf", mt, mx, my, &format!("Aussenposten {} wird angegriffen", nm));
                        }
                        z.outer_attack[ku] = t;
                        break;
                    }
                }
            }
        }
        for i in 0..6 { if seen[i] == 0 { z.outer_id[i] = 0; } }
    }
}

/// Unterwegs = feindliche Kampffahrzeuge mehr als 15 Kacheln von der Mitte ihrer Gebaeude (ohne bekannte Basis: alle);
/// Rust (kampfModell): nur, was naeher kommt; Drohung fuer die Kolonie; Heimwache der Feindbasis
pub(super) fn en_route_measure(world: &mut dyn World, z: &mut State, bld: i32) {
    let par_ = par(z.player);
    {
        let mut en_route = 0;
        let (mut new_id, mut new_d, mut new_n) = ([0i32; 128], [0i32; 128], 0usize);
        let mut home = 0;
        let mut back = 0.0f64;
        let mut threat = 0;
        let mut p = 0;
        while p < world.NoPlayers() {
            if p == z.player || world.IsAlliedTo(z.player, p) { p += 1; continue; }
            for u in world.PlayerVehicleEnum(p) {
                let w = combat_value(world, u);
                if w == 0 { continue; }
                let lo = world.Location(u);
                let ex = ed_x(world, z, lo);
                let ey = ed_y(world, z, lo);
                let outside = bld == 0 || distance2(world, ex, ey, z.enemy_x, z.enemy_y) > 15 * 15;
                if !outside { home += w; }
                if bld != 0 {
                    // abwehrRueckkehr: wer vor unserer Truppe zurueck sein kann, zaehlt voll, weiter weg abnehmend
                    let d_home = (distance2(world, ex, ey, z.enemy_x, z.enemy_y) as f64).sqrt();
                    let d_uns = (distance2(world, z.bx, z.by, z.enemy_x, z.enemy_y) as f64).sqrt();
                    let f = if d_home <= 15.0 || d_home <= d_uns { 1.0 } else { (1.0 - (d_home - d_uns) / 30.0).clamp(0.0, 1.0) };
                    back += w as f64 * f;
                }
                // Rust (kampfModell): nur, was auf uns zukommt -- seit dem letzten Scan mehr als 2 Kacheln naeher an der
                // eigenen Basis. Stehende Wachen an Aussenposten oder Paessen sperren sonst jeden Angriff (mp4_12).
                let d = (distance2(world, ex, ey, z.bx, z.by) as f64).sqrt() as i32;
                let before = (0..z.en_route_n as usize).find(|&i| z.en_route_id[i] == u).map(|i| z.en_route_d[i]);
                if new_n < 128 { new_id[new_n] = u; new_d[new_n] = d; new_n += 1; }
                let nearer = before.is_some_and(|v| d < v - 2);
                if outside && nearer { en_route += w; }
                // Drohung fuer die Kolonie: im Nahradius und entweder im Anmarsch oder naeher an uns als an der
                // eigenen Basis. Die Heimwache vor der Feindbasis bedroht nichts, auch wenn die Basen nah beieinander liegen.
                let d_enemy = if bld == 0 { i32::MAX } else { distance2(world, ex, ey, z.enemy_x, z.enemy_y) };
                let d_own = distance2(world, ex, ey, z.bx, z.by);
                if (d_own as f64) < par_.near_radius * par_.near_radius && (nearer || d_own < d_enemy) { threat += w; }
            }
            p += 1;
        }
        z.en_route_n = new_n as i32; z.en_route_id = new_id; z.en_route_d = new_d;
        z.enemy_army_home = home;
        z.enemy_army_back = back as i32;
        z.enemy_threat = threat;
        z.enemy_en_route = en_route;
    }
}

/// Verluste: weniger eigene Gebaeude als beim letzten Scan, waehrend ein Angriff laeuft
pub(super) fn losses_notify(world: &mut dyn World, z: &mut State, t: i32) {
    {
        let mut n = 0;
        for &ty in BUILDING.iter() { n += world.PlayerBuildingEnum(z.player, ty).len() as i32; }
        if z.own_bld != 0 && n < z.own_bld && z.last_attack != 0 && t - z.last_attack < 1000 {
            notify(world, z, "kampf", mapNone, z.bx, z.by, &format!("Verlust beim Angriff: {} Gebaeude weniger (jetzt {})", z.own_bld - n, n));
        }
        z.own_bld = n;
    }
}

/// Gefechte erfassen: ein Gefecht laeuft, solange Feind-Kampfeinheiten in der Kolonie sind, endet 1000 Ticks danach;
/// danach Reserve aus dem Verlust lernen
pub(super) fn wave_learn(world: &mut dyn World, z: &mut State, t: i32, near: i32, own: i32) {
    let par_ = par(z.player);
    if near > 0 {
        if z.wave_tip == 0 { z.wave_start = t; z.wave_own_start = own; z.wave_own_min = own; }
        if near > z.wave_tip { z.wave_tip = near; }
        if own < z.wave_own_min { z.wave_own_min = own; }
    } else if z.wave_tip > 0 && t - z.last_attack > 1000 {
        // Lernen: Anteil des eigenen Kampfwerts, der in dieser Welle verloren ging.
        let loss = z.wave_own_start - z.wave_own_min;
        let share = if z.wave_own_start > 0 { loss as f64 / z.wave_own_start as f64 } else if loss > 0 { 1.0 } else { 0.0 };
        let old = z.reserve;
        // gedaempft: halb so starker Anstieg, Deckel 2,5
        if share > 0.05 { z.reserve *= 1.0 + share * par_.reserve_learning_rate; } else { z.reserve *= par_.reserve_decline; }
        if z.reserve < 1.0 { z.reserve = 1.0; }
        if z.reserve > par_.reserve_max { z.reserve = par_.reserve_max; }
        if loss > 0 { z.loss_sum += loss; }
        if l_colony_alive(world, z) { z.survived += 1; }
        notify(world, z, "lernen", mapNone, z.bx, z.by, &format!("Gefecht {}: eigener Wert {} -> Tiefst {} (Verlust {} %) -- Reserve {:.2} -> {:.2}",
              z.cnt_waves + 1, z.wave_own_start, z.wave_own_min, (share * 100.0) as i32, old, z.reserve));
        z.next_save = 0; // Gelerntes gleich sichern
        if z.cnt_waves == 8 { for i in 1..8 { z.waves[i - 1] = z.waves[i]; } z.cnt_waves = 7; }
        z.waves[z.cnt_waves as usize] = z.wave_tip; z.cnt_waves += 1;
        notify(world, z, "kampf", mapNone, z.bx, z.by, &format!("Gefecht {} vorbei: Feind in der Kolonie bis Wert {}", z.cnt_waves, z.wave_tip));
        z.wave_tip = 0;
    }
}

/// Soll-Armee aus dem Feind und seinem Potenzial (Fabriken x Stueck in der Reaktionszeit), mit gelernter Reserve
pub(super) fn target_count_army(world: &mut dyn World, z: &mut State, army: i32, factories: i32) {
    let par_ = par(z.player);
    {
        let mut veh = chassis_choice(world, z, 1 << 20); if veh == 0 { veh = mapLynx; }
        let weapon = weapon_choice(world, z, veh, 1 << 20);
        let mut value = sdk_value_t(world, veh, weapon);
        if z.enemy_best_value > value { value = z.enemy_best_value; } // gesehene Feind-Qualitaet statt Annahme Gleichstand
        // Bauzeit je Fahrzeug in Ticks: mindestens 2000 Ticks je Fahrzeug und Fabrik
        let mut build = world.GetBuildTime(veh, z.player) * 4;
        if build < 2000 { build = 2000; }
        let piece = par_.reaction as i32 / (if build > 0 { build } else { 2400 }) + 1;
        z.enemy_potential = army + factories * piece * value;
    }
    // Reserve nur auf die tatsaechliche Armee und ihr Wachstum
    let real = ((army as f64 + z.enemy_growth * par_.reaction / 1000.0) * z.reserve + 0.5) as i32;
    z.target_count_army = if real > z.enemy_potential { real } else { z.enemy_potential };
    early_defense(world, z);
}

/// Fruehe Wehr (Nutzer 2026-11-19: die Kolonie muss sich frueh verteidigen koennen, danach wird die KI selbststaendiger):
/// der frueheste Angriff aus der Karte -- Wegkacheln zur Feindbasis x Fahrzeit je Kachel (PAR fwFahrt) plus die Zeit, die
/// ein Gegner mindestens zum Aufruesten braucht (PAR fwAufruest). Von fwVorlauf Ticks davor bis fwNach Ticks danach ist
/// das Armee-Soll mindestens fwWert; die Wege dahin (Tuerme, Fahrzeuge, Forschung) waehlt die KI wie sonst.
fn early_defense(world: &mut dyn World, z: &mut State) {
    let _prof = super::helpers::profile::scope("ki::raster/fruehabwehr");   // op2-ki#47
    let p = par(z.player);
    if z.fw_attack == 0 && z.enemy_bld != 0 && super::super::expansion::heavy_claim(world, z) {   // grosse Karte: Haeppchen (op2-ki#47)
        // Nutzer 2026-11-19: das Eintreffen aus Bau- und Fahrzeit zur naechsten feindlichen Basis (nicht zum Mittelpunkt
        // aller Feindgebaeude): Lynx-Forschung des Gegners (PAR fwAufruest, gemessen mit der schnellsten Eroeffnung) + Bauzeit
        // des Lynx (Spieldaten) + Wegkacheln x Fahrzeit je Kachel (PAR fwFahrt, gemessen im Sparring)
        let (b, h) = (z.width, z.height);
        // nur die Befahrbarkeit und die Weglaenge (wie Terrain::new(..).path, op2-ki#47)
        let mut free = vec![false; (b * h).max(0) as usize];
        for y in 0..h { for x in 0..b { let l = engine(world, z, x, y); free[(y * b + x) as usize] = super::super::terrain::passable(world.GetCellType(l)); } }
        let mut best: Option<(i32, i32, (i32, i32))> = None;   // (Weg, Spieler, Ort)
        for q in 0..world.NoPlayers() {
            if q == z.player || world.IsAlliedTo(z.player, q) { continue; }
            for u in world.PlayerBuildingEnum(q, mapCommandCenter) {
                if !world.IsLive(u) { continue; }
                let lo = world.Location(u);
                let place = (ed_x(world, z, lo), ed_y(world, z, lo));
                let g_path = super::super::terrain::path_length(&free, b, h, (z.bx, z.by), place);
                let path = if g_path > 0 { g_path } else { ((distance2(world, z.bx, z.by, place.0, place.1) as f64).sqrt() * 1.3) as i32 };
                if best.is_none_or(|bb| path < bb.0) { best = Some((path, q, place)); }
            }
        }
        let (path, q, place) = best.unwrap_or((((distance2(world, z.bx, z.by, z.enemy_x, z.enemy_y) as f64).sqrt() * 1.3) as i32, -1, (z.enemy_x, z.enemy_y)));
        let build = if q >= 0 { world.GetBuildTime(mapLynx, q) * 4 } else { 0 };
        z.fw_attack = (p.fw_upgrades + build as f64 + path as f64 * p.fw_trip) as i32;
        notify(world, z, "kampf", mapLynx, place.0, place.1, &format!(
            "Fruehe Wehr: fruehester Angriff um Tick {} (Lynx-Forschung {:.0} + Bau {} + {} Wegkacheln zur naechsten Feindbasis x {:.0}), Mindestabwehr Wert {:.0} von Tick {} bis {}",
            z.fw_attack, p.fw_upgrades, build, path, p.fw_trip, p.fw_value, z.fw_attack - p.fw_lead_time as i32, z.fw_attack + p.fw_after as i32));
    }
    let t = world.Tick();
    // Frueheres Ende: ist zum geschaetzten Angriff weder eine feindliche Armee noch eine Fahrzeugfabrik zu sehen, ruestet
    // der Gegner nicht frueh -- die KI verteilt wieder frei (fwAngriff -1 = vorbei)
    if z.fw_attack > 0 && t >= z.fw_attack && z.enemy_army == 0 && z.enemy_factories == 0 {
        notify(world, z, "kampf", mapLynx, z.enemy_x, z.enemy_y, "Fruehe Wehr vorbei: zum geschaetzten Angriff weder Feindarmee noch Fahrzeugfabrik");
        z.fw_attack = -1;
    }
    let (from, until) = (z.fw_attack - p.fw_lead_time as i32, z.fw_attack + p.fw_after as i32);
    if z.fw_attack > 0 && t >= from && t <= until {
        if (z.target_count_army as f64) < p.fw_value { z.target_count_army = p.fw_value as i32; }
        // erwartete Bedrohung: steigt im Vorlauf bis fwBedrohung zum geschaetzten Angriff (Verteidigung und
        // Militaerforschung werden dringlich, bevor der Feind zu sehen ist)
        let share = if p.fw_lead_time > 0.0 { ((t - from) as f64 / p.fw_lead_time).clamp(0.0, 1.0) } else { 1.0 };
        let b = (p.fw_threat * share) as i32;
        if b > z.threat { z.threat = b.min(100); }
    }
}
