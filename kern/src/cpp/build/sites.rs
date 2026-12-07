//! Bauplaetze: Kolonie-, Aussen-, Schmelzen- und Turmplaetze, Mauern, Bau aufzeichnen, freier Warteplatz.
use super::*;
use super::super::*;
use super::{BUILDING, TECH_SPACEFLIGHT, B_TARGET};

// ---------------------------------------------------------------------------------------------------
// Bauen ueber eine BuildingGroup der Spiel-KI / building via the game's own BuildingGroup
// Die KI entscheidet nur noch WAS (bedarf) und WO (platzWaehlen) gebaut wird. Den Rest macht die BuildingGroup der Engine.

/// C++: bool stehtDa(const Zustand& z, const Platz& p)  (op2_ki.hpp:2581)
pub fn stands_present(world: &mut dyn World, z: &State, p: &Site) -> bool {
    let g = footprint(world, p.typ as i32);
    let a = engine(world, z, p.x0 as i32, p.y0 as i32);
    let b = engine(world, z, p.x0 as i32 + g.w - 1, p.y0 as i32 + g.h - 1);
    let r = Rect::new(a, b);
    for u in world.InRectEnumerator(r) {
        if world.IsBuilding(u) && world.GetType(u) == p.typ as i32 && world.OwnerID(u) == z.player { return true; }
    }
    false
}

// Fertig und ruhig? Ein TakeUnit auf ein Gebaeude im Bau (moDevelop) oder kurz davor macht es kaputt.
/// C++: bool bereit(UnitEx u)  (op2_ki.hpp:2592)
pub fn ready(world: &mut dyn World, u: Id) -> bool {
    u != 0 && world.IsLive(u) && world.GetCurAction(u) == moDone && !world.IsBusy(u)
}

/// C++: bool inGruppe(BuildingGroup& g, int id)  (op2_ki.hpp:2594)
pub fn in_group(world: &mut dyn World, g: Group, id: i32) -> bool {
    for v in world.GroupEnumerator(g) { if v == id { return true; } }
    false
}

// Wachtuerme verteidigen die Kolonie als Ganzes. Davor muss das Schussfeld frei sein (Laser schiesst nicht ueber Mauern/Gebaeude).
/// C++: bool schussfeldFrei(const Rechteck* hin, int nh, int x, int y, double ux, double uy)  (op2_ki.hpp:2611)
pub fn field_of_fire_free(world: &mut dyn World, z: &State, there: &[Rectangle], n_obstacles: i32, x: i32, y: i32, ux: f64, uy: f64) -> bool {
    // Rust (kampfModell): Laenge = Reichweite der Turmwaffe des Spielers (mit Erforschtem); Waffen, die ueber Mauern und
    // Gebaeude schiessen (Saeure, Thor, EMP, Schaum, ESG, RPG), brauchen keine freie Bahn.
    let mut length = FIELD_OF_FIRE;
    let w = own_weapon(world, z);
    if matches!(w, mapAcidCloud | mapThorsHammer | mapEMP | mapStickyfoam | mapESG | mapRPG) { return true; }
    let r = world.GetWeaponRange(w, z.player);
    if r > 0 { length = r; }
    for d in 1..=length {
        let fx = (x as f64 + ux * d as f64 + 0.5) as i32;
        let fy = (y as f64 + uy * d as f64 + 0.5) as i32;
        for h in 0..n_obstacles as usize {
            if fx >= there[h].x0 && fx < there[h].x0 + there[h].w && fy >= there[h].y0 && fy < there[h].y0 + there[h].h { return false; }
        }
    }
    true
}

/// Lambda `ausdehnung` aus koloniePlatz.
pub(super) fn extent(world: &mut dyn World, z: &State, there: &[Rectangle], n_obstacles: i32, ux: f64, uy: f64) -> f64 {
    let mut ext = 2.0;
    for h in 0..n_obstacles as usize {
        if there[h].w == 1 && there[h].h == 1 { continue; }
        if distance2(world, there[h].x0 + there[h].w / 2, there[h].y0 + there[h].h / 2, z.bx, z.by) > 20 * 20 { continue; }
        for cx in 0..2 {
            for cy in 0..2 {
                let pr = (there[h].x0 + cx * there[h].w - z.bx) as f64 * ux + (there[h].y0 + cy * there[h].h - z.by) as f64 * uy;
                if pr > ext { ext = pr; }
            }
        }
    }
    ext
}

