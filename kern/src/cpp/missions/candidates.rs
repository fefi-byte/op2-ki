//! Moegliche Missionen und ihre Bewertung in Erz: Wert (Zielwert, Erzfluss ueber den Horizont, Sieg) minus erwarteter
//! eigener Verlust (Lanchester gegen die Abwehr vor Ort). Abwehr vor Ort = Tuerme in 7 Kacheln + Feindarmee nach
//! Entfernung; wer schneller am Ort ist als unser Pool, zaehlt voll.
use super::*;

pub struct Candidate { pub kind: i32, pub x: i32, pub y: i32, pub target: Id, pub value: f64, pub loss: f64, pub net: f64, pub target_count: i32, pub dd: f64, pub why: String }

/// Was die Kandidatensuche ueber die Lage braucht (Kacheln, Kampfwerte)
pub struct Picture { pub builder: Vec<(i32, i32)>, pub enemy: Vec<(i32, i32, i32)>, pub towers: Vec<(i32, i32, i32)>, pub bld: Vec<(Id, i32, i32, i32, i32)>, pub truck: Vec<(Id, i32, i32)>,
                  pub own_bld: Vec<(i32, i32, i32)>, pub pool: (i32, i32), pub strength: i32, pub base: Option<(i32, i32)>, pub enemy_army: i32 }

fn d(a: (i32, i32), b: (i32, i32)) -> f64 { ((wrap_dx(a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)) as f64).sqrt() }

pub fn picture(world: &mut dyn World, z: &State) -> Picture {
    let sp = z.player;
    let (mut enemy, mut towers, mut bld, mut truck, mut builder) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for p in 0..world.NoPlayers() {
        if p == sp || world.IsAlliedTo(sp, p) { continue; }
        for u in world.PlayerVehicleEnum(p) {
            if !world.IsLive(u) { continue; }
            let lo = world.Location(u); let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
            let ty = world.GetType(u);
            if ty == mapCargoTruck { truck.push((u, x, y)); continue; }
            if ty == mapConVec || ty == mapRoboMiner || ty == mapRoboSurveyor { builder.push((x, y)); continue; }
            let w = combat_value(world, u); if w > 0 { enemy.push((x, y, w)); }
        }
        for &ty in BUILDING.iter() {
            for b in world.PlayerBuildingEnum(p, ty) {
                if !world.IsLive(b) { continue; }
                let lo = world.Location(b); let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
                if ty == mapGuardPost { let w = combat_value(world, b); towers.push((x, y, w)); continue; }
                let w = super::super::troop_plan::target_value(world, ty, p);
                bld.push((b, ty, x, y, w));
            }
        }
    }
    let mut own_bld = Vec::new();
    for &ty in BUILDING.iter() {
        for b in world.PlayerBuildingEnum(sp, ty) {
            if !world.IsLive(b) { continue; }
            let lo = world.Location(b); let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
            own_bld.push((x, y, super::super::troop_plan::target_value(world, ty, sp)));
        }
    }
    // eigene Lastwagen gehoeren zur Wirtschaft, die die Abwehr schuetzt
    for u in world.PlayerVehicleEnum(sp) {
        if !world.IsLive(u) || world.GetType(u) != mapCargoTruck { continue; }
        let lo = world.Location(u); own_bld.push((ed_x(world, z, lo), ed_y(world, z, lo), 1400));
    }
    let pool = z.miss_pool;
    let (car, _, ppos, pn) = groups_situation(world, z, pool);
    let mut strength = car;
    for i in 0..8 { if z.miss_kind[i] != 0 { let (combat_val, _, _, _) = groups_situation(world, z, z.miss_group[i]); strength += combat_val; } }
    let enemy_army = enemy.iter().map(|f| f.2).sum();
    Picture { builder, enemy, towers, bld, truck, own_bld, pool: if pn > 0 { ppos } else { pool_point(world, z) }, strength, base: super::super::expansion::enemy_base(world, z), enemy_army }
}

/// Abwehr am Ort o: Tuerme in 7 Kacheln voll; Feindfahrzeuge in 10 Kacheln voll, naeher am Ort als unser Pool 0.7, sonst
/// abnehmend bis 40 Kacheln
pub fn defense(b: &Picture, o: (i32, i32)) -> f64 {
    let pool_dist = d(b.pool, o);
    let mut a: f64 = b.towers.iter().filter(|t| d((t.0, t.1), o) <= 7.0).map(|t| t.2 as f64).sum();
    for &(x, y, w) in b.enemy.iter() {
        let df = d((x, y), o);
        let f = if df <= 10.0 { 1.0 } else if df < pool_dist { 0.7 } else { (1.0 - (df - 10.0) / 30.0).clamp(0.0, 1.0) * 0.7 };
        a += w as f64 * f;
    }
    a
}

