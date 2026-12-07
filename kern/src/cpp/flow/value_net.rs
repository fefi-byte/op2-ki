//! Wertnetz (netz::): kleines gelerntes Netz, das Lage und Angriffe bewertet (nur Spur/Meldungen, falls geladen).
use super::*;
use super::super::*;
use super::{SCORE_TICK, SCAN_CYCLE, B_COUNT, BUILDING, OreTypeCommon, Bar3, Bar2, VariantRandom, AI_MEASUREMENT};

// ---------------------------------------------------------------- netz:: (kleines Netz aus Datei)

/// C++: bool laden(Netz& n, const char* name)  (op2_ki.hpp:6343)
pub fn load(world: &mut dyn World, n: &mut Net, name: &str) -> bool {
    if n.tried != 0 { return n.loaded != 0; }
    n.tried = 1;
    let file = format!("KI-Netz-{}.txt", name);
    let mut path = String::new();
    knowledge_path(world, &mut path, 600, &file);
    let text = match world.file_read(&path) { Some(t) => t, None => return false };
    let mut f = Reader::new(&text);
    fn head(f: &mut Reader, n: &mut Net) -> Option<(String, i32)> {
        let head = f.word(15)?;
        let _nm = f.word(31)?;
        let ver = f.whole()?;
        n.a = f.whole()?;
        n.off = f.whole()?;
        n.layers = f.whole()?;
        Some((head, ver))
    }
    let mut ok = match head(&mut f, n) {
        Some((head, ver)) => head == "KI-NETZ" && ver == FEATURE_VERSION && n.a > 0 && n.a <= MAX_A as i32 &&
            n.off > 0 && n.off <= MAX_OFF as i32 && n.layers > 0 && n.layers <= MAX_LAYER as i32,
        None => false,
    };
    let mut i = 0;
    while ok && i < n.a { match f.number() { Some(v) => n.mx[i as usize] = v, None => ok = false } i += 1; }
    i = 0;
    while ok && i < n.a { match f.number() { Some(v) => n.sx[i as usize] = v, None => ok = false } i += 1; }
    i = 0;
    while ok && i < n.off { match f.number() { Some(v) => n.my[i as usize] = v, None => ok = false } i += 1; }
    i = 0;
    while ok && i < n.off { match f.number() { Some(v) => n.sy[i as usize] = v, None => ok = false } i += 1; }
    let mut k = 0usize;
    while ok && (k as i32) < n.layers {
        let mut act = String::new();
        ok = (|| -> Option<()> {
            n.lines[k] = f.whole()?;
            n.columns[k] = f.whole()?;
            act = f.word(15)?;
            Some(())
        })().is_some() && n.lines[k] <= MAX_A as i32 &&
             n.columns[k] <= MAX_WIDE as i32 && n.lines[k] * n.columns[k] <= (MAX_A * MAX_WIDE) as i32;
        if !ok { break; }
        n.tanh_[k] = if act == "tanh" { 1 } else { 0 };
        let mut i = 0;
        while ok && i < n.lines[k] * n.columns[k] { match f.number() { Some(v) => n.weights[k][i as usize] = v, None => ok = false } i += 1; }
        let mut i = 0;
        while ok && i < n.columns[k] { match f.number() { Some(v) => n.b[k][i as usize] = v, None => ok = false } i += 1; }
        k += 1;
    }
    n.loaded = if ok { 1 } else { 0 };
    ok
}

/// C++: bool rechnen(const Netz& n, const float* x, int anzahl, float* out)  (op2_ki.hpp:6374)
// Vorwaertsrechnung; out bekommt die Ausgaenge in Originalskala. Forward pass, outputs de-normalised.
pub fn compute(world: &mut dyn World, n: &Net, x: &[f32], count: i32, out: &mut [f32]) -> bool {
    if n.loaded == 0 || count != n.a { return false; }
    let mut a = [0f32; if MAX_WIDE > MAX_A { MAX_WIDE } else { MAX_A }];
    let mut new = [0f32; MAX_WIDE];
    // begrenzt: Lagen weit ausserhalb der Trainingsdaten sollen das Netz nicht in die Saettigung treiben
    for i in 0..n.a as usize {
        let v = (x[i] - n.mx[i]) / n.sx[i];
        a[i] = if v > 6.0 { 6.0 } else if v < -6.0 { -6.0 } else { v };
    }
    let mut width = n.a as usize;
    for k in 0..n.layers as usize {
        let sp = n.columns[k] as usize;
        for j in 0..sp {
            let mut s = n.b[k][j];
            for i in 0..width { s += a[i] * n.weights[k][i * sp + j]; }
            new[j] = if n.tanh_[k] != 0 { libm::tanhf(s) } else { s };
        }
        width = sp;
        for j in 0..width { a[j] = new[j]; }
    }
    for j in 0..n.off as usize { out[j] = a[j] * n.sy[j] + n.my[j]; }
    true
}

