//! Erzbaken: Minen und Baken finden, Balken (Ertrag), beste freie Bake suchen.
use super::*;
use super::super::*;
use super::{TECH_RARE_ORE, VALUE_LYNX, BUILDING, ix, exy};

/// C++: int hoechsteEinheit()  (op2_ki.hpp:3229)
pub fn highest_unit(world: &mut dyn World) -> i32 {
    let n = world.highest_unit();
    if n > 0 && n < 4096 { n } else { 0 }
}

/// C++: bool mineAuf(const LOCATION& l)  (op2_ki.hpp:3235)
pub fn mine_on(world: &mut dyn World, l: Loc) -> bool {
    // ueber die Gebaeudelisten (wie jetzt C++): der LocationEnumerator des Spiels liefert eine Mine erst nach einer
    // unbekannten Weile (gemessen 2026-11-12: 840 Ticks lang nicht)
    // alle Minen, auch die einer anderen Basis des Spielers (in einer BasisWelt sieht die Basis nur ihre eigenen; sonst galt
    // die Bake unter der Mine der Zweitbasis als frei und die Startbasis schickte endlos Robo-Miner hin, op2-ki#29)
    for p in 0..world.NoPlayers() {
        for typ in [mapCommonOreMine, mapRareOreMine] {
            for u in super::super::base_world::without_sight(|| world.PlayerBuildingEnum(p, typ)) {
                if world.IsLive(u) { let m = world.Location(u); if m.x == l.x && m.y == l.y { return true; } }
            }
        }
    }
    false
}

/// C++: int bakenBalken(const Zustand& z, UnitEx& b, bool* bekannt = nullptr)  (op2_ki.hpp:3244)
// Ertrag einer Bake in Balken (1..3), wie ein Spieler ihn kennt: erst nach dem Vermessen; vorher die Erwartung 2.
// Engine: barYield 0 = Bar3, 1 = Bar2, 2 = Bar1.
pub fn beacons_bars(world: &mut dyn World, z: &State, b: &mut Id, known: Option<&mut bool>) -> i32 {
    let surveyed = (world.GetSurveyedBy(*b) & (1 << z.player)) != 0;
    if let Some(k) = known { *k = surveyed; }
    if !surveyed { return 2; }
    let y = world.GetBarYield(*b);
    if y == 0 { 3 } else if y == 1 { 2 } else if y == 2 { 1 } else { 2 }
}

pub(super) struct Search { f: BeaconsFind, ids: [i32; 64], nids: usize, next_unsurveyed: i32 }

