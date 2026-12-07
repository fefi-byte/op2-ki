//! Eine Mission fuehren: Phase 0 Anmarsch, 1 Wirken (angreifen bzw. halten), 2 Rueckzug. Abbruch unter missionRueck des
//! Startwerts oder bei Uebermacht vor Ort; Halten weicht aus und kommt spaeter wieder (neue Wahl).
use super::*;

fn d2(a: (i32, i32), b: (i32, i32)) -> i32 { wrap_dx(a.0 - b.0).pow(2) + (a.1 - b.1).pow(2) }

/// Fahren wie die C++-KI: die Gruppe bekommt ein Wach-Rechteck am Ziel und faehrt selbst hin (Einzelbefehle an Fahrzeuge
/// einer Kampfgruppe ueberschreibt die Gruppe). Neu gesetzt bei neuem Ziel oder alle 2000 Ticks.
fn drive(world: &mut dyn World, z: &mut State, i: usize, t: i32, target: (i32, i32)) {
    let g = z.miss_group[i];
    let new = z.miss_order[i] == 0 || t - z.miss_order[i] >= 2000;
    if !new { return; }
    let r = Rect::new(engine(world, z, target.0 - 2, target.1 - 2), engine(world, z, target.0 + 2, target.1 + 2));
    let area = Rect::new(engine(world, z, target.0 - 6, target.1 - 6), engine(world, z, target.0 + 6, target.1 + 6));
    guards(world, g, r, &[area], 1);
    z.miss_order[i] = t;
}

/// Angreifen wie angriffZielSetzen: DoAttack faehrt nicht in Reichweite. Wer eine Bedrohung in Reichweite hat, schiesst
/// auf sie; wer das Ziel in Reichweite hat, greift es an; die anderen fahren bis knapp in Reichweite heran.
fn attack(world: &mut dyn World, z: &mut State, i: usize, target: Id) {
    let g = z.miss_group[i];
    let mut threat: Vec<Id> = Vec::new();
    for p in 0..world.NoPlayers() {
        if p == z.player || world.IsAlliedTo(z.player, p) { continue; }
        for u in world.PlayerVehicleEnum(p) { if world.IsLive(u) && combat_value(world, u) > 0 { threat.push(u); } }
        for u in world.PlayerBuildingEnum(p, mapGuardPost) { if world.IsLive(u) { threat.push(u); } }
    }
    let target_loc = world.Location(target);
    for v in world.GroupEnumerator(g) {
        if !world.IsLive(v) || !fighters(world, v) { continue; }
        let act = world.GetCurAction(v);
        if act != moDone && act != moMove { continue; }
        let wi = world.GetWeapon(v);
        let reach = if world.GetWeaponRange(wi, z.player) > 0 { world.GetWeaponRange(wi, z.player) } else { 4 };
        let vl = world.Location(v);
        let mut best = (reach + 1) * (reach + 1) + 1; let mut bi: Option<Id> = None;
        for &b in threat.iter() {
            let bl = world.Location(b); let d = distance2(world, vl.x, vl.y, bl.x, bl.y);
            if d < best { best = d; bi = Some(b); }
        }
        if let Some(b) = bi { if act == moMove || !world.IsBusy(v) { world.DoAttack(v, b); } continue; }
        let d2 = distance2(world, vl.x, vl.y, target_loc.x, target_loc.y);
        if d2 <= (reach + 1) * (reach + 1) { if act == moMove || !world.IsBusy(v) { world.DoAttack(v, target); } continue; }
        if act != moDone || world.IsBusy(v) { continue; }
        let d = (d2 as f64).sqrt(); let f = (d - (reach - 1) as f64) / d;
        let there = wrap_loc(z, Loc::new(vl.x + ((wrap_dx(target_loc.x - vl.x) as f64) * f + 0.5) as i32, vl.y + (((target_loc.y - vl.y) as f64) * f + 0.5) as i32));
        world.DoMove(v, there);
    }
}

