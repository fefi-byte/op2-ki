//! Zwecke je Basis (op2-ki#8, Mehrbasen 2): statt eines Typs oder einer Rolle hat jede Basis **Zwecke** -- Erz, Platz,
//! Front, Zuflucht --, mehrere zugleich, aus der Lage berechnet und veraenderlich. Gerechnet wird in **Erzwert im
//! Planungshorizont** (PAR horizont, dieselbe Waehrung wie Bauwahl, Kampf und Gruendung); Anteile nur zur Anzeige.
//!
//! | Zweck | woraus | Wert |
//! |---|---|---|
//! | Erz | laufende Routen der Basis, Ertrag je Route wie die Bilanz (gemessen/gelernt, sonst aus dem Weg), Seltenerz doppelt | Foerderung im Horizont |
//! | Platz | Kolonie-Gebaeude der Basis (Wohnen, Labore, Fabriken, Versorgung) | Erz + 2 x Seltenerz ihrer Kosten |
//! | Front | Bedrohung am Ort (Feindarmee in der Naehe, Naehe der Feindbasis) | geschuetzter Wert dahinter x Bedrohung |
//! | Zuflucht | Gefaehrdung der Startbasis gegen die hier (Belagerung; Lava/Blight sieht die Welt nicht) | Kolonie-Wert x Unterschied |
//!
//! Tempo: Erz, Platz, Zuflucht gleitend (~5000 Ticks); Front steigt sofort und klingt langsam ab (~20 000 Ticks).
//! Schutz vor Ausreissern: Front hoechstens der geschuetzte Wert, Zuflucht hoechstens der Kolonie-Wert (gemessene Werte).
//! Mission: ein vorgegebener Zweck (`Basis.zweckVorgabe`) bekommt mindestens ZWECK_MIN_ANTEIL am Basiswert.
//!
//! Die Zwecke wirken **nur als Gewichte** (Personal #10, Verteidigung #11, Aufgabe #12) ueber `basisWert`/`basisAnteil`;
//! die Bauwahl bleibt unberuehrt. Gerechnet je Spur-Takt, spielerweit (sieht alle Einheiten), schreibt nur eigene Felder
//! (`Basis.zweck*`) -- das Spiel aendert sich dadurch nicht. Spur-Zeile `"art":"basis"`.
use super::*;

/// Zwecke (Index in `Basis.zweck`)
pub const PURPOSE_ORE: usize = 0;
pub const PURPOSE_SITE: usize = 1;
pub const PURPOSE_FRONT: usize = 2;
pub const PURPOSE_REFUGE: usize = 3;
pub const PURPOSE_NAMES: [&str; 4] = ["erz", "platz", "front", "zuflucht"];

/// Glaettung von Erz, Platz, Zuflucht (Ticks) und Abklingen der Front (Ticks)
pub const PURPOSE_SMOOTHING: f64 = 5000.0;
pub const FRONT_DECAY: f64 = 20000.0;
/// Obergrenze der Front als Vielfaches des geschuetzten (gemessenen) Werts -- auch die abklingende Front faellt, wenn die
/// Basis ihre Werte verliert
pub const FRONT_LIMIT: f64 = 1.0;
/// Umkreis (Kacheln), in dem Feind- und eigene Kampfkraft fuer die Bedrohung am Ort zaehlen
pub const THREAT_RADIUS: i32 = 40;
/// Grundwiderstand einer Basis (Erzwert), damit ein einzelner Spaeher keine volle Bedrohung ist
pub const THREAT_BASE: f64 = 1000.0;
/// Bis zu dieser Entfernung (Kacheln) zaehlt die Naehe einer Feindbasis; ganz nah = halbe Bedrohung
pub const ENEMY_BASE_VICINITY: i32 = 80;
/// Mindestanteil eines Zwecks aus dem Missionsbefehl am Basiswert
pub const PURPOSE_MIN_SHARE: f64 = 0.5;