/// Verlust in Kampfwert, wenn Kraft e auf Abwehr dd trifft (Lanchester, wie das Zermuerben)
pub fn loss_kw(e: f64, dd: f64) -> f64 {
    if dd <= 0.0 { return 0.0; }
    if e >= dd { e * (1.0 - (1.0 - (dd / e).powi(2)).sqrt()) } else { e }
}

fn locked(z: &State, x: i32, y: i32, t: i32) -> bool {
    (0..16).any(|j| z.miss_lock_until[j] > t && wrap_dx(z.miss_lock_x[j] - x).pow(2) + (z.miss_lock_y[j] - y).pow(2) <= 64)
}

fn candidate(kind: i32, x: i32, y: i32, target: Id, value: f64, dd: f64, why: String) -> Candidate {
    let sup = 1.5;
    let target_count = ((dd * sup).ceil() as i32).max(if kind == DEFENSE { 10 } else { 20 });   // keine 2-Lynx-Grueppchen
    let loss = loss_kw(target_count as f64, dd) * ORE_PER_KW;
    Candidate { kind, x, y, target, value, loss, net: value - loss, target_count, dd, why }
}

/// Alle Kandidaten der Lage
pub fn candidates(world: &mut dyn World, z: &State, l: &Situation, t: i32) -> Vec<Candidate> {
    let b = picture(world, z);
    let pm = par(z.player);
    let h = pm.mission_horizon / 1000.0;
    let sup = pm.mission_superior.max(1.0);
    let mut cands: Vec<Candidate> = Vec::new();
    let mut new = |k: Candidate| {
        let mut k = k;
        // gelernt: geschaetzte Abwehr mal Korrektur der Art (nur mit missionLernen), dann Soll und Verlust neu
        let f = super::learn::correction(z, k.kind);
        if f != 1.0 { let raw = k.dd; k = candidate(k.kind, k.x, k.y, k.target, k.value, raw * f, std::mem::take(&mut k.why)); k.dd = raw; }
        k.target_count = ((k.target_count as f64) * sup / 1.5).ceil() as i32;
        if !locked(z, k.x, k.y, t) { cands.push(k); }
    };
    // Ueberfall: Wirtschaft (Kraftwerke, Schmelzen, Minen, Lager, Fabriken) und Lastwagen
    for &(id, ty, x, y, w) in b.bld.iter() {
        let k = super::super::troop_plan::target_class(ty);
        if !matches!(k, Some(1) | Some(2) | Some(3) | Some(5)) && ty != mapCommonStorage && ty != mapRareStorage { continue; }
        let dd = defense(&b, (x, y));
        new(candidate(RAID, x, y, id, w as f64, dd, format!("{} (Abwehr vor Ort {:.0})", name(world, ty), dd)));
    }
    for &(id, x, y) in b.truck.iter() {
        let dd = defense(&b, (x, y));
        // Lastwagen: Kosten + die Ladung, die er in der Zeit nicht faehrt
        new(candidate(RAID, x, y, id, 1400.0 + 0.3 * 1400.0 * h, dd, format!("Lastwagen (Abwehr vor Ort {:.0})", dd)));
    }
    // Entscheidungsschlag: Zentrale und Strukturfabrik; Wert = Sieg anteilig (beide muessen fallen)
    for &(id, ty, x, y, _) in b.bld.iter() {
        if ty != mapCommandCenter && ty != mapStructureFactory { continue; }
        let n = b.bld.iter().filter(|g| g.1 == mapCommandCenter || g.1 == mapStructureFactory).count().max(1);
        // auch gegen das, was der Feind in der Reaktionszeit aufstellt (Armee + Fabriken)
        let dd = defense(&b, (x, y)).max(z.enemy_potential as f64);
        new(candidate(DECISION, x, y, id, pm.mission_victory / n as f64, dd, format!("{} ({} von {} fuer den Sieg, Abwehr {:.0})", name(world, ty), 1, n, dd)));
    }
    // Erz halten: Baken ausserhalb der eigenen Basis ohne Feindmine; Wert = Erzfluss ueber den Horizont, gewichtet mit dem
    // Druck des Feindes (naeher an seiner Basis = umkaempft)
    for k in 0..z.kb_n.max(0) as usize {
        let (x, y) = (z.kb_x[k] as i32, z.kb_y[k] as i32);
        if d((x, y), (z.bx, z.by)) <= OUTER_R as f64 { continue; }
        if b.bld.iter().any(|g| g.1 == mapCommonOreMine && d((g.2, g.3), (x, y)) <= 3.0) { continue; }
        let own = b.own_bld.iter().any(|g| d((g.0, g.1), (x, y)) <= 3.0 && g.2 > 1400);
        // umkaempft: eigene Mine dort, oder ein feindlicher Bauer (ConVec, Robo-Miner, Surveyor) in 10 Kacheln
        let contested = own || b.builder.iter().any(|q| d(*q, (x, y)) <= 10.0);
        if !contested { continue; }
        let pressure = b.base.map_or(0.5, |fb| (d((z.bx, z.by), (x, y)) / (d((z.bx, z.by), (x, y)) + d(fb, (x, y))).max(1.0)).clamp(0.0, 1.0));
        let dd = defense(&b, (x, y)).max(b.enemy_army as f64 * 0.25 * pressure);
        let value = 1400.0 * h * if own { 1.0 } else { 0.5 } * (0.3 + 0.7 * pressure);
        new(candidate(HOLD_ORE, x, y, 0, value, dd, format!("Bake{} (Druck {:.2})", if own { " mit eigener Mine" } else { ", Feind will dort bauen" }, pressure)));
    }
    // Pass halten und Vorposten: auf den Wegen von der Feindbasis zu uns
    if let Some(fb) = b.base {
        let rs = super::super::routes::routes(world, z, fb, (z.bx, z.by));
        let r = super::super::routes::raster(world, z);
        let colony: f64 = b.own_bld.iter().map(|g| g.2 as f64).sum();
        for route in rs.iter() {
            let n = route.path.len();
            if n < 20 { continue; }
            // engste Stelle im mittleren Teil des Wegs
            let (mut best, mut bp) = (i32::MAX, route.path[n / 2]);
            for &(x, y) in route.path[n / 4..n * 3 / 4].iter().step_by(2) {
                let space = super::super::routes::clearance(&r, x, y);
                if space < best { best = space; bp = (x, y); }
            }
            let share = (b.enemy_army as f64 / (b.strength.max(1) as f64)).min(2.0);
            let dd = (b.enemy_army as f64 * 0.4).max(defense(&b, bp));
            new(candidate(HOLD_PASS, bp.0, bp.1, 0, 0.06 * colony * share, dd * 0.6, format!("engste Stelle {} Kacheln auf dem Weg der Feindbasis zu uns", 2 * best - 1)));
            // Vorposten: 16..24 Wegkacheln vor der Feindbasis, ausser Turmreichweite
            for a in 16..=24usize {
                if a >= n { break; }
                let p = route.path[a];
                if b.towers.iter().any(|t| d((t.0, t.1), p) <= 9.0) { continue; }
                let pressure: f64 = b.bld.iter().filter(|g| d((g.2, g.3), p) <= 15.0 && g.1 != mapCommandCenter).map(|g| g.4 as f64).sum();
                let truck = b.truck.iter().filter(|w| d((w.1, w.2), p) <= 15.0).count() as f64;
                let dd = defense(&b, p);
                new(candidate(OUTPOST, p.0, p.1, 0, 0.15 * pressure + 600.0 * truck * h / 10.0, dd * 0.8, format!("vor der Feindbasis, {} Wirtschaftswert und {} Lastwagen in 15 Kacheln", pressure as i32, truck)));
                break;
            }
        }
    }
    // Abwehr: Feinde an unseren Gebaeuden
    let mut targets: Vec<(i32, i32, i32)> = Vec::new();
    for &(x, y, w) in b.enemy.iter() {
        if b.own_bld.iter().any(|g| d((g.0, g.1), (x, y)) <= 14.0) { targets.push((x, y, w)); }
    }
    if !targets.is_empty() {
        let n = targets.len() as i32;
        let m = (targets.iter().map(|e| e.0).sum::<i32>() / n, targets.iter().map(|e| e.1).sum::<i32>() / n);
        let fw: i32 = targets.iter().map(|e| e.2).sum();
        let threatened: f64 = b.own_bld.iter().filter(|g| d((g.0, g.1), m) <= 14.0).map(|g| g.2 as f64).sum();
        let k = candidate(DEFENSE, m.0, m.1, 0, threatened.max(fw as f64 * ORE_PER_KW), fw as f64 * 1.2 / 1.5, format!("{} Feindfahrzeuge (Kampfkraft {}) an der Kolonie", n, fw));
        cands.push(k);
    }
    let _ = l;
    cands
}