/// Feind-Kampfkraft in r Kacheln um o
fn enemy_at(world: &mut dyn World, z: &State, o: (i32, i32), r: i32) -> i32 {
    let mut s = 0;
    for p in 0..world.NoPlayers() {
        if p == z.player || world.IsAlliedTo(z.player, p) { continue; }
        for u in world.PlayerVehicleEnum(p) {
            if !world.IsLive(u) { continue; }
            let w = combat_value(world, u); if w <= 0 { continue; }
            let lo = world.Location(u); if d2((ed_x(world, z, lo), ed_y(world, z, lo)), o) <= r * r { s += w; }
        }
        for u in world.PlayerBuildingEnum(p, mapGuardPost) {
            if !world.IsLive(u) { continue; }
            let lo = world.Location(u); if d2((ed_x(world, z, lo), ed_y(world, z, lo)), o) <= r * r { s += combat_value(world, u); }
        }
    }
    s
}

/// Naechstes lohnendes Wirtschaftsziel in 10 Kacheln (fuer den Ueberfall nach dem ersten Ziel)
fn next_target(world: &mut dyn World, z: &State, o: (i32, i32)) -> Option<(Id, (i32, i32))> {
    let mut best: Option<(i32, Id, (i32, i32))> = None;
    for p in 0..world.NoPlayers() {
        if p == z.player || world.IsAlliedTo(z.player, p) { continue; }
        for u in world.PlayerVehicleEnum(p) {
            if !world.IsLive(u) || world.GetType(u) != mapCargoTruck { continue; }
            let lo = world.Location(u); let q = (ed_x(world, z, lo), ed_y(world, z, lo));
            let dd = d2(q, o); if dd <= 100 && best.map_or(true, |b| dd < b.0) { best = Some((dd, u, q)); }
        }
        for &ty in [mapCommonOreMine, mapRareOreMine, mapCommonOreSmelter, mapRareOreSmelter, mapTokamak, mapMHDGenerator, mapSolarPowerArray, mapGeothermalPlant, mapCommonStorage, mapAgridome].iter() {
            for u in world.PlayerBuildingEnum(p, ty) {
                if !world.IsLive(u) { continue; }
                let lo = world.Location(u); let q = (ed_x(world, z, lo), ed_y(world, z, lo));
                let dd = d2(q, o); if dd <= 100 && best.map_or(true, |b| dd < b.0) { best = Some((dd, u, q)); }
            }
        }
    }
    best.map(|b| (b.1, b.2))
}