/// Kolonie-Gebaeude fuer den Zweck Platz
const SITE_TYPES: [i32; 19] = [mapResidence, mapReinforcedResidence, mapAdvancedResidence, mapBasicLab, mapStandardLab, mapAdvancedLab,
    mapStructureFactory, mapVehicleFactory, mapConsumerFactory, mapArachnidFactory, mapAgridome, mapMedicalCenter, mapNursery,
    mapUniversity, mapRecreationFacility, mapForum, mapDIRT, mapGORF, mapSpaceport];

/// Zwecke der Basis k (Erzwert im Horizont) mit dem Zuschlag aus der Missionsvorgabe
pub fn purposes(z: &State, k: usize) -> [f64; 4] {
    if k >= count_bases(z) { return [0.0; 4]; }
    let b = &z.bases[k]; let mut w = b.purpose;
    if b.purpose_preset > 0 { w[(b.purpose_preset as usize - 1).min(3)] += b.purpose_min; }
    w
}

/// Wert der Basis k (Summe der Zwecke, Erzwert im Horizont)
pub fn base_value(z: &State, k: usize) -> f64 { purposes(z, k).iter().sum() }

/// Anteil der Basis k am Gesamtwert aller Basen des Spielers (0..1; ohne Wert gleich verteilt)
pub fn base_share(z: &State, k: usize) -> f64 {
    let n = count_bases(z);
    if k >= n { return 0.0; }
    let g: f64 = (0..n).map(|j| base_value(z, j)).sum();
    if g > 0.0 { base_value(z, k) / g } else { 1.0 / n as f64 }
}

/// Gewicht der Basis k fuers Personal (op2-ki#10, Plan 01.12.): ihr Wert gegen den Wert der Startbasis, begrenzt auf
/// 1 +- `spanne` (Startbasis = Massstab, Gewicht 1: Bauwahl, Lage und Ausbildung rechnen weiter mit den Raengen der Startbasis,
/// die Reihenfolge der Gebaeude aller Basen ist dieselbe wie mit Gewichten um den Mittelwert). Nur eine Basis: 1. Ein
/// Basis ohne gemessenen Wert (neu, Schmelze laeuft noch nicht): 1. Ein Missionsbefehl (befohlene Basis) gilt mindestens so viel wie die Startbasis (Mindestgewicht 1) -- editor#7: sonst legte
/// die Rangliste die Strukturfabrik der befohlenen Basis immer wieder still.
pub fn personal_weight(z: &State, k: usize, span: f64) -> f64 {
    let n = count_bases(z);
    if k == 0 || n <= 1 || k >= n || span <= 0.0 { return 1.0; }
    let (w0, wk) = (base_value(z, 0), base_value(z, k));
    // noch ohne gemessenen Wert (in Gruendung, oder Schmelze/Mine laufen noch nicht -- der Erz-Zweck kommt erst aus laufenden
    // Routen): neutral 1. Sonst legte die Rangliste die Schmelze einer neuen Basis still, und sie bekam nie einen Wert.
    let mut g = if z.bases[k].founding != 1 || wk <= 0.0 { 1.0 }
        else if w0 > 0.0 { (wk / w0).clamp(1.0 - span, 1.0 + span) } else { 1.0 + span };
    if ordered(z, k) { g = g.max(1.0); }
    g
}

/// Ist die Basis k ein befohlener Aussenposten der Mission (Auftrag N, modus::setzePosten)?
fn ordered(z: &State, k: usize) -> bool {
    let b = &z.bases[k];
    b.kind == BASE_POST && b.second > 0 && (b.second as usize) <= super::second_base::MAX_SB
        && super::second_base::zb(z.player, b.second as usize - 1).job > 0
}

/// Anteile der Zwecke am Wert der Basis k (0..1)
pub fn purpose_shares(z: &State, k: usize) -> [f64; 4] {
    let w = base_value(z, k);
    let (mut a, v) = ([0.0; 4], purposes(z, k));
    if w > 0.0 { for i in 0..4 { a[i] = v[i] / w; } }
    a
}

/// Zweck aus dem Missionsbefehl vorgeben (Mindestgewicht); `zweck` = ZWECK_* oder None
pub fn purpose_preset(z: &mut State, k: usize, purpose: Option<usize>) {
    if k < MAX_BASES { z.bases[k].purpose_preset = purpose.map(|i| i as i32 + 1).unwrap_or(0); }
}