/// C++: int netzMerkmale(const Zustand& z, const Lage& l, float* v)  (op2_ki.hpp:6396)
// Merkmale wie ki-test/merkmale.py (Reihenfolge und Skalen gleich). Features as in merkmale.py.
pub fn net_features(world: &mut dyn World, z: &State, l: &Situation, v: &mut [f32]) -> i32 {
    let pl = z.player;
    let mut n = 0usize;
    let children = world.Kids(pl);
    let workers = world.Workers(pl);
    let sci = world.Scientists(pl);
    macro_rules! in_addition { ($e:expr) => {{ let w: f32 = $e; v[n] = w; n += 1; }}; }
    in_addition!(world.Tick() as f32 / 100000.0); in_addition!((children + workers + sci) as f32 / 100.0);
    in_addition!(children as f32 / 100.0); in_addition!(workers as f32 / 100.0); in_addition!(sci as f32 / 100.0);
    in_addition!(l.ore as f32 / 10000.0); in_addition!(world.RareOre(pl) as f32 / 10000.0); in_addition!(l.food as f32 / 10000.0); in_addition!(l.food_net as f32 / 100.0);
    let morale = morale_number(world, z);
    in_addition!(morale as f32 / 100.0);
    in_addition!((world.GetAmountPowerGenerated(pl) - world.GetAmountPowerConsumed(pl)) as f32 / 1000.0);
    const BLD: [i32; 14] = [mapCommonOreSmelter, mapCommonOreMine, mapRareOreSmelter, mapRareOreMine, mapVehicleFactory,
                            mapStandardLab, mapAdvancedLab, mapResidence, mapGuardPost, mapAgridome, mapTokamak,
                            mapNursery, mapUniversity, mapMedicalCenter];
    for t in BLD { in_addition!(l.bld[t as usize] as f32 / 10.0); }
    const VEH: [i32; 6] = [mapLynx, mapPanther, mapTiger, mapCargoTruck, mapConVec, mapRoboMiner];
    for t in VEH { in_addition!(l.veh[t as usize] as f32 / 20.0); }
    in_addition!(z.enemy_army as f32 / 100.0); in_addition!(z.enemy_near as f32 / 100.0); in_addition!(z.enemy_bld as f32 / 20.0); in_addition!(z.own_army as f32 / 100.0);
    in_addition!(z.target_count_army as f32 / 100.0); in_addition!(z.threat as f32 / 100.0); in_addition!(z.own_mobile as f32 / 100.0); in_addition!(z.combat_mode as f32);
    in_addition!(if z.target == 2 { 1.0 } else { 0.0 }); in_addition!(if z.target == 3 { 1.0 } else { 0.0 });
    n as i32
}

/// C++: int netzParameter(const Zustand& z, float* v)  (op2_ki.hpp:6416)
// Stellschrauben auf 0..1 wie ki-test/optimierer.py (PARAMETER).
pub fn net_parameter(world: &mut dyn World, z: &State, v: &mut [f32]) -> i32 {
    let q = par(z.player);
    let g: [(f64, f64, f64); 21] = [(q.reaction, 2000.0, 15000.0), (q.horizon, 5000.0, 50000.0), (q.superiority, 0.8, 3.0),
                  (q.factory_gain, 0.4, 1.0), (q.reserve_start, 0.8, 3.0), (q.reserve_learning_rate, 0.0, 1.0),
                  (q.reserve_decline, 0.8, 1.0), (q.reserve_max, 1.0, 4.0), (q.tower_share, 0.0, 0.8),
                  (q.attrit_distance, 2000.0, 30000.0), (q.smelter_benefit, 0.3, 3.0), (q.living_space_limit, 60.0, 98.0),
                  (q.unlock_value, 0.0, 1.0), (10.0, 2.0, 60.0), (40.0, 10.0, 90.0),   // entfallene Reparatur-Schwellen: alte Standardwerte, Netz-Format bleibt
                  (q.near_radius, 12.0, 40.0), (q.home_hold, 0.0, 2.0), (q.increase, 1.0, 1.5), (q.precaution, 0.0, 100.0),
                  (q.smelters_per_mine, 0.5, 2.0), (q.emp_threshold, 0.1, 5.0)];
    let mut n = 0usize;
    for e in g.iter() { v[n] = ((e.0 - e.1) / (e.2 - e.1)) as f32; n += 1; }
    n as i32
}

/// C++: float netzWert(const Zustand& z, const Lage& l)  (op2_ki.hpp:6431)
// Erwartete Punkte bei Tick 80000 laut Wertnetz (oder -1e9 ohne Netz). Value-net prediction.
pub fn net_value(world: &mut dyn World, z: &State, l: &Situation) -> f32 {
    if !NET_VALUE.with(|vnet| load(world, &mut vnet.borrow_mut(), "wert")) { return -1e9; }
    let mut v = [0f32; MAX_A];
    let mut n = net_features(world, z, l, &mut v);
    n += net_parameter(world, z, &mut v[n as usize..]);
    let mut out = [0f32; MAX_OFF];
    if NET_VALUE.with(|vnet| compute(world, &vnet.borrow(), &v, n, &mut out)) { out[0] } else { -1e9 }
}

/// C++: bool netzAngriff(const Zustand& z, const Lage& l, int art, int fahrzeuge, int wertTruppe, float& zer, float& ver)  (op2_ki.hpp:6438)
// Erwartete Zerstoerung/Verluste eines Angriffs laut Angriffsnetz. Attack-net prediction.
pub fn net_attack(world: &mut dyn World, z: &State, l: &Situation, kind: i32, vehicles: i32, value_troop: i32, attr: &mut f32, ver: &mut f32) -> bool {
    if !NET_ATTACK.with(|na| load(world, &mut na.borrow_mut(), "angriff")) { return false; }
    let mut v = [0f32; MAX_A];
    let mut n = net_features(world, z, l, &mut v) as usize;
    for k in 0..3 { v[n] = if kind == k { 1.0 } else { 0.0 }; n += 1; }
    v[n] = vehicles as f32 / 50.0; n += 1;
    v[n] = value_troop as f32 / 300.0; n += 1;
    n += net_parameter(world, z, &mut v[n..]) as usize;
    let mut out = [0f32; MAX_OFF];
    if !NET_ATTACK.with(|na| compute(world, &na.borrow(), &v, n as i32, &mut out)) { return false; }
    *attr = out[0]; *ver = out[1];
    true
}
