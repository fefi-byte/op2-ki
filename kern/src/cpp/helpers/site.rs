//! Plaetze pruefen: Hindernisse (ohne Kolonie-Reservierungen), platzFrei, Explosionsabstand. Die Platzwahl liegt in
//! planung/platzwahl.rs (Kolonie).
use super::*;
use super::super::*;

// Wegefeld je Spieler und Basis (Basis = z.aktiveBasis)
thread_local! { static PATHS: std::cell::RefCell<[[Option<(i32, i32, std::rc::Rc<Vec<i32>>)>; MAX_BASES]; 8]> = std::cell::RefCell::new(Default::default()); }
pub fn reset_paths() { PATHS.with(|w| *w.borrow_mut() = Default::default()); }

/// Wegabstand (8 Nachbarn, Gelaende) von der eigenen Basismitte, je Spieler alle 2000 Ticks neu; -1 = nicht erreichbar
fn path_field(world: &mut dyn World, z: &State) -> std::rc::Rc<Vec<i32>> {
    let _prof = super::helpers::profile::scope("ki::raster/wegefeld");   // op2-ki#47
    let sp = (z.player & 7) as usize; let bn = base_num(z); let t = world.Tick();
    if let Some(f) = PATHS.with(|w| w.borrow()[sp][bn].as_ref().filter(|e| t >= e.0 && t - e.0 < 2000 && e.1 == z.bx * 1024 + z.by).map(|e| e.2.clone())) { return f; }
    let r = super::super::routes::raster(world, z);
    let (b, h) = (r.b, r.h);
    let mut d = vec![-1i32; (b * h) as usize];
    let mut q = std::collections::VecDeque::new();
    for dy in -2..=2 { for dx in -2..=2 {
        let y = z.by + dy;
        let Some(x) = grid_x(z.bx + dx, b) else { continue };
        if y < 0 || y >= h { continue; }
        let i = (y * b + x) as usize; if d[i] < 0 { d[i] = 0; q.push_back((x, y)); }
    } }
    while let Some((x, y)) = q.pop_front() {
        let dv = d[(y * b + x) as usize];
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let ny = y + dy;
            let Some(nx) = grid_x(x + dx, b) else { continue };   // Weltkarte: ueber die Naht (op2-ki#50)
            if ny < 0 || ny >= h { continue; }
            let j = (ny * b + nx) as usize;
            if d[j] >= 0 || !r.free[j] { continue; }
            if dx != 0 && dy != 0 && !r.free[(y * b + nx) as usize] && !r.free[(ny * b + x) as usize] { continue; }
            d[j] = dv + 1; q.push_back((nx, ny));
        }
    }
    let f = std::rc::Rc::new(d);
    PATHS.with(|w| w.borrow_mut()[sp][bn] = Some((t, z.bx * 1024 + z.by, f.clone())));
    f
}

/// Wegabstand (Kacheln, 8 Nachbarn) von der Basismitte zur Kachel; -1 = nicht erreichbar
pub fn path_distance(world: &mut dyn World, z: &State, x: i32, y: i32) -> i32 {
    let f = path_field(world, z);
    let b = grid_size(z).0.max(1);
    let Some(x) = grid_x(x, b) else { return -1 };
    if y < 0 || y >= z.height { return -1; }
    f.get((y * b + x) as usize).copied().unwrap_or(-1)
}

// Gebaeude eines Typs: fertig + geplant/im Bau
/// C++: int geplant(const Zustand& z, int typ)  (op2_ki.hpp:725)
pub fn planned(world: &mut dyn World, z: &State, typ: i32) -> i32 {
    let mut n = 0;
    for i in 0..z.count_sites as usize {
        if z.sites[i].typ as i32 == typ && (z.sites[i].state == P_TRIP || z.sites[i].state == P_BUILDS) { n += 1; }
    }
    n
}

// Bauplatz: jedes Gebaeude bringt zwei Roehrenstuecke mit (rechts, unten, Mitte der Seite im 1 Kachel breiten Rand;
// ausser Kraftwerken und Minen). Gebaeude stehen genau 1 Kachel auseinander, Stutzen trifft die Seite des anderen.

/// C++: bool hatStutzen(int typ)  (op2_ki.hpp:747)
pub fn has_trim(world: &mut dyn World, typ: i32) -> bool {
    match typ {
        mapTokamak | mapMHDGenerator | mapSolarPowerArray | mapGeothermalPlant
        | mapCommonOreMine | mapRareOreMine | mapMagmaWell
        | mapGuardPost | mapLightTower => false,
        _ => true,
    }
}