/// Mitte der Basis k (Startbasis aus dem Zustand, ausserhalb der Basis-Schleife)
fn middle(z: &State, k: usize) -> (i32, i32) { if k == 0 { (z.bx, z.by) } else { (z.bases[k].bx, z.bases[k].by) } }

/// Naechste Basis zu (x, y): Gebaeude gehoeren der naechsten Basis in ihrem Gebiet, sonst der Startbasis
pub fn next_base(z: &State, x: i32, y: i32) -> usize {
    let (mut best, mut bd) = (0usize, i32::MAX);
    for k in 0..count_bases(z) {
        let (mx, my) = middle(z, k);
        let d = wrap_dx(x - mx).pow(2) + (y - my).pow(2);
        // ein ruhender Eintrag der automatischen Zweitbasis (aufgegeben, op2-ki#12, oder Gruendung abgebrochen) besitzt nichts
        if k > 0 && z.bases[k].kind == BASE_SECOND && z.bases[k].founding == 0 { continue; }
        if d < bd && (k == 0 || d <= super::second_base::AREA_RADIUS.pow(2)) { best = k; bd = d; }
    }
    best
}

/// Erzwert einer Einheit (Erz + 2 x Seltenerz, beim Fahrzeug mit Waffe)
fn ore_value(world: &mut dyn World, u: Id) -> f64 {
    let p = world.OwnerID(u); let t = world.GetType(u);
    let mut w = (world.GetOreCost(t, p) + 2 * world.GetRareOreCost(t, p)) as f64;
    if world.IsVehicle(u) || t == mapGuardPost {
        let weapon = world.GetWeapon(u);
        if weapon > 0 && weapon < 128 { w += (world.GetOreCost(weapon, p) + 2 * world.GetRareOreCost(weapon, p)) as f64; }
    }
    w.max(1.0)
}

fn combat_typ(t: i32) -> bool { t == mapLynx || t == mapPanther || t == mapTiger || t == mapScorpion }

/// Momentaufnahme der Feindlage fuer die Bedrohung: Kampffahrzeuge (x, y, Erzwert) und Feindbasen (x, y)
struct EnemyPicture { army: Vec<(i32, i32, f64)>, bases: Vec<(i32, i32)> }

fn enemy_picture(world: &mut dyn World, z: &State) -> EnemyPicture {
    let mut f = EnemyPicture { army: Vec::new(), bases: Vec::new() };
    for p in 0..world.NoPlayers() {
        if p == z.player || world.IsAlliedTo(z.player, p) { continue; }
        for u in world.PlayerVehicleEnum(p) {
            if !world.IsLive(u) || !combat_typ(world.GetType(u)) { continue; }
            let lo = world.Location(u); let w = ore_value(world, u);
            f.army.push((ed_x(world, z, lo), ed_y(world, z, lo), w));
        }
        for typ in [mapCommandCenter, mapStructureFactory, mapVehicleFactory] {
            for u in world.PlayerBuildingEnum(p, typ) {
                if world.IsLive(u) { let lo = world.Location(u); f.bases.push((ed_x(world, z, lo), ed_y(world, z, lo))); }
            }
        }
    }
    f
}

/// Gewichtete Summe (Naehe 1 - d/R) von Werten im Umkreis R um (x, y)
fn near_sum(pts: &[(i32, i32, f64)], x: i32, y: i32) -> f64 {
    let r = THREAT_RADIUS as f64;
    pts.iter().map(|&(px, py, w)| { let d = ((wrap_dx(px - x).pow(2) + (py - y).pow(2)) as f64).sqrt(); if d < r { w * (1.0 - d / r) } else { 0.0 } }).sum()
}