/// C++: int koloniePlatz(Zustand& z)  (op2_ki.hpp:2620)
pub fn colony_site(world: &mut dyn World, z: &mut State) -> i32 {
    // Erweiterung Gelaende (Rust): erst die Paesse der Engstelle besetzen
    if par(z.player).terrain > 0.0 { let i = super::expansion::pass_tower(world, z); if i >= 0 { return i; } }
    // Front statt Ring: Tuerme in einer Linie quer zur Feindrichtung, 3 Kacheln vor dem aeussersten Gebaeude, je 2 auseinander.
    // Ist die Linie voll, kommt eine zweite Reihe. Weitere Seiten erst, wenn von dort schon Feinde kamen (angriffSektoren).
    let mut there = [Rectangle::default(); 160];
    let n_obstacles = obstacles(world, z, &mut there, 160);
    let (mut eux, mut euy) = (0.0f64, 0.0f64);
    enemy_direction(world, z, z.bx, z.by, &mut eux, &mut euy);
    if par(z.player).wall_line >= 0.5 { (eux, euy) = super::super::wall::axis(eux, euy); }
    #[derive(Clone, Copy, Default)]
    struct R { ux: f64, uy: f64, weight: f64 }
    let mut rt = [R::default(); 9];
    let mut nr = 0usize;
    let pt = par(z.player);
    rt[nr] = R { ux: eux, uy: euy, weight: pt.tower_front }; nr += 1;
    for sector in 0..8 {
        if (z.attack_sectors & (1 << sector)) == 0 { continue; }
        let w = sector as f64 * 3.14159265358979 / 4.0;
        let (ux, uy) = (libm::cos(w), libm::sin(w));
        if ux * eux + uy * euy > 0.7 { continue; } // liegt schon in der Front
        rt[nr] = R { ux, uy, weight: 1.0 }; nr += 1;
    }
    // Richtung mit den wenigsten Tuermen je Gewicht zuerst
    let mut row = [0usize; 9];
    let mut last = [0.0f64; 9];
    for i in 0..nr {
        let r = extent(world, z, &there, n_obstacles, rt[i].ux, rt[i].uy) + pt.tower_forward;
        let tx = (z.bx as f64 + rt[i].ux * r + 0.5) as i32;
        let ty = (z.by as f64 + rt[i].uy * r + 0.5) as i32;
        last[i] = towers_at(world, z, tx, ty, 9) as f64 / rt[i].weight;
        row[i] = i;
    }
    for i in 0..nr { for j in (i + 1)..nr { if last[row[j]] < last[row[i]] { let t = row[i]; row[i] = row[j]; row[j] = t; } } }
    const OFFSET: [i32; 9] = [0, 1, -1, 2, -2, 3, -3, 4, -4];
    for q in 0..nr {
        let d = rt[row[q]];
        let r0 = extent(world, z, &there, n_obstacles, d.ux, d.uy) + pt.tower_forward;
        for line in 0..3 {
            for k in 0..9 {
                let r = r0 + line as f64 * pt.tower_distance;
                let x = (z.bx as f64 + d.ux * r - d.uy * OFFSET[k] as f64 * pt.tower_distance + 0.5) as i32;
                let y = (z.by as f64 + d.uy * r + d.ux * OFFSET[k] as f64 * pt.tower_distance + 0.5) as i32;
                let mut g: &'static str = "";
                if !site_free(world, z, x, y, 1, 1, &there, n_obstacles, &mut g) || !field_of_fire_free(world, z, &there, n_obstacles, x, y, d.ux, d.uy) { continue; }
                super::super::wall::remember_direction(z, x, y, d.ux, d.uy);
                let idx = site_entry(world, z, mapGuardPost, x, y);
                if idx >= 0 {
                    notify(world, z, "kampf", mapGuardPost, x, y, &format!("Wachturm {} (Richtung {} Grad, Reihe {}, Platz {} der Linie)",
                          if row[q] == 0 { "in der Front zum Feind" } else { "auf einer Seite, von der schon angegriffen wurde" },
                          (libm::atan2(d.uy, d.ux) * 180.0 / 3.14159265358979) as i32, line + 1, k + 1));
                }
                return idx;
            }
        }
    }
    -1
}

// Turm fuer einen Aussenposten: an der Feindseite der Mine, 3-5 Kacheln, mit freiem Schussfeld.
/// C++: int aussenPlatz(Zustand& z, int a)  (op2_ki.hpp:2684)
pub fn outer_site(world: &mut dyn World, z: &mut State, a: i32) -> i32 {
    let a = a as usize;
    let mut there = [Rectangle::default(); 160];
    let n_obstacles = obstacles(world, z, &mut there, 160);
    let (mut ux, mut uy) = (0.0f64, 0.0f64);
    enemy_direction(world, z, z.outer_x[a], z.outer_y[a], &mut ux, &mut uy);
    if par(z.player).wall_line >= 0.5 { (ux, uy) = super::super::wall::axis(ux, uy); }
    for ring in 0..4 {
        for s2 in 0..5 {
            let side = (if s2 % 2 != 0 { 1 } else { -1 }) * ((s2 + 1) / 2);
            let r = (3 + ring) as f64;
            let x = (z.outer_x[a] as f64 + ux * r - uy * side as f64 * 1.5 + 0.5) as i32;
            let y = (z.outer_y[a] as f64 + uy * r + ux * side as f64 * 1.5 + 0.5) as i32;
            let mut g: &'static str = "";
            if !site_free(world, z, x, y, 1, 1, &there, n_obstacles, &mut g) || !field_of_fire_free(world, z, &there, n_obstacles, x, y, ux, uy) { continue; }
            super::super::wall::remember_direction(z, x, y, ux, uy);
            let idx = site_entry(world, z, mapGuardPost, x, y);
            if idx >= 0 {
                notify(world, z, "kampf", mapGuardPost, x, y, &format!("Wachturm fuer den Aussenposten bei {},{}", z.outer_x[a], z.outer_y[a]));
            }
            return idx;
        }
    }
    -1
}