/// C++: Rechteck rechteckUm(int typ, int cx, int cy)  (op2_ki.hpp:758)
pub fn rectangle_around(world: &mut dyn World, typ: i32, cx: i32, cy: i32) -> Rectangle {        // aus der Mitte (Location)
    let g = footprint(world, typ);
    Rectangle { x0: cx - g.w / 2, y0: cy - g.h / 2, w: g.w, h: g.h, trim: has_trim(world, typ) }
}

/// Alle eigenen Gebaeude und geplanten Plaetze (gesperrte Plaetze als Hindernis ohne Stutzen). Was die Kolonie zusaetzlich
/// freihaelt (Bebauungsplan, Raumhafen), ergaenzt planung::hindernisse.
pub fn obstacles_base(world: &mut dyn World, z: &State, out: &mut [Rectangle], max: i32) -> i32 {
    let mut n: i32 = 0;
    // alle Gebaeude des Spielers, auch die anderer Basen (die Sicht der Basis haelt sie sonst fuer frei)
    for &t in BUILDING.iter() {
        let all = super::super::base_world::without_sight(|| world.PlayerBuildingEnum(z.player, t));
        for u in all {
            if n >= max { break; }
            let l = world.Location(u);
            let (ex, ey) = (ed_x(world, z, l), ed_y(world, z, l));
            out[n as usize] = rectangle_around(world, t, ex, ey);
            n += 1;
        }
    }
    let mut i = 0;
    while i < z.count_sites && n < max {
        let q = &z.sites[i as usize];
        i += 1;
        if q.state == P_FREE { continue; }
        let g = footprint(world, q.typ as i32);
        let st = q.state != P_LOCKED && has_trim(world, q.typ as i32);
        out[n as usize] = Rectangle { x0: q.x0 as i32, y0: q.y0 as i32, w: g.w, h: g.h, trim: st };
        n += 1;
    }
    n
}

/// C++: bool ueberlappt(int ax, int ay, int aw, int ah, int bx, int by, int bw, int bh)  (op2_ki.hpp:783)
pub fn overlaps(world: &mut dyn World, ax: i32, ay: i32, aw: i32, ah: i32, bx: i32, by: i32, bw: i32, bh: i32) -> bool {
    ax < bx + bw && bx < ax + aw && ay < by + bh && by < ay + ah
}

// Grundflaeche bebaubar, Rand befahrbar, keine Bake/kein Wrack, nichts Geplantes im Weg,
// kein Roehrenstutzen unter der Grundflaeche.
/// C++: bool platzFrei(const Zustand& z, int x0, int y0, int w, int h, const Rechteck* hin, int nh, const char** grund)  (op2_ki.hpp:789)
pub fn site_free(world: &mut dyn World, z: &State, x0: i32, y0: i32, w: i32, h: i32, there: &[Rectangle], n_obstacles: i32, reason: &mut &'static str) -> bool {
    // Rust: aufgezeichnete, noch nicht gebaute Mauern samt Rand und Tore freihalten (sonst raeumt der Bau die Mauer ab)
    if super::super::wall::planned_in(z, x0 - 1, y0 - 1, w + 2, h + 2) { *reason = "Mauer geplant"; return false; }
    if super::super::wall::gate_in(z, x0, y0, w, h) { *reason = "Tor"; return false; }
    site_free_without_wall(world, z, x0, y0, w, h, there, n_obstacles, reason)
}

/// platzFrei ohne die Objektpruefung (Fahrzeuge, Gebaeude, Wracks per InRectEnumerator, `objekteFrei`): Mauern, Kartenrand,
/// Baken, Rechtecke, Untergrund. platzFrei = platzFreiOhneObjekte && objekteFrei. Fuer Suchen ueber viele Kandidaten, die
/// die teure Objektpruefung nur fuer die besten brauchen (vorplan::kandidaten, op2-ki#34).
pub fn site_free_without_objects(world: &mut dyn World, z: &State, x0: i32, y0: i32, w: i32, h: i32, there: &[Rectangle], n_obstacles: i32, reason: &mut &'static str) -> bool {
    if super::super::wall::planned_in(z, x0 - 1, y0 - 1, w + 2, h + 2) { *reason = "Mauer geplant"; return false; }
    if super::super::wall::gate_in(z, x0, y0, w, h) { *reason = "Tor"; return false; }
    terrain_free(world, z, x0, y0, w, h, there, n_obstacles, reason)
}