/// Bedrohung am Ort (0..1) und naechste Feindstellung
fn threat(f: &EnemyPicture, own: &[(i32, i32, f64)], x: i32, y: i32) -> (f64, Option<(i32, i32)>) {
    let enemy_near = near_sum(&f.army, x, y);
    let own_near = near_sum(own, x, y);
    let army = enemy_near / (enemy_near + own_near + THREAT_BASE);
    let next = f.bases.iter().copied().min_by_key(|&(bx, by)| wrap_dx(bx - x).pow(2) + (by - y).pow(2));
    let place = next.map(|(bx, by)| {
        let d = ((wrap_dx(bx - x).pow(2) + (by - y).pow(2)) as f64).sqrt();
        0.5 * (1.0 - d / ENEMY_BASE_VICINITY as f64).clamp(0.0, 1.0)
    }).unwrap_or(0.0);
    // Richtung des Feindes: naechste Feindbasis, sonst der naechste Feindtrupp
    let spot = next.or_else(|| f.army.iter().min_by_key(|&&(ax, ay, _)| wrap_dx(ax - x).pow(2) + (ay - y).pow(2)).map(|&(ax, ay, _)| (ax, ay)));
    (army.max(place).clamp(0.0, 1.0), spot)
}

/// Bedrohung (0..1) an beliebigen Orten wie fuer die Zwecke (Feindarmee im Umkreis gegen die eigene Kraft dort, Naehe der
/// Feindbasis) -- fuer den Gruendungsplaner (op2-ki#7): Verlustchance einer Basis an einem Kandidaten-Ort
pub fn threat_at(world: &mut dyn World, z: &State, places: &[(i32, i32)]) -> Vec<f64> {
    let p = z.player;
    let mut own: Vec<(i32, i32, f64)> = Vec::new();
    for u in world.PlayerVehicleEnum(p) {
        if world.IsLive(u) && combat_typ(world.GetType(u)) { let lo = world.Location(u); let w = ore_value(world, u); own.push((ed_x(world, z, lo), ed_y(world, z, lo), w)); }
    }
    for u in world.PlayerBuildingEnum(p, mapGuardPost) {
        if world.IsLive(u) { let lo = world.Location(u); let w = ore_value(world, u); own.push((ed_x(world, z, lo), ed_y(world, z, lo), w)); }
    }
    let fb = enemy_picture(world, z);
    places.iter().map(|&(x, y)| threat(&fb, &own, x, y).0).collect()
}

/// Liegt Basis a (Mitte) zwischen Basis b und dem Feind (Engstelle): a naeher am Feind als b, a naeher an b als der Feind,
/// und der Weg b -> Feind fuehrt grob ueber a (Winkel unter ~45 Grad)
fn lies_before(a: (i32, i32), b: (i32, i32), enemy: (i32, i32)) -> bool {
    let d2 = |p: (i32, i32), q: (i32, i32)| (wrap_dx(p.0 - q.0).pow(2) + (p.1 - q.1).pow(2)) as f64;
    if d2(a, enemy) >= d2(b, enemy) || d2(a, b) >= d2(b, enemy) { return false; }
    let (ux, uy) = ((a.0 - b.0) as f64, (a.1 - b.1) as f64);
    let (vx, vy) = ((enemy.0 - b.0) as f64, (enemy.1 - b.1) as f64);
    let n = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt();
    n > 0.0 && (ux * vx + uy * vy) / n > 0.7
}