/// Ein Takt der Mission auf Platz i
pub fn mission_step(world: &mut dyn World, z: &mut State, i: usize, t: i32) {
    let kind = z.miss_kind[i]; let g = z.miss_group[i];
    let (combat_val, ore, pos, n) = groups_situation(world, z, g);
    let place = (z.miss_x[i], z.miss_y[i]);
    if n == 0 { finish(world, z, i, t, "keine Fahrzeuge mehr", true); return; }
    // Rueckzug: Verluste oder Uebermacht vor Ort
    if z.miss_phase[i] < 2 {
        let enemy = enemy_at(world, z, pos, 10);
        let back = par(z.player).mission_back;
        let reason = if (ore as f64) < back * z.miss_start[i] as f64 { Some(format!("nur noch {} von {} Erzwert", ore, z.miss_start[i])) }
                    else if enemy as f64 > combat_val as f64 * if kind == DECISION { 1.6 } else { 1.3 } { Some(format!("Uebermacht vor Ort: Feind {} gegen eigene {}", enemy, combat_val)) }
                    else if kind == RAID && z.miss_phase[i] == 1 && t - z.miss_since[i] > 8000 { Some("Ueberfall dauert vor Ort zu lange".to_string()) }
                    else if kind == DECISION && z.miss_phase[i] == 1 && t - z.miss_since[i] > 20000 { Some("Entscheidungsschlag kommt vor Ort nicht voran".to_string()) }
                    else if z.miss_phase[i] == 0 && t - z.miss_since[i] > 20000 { Some("Anmarsch dauert zu lange".to_string()) }
                    else if kind == DEFENSE && t - z.miss_since[i] > 6000 { Some("Abwehr nach 6000 Ticks neu bewerten".to_string()) }
                    else { None };
        if let Some(cause) = reason {
            z.miss_phase[i] = 2; z.miss_order[i] = 0; z.miss_since[i] = t;   // ab jetzt zaehlt die Rueckzugsfrist
            notify(world, z, "kampf", mapLynx, pos.0, pos.1, &format!("Mission {} ({}): Rueckzug -- {}", i, kind_name(kind), cause));
        }
    }
    match z.miss_phase[i] {
        0 => {
            // Anmarsch; Ueberfall/Entscheidung/Abwehr: bis 7 Kacheln ans Ziel, Halten: an den Ort
            let target_loc = z.miss_target[i];
            let target = if target_loc != 0 && world.IsLive(target_loc) { let lo = world.Location(target_loc); (ed_x(world, z, lo), ed_y(world, z, lo)) } else { place };
            let near = if matches!(kind, RAID | DECISION | DEFENSE) { 49 } else { 16 };
            // Ziel unterwegs gefallen: gleich wirken (naechstes Ziel oder Rueckzug)
            let fallen = matches!(kind, RAID | DECISION) && (target_loc == 0 || !world.IsLive(target_loc));
            if fallen || d2(pos, target) <= near {
                let approach = t - z.miss_since[i];
                z.miss_phase[i] = 1; z.miss_order[i] = 0; z.miss_since[i] = t;   // Fristen vor Ort zaehlen ab der Ankunft
                if matches!(kind, HOLD_ORE | HOLD_PASS | OUTPOST) {
                    let r = Rect::new(engine(world, z, place.0 - 2, place.1 - 2), engine(world, z, place.0 + 2, place.1 + 2));
                    let cause = Rect::new(engine(world, z, place.0 - 7, place.1 - 7), engine(world, z, place.0 + 7, place.1 + 7));
                    guards(world, g, r, &[cause], 1);
                }
                notify(world, z, "kampf", mapLynx, pos.0, pos.1, &format!("Mission {} ({}): angekommen nach {} Ticks mit {} Fahrzeugen", i, kind_name(kind), approach, n));
            } else { drive(world, z, i, t, target); }
        }
        1 => match kind {
            RAID | DECISION => {
                let target_loc = z.miss_target[i];
                if target_loc != 0 && world.IsLive(target_loc) && world.OwnerID(target_loc) != z.player { attack(world, z, i, target_loc); return; }
                if kind == RAID {
                    if let Some((u, q)) = next_target(world, z, pos) {
                        z.miss_target[i] = u; z.miss_x[i] = q.0; z.miss_y[i] = q.1;
                        let ty = world.GetType(u); let nm = name(world, ty);
                        notify(world, z, "kampf", mapLynx, q.0, q.1, &format!("Mission {} (Ueberfall): Ziel zerstoert -- weiter auf {} bei {},{}", i, nm, q.0, q.1));
                        return;
                    }
                }
                z.miss_phase[i] = 2; z.miss_order[i] = 0;
                notify(world, z, "kampf", mapLynx, pos.0, pos.1, &format!("Mission {} ({}): Ziel zerstoert -- Rueckzug mit {} Fahrzeugen", i, kind_name(kind), n));
            }
            DEFENSE => {
                // naechsten Feind an der Kolonie angreifen; keiner mehr -> fertig
                let mut best: Option<(i32, Id)> = None;
                for p in 0..world.NoPlayers() {
                    if p == z.player || world.IsAlliedTo(z.player, p) { continue; }
                    for u in world.PlayerVehicleEnum(p) {
                        if !world.IsLive(u) || combat_value(world, u) <= 0 { continue; }
                        let lo = world.Location(u); let q = (ed_x(world, z, lo), ed_y(world, z, lo));
                        let dd = d2(q, place); if dd <= 18 * 18 && best.map_or(true, |b| dd < b.0) { best = Some((dd, u)); }
                    }
                }
                match best { Some((_, u)) => attack(world, z, i, u), None => finish(world, z, i, t, "Kolonie frei", false) }
            }
            _ => {}   // Halten: die Gruppe bewacht den Ort (DoGuardRect); das Gefecht fuehrt gefecht::fuehren
        },
        _ => {
            let home = pool_point(world, z);
            let unsuccessful = (ore as f64) < 0.8 * z.miss_start[i] as f64;
            if d2(pos, home) <= 64 { finish(world, z, i, t, "zurueck am Sammelpunkt", unsuccessful); }
            else if z.miss_phase[i] == 2 && t - z.miss_since[i] > 3000 { finish(world, z, i, t, "Rueckzugsfrist abgelaufen (Rest faehrt zum Sammelpunkt)", unsuccessful); }
            else { drive(world, z, i, t, home); }
        }
    }
}