// Turm an eine Schmelze ohne Schutz (und Kraftwerke). Feindseite, wie beim Aussenposten. Guard the smelter that holds the ore stock.
/// C++: int schmelzPlatz(Zustand& z)  (op2_ki.hpp:2706)
pub fn smelter_site(world: &mut dyn World, z: &mut State) -> i32 {
    let mut there = [Rectangle::default(); 160];
    // auch Kraftwerke (Eden verlor sie oft; ohne Strom fielen Wohnhaeuser und Agrardome aus)
    let protection_types: [i32; 2] = [mapCommonOreSmelter, mapTokamak];
    for st in 0..2usize {
        if st == 1 && protection_types[1] == mapCommonOreSmelter { break; }
        for s in world.PlayerBuildingEnum(z.player, protection_types[st]) {
            if !world.IsLive(s) { continue; }
            let ls = world.Location(s);
            let (sx, sy) = (ed_x(world, z, ls), ed_y(world, z, ls));
            if towers_at(world, z, sx, sy, 6) > 0 { continue; }
            let n_obstacles = obstacles(world, z, &mut there, 160);
            let (mut ux, mut uy) = (0.0f64, 0.0f64);
            enemy_direction(world, z, sx, sy, &mut ux, &mut uy);
            if par(z.player).wall_line >= 0.5 { (ux, uy) = super::super::wall::axis(ux, uy); }
            for ring in 0..4 {
                for s2 in 0..5 {
                    let side = (if s2 % 2 != 0 { 1 } else { -1 }) * ((s2 + 1) / 2);
                    let r = (4 + ring) as f64;
                    let x = (sx as f64 + ux * r - uy * side as f64 * 1.5 + 0.5) as i32;
                    let y = (sy as f64 + uy * r + ux * side as f64 * 1.5 + 0.5) as i32;
                    let mut g: &'static str = "";
                    if !site_free(world, z, x, y, 1, 1, &there, n_obstacles, &mut g) || !field_of_fire_free(world, z, &there, n_obstacles, x, y, ux, uy) { continue; }
                    super::super::wall::remember_direction(z, x, y, ux, uy);
                    let idx = site_entry(world, z, mapGuardPost, x, y);
                    if idx >= 0 {
                        notify(world, z, "kampf", mapGuardPost, x, y, &format!("Wachturm fuer {} bei {},{}", if st != 0 { "das Kraftwerk" } else { "die Schmelze" }, sx, sy));
                    }
                    return idx;
                }
            }
        }
    }
    -1
}

/// C++: int wachtPlatz(Zustand& z)  (op2_ki.hpp:2739)
pub fn guards_site(world: &mut dyn World, z: &mut State) -> i32 {
    { let i = super::super::wall::access_tower(world, z); if i >= 0 { return i; } }
    let a = outer_tower_missing(world, z);
    if a >= 0 { return outer_site(world, z, a); }
    { let i = smelter_site(world, z); if i >= 0 { return i; } }
    colony_site(world, z)
}

// Mauer vor einem wichtigen Gebaeude zur Feindseite: 2 Kacheln vor seiner Front, so breit wie das Gebaeude plus je eine Kachel.
/// C++: void mauerVor(Zustand& z, int x0, int y0, int w, int h)  (op2_ki.hpp:2753)
pub fn wall_before(world: &mut dyn World, z: &mut State, x0: i32, y0: i32, w: i32, h: i32) {
    let mut there = [Rectangle::default(); 160];
    let n_obstacles = obstacles(world, z, &mut there, 160);
    let cx = x0 as f64 + w as f64 / 2.0;
    let cy = y0 as f64 + h as f64 / 2.0;
    let (mut ux, mut uy) = (0.0f64, 0.0f64);
    enemy_direction(world, z, cx as i32, cy as i32, &mut ux, &mut uy);
    if par(z.player).wall_line >= 0.5 { (ux, uy) = super::super::wall::axis(ux, uy); }
    let forward = (ux.abs() * w as f64 + uy.abs() * h as f64) / 2.0 + 2.0;
    let half = ((uy.abs() * w as f64 + ux.abs() * h as f64) / 2.0) as i32 + 1;
    let mut n = 0;
    for q in -half..=half {
        let x = (cx + ux * forward - uy * q as f64 + 0.5) as i32;
        let y = (cy + uy * forward + ux * q as f64 + 0.5) as i32;
        let mut g: &'static str = "";
        if !site_free_without_wall(world, z, x, y, 1, 1, &there, n_obstacles, &mut g) || super::super::wall::gate_in(z, x, y, 1, 1) { continue; }
        super::super::wall::reserve(world, z, x, y);
        n += 1;
    }
    if n != 0 { notify(world, z, "kampf", mapWall, cx as i32, cy as i32, &format!("{} Mauerkacheln vor {},{} zur Feindseite", n, x0, y0)); }
}