/// Zwecke aller Basen neu rechnen (je Spur-Takt, ausserhalb der Basis-Schleife, Startbasis im Zustand)
pub fn purposes_compute(world: &mut dyn World, z: &mut State) {
    if z.active_base != 0 { return; }
    let t = world.Tick();
    let n = count_bases(z);
    let p = z.player;
    let horizon = par(p).horizon / 1000.0;
    // Erz: Ertrag der laufenden Routen der Basis (Startbasis im Zustand, die anderen in z.basen) wie die Bilanz (planung/lage.rs):
    // je Route der gemessene Zufluss je Route oder der gelernte Ertrag, mindestens die Schaetzung aus dem Weg Mine -> Schmelze.
    // (zuflussErz ist netto -- Ausgaben abgezogen -- und taugt allein nicht als Foerderung.) Seltenerz zaehlt doppelt.
    let mut routes: Vec<Vec<(Id, Id)>> = vec![Vec::new(); n]; let mut rare: Vec<Vec<(Id, Id)>> = vec![Vec::new(); n];
    for k in 0..n {
        let (mi, si, rare_mine, rare_smelter) = if k == 0 { (z.mines_id, z.smelter_id, z.rare_mine_id, z.rare_smelter_id) }
            else { let b = &z.bases[k]; (b.mines_id, b.smelter_id, b.rare_mine_id, b.rare_smelter_id) };
        for i in 0..mi.len() { if mi[i] != 0 && si[i] != 0 && world.IsLive(mi[i]) && world.IsLive(si[i]) { routes[k].push((mi[i], si[i])); } }
        for i in 0..rare_mine.len() { if rare_mine[i] != 0 && rare_smelter[i] != 0 && world.IsLive(rare_mine[i]) && world.IsLive(rare_smelter[i]) { rare[k].push((rare_mine[i], rare_smelter[i])); } }
    }
    let (re, rs) = (routes.iter().map(|r| r.len()).sum::<usize>(), rare.iter().map(|r| r.len()).sum::<usize>());
    let measured_per = if re > 0 { z.inflow_ore / re as f64 } else { 0.0 };
    let per_route = |world: &mut dyn World, (m, s): (Id, Id)| {
        let (ml, sl) = (world.Location(m), world.Location(s));
        let d = ((wrap_dx(ml.x - sl.x).pow(2) + (ml.y - sl.y).pow(2)) as f64).sqrt();
        let estimated = (2.0 * 500.0 * 1000.0 / (300.0 + 60.0 * d)).min(1400.0);
        measured_per.max(z.ore_per_route_learned).max(estimated)
    };
    let mut ore = [0.0f64; MAX_BASES];
    for k in 0..n {
        let mut e = 0.0;
        for &r in &routes[k] { e += per_route(world, r); }
        for &r in &rare[k] { e += 2.0 * if z.inflow_rare > 0.0 && rs > 0 { z.inflow_rare / rs as f64 } else { per_route(world, r) / 2.0 }; }
        ore[k] = e * horizon;
    }
    // Platz: Kolonie-Gebaeude je Basis; dazu eigene Kampfkraft (Fahrzeuge, Wachtuerme) fuer die Bedrohung
    let mut site = [0.0f64; MAX_BASES];
    for typ in SITE_TYPES {
        for u in world.PlayerBuildingEnum(p, typ) {
            if !world.IsLive(u) { continue; }
            let lo = world.Location(u); let k = next_base(z, ed_x(world, z, lo), ed_y(world, z, lo));
            site[k] += ore_value(world, u);
        }
    }
    let mut own: Vec<(i32, i32, f64)> = Vec::new();
    for u in world.PlayerVehicleEnum(p) {
        if world.IsLive(u) && combat_typ(world.GetType(u)) { let lo = world.Location(u); let w = ore_value(world, u); own.push((ed_x(world, z, lo), ed_y(world, z, lo), w)); }
    }
    for u in world.PlayerBuildingEnum(p, mapGuardPost) {
        if world.IsLive(u) { let lo = world.Location(u); let w = ore_value(world, u); own.push((ed_x(world, z, lo), ed_y(world, z, lo), w)); }
    }
    let fb = enemy_picture(world, z);
    // Glaetten (erste Messung: direkt)
    let a = (TRACE_CYCLE as f64 / PURPOSE_SMOOTHING).min(1.0);
    let decay = 1.0 - (TRACE_CYCLE as f64 / FRONT_DECAY).min(1.0);
    let smooth = |old: f64, new: f64, first: bool| if first { new } else { old + a * (new - old) };
    for k in 0..n {
        let first = z.bases[k].purpose_since == 0;
        let b = &mut z.bases[k];
        b.purpose[PURPOSE_ORE] = smooth(b.purpose[PURPOSE_ORE], ore[k], first);
        b.purpose[PURPOSE_SITE] = smooth(b.purpose[PURPOSE_SITE], site[k], first);
    }
    // gemessener Wert je Basis (Erz + Platz): Grundlage und Obergrenze fuer Front und Zuflucht
    let measured: Vec<f64> = (0..n).map(|k| z.bases[k].purpose[PURPOSE_ORE] + z.bases[k].purpose[PURPOSE_SITE]).collect();
    let centers: Vec<(i32, i32)> = (0..n).map(|k| middle(z, k)).collect();
    let threats: Vec<(f64, Option<(i32, i32)>)> = centers.iter().map(|&(x, y)| threat(&fb, &own, x, y)).collect();
    // Gefaehrdung der Startbasis gleitend fuer den Gruendungsplaner (Anlaesse Ausweichen/Front, op2-ki#23; nur gemerkt)
    super::founding::siege_measure(p, t, threats[0].0);
    for k in 0..n {
        // Front: was die Basis schuetzt (sich selbst + Basen, vor denen sie zum Feind hin liegt) x Bedrohung, hoechstens der
        // geschuetzte Wert
        let mut protected = measured[k];
        if let Some(enemy) = threats[k].1 {
            for j in 0..n { if j != k && lies_before(centers[k], centers[j], enemy) { protected += measured[j]; } }
        }
        let front = (protected * threats[k].0).min(protected);
        // Zuflucht: Kolonie-Wert der Startbasis x (Gefaehrdung daheim - hier), hoechstens der Kolonie-Wert
        let colony = z.bases[0].purpose[PURPOSE_SITE];
        // (nur gegruendete Basen: ein Eintrag ohne Kommandozentrale ist noch keine Zuflucht)
        let refuge = if k == 0 || z.bases[k].founding == 0 { 0.0 } else { (colony * (threats[0].0 - threats[k].0).max(0.0)).min(colony) };
        let first = z.bases[k].purpose_since == 0;
        let b = &mut z.bases[k];
        b.purpose[PURPOSE_FRONT] = if first { front } else { front.max(b.purpose[PURPOSE_FRONT] * decay).min(FRONT_LIMIT * protected) };
        b.purpose[PURPOSE_REFUGE] = smooth(b.purpose[PURPOSE_REFUGE], refuge, first);
        b.threat = threats[k].0;
        // Missionsvorgabe: Mindestanteil am Basiswert
        if b.purpose_preset > 0 {
            let i = (b.purpose_preset as usize - 1).min(3);
            let rest: f64 = (0..4).filter(|&j| j != i).map(|j| b.purpose[j]).sum();
            let min = rest * PURPOSE_MIN_SHARE / (1.0 - PURPOSE_MIN_SHARE);
            b.purpose_min = (min - b.purpose[i]).max(0.0);
        } else { b.purpose_min = 0.0; }
        if b.purpose_since == 0 { b.purpose_since = t.max(1); }
    }
}