/// platzFrei ohne die Pruefung auf geplante Mauern (fuer Mauerkacheln selbst: sie duerfen aneinander liegen)
pub fn site_free_without_wall(world: &mut dyn World, z: &State, x0: i32, y0: i32, w: i32, h: i32, there: &[Rectangle], n_obstacles: i32, reason: &mut &'static str) -> bool {
    terrain_free(world, z, x0, y0, w, h, there, n_obstacles, reason) && objects_free(world, z, x0, y0, w, h, reason)
}

/// Teil von platzFreiOhneMauer ohne Objekte: Kartenrand, Baken, Rechtecke samt Stutzen, Untergrund und Rand
fn terrain_free(world: &mut dyn World, z: &State, x0: i32, y0: i32, w: i32, h: i32, there: &[Rectangle], n_obstacles: i32, reason: &mut &'static str) -> bool {
    if !on_map(world, z, x0 - 1, y0 - 1, 2) || !on_map(world, z, x0 + w, y0 + h, 2) { *reason = "Kartenrand"; return false; }
    // Baken freihalten: Grundflaeche der Mine (2x1, Bake rechts) samt Rand
    for i in 0..z.kb_n as usize {
        if overlaps(world, x0 - 1, y0 - 1, w + 2, h + 2, z.kb_x[i] as i32 - 2, z.kb_y[i] as i32 - 1, 4, 3) { *reason = "Bake"; return false; }
    }
    for i in 0..n_obstacles as usize {
        let r = &there[i];
        // Abstand mindestens 1 Kachel: der Rand des einen darf die Grundflaeche des anderen nicht beruehren
        if overlaps(world, x0 - 1, y0 - 1, w + 2, h + 2, r.x0, r.y0, r.w, r.h) { *reason = "Gebaeude/Plan"; return false; }
        if r.trim {
            let (sx, sy) = (r.x0 + r.w, r.y0 + r.h / 2);        // rechter Stutzen
            let (ux, uy) = (r.x0 + r.w / 2, r.y0 + r.h);        // unterer Stutzen
            if overlaps(world, x0, y0, w, h, sx, sy, 1, 1) || overlaps(world, x0, y0, w, h, ux, uy, 1, 1) {
                *reason = "Roehrenstutzen"; return false;
            }
        }
    }
    for y in (y0 - 1)..=(y0 + h) {
        for x in (x0 - 1)..=(x0 + w) {
            let c = cell(world, z, x, y);
            let inside = x >= x0 && x < x0 + w && y >= y0 && y < y0 + h;
            if if inside { !cell_buildable(world, c) } else { !cell_passable(world, c) } {
                *reason = if inside { "Untergrund" } else { "Rand" }; return false;
            }
        }
    }
    true
}

/// Objekte auf Grundflaeche und Rand (InRectEnumerator): ein Gebaeude, eine Bake oder ein Wrack, oder ein stehendes
/// Fahrzeug (kein ConVec) in der Grundflaeche blockiert. Liest nur.
pub fn objects_free(world: &mut dyn World, z: &State, x0: i32, y0: i32, w: i32, h: i32, reason: &mut &'static str) -> bool {
    let rr = Rect::new(engine(world, z, x0 - 1, y0 - 1), engine(world, z, x0 + w, y0 + h));
    for u2 in world.InRectEnumerator(rr) {
        if world.IsVehicle(u2) {
            // Fahrende Fahrzeuge sind gleich weg; ein stehendes in der Grundflaeche blockiert den Bau.
            let l = world.Location(u2);
            let (vx, vy) = (ed_x(world, z, l), ed_y(world, z, l));
            if vx >= x0 && vx < x0 + w && vy >= y0 && vy < y0 + h && world.GetCurAction(u2) == moDone && world.GetType(u2) != mapConVec {
                *reason = "Fahrzeug steht im Weg"; return false;
            }
            continue;
        }
        *reason = if world.IsBuilding(u2) { "Gebaeude" } else { "Bake/Wrack" };
        return false;
    }
    true
}