// Mauern neben einem Wachturm: je 2 Kacheln links und rechts, quer zur Feindrichtung. Nicht davor -- ein Laser schiesst nicht ueber Mauern.
/// C++: void mauerNeben(Zustand& z, int tx, int ty)  (op2_ki.hpp:2771)
pub fn wall_beside(world: &mut dyn World, z: &mut State, tx: i32, ty: i32) {
    let mut there = [Rectangle::default(); 160];
    let n_obstacles = obstacles(world, z, &mut there, 160);
    let (mut ux, mut uy) = (0.0f64, 0.0f64);
    enemy_direction(world, z, tx, ty, &mut ux, &mut uy);
    let mut set = 0;
    let line = par(z.player).wall_line >= 0.5;
    if line {
        (ux, uy) = super::super::wall::direction_for(z, tx, ty).unwrap_or_else(|| super::super::wall::axis(ux, uy));
        super::super::wall::line(world, z, tx, ty, ux, uy);
    }
    const SIDE: [i32; 6] = [-2, -3, 2, 3, -4, 4];
    for si in 0..(if line { 0 } else { 6 }) {
        let side = SIDE[si];
        let x = (tx as f64 - uy * side as f64 + 0.5) as i32;
        let y = (ty as f64 + ux * side as f64 + 0.5) as i32;
        let mut g: &'static str = "";
        if !site_free_without_wall(world, z, x, y, 1, 1, &there, n_obstacles, &mut g) || super::super::wall::gate_in(z, x, y, 1, 1) { continue; }
        super::super::wall::reserve(world, z, x, y);
        set += 1;
    }
    // Mauern davor: lohnt nur, wenn der eigene Turm darueber schiessen kann und mindestens die Haelfte der feindlichen
    // Feuerkraft nicht. Walls in front only if our tower fires over them and at least half of the enemy firepower cannot.
    {
        let wpn = own_weapon(world, z);
        let (mut direct, mut total) = (0, 0);
        for p in 0..world.NoPlayers() {
            if p == z.player || world.IsAlliedTo(z.player, p) { continue; }
            for u in world.PlayerVehicleEnum(p) {
                if !world.IsLive(u) || combat_value(world, u) <= 0 { continue; }
                let k = combat_value(world, u);
                let w = world.GetWeapon(u);
                total += k;
                if w == mapLaser || w == mapMicrowave || w == mapRailGun { direct += k; }
            }
        }
        if wpn != mapLaser && wpn != mapMicrowave && wpn != mapRailGun && total > 0 && direct * 2 >= total {
            let mut forward = 0;
            for q in -1..=1 {
                let x = (tx as f64 + ux * 2.0 - uy * q as f64 + 0.5) as i32;
                let y = (ty as f64 + uy * 2.0 + ux * q as f64 + 0.5) as i32;
                let mut g: &'static str = "";
                if !site_free_without_wall(world, z, x, y, 1, 1, &there, n_obstacles, &mut g) || super::super::wall::gate_in(z, x, y, 1, 1) { continue; }
                super::super::wall::reserve(world, z, x, y);
                forward += 1;
            }
            if forward != 0 {
                let wn = name(world, wpn);
                notify(world, z, "kampf", mapWall, tx, ty, &format!("{} Mauerkacheln vor dem Wachturm ({} schiesst darueber, Feind zu {} % direkt)", forward, wn, direct * 100 / total));
            }
        }
    }
    if set != 0 { notify(world, z, "kampf", mapWall, tx, ty, &format!("{} Mauerkacheln neben dem Wachturm aufgezeichnet (Schussfeld nach vorn frei)", set)); }
}

/// C++: bool bauAufzeichnen(Zustand& z, int typ, const char* warum)  (op2_ki.hpp:2818)
pub fn build_record(world: &mut dyn World, z: &mut State, typ: i32, why: &str) -> bool {
    // Ohne freie Bucht und ohne passenden Bausatz bliebe die BuildingGroup an diesem Auftrag haengen.
    // Without a free bay and no matching kit the BuildingGroup would hang on this order.
    if stock_active(z) && !build_kit_possible(world, z, typ) { return false; }
    let i = if let Some(i) = super::super::order::site_wish(world, z, typ) { i }
            else if typ == mapGuardPost { guards_site(world, z) } else { site_choose(world, z, typ) };
    if i < 0 { return false; }
    let iu = i as usize;
    let g = footprint(world, typ);
    let (px0, py0) = (z.sites[iu].x0 as i32, z.sites[iu].y0 as i32);
    let place = engine(world, z, px0 + g.w / 2, py0 + g.h / 2);
    let weapon = if typ == mapGuardPost { own_weapon(world, z) } else { mapNone };
    world.RecordBuilding(z.build, place, typ, weapon);
    // Missionsmodus: keine Mauerstuecke an jedem Turm, die Mauern stehen an den Zugaengen aus dem Gelaende (mauer.rs)
    if typ == mapGuardPost && !super::super::wall::is_access_tower(z, px0, py0) && !super::super::mode::behavior_of(z).walls_at_accesses { wall_beside(world, z, px0, py0); }
    if z.enemy_notified != 0 && (typ == mapTokamak || typ == mapCommonOreSmelter || typ == mapCommandCenter || typ == mapVehicleFactory) {
        let gg = footprint(world, typ);
        wall_before(world, z, px0, py0, gg.w, gg.h);
    }
    let tick = world.Tick();
    {
        let p = &mut z.sites[iu];
        p.state = P_TRIP; p.since = tick; p.convec = 0;
    }
    let (px0, py0) = (z.sites[iu].x0 as i32, z.sites[iu].y0 as i32);
    let (ox, oy) = (ed_x(world, z, place), ed_y(world, z, place));
    notify(world, z, "bau", typ, px0, py0, &format!("BuildingGroup baut: {} (Platz {}x{}, Mitte {},{})", why, g.w, g.h, ox, oy));
    true
}