// Lambda `pruefe` aus bakeSuchen.
pub(super) fn beacon_check(world: &mut dyn World, z: &State, ore_typ: i32, s: &mut Search, u: Id) {
    if world.GetType(u) != mapMiningBeacon { return; }
    for i in 0..s.nids { if s.ids[i] == u { return; } }
    if s.nids < 64 { s.ids[s.nids] = u; s.nids += 1; }
    s.f.seen += 1;
    if world.GetOreType(u) != ore_typ { return; }                         // 0 gewoehnlich, 1 Seltenerz
    s.f.common += 1;
    let l = world.Location(u);
    if mine_on(world, l) { return; }
    for i in 0..8 { if z.lock_beacon[i] == u && world.Tick() < z.lock_until[i] { return; } }
    // Missionsmodus: Minen nur im Umkreis minenUmkreis der Basis und hoechstens minenJeSorte je Sorte (die zweite Basis
    // erschliesst ihre Baken selbst, zweitbasis.rs)
    let pm = par(z.player);
    // op2-ki#27: braucht ein Befehl (Zweitbasis) Seltenerz und liegt keine Seltenerz-Bake im Umkreis, nimmt die Startbasis
    // jede freie (cAuto7Basis: die einzige liegt am Ort des befohlenen Postens -- dessen Schmelze uebernimmt die Mine spaeter,
    // routenSelten fuehrt jede Mine zur naechsten Seltenerz-Schmelze)
    let order = ore_typ == 1 && super::super::second_base::rare_for_order(world, z) > 0;
    if !order && (pm.mines_radius > 0.0 || pm.mines_per_sort > 0.0) {
        let (bx, by) = exy(world, z, l);
        let r2 = (pm.mines_radius * pm.mines_radius) as i32;
        if pm.mines_radius > 0.0 && distance2(world, bx, by, z.bx, z.by) > r2 { return; }
        if pm.mines_per_sort > 0.0 {
            let typ = if ore_typ == 1 { mapRareOreMine } else { mapCommonOreMine };
            let radius = if pm.mines_radius > 0.0 { r2 } else { 35 * 35 };
            let n = world.PlayerBuildingEnum(z.player, typ).into_iter().filter(|&m| { let ml = world.Location(m); let (mx, my) = exy(world, z, ml); distance2(world, mx, my, z.bx, z.by) <= radius }).count();
            if n as f64 >= pm.mines_per_sort { return; }
        }
    }
    s.f.free += 1;
    let mut known = false;
    let mut uu = u;
    let bars = beacons_bars(world, z, &mut uu, Some(&mut known));
    let (bx, by) = exy(world, z, l);
    let d = (distance2(world, bx, by, z.bx, z.by) as f64).sqrt();
    let mut value = bars as f64 * 1000.0 / (300.0 + 60.0 * d);       // Erz je Lastwagen und Zeit, relativ
    if z.enemy_bld != 0 {
        let df = (distance2(world, bx, by, z.enemy_x, z.enemy_y) as f64).sqrt();
        if df < d { value *= df / (if d > 1.0 { d } else { 1.0 }); }    // naeher am Feind: gefaehrdet
    }
    if value > s.f.value { s.f.value = value; s.f.best = u; s.f.bars = bars; }
    // vermessen nur, was nicht naeher am Feind liegt als an der eigenen Basis
    let enemy_side = z.enemy_bld != 0 && distance2(world, bx, by, z.enemy_x, z.enemy_y) < distance2(world, bx, by, z.bx, z.by);
    if !known && !enemy_side && distance2(world, bx, by, z.bx, z.by) < s.next_unsurveyed {
        s.next_unsurveyed = distance2(world, bx, by, z.bx, z.by);
        s.f.unsurveyed = u;
    }
}

/// C++: BakenFund bakeSuchen(const Zustand& z, int erzTyp = 0)  (op2_ki.hpp:3258)
// Beste freie Erz-Bake der Sorte `erzTyp` nach erwartetem Ertrag; dazu die naechste unvermessene Bake.
// Drei Wege, weil nicht sicher ist, welcher Aufzaehler Baken liefert: alle Einheitennummern, Rechteck, Umkreis.
pub fn beacon_search(world: &mut dyn World, z: &State, ore_typ: i32) -> BeaconsFind {
    let mut f = BeaconsFind::default();
    f.seen = 0; f.common = 0; f.free = 0; f.units = 0; f.bars = 0; f.value = -1.0;
    let mut s = Search { f, ids: [0; 64], nids: 0, next_unsurveyed: 1 << 30 };
    // Die Aufzaehler der Engine liefern Baken offenbar nicht -- darum zuerst alle Einheitennummern durchgehen.
    {
        let until = highest_unit(world);
        s.f.units = until;
        for id in 1..=until {
            let u: Id = id;
            if !world.IsLive(u) { continue; }
            beacon_check(world, z, ore_typ, &mut s, u);
        }
    }
    {
        let a = engine(world, z, 1, 1);
        let b = engine(world, z, z.width - 2, z.height - 2);
        let all = Rect::new(a, b);
        for u in world.InRectEnumerator(all) { beacon_check(world, z, ore_typ, &mut s, u); }
    }
    {
        let m = engine(world, z, z.bx, z.by);
        for u in world.InRangeEnumerator(m, 60) { beacon_check(world, z, ore_typ, &mut s, u); }
    }
    for i in 0..z.count_beacons as usize {
        let o = engine(world, z, z.beacons_x[i], z.beacons_y[i]);
        for u in world.LocationEnumerator(o) { beacon_check(world, z, ore_typ, &mut s, u); }
    }
    s.f
}

/// C++: bool seltenBakeDa(const Zustand& z)  (op2_ki.hpp:3320)
pub fn rare_beacon_present(world: &mut dyn World, z: &State) -> bool {
    if rare_routes(world, z) != 0 { return true; }
    if !world.PlayerBuildingEnum(z.player, mapRareOreMine).is_empty() { return true; }
    beacon_search(world, z, 1).best != 0
}