// Neuen Eintrag in z.plaetze anlegen (freigewordene wiederverwenden). -1 = voll.
/// C++: int platzEintrag(Zustand& z, int typ, int x0, int y0)  (op2_ki.hpp:833)
pub fn site_entry(world: &mut dyn World, z: &mut State, typ: i32, x0: i32, y0: i32) -> i32 {
    let mut k: i32 = -1;
    for i in 0..z.count_sites as usize {
        if z.sites[i].state == P_FREE && z.sites[i].convec == 0 { k = i as i32; break; }
    }
    // Missionsmodus: Liste voll -- den aeltesten Eintrag eines stehenden Gebaeudes wiederverwenden (das Gebaeude selbst zaehlt in
    // hindernisse ueber das Spiel), sonst einen seit 30000 Ticks gesperrten Platz. Vorher blieben stehende und gesperrte Plaetze
    // fuer immer belegt: nach 48 Plaetzen baute die KI nichts mehr (cm03 ab Tick ~245 000, Hungersnot). Im Mehrspieler-Modus
    // (noch) nicht, damit er gleich bleibt.
    if k < 0 && z.count_sites >= MAX_SITES as i32 && super::super::mode::behavior_of(z).sites_reuse {
        let t = world.Tick();
        let n = z.count_sites as usize;
        k = (0..n).filter(|&i| z.sites[i].state == P_STANDS).min_by_key(|&i| z.sites[i].since).map(|i| i as i32)
            .or_else(|| (0..n).filter(|&i| z.sites[i].state == P_LOCKED && t - z.sites[i].since > 30000).min_by_key(|&i| z.sites[i].since).map(|i| i as i32))
            .unwrap_or(-1);
    }
    if k < 0 {
        if z.count_sites >= MAX_SITES as i32 { return -1; }
        k = z.count_sites;
        z.count_sites += 1;
    }
    let t = world.Tick();
    let p = &mut z.sites[k as usize];
    p.x0 = x0 as i16; p.y0 = y0 as i16; p.typ = typ as i16; p.state = P_FREE;
    p.convec = 0; p.since = t; p.attempts = 0; p.raster = -1;
    k
}

// Tokamak und Grosslabor explodieren mit Flaechenschaden: moeglichst 3 Felder Luft zu anderen Gebaeuden. Strafe je
// fehlendem Feld; als Wertung, nicht als Verbot.
/// C++: int explosionsStrafe(const Zustand& z, int typ, int x0, int y0, int w, int h)  (op2_ki.hpp:850)
pub fn explosions_penalty(world: &mut dyn World, z: &State, typ: i32, x0: i32, y0: i32, w: i32, h: i32) -> i32 {
    let rr = explosions_rectangles(world, z, typ);
    explosions_penalty_off(&rr, x0, y0, w, h)
}

/// Die Grundflaechen, die explosionsStrafe fuer einen Bau von `typ` zaehlt (stehende Gebaeude, dann belegte Plaetze). Haengt
/// nicht vom Ort ab: wer viele Orte wertet, holt sie einmal (vorplan::kandidaten -- vorher je Ort bis zu 37 Gebaeude-
/// Enumeratoren, auf grossen Karten der teuerste Teil des Plans, op2-ki#34).
pub fn explosions_rectangles(world: &mut dyn World, z: &State, typ: i32) -> Vec<Rectangle> {
    let itself = typ == mapTokamak || typ == mapAdvancedLab;
    let mut rr: Vec<Rectangle> = Vec::new();
    for &t in BUILDING.iter() {
        if t == mapGuardPost { continue; }
        let expl = t == mapTokamak || t == mapAdvancedLab;
        if !itself && !expl { continue; }
        for u in world.PlayerBuildingEnum(z.player, t) {
            if !world.IsLive(u) { continue; }
            let (lx, ly) = (world.Location(u), world.Location(u));
            let (ex, ey) = (ed_x(world, z, lx), ed_y(world, z, ly));
            rr.push(rectangle_around(world, t, ex, ey));
        }
    }
    for i in 0..z.count_sites as usize {
        let q = &z.sites[i];
        if q.state == P_FREE || q.typ as i32 == mapGuardPost { continue; }
        if !itself && q.typ as i32 != mapTokamak && q.typ as i32 != mapAdvancedLab { continue; }
        let g = footprint(world, q.typ as i32);
        rr.push(Rectangle { x0: q.x0 as i32, y0: q.y0 as i32, w: g.w, h: g.h, trim: false });
    }
    rr
}

/// explosionsStrafe mit den Rechtecken aus explosionsRechtecke: je Grundflaeche naeher als 3 Felder (3 - Luecke) * 300
pub fn explosions_penalty_off(rr: &[Rectangle], x0: i32, y0: i32, w: i32, h: i32) -> i32 {
    let mut penalty = 0;
    for r in rr {
        let dx = 0.max((r.x0 - (x0 + w)).max(x0 - (r.x0 + r.w)));
        let dy = 0.max((r.y0 - (y0 + h)).max(y0 - (r.y0 + r.h)));
        let lu = dx.max(dy);
        if lu < 3 { penalty += (3 - lu) * 300; }
    }
    penalty
}