// Freier Warteplatz: nahe dem Wunschpunkt ein Feld von (2h+1) x (2h+1) Kacheln, auf dem samt 2 Kacheln Rand kein eigenes Gebaeude
// steht, das nicht auf dem Weg einer Erzroute liegt, befahrbar ist und -- fuer die Wache -- keinen Turm in der Naehe hat.
// Ringsuche, hoechstens 11 Kacheln von der Basismitte. Free waiting area near the wish point.
/// C++: void freierWarteplatz(const Zustand& z, int& x, int& y, int h, bool turmAbstand)  (op2_ki.hpp:2841)
pub fn freer_waiting_site(world: &mut dyn World, z: &State, x: &mut i32, y: &mut i32, h: i32, tower_distance: bool) {
    waiting_site_search(world, z, x, y, h, tower_distance, 11, 14, None);
}

/// Wie freierWarteplatz, aber fuer die Kampfgruppen daheim (Sammelgruppe, Reserve daheim; die Wache nicht, ihr Platz liegt bewusst zum Feind hin): findet sich in der Basis (11 Kacheln
/// um die Mitte) kein freies Feld, weiter aussen suchen (bis 20 Kacheln) statt auf dem Wunschpunkt zu bleiben. Der lag in einer
/// vollen Basis auf den Gebaeuden: gross_4 Seed 2 P2 (op2-ki#38) -- Sammelplatz 145,189 ueber der Strukturfabrik, 32 Lynx
/// stauten sich auf ihrem Dock, der ConVec kam nie an den Bausatz, die BuildingGroup baute 150 000 Ticks nichts.
/// Like freierWarteplatz, but for the fight groups at home: if the base has no free spot, search further out.
pub fn freer_waiting_site_far(world: &mut dyn World, z: &State, x: &mut i32, y: &mut i32, h: i32, tower_distance: bool) {
    freer_waiting_site_far_without(world, z, x, y, h, tower_distance, None);
}

/// Wie freierWarteplatzWeit, meidet aber zusaetzlich die Grundflaeche `meiden` (x0, y0, x1, y1, Editor-Kacheln) wie ein
/// Gebaeude: die Baustelle eines haengenden Auftrags, auf der die Gruppe steht (op2-ki#39, baustelleBelegt).
pub fn freer_waiting_site_far_without(world: &mut dyn World, z: &State, x: &mut i32, y: &mut i32, h: i32, tower_distance: bool, avoid: Option<(i32, i32, i32, i32)>) {
    if waiting_site_search(world, z, x, y, h, tower_distance, 11, 14, avoid) { return; }
    waiting_site_search(world, z, x, y, h, false, 20, 22, avoid);
}

/// Wartezeit, ab der ein offener Auftrag als blockiert gilt, wenn Fahrzeuge einer Wartegruppe auf seiner Baustelle stehen
/// (op2-ki#39). Bis dahin holt der ConVec meist noch den Bausatz.
pub const CLEAR_AB: i32 = 2000;

/// Grundflaeche (x0, y0, x1, y1) eines offenen Bauauftrags der Basis, der seit mindestens FREIRAEUMEN_AB Ticks nicht steht
/// und auf dessen Baustelle (samt 1 Kachel Rand) Fahrzeuge der Gruppe `g` stehen -- sonst None. Anlass: gross_4 Seed 2 P1
/// (+haeufig, op2-ki#39): die Sammelgruppe stand auf der Seltenerz-Schmelze 65,50, der Wachhund brach den Auftrag nach 8020
/// Ticks ab und die Partie bekam kein Seltenerz. Liefert dazu Platznummer und Zahl der Fahrzeuge.
pub fn build_site_occupied(world: &mut dyn World, z: &State, g: Group) -> Option<(usize, i32, (i32, i32, i32, i32))> {
    let t = world.Tick();
    let mut place: Vec<(usize, (i32, i32, i32, i32))> = Vec::new();
    for i in 0..z.count_sites.max(0) as usize {
        let q = z.sites[i];
        if q.state != P_TRIP && q.state != P_BUILDS { continue; }
        if z.stock_site == i as i32 + 1 || t - q.since < CLEAR_AB { continue; }
        let foot = footprint(world, q.typ as i32);
        place.push((i, (q.x0 as i32 - 1, q.y0 as i32 - 1, q.x0 as i32 + foot.w, q.y0 as i32 + foot.h)));
    }
    if place.is_empty() { return None; }
    let mut n = vec![0i32; place.len()];
    for v in world.GroupEnumerator(g) {
        if !world.IsLive(v) { continue; }
        let lo = world.Location(v);
        let (vx, vy) = (ed_x(world, z, lo), ed_y(world, z, lo));
        for (k, &(_, (x0, y0, x1, y1))) in place.iter().enumerate() {
            if vx >= x0 && vx <= x1 && vy >= y0 && vy <= y1 { n[k] += 1; }
        }
    }
    place.iter().zip(n.iter()).find(|(_, &c)| c > 0).map(|(&(i, r), &c)| (i, c, r))
}