/// Spur-Zeile "basis": je Basis Mitte, Gruendungsstand, Wert, Zwecke (Erzwert) und Anteile in Prozent, Bedrohung am Ort
pub fn trace_bases(world: &mut dyn World, z: &State) {
    let mut p = Buffer::default();
    p.f(&format!("{{\"t\":{},\"art\":\"basis\",\"p\":{},\"basen\":[", world.Tick(), z.player));
    for k in 0..count_bases(z) {
        let b = &z.bases[k]; let (x, y) = middle(z, k); let shares = purpose_shares(z, k); let v = purposes(z, k);
        p.f(&format!("{}{{\"nr\":{},\"x\":{},\"y\":{},\"gruendung\":{},\"wert\":{:.0},\"anteil\":{:.0},\"erz\":{:.0},\"platz\":{:.0},\"front\":{:.0},\"zuflucht\":{:.0},\
\"pz\":[{:.0},{:.0},{:.0},{:.0}],\"bedrohung\":{:.2},\"vorgabe\":\"{}\"{}}}",
            if k > 0 { "," } else { "" }, k, x, y, if k == 0 { 1 } else { b.founding }, base_value(z, k), 100.0 * base_share(z, k),
            v[0], v[1], v[2], v[3], 100.0 * shares[0], 100.0 * shares[1], 100.0 * shares[2], 100.0 * shares[3], b.threat,
            if b.purpose_preset > 0 { PURPOSE_NAMES[(b.purpose_preset as usize - 1).min(3)] } else { "" },
            // Anlass der Gruendung (Gruendungsplaner, op2-ki#7) -- nur wenn gesetzt, sonst bleibt die Zeile wie bisher
            if b.occasion > 0 { format!(",\"anlass\":\"{}\"", PURPOSE_NAMES[(b.occasion as usize - 1).min(3)]) } else { String::new() }));
    }
    p.raw("]}");
    p.write(world);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chokepoint() {
        // Feind rechts bei (100, 0); Basis a bei (50, 0) liegt vor b (0, 0), nicht umgekehrt; seitlich (0, 60) nicht
        assert!(lies_before((50, 0), (0, 0), (100, 0)));
        assert!(!lies_before((0, 0), (50, 0), (100, 0)));
        assert!(!lies_before((0, 60), (0, 0), (100, 0)));
    }
    #[test]
    fn threat_limits() {
        let f = EnemyPicture { army: vec![(10, 0, 5000.0)], bases: vec![(200, 0)] };
        let (b, spot) = threat(&f, &[], 0, 0);
        assert!(b > 0.5 && b < 1.0, "{b}");
        assert_eq!(spot, Some((200, 0)));
        let (b2, _) = threat(&f, &[(0, 0, 50000.0)], 0, 0);
        assert!(b2 < b, "eigene Kraft senkt die Bedrohung");
        let empty = EnemyPicture { army: vec![], bases: vec![] };
        assert_eq!(threat(&empty, &[], 0, 0), (0.0, None));
    }
    #[test]
    fn personal_weight_the_bases() {
        // op2-ki#10: Startbasis = 1, andere nach Wert gegen die Startbasis, begrenzt auf 1 +- Spanne; nur eine Basis: 1
        let mut z = State::null();
        z.count_bases = 1;
        assert_eq!(personal_weight(&z, 0, 0.3), 1.0);
        z.count_bases = 3;
        z.bases[0].purpose = [1000.0, 1000.0, 0.0, 0.0];
        z.bases[1].purpose = [3000.0, 0.0, 0.0, 0.0];
        z.bases[2].purpose = [100.0, 0.0, 0.0, 0.0];
        z.bases[1].founding = 1; z.bases[2].founding = 1;
        assert_eq!(personal_weight(&z, 0, 0.3), 1.0);
        assert!((personal_weight(&z, 1, 0.3) - 1.3).abs() < 1e-9);
        assert!((personal_weight(&z, 2, 0.3) - 0.7).abs() < 1e-9);
        z.bases[2].purpose = [1800.0, 0.0, 0.0, 0.0];
        assert!((personal_weight(&z, 2, 0.3) - 0.9).abs() < 1e-9);
        // noch ohne Wert oder in Gruendung: neutral
        z.bases[2].purpose = [0.0; 4];
        assert_eq!(personal_weight(&z, 2, 0.3), 1.0);
        z.bases[1].founding = 0;
        assert_eq!(personal_weight(&z, 1, 0.3), 1.0);
        z.bases[1].founding = 1;
        // Spanne 0: alle gleich
        assert_eq!(personal_weight(&z, 1, 0.0), 1.0);
    }
    #[test]
    fn shares_and_preset() {
        let mut z = State::null();
        z.count_bases = 2;
        z.bases[0].purpose = [600.0, 400.0, 0.0, 0.0];
        z.bases[1].purpose = [1000.0, 0.0, 0.0, 0.0];
        assert!((base_share(&z, 1) - 0.5).abs() < 1e-9);
        assert!((purpose_shares(&z, 0)[PURPOSE_ORE] - 0.6).abs() < 1e-9);
        purpose_preset(&mut z, 1, Some(PURPOSE_FRONT));
        assert_eq!(z.bases[1].purpose_preset, 3);
        // Zuschlag zaehlt im Wert, bleibt aber ausserhalb der geglaetteten Zwecke
        z.bases[1].purpose_min = 1000.0;
        assert_eq!(purposes(&z, 1), [1000.0, 0.0, 1000.0, 0.0]);
        assert_eq!(z.bases[1].purpose[PURPOSE_FRONT], 0.0);
        assert!((purpose_shares(&z, 1)[PURPOSE_FRONT] - 0.5).abs() < 1e-9);
    }
}