/// Ringsuche um den Wunschpunkt (hoechstens `ring` Kacheln), nur Felder bis `basisMax` Kacheln von der Basismitte; true = gefunden
/// (x, y verschoben), false = nichts frei (x, y unveraendert).
fn waiting_site_search(world: &mut dyn World, z: &State, x: &mut i32, y: &mut i32, h: i32, tower_distance: bool, base_max: i32, ring: i32, avoid: Option<(i32, i32, i32, i32)>) -> bool {
    let mut tower_distance = tower_distance;
    let mut rx0 = [0i32; 160];
    let mut ry0 = [0i32; 160];
    let mut rx1 = [0i32; 160];
    let mut ry1 = [0i32; 160];
    let mut nr = 0usize;
    for &t in BUILDING.iter() {
        for b in world.PlayerBuildingEnum(z.player, t) {
            if nr >= 160 { break; }
            if !world.IsLive(b) { continue; }
            let lo = world.Location(b);
            let g = footprint(world, t);
            rx0[nr] = ed_x(world, z, lo) - g.w / 2 - 2; ry0[nr] = ed_y(world, z, lo) - g.h / 2 - 2;
            rx1[nr] = rx0[nr] + g.w + 3; ry1[nr] = ry0[nr] + g.h + 3; nr += 1;
        }
    }
    // die zu raeumende Baustelle wie ein Gebaeude (Rand 2 Kacheln) meiden (op2-ki#39)
    if let Some((x0, y0, x1, y1)) = avoid { if nr < 160 { rx0[nr] = x0 - 2; ry0[nr] = y0 - 2; rx1[nr] = x1 + 2; ry1[nr] = y1 + 2; nr += 1; } }
    // Erzrouten als Strecken
    let mut sx0 = [0.0f64; 8];
    let mut sy0 = [0.0f64; 8];
    let mut sx1 = [0.0f64; 8];
    let mut sy1 = [0.0f64; 8];
    let mut n_routes = 0usize;
    let mut pairs: Vec<(i32, i32)> = Vec::new();
    for i in 0..MAX_MINES { pairs.push((z.mines_id[i], z.smelter_id[i])); }
    for i in 0..2 { pairs.push((z.rare_mine_id[i], z.rare_smelter_id[i])); }
    for &(mine, smelter) in pairs.iter() {
        // strecke(mine, schmelze)
        if mine == 0 || smelter == 0 || n_routes >= 8 { continue; }
        let (m, s2): (Id, Id) = (mine, smelter);
        if !world.IsLive(m) || !world.IsLive(s2) { continue; }
        let a = world.Location(m);
        let b = world.Location(s2);
        sx0[n_routes] = ed_x(world, z, a) as f64; sy0[n_routes] = ed_y(world, z, a) as f64;
        sx1[n_routes] = ed_x(world, z, b) as f64; sy1[n_routes] = ed_y(world, z, b) as f64; n_routes += 1;
    }
    let free = |world: &mut dyn World, cx: i32, cy: i32, tower_distance: bool| -> bool {
        if !on_map(world, z, cx - h, cy - h, 1) || !on_map(world, z, cx + h, cy + h, 1) { return false; }
        let c = cell(world, z, cx, cy);
        if !cell_passable(world, c) { return false; }
        for i in 0..nr { if cx + h >= rx0[i] && cx - h <= rx1[i] && cy + h >= ry0[i] && cy - h <= ry1[i] { return false; } }
        for i in 0..n_routes {
            let (vx, vy) = (sx1[i] - sx0[i], sy1[i] - sy0[i]);
            let ll = vx * vx + vy * vy;
            let mut u = if ll > 0.0 { ((cx as f64 - sx0[i]) * vx + (cy as f64 - sy0[i]) * vy) / ll } else { 0.0 };
            if u < 0.0 { u = 0.0; }
            if u > 1.0 { u = 1.0; }
            let dx = cx as f64 - (sx0[i] + u * vx);
            let dy = cy as f64 - (sy0[i] + u * vy);
            if dx * dx + dy * dy < (h as f64 + 2.5) * (h as f64 + 2.5) { return false; }
        }
        if tower_distance && towers_at(world, z, cx, cy, h + 3) > 0 { return false; }
        true
    };
    for passage in 0..2 {
        if passage == 1 { if !tower_distance { break; } tower_distance = false; }
        for r in 0..=ring {
            let (mut bx, mut by) = (0i32, 0i32);
            let mut bd = 1e9f64;
            for dy in -r..=r {
                for dx in -r..=r {
                    if (if dx < 0 { -dx } else { dx }) != r && (if dy < 0 { -dy } else { dy }) != r { continue; }
                    let d = (dx * dx + dy * dy) as f64;
                    if distance2(world, *x + dx, *y + dy, z.bx, z.by) > base_max * base_max { continue; } // in der Basis bleiben
                    if d < bd && free(world, *x + dx, *y + dy, tower_distance) { bd = d; bx = dx; by = dy; }
                }
            }
            if bd < 1e9 { *x += bx; *y += by; return true; }
        }
    }
    false
}

// Gemerkte Platzmitten je Spieler (g_platz in globale.rs): 0 Wache, 1 Sammelgruppe, 2 Reserve daheim, 3 Baugruppe, 4 Fabrikgruppe.


/// Kann eine Strukturfabrik den Bausatz `typ` liefern: liegt er schon in einer Bucht, oder ist eine Bucht frei?
/// Ohne Strukturfabrik: ja (dann entscheidet anderes). Rust 2026-11-26 (Savant in op2-rs: volle Buchten der Mission).
/// Can a Structure Factory deliver kit `typ`: is it in a bay already, or is a bay free?
pub fn build_kit_possible(world: &mut dyn World, z: &State, typ: i32) -> bool {
    let sfs: Vec<Id> = world.PlayerBuildingEnum(z.player, mapStructureFactory).into_iter().filter(|&f| world.IsLive(f)).collect();
    if sfs.is_empty() { return true; }
    sfs.iter().any(|&f| (0..6).any(|b| { let k = world.GetFactoryCargo(f, b); k == typ || k == mapNone }))
}

/// Bausaetze aus dem Vorrat: was schon in den Buchten der Strukturfabriken liegt (eine Mission kann sie gefuellt
/// haben), wird zuerst aufgebaut -- es kostet nichts mehr, und volle Buchten halten sonst jeden neuen Bausatz auf.
/// Rust 2026-11-26. Kits in stock: what is already in the Structure Factories' bays is built first.
/// Vorrat beachten: wenn die Strukturfabriken zu Spielbeginn Bausaetze hatten (eine Mehrspielerkarte stattet sie aus), oder
/// mit PAR vorrat auch fuer spaeter liegengebliebene. Use the stock: if the factories had kits at the start, or with PAR vorrat.
pub fn stock_active(z: &State) -> bool { z.stock_start == 1 || par(z.player).stock >= 0.5 }

/// Beim ersten Schritt, vor dem ersten Bauauftrag: lagen zu Spielbeginn Bausaetze in den Buchten?
/// At the first step, before the first build order: were there kits in the bays at the start?
pub fn stock_check(world: &mut dyn World, z: &mut State) {
    if z.stock_start == 0 {
        let sfs: Vec<Id> = world.PlayerBuildingEnum(z.player, mapStructureFactory).into_iter().filter(|&f| world.IsLive(f)).collect();
        let mut types: Vec<i32> = Vec::new();
        for &f in &sfs { for b in 0..6 { let k = world.GetFactoryCargo(f, b); if k != mapNone { types.push(k); } } }
        let kits: Vec<String> = types.iter().map(|&k| name(world, k).to_string()).collect();
        z.stock_start = if kits.is_empty() { 2 } else { 1 };
        // Ein ConVec stellt die Startbausaetze auf, waehrend die BuildingGroup mit den anderen baut (sie nutzt immer nur
        // einen). Jetzt reservieren, bevor die Gruppe ihn aufnimmt -- aus der Gruppe holen liess das Original abstuerzen.
        // One ConVec sets up the starting kits while the BuildingGroup builds with the others; reserved before the
        // group takes it (taking units out of the group crashed the original).
        if !kits.is_empty() {
            let cvs: Vec<Id> = world.PlayerVehicleEnum(z.player).into_iter().filter(|&u| world.IsLive(u) && world.GetType(u) == mapConVec).collect();
            if cvs.len() >= 2 { z.stock_cv = *cvs.iter().max().unwrap(); }
        }
        if !kits.is_empty() {
            notify(world, z, "info", mapStructureFactory, z.bx, z.by, &format!("Bausaetze zu Spielbeginn in der Strukturfabrik: {} -- werden zuerst gebaut", kits.join(", ")));
        }
    }
}

/// Der Vorrat-ConVec: Bausatz aus der Bucht laden (Fahrzeugfabrik zuerst), selbst aufstellen, naechster; am Ende geht er in
/// die BuildingGroup. The stock ConVec: load a kit from a bay (vehicle factory first), set it up, next one; at the end it
/// joins the BuildingGroup.
fn stock_con_vec(world: &mut dyn World, z: &mut State) {
    if z.stock_cv <= 0 { return; }
    let c = z.stock_cv;
    let t = world.Tick();
    if !world.IsLive(c) { z.stock_cv = -1; z.stock_site = 0; return; }
    if z.stock_site > 0 {
        let i = (z.stock_site - 1) as usize;
        let q = z.sites[i];
        if q.state == P_STANDS || stands_present(world, z, &q) {
            z.sites[i].state = P_STANDS; z.sites[i].since = t;
            notify(world, z, "fertig", q.typ as i32, q.x0 as i32, q.y0 as i32, "Gebaeude steht (Vorrat-ConVec)");
            z.stock_site = 0;
        } else if t - z.stock_since > 6000 {
            z.sites[i].state = P_LOCKED;
            notify(world, z, "warte", q.typ as i32, q.x0 as i32, q.y0 as i32, "Vorrat-ConVec: Bau kommt nicht zustande, Platz gesperrt");
            z.stock_site = 0;
        } else if world.GetCurAction(c) == moDone && !world.IsBusy(c) && t - z.stock_since > 200 && world.GetCargo(c) > 0 && world.GetCargo(c) != mapNone {
            // noch beladen und untaetig: Bauauftrag erneuern. Still loaded and idle: repeat the order.
            let g = footprint(world, q.typ as i32);
            let corner = engine(world, z, q.x0 as i32 + g.w, q.y0 as i32 + g.h);
            world.DoBuild(c, q.typ as i32, corner);
            z.stock_since = t;
        }
        return;
    }
    let kit = world.GetCargo(c);
    if kit > 0 && kit != mapNone && BUILDING.contains(&kit) {
        if world.GetCurAction(c) != moDone || world.IsBusy(c) { return; }
        let i = site_choose(world, z, kit);
        if i < 0 { return; }
        let iu = i as usize;
        z.sites[iu].state = P_TRIP; z.sites[iu].since = t; z.sites[iu].convec = c;
        let (x0, y0) = (z.sites[iu].x0 as i32, z.sites[iu].y0 as i32);
        let g = footprint(world, kit);
        let corner = engine(world, z, x0 + g.w, y0 + g.h);
        world.DoBuild(c, kit, corner);
        z.stock_site = i + 1; z.stock_since = t;
        notify(world, z, "bau", kit, x0, y0, &format!("Vorrat-ConVec {} stellt den Startbausatz auf (Platz {}x{})", c, g.w, g.h));
        return;
    }
    // Leer: naechsten Bausatz aus einer Bucht holen. Empty: fetch the next kit from a bay.
    const ROW: [i32; 6] = [mapVehicleFactory, mapTokamak, mapResidence, mapNursery, mapUniversity, mapRobotCommand];
    let sfs: Vec<Id> = world.PlayerBuildingEnum(z.player, mapStructureFactory).into_iter().filter(|&f| world.IsLive(f)).collect();
    let mut choice: Option<(usize, Id, i32)> = None;
    let mut any = false;   // liegt ueberhaupt noch ein Startbausatz? any kit left at all?
    for &f in &sfs {
        for b in 0..6 {
            let k = world.GetFactoryCargo(f, b);
            if k == mapNone || !BUILDING.contains(&k) { continue; }
            any = true;
            if world.GetCurAction(f) != moDone { continue; }   // Fabrik beschaeftigt: spaeter. Factory busy: later.
            // nicht, wofuer die BuildingGroup schon einen Auftrag hat. Not what the group already has an order for.
            if z.sites.iter().any(|p| p.typ as i32 == k && p.state == P_TRIP) { continue; }
            let r = ROW.iter().position(|&x| x == k).unwrap_or(ROW.len());
            if choice.map_or(true, |w| r < w.0) { choice = Some((r, f, b)); }
        }
    }
    let Some((_r, f, b)) = choice else {
        if any { return; }
        // Vorrat leer: der ConVec geht in die BuildingGroup. Stock empty: the ConVec joins the group.
        if z.build_at != 0 && world.GetCurAction(c) == moDone { world.TakeUnit(z.build, c); z.stock_cv = -1;
            notify(world, z, "info", mapConVec, z.bx, z.by, "Vorrat-ConVec: alle Startbausaetze aufgestellt, er geht in die BuildingGroup"); }
        return;
    };
    let dock = world.GetDockLocation(f);
    let cl = world.Location(c);
    if cl.x == dock.x && cl.y == dock.y {
        if t - z.stock_since > 500 { world.DoTransferCargo(f, b); z.stock_since = t; }
    } else if world.GetCurAction(c) == moDone || t - z.stock_since > 3000 {
        world.DoDock(c, dock); z.stock_since = t;
    }
}

pub fn stock_build_up(world: &mut dyn World, z: &mut State) {
    stock_check(world, z);
    if !stock_active(z) { return; }
    stock_con_vec(world, z);
    let sfs: Vec<Id> = world.PlayerBuildingEnum(z.player, mapStructureFactory).into_iter().filter(|&f| world.IsLive(f)).collect();
    let mut in_stock: Vec<i32> = Vec::new();
    for &f in &sfs {
        for b in 0..6 {
            let k = world.GetFactoryCargo(f, b);
            if k != mapNone && BUILDING.contains(&k) { in_stock.push(k); }
        }
    }
    // Immer nur ein Vorrat-Bausatz unterwegs: die BuildingGroup baut der Reihe nach, und eigene Vorhaben (Labor fuer
    // die Kampfforschung) reihen sich so abwechselnd ein, sobald eine Bucht frei ist.
    // Only one stock kit under way at a time, so the AI's own plans (the lab for combat research) take turns.
    // Labor zuerst: solange es kein AdvancedLab gibt und keins unterwegs ist, nur einen Bausatz nehmen, damit eine
    // Bucht frei wird -- die Kampfforschung (Lynx) braucht das Labor. Danach der Rest, einzeln.
    // Lab first: until an Advanced Lab stands or is on its way, take only one kit so a bay frees up.
    let lab = world.PlayerBuildingEnum(z.player, mapAdvancedLab).into_iter().any(|u| world.IsLive(u))
        || z.sites.iter().any(|p| p.typ as i32 == mapAdvancedLab && p.state != P_FREE);
    let en_route = z.sites.iter().filter(|p| p.state == P_TRIP && in_stock.contains(&(p.typ as i32))).count();
    // Ist eine Bucht frei, kommt das Labor vor allen weiteren Bausaetzen. A free bay: the lab goes first.
    if !lab && build_kit_possible(world, z, mapAdvancedLab) && !in_stock.contains(&mapAdvancedLab) {
        if build_record(world, z, mapAdvancedLab, "Labor zuerst: AdvancedLab fuer die Kampfforschung vor den uebrigen Startbausaetzen") {
            return;
        }
    }
    if en_route > 0 || z.stock_cv > 0 { return; }
    const ROW: [i32; 6] = [mapTokamak, mapVehicleFactory, mapResidence, mapNursery, mapUniversity, mapRobotCommand];
    let rank = |k: i32| ROW.iter().position(|&r| r == k).unwrap_or(ROW.len());
    let mut choice = in_stock.clone();
    choice.sort_by_key(|&k| rank(k));
    choice.dedup();
    // Nur Bausaetze, fuer die noch kein Auftrag laeuft. Only kits without an order yet.
    let free = choice.into_iter().find(|&k| {
        let stock = in_stock.iter().filter(|&&x| x == k).count();
        let en_route = z.sites.iter().filter(|p| p.typ as i32 == k && p.state == P_TRIP).count();
        stock > en_route
    });
    if let Some(k) = free {
        build_record(world, z, k, "Bausatz aus dem Vorrat der Strukturfabrik");
    }
}
