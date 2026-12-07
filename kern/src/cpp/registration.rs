//! Anmeldungen knapper Mittel zwischen den Bereichen (Rollen-Umbau Schritt 4, DOKU/bereiche.md). Ein Bereich, der Arbeiter,
//! die Fahrzeugfabrik oder Erz braucht, meldet es hier an; nur dieses Modul schreibt die Wunschfelder des Zustands. Die
//! Rangliste der Ansprueche selbst (Lage, `anspruchDazu`/`beansprucht`) und die Vormerkungen der Bauwahl bleiben, wo sie sind.
use super::*;

/// So lange (Ticks) gilt ein Arbeiterwunsch
pub const WISH_APPLIES: i32 = 1000;

// ---- Arbeiter --------------------------------------------------------------------------------------------------------
/// Arbeiter fuer ein Gebaeude wuenschen, das sonst nicht laeuft (Fahrzeugfabrik, Strukturfabrik + Bau, geparktes Gebaeude).
/// Die Arbeiter-Rangliste (bau/arbeit.rs) legt dafuer Unwichtigeres still. Ein neuer Wunsch ersetzt den alten.
pub fn workers_request(world: &mut dyn World, z: &mut State, workers: i32, rank: i32) {
    z.wish_workers = workers; z.wish_rank = rank; z.wish_since = world.Tick();
}
/// Wunsch erfuellt (das Gebaeude laeuft wieder)
pub fn workers_wish_done(z: &mut State) { z.wish_workers = 0; }
/// Offener Wunsch: (Arbeiter, Rang), solange er juenger als WUNSCH_GILT ist
pub fn workers_wish(world: &mut dyn World, z: &State) -> Option<(i32, i32)> {
    if z.wish_workers > 0 && world.Tick() - z.wish_since < WISH_APPLIES { Some((z.wish_workers, z.wish_rank)) } else { None }
}
/// Neue Partie im selben Thread: alle Spieler (globale::zuruecksetzen)
pub fn reset_registration() { VEH_WISH.with(|w| *w.borrow_mut() = [(0, 0, 0, 0); 8]); ORE_WISH.with(|w| *w.borrow_mut() = [[(0, 0, 0, 0, 0); MAX_BASES]; 8]); ORE_MESSAGE.with(|m| *m.borrow_mut() = [[0; MAX_BASES]; 8]); }
/// Neues Spiel
pub fn reset(z: &mut State) {
    z.wish_workers = 0; z.wish_rank = 0; z.wish_since = 0;
    VEH_WISH.with(|w| w.borrow_mut()[(z.player & 7) as usize] = (0, 0, 0, 0));
}

// ---- Fahrzeugfabrik --------------------------------------------------------------------------------------------------
/// Truppenfuehrung: Wache, Sammelgruppe oder Reserve unter Soll -- die Fabrikgruppe soll Kampffahrzeuge bauen
pub fn combat_demand_notify(z: &mut State, an: bool) { z.groups_demand = if an { 1 } else { 0 }; }
/// Braucht der Kampf Fahrzeuge aus der Fabrik?
pub fn combat_demand(z: &State) -> bool { z.groups_demand != 0 }
/// Die zweite Basis wartet auf ConVecs aus der Fabrik der Hauptbasis (nur mit getrennten Basen)
pub fn second_base_waits(z: &State) -> bool { super::mode::behavior_of(z).bases_separate && super::second_base::waits_on_vehicle(z) }
/// Wer die Fahrzeugfabrik gerade braucht (sie darf dann nicht stillgelegt werden)
#[derive(Clone, Copy)]
pub struct FactoryWishes { pub combat: bool, pub second_base: bool, pub order: bool }
pub fn factory_wishes(world: &mut dyn World, z: &State) -> FactoryWishes {
    FactoryWishes { combat: combat_demand(z), second_base: second_base_waits(z), order: super::order::vehicles_open(world, z) }
}
thread_local! {
    /// Wirtschaftsfahrzeug, das eine Basis ohne bereite Fabrik in der Naehe braucht (automatische Zweitbasis: Lastwagen,
    /// Robo-Miner, ConVec, Earthworker): (Typ, Tick, Ziel x, Ziel y in Editor-Kacheln) je Spieler
    static VEH_WISH: std::cell::RefCell<[(i32, i32, i32, i32); 8]> = const { std::cell::RefCell::new([(0, 0, 0, 0); 8]) };
}
/// Eine Basis ohne freie naechste Fabrik wuenscht ein Wirtschaftsfahrzeug fuer ihre Mitte (zx, zy); die Fahrzeugwahl der
/// Startbasis baut es (fahrzeugWahl) in der Fabrik mit der kuerzesten Lieferzeit dorthin (fabrikFuer), die Basis nimmt es
/// dann als freies. Gilt WUNSCH_GILT Ticks, die Basis erneuert ihn, solange er offen ist.
pub fn vehicle_request(world: &mut dyn World, z: &State, typ: i32, target_x: i32, target_y: i32) {
    let t = world.Tick();
    VEH_WISH.with(|w| w.borrow_mut()[(z.player & 7) as usize] = (typ, t, target_x, target_y));
}
/// Die Fahrzeugwahl hat ein Fahrzeug dieses Typs in Auftrag gegeben: ein offener Wunsch nach diesem Typ ist erfuellt
/// (op2-ki#9; vorher galt er weiter, bis die Basis ein freies Fahrzeug fand -- die Startbasis baute fuer eine Mine der
/// Zweitbasis 4 Robo-Miner in ~1400 Ticks, op2-ki#22)
pub fn vehicle_wish_fulfilled(z: &State, typ: i32) {
    VEH_WISH.with(|w| { let mut w = w.borrow_mut(); let i = (z.player & 7) as usize; if w[i].0 == typ { w[i] = (0, 0, 0, 0); } });
}
/// Offener Fahrzeugwunsch einer anderen Basis (Typ)
pub fn vehicle_wish(world: &mut dyn World, z: &State) -> Option<i32> {
    vehicle_wish_target(world, z).map(|(typ, _, _)| typ)
}
/// Offener Fahrzeugwunsch mit Ziel: (Typ, x, y in Editor-Kacheln)
pub fn vehicle_wish_target(world: &mut dyn World, z: &State) -> Option<(i32, i32, i32)> {
    let (typ, since, x, y) = VEH_WISH.with(|w| w.borrow()[(z.player & 7) as usize]);
    if typ > 0 && world.Tick() - since < WISH_APPLIES { Some((typ, x, y)) } else { None }
}

// ---- Fahrzeugfabrik-Pool (op2-ki#9 Stufe 2, Plan 01.12.) ---------------------------------------------------------------
/// Lieferzeit (Ticks) eines Fahrzeugs aus einer Fabrik: Warteschlange (Rest des laufenden Auftrags) + Fahrweg zur Zielbasis
/// (Luftlinie x 1,3 fuer Umwege, ConVec-Tempo)
pub fn delivery_time(wait: f64, path_tiles: f64) -> f64 { wait.max(0.0) + path_tiles * 1.3 * super::second_base::CV_TICKS_PER_TILE }

/// Fahrzeugfabriken des gemeinsamen Pools: alle laufenden (Strom, Arbeiter, fertig gebaut) des Spielers, ausser denen einer
/// unabhaengigen Basis des Missionsmodus (die baut nur fuer sich, Stufe 4)
pub fn pool_factories(world: &mut dyn World, z: &State) -> Vec<Id> {
    let sp = z.player;
    let all = super::base_world::without_sight(|| world.PlayerBuildingEnum(sp, mapVehicleFactory));
    all.into_iter().filter(|&v| world.IsLive(v) && world.GetCurAction(v) != moObjWait && world.HasPower(v) && world.HasWorkers(v)
        && !super::second_base::not_start(&*world, z, v)).collect()
}

/// Die Fabrik des Pools mit der kuerzesten Lieferzeit fuer ein Fahrzeug `typ` an die Editor-Kachel (zx, zy); dazu, ob sie
/// gerade frei ist. Eine belegte Fabrik wartet den Rest ihres Auftrags (bekannt beim Auftrag der Startbasis, sonst die
/// halbe Bauzeit des Typs). None: keine Fabrik laeuft.
pub fn factory_for(world: &mut dyn World, z: &State, typ: i32, target_x: i32, target_y: i32) -> Option<(Id, bool)> {
    let t = world.Tick();
    let sp = z.player;
    let mut best: Option<(f64, Id, bool)> = None;
    for v in pool_factories(world, z) {
        let free = !world.IsBusy(v) && world.GetCurAction(v) == moDone;
        let wait = if free { 0.0 } else if z.veh_typ != 0 && z.veh_vf == v {
            (world.GetBuildTime(z.veh_typ, sp) * 4 - (t - z.veh_since)) as f64
        } else { (world.GetBuildTime(typ, sp) * 2) as f64 };
        let lo = world.Location(v);
        let (vx, vy) = (ed_x(world, z, lo), ed_y(world, z, lo));
        let path = ((wrap_dx(vx - target_x).pow(2) + (vy - target_y).pow(2)) as f64).sqrt();
        let lz = delivery_time(wait, path);
        if best.map_or(true, |(b, _, _)| lz < b) { best = Some((lz, v, free)); }
    }
    best.map(|(_, v, free)| (v, free))
}

/// Ein Kampffahrzeug ist dazugekommen oder in Auftrag (fuer die Selbstpruefung)
pub fn combat_veh_seen(z: &mut State, t: i32) { z.last_combat_veh = t; }

// ---- Erz -------------------------------------------------------------------------------------------------------------
thread_local! {
    /// Bauwunsch je Basis (op2-ki#9 Stufe 3): (Typ, Rang, Erz, Seltenerz, Tick) je Spieler und Basis-Eintrag
    static ORE_WISH: std::cell::RefCell<[[(i32, i32, i32, i32, i32); MAX_BASES]; 8]> = const { std::cell::RefCell::new([[(0, 0, 0, 0, 0); MAX_BASES]; 8]) };
}
/// Anspruchs-Typ eines Bauwunschs der Basis `nr` in der Rangliste (negativ: kein Gebaeudetyp; `beansprucht(.., ohneVorhaben)`
/// laesst damit genau den eigenen Wunsch aus)
pub fn ore_wish_typ(nr: usize) -> i32 { -100 - nr as i32 }
/// Erz-Rangliste ueber alle Basen (op2-ki#9 Stufe 3, Plan 01.12.): eine Basis ohne eigene Bauwahl (Zweitbasis) meldet ihren
/// naechsten Bau mit Rang (Nutzen, Basiswert als Gewicht) an; die Startbasis traegt ihn in ihre Ansprueche ein
/// (`erzWuenscheEintragen`), so halten wichtigere Bauwuensche jeder Basis ihr Erz gegen unwichtigere jeder anderen.
pub fn ore_request(world: &mut dyn World, z: &State, nr: usize, typ: i32, rank: i32, ore: i32, rare: i32) {
    if nr == 0 || nr >= MAX_BASES { return; }
    let t = world.Tick();
    // je Basis ein Wunsch: im selben Schritt bleibt der wichtigste (sonst ersetzte die Fahrzeugfabrik den Turm davor)
    ORE_WISH.with(|w| { let mut w = w.borrow_mut(); let e = &mut w[(z.player & 7) as usize][nr];
        if !(e.0 > 0 && e.4 == t && e.1 >= rank) { *e = (typ, rank, ore, rare, t); } });
}
thread_local! {
    /// letzte Meldung "angemeldet" je Spieler und Basis (Tick)
    static ORE_MESSAGE: std::cell::RefCell<[[i32; MAX_BASES]; 8]> = const { std::cell::RefCell::new([[0; MAX_BASES]; 8]) };
}
/// Darf die Basis `nr` ihren Bauwunsch melden (hoechstens alle 4000 Ticks)?
pub fn ore_wish_notify(world: &mut dyn World, z: &State, nr: usize) -> bool {
    if nr >= MAX_BASES { return false; }
    let t = world.Tick();
    ORE_MESSAGE.with(|m| { let mut m = m.borrow_mut(); let e = &mut m[(z.player & 7) as usize][nr];
        if *e != 0 && t - *e < 4000 { false } else { *e = t; true } })
}
/// Offener Bauwunsch der Basis `nr` (Typ)
pub fn ore_wish(world: &mut dyn World, z: &State, nr: usize) -> Option<i32> {
    if nr >= MAX_BASES { return None; }
    let (typ, _, _, _, since) = ORE_WISH.with(|w| w.borrow()[(z.player & 7) as usize][nr]);
    if typ > 0 && world.Tick() - since < WISH_APPLIES { Some(typ) } else { None }
}
/// Das Erz fuer den Bau `typ` reicht: ein Wunsch der Basis `nr` nach diesem Typ ist erledigt
pub fn ore_wish_done(z: &State, nr: usize, typ: i32) {
    if nr >= MAX_BASES { return; }
    ORE_WISH.with(|w| { let mut w = w.borrow_mut(); let e = &mut w[(z.player & 7) as usize][nr]; if e.0 == typ { *e = (0, 0, 0, 0, 0); } });
}
/// Offene Bauwuensche der Zweitbasen (juenger als WUNSCH_GILT) als Ansprueche in die Lage (arbeitErheben, Startbasis)
pub fn ore_wishes_enter(world: &mut dyn World, z: &State, l: &mut Situation) {
    let t = world.Tick();
    let all = ORE_WISH.with(|w| w.borrow()[(z.player & 7) as usize]);
    for (nr, &(typ, rank, ore, rare, since)) in all.iter().enumerate() {
        if typ <= 0 || t - since >= WISH_APPLIES { continue; }
        claim_in_addition(world, l, ore_wish_typ(nr), rank, 0, 0, ore, rare, true);
    }
}
/// Erz fuer etwas vormerken, das Vorrang vor neuen Bauten hat (Aussenposten der Mission, offene Roehren).
/// `nurWennLeer`: den Grund nur setzen, wenn noch keiner eingetragen ist.
pub fn ore_reserve(l: &mut Situation, ore: i32, what_for: &'static str, only_if_empty: bool) {
    l.before_ore += ore;
    if !only_if_empty || l.before_for.is_empty() { l.before_for = what_for; }
}

#[cfg(test)]
mod tests {
    use super::delivery_time;
    #[test]
    fn delivery_time_of_the_factory_pools() {
        // freie Fabrik weit weg gegen belegte nah: die nahe gewinnt, solange ihr Rest kuerzer ist als der Umweg
        let far = delivery_time(0.0, 80.0);
        let near = delivery_time(1200.0, 10.0);
        assert!(near < far, "{} {}", near, far);
        assert!(delivery_time(5000.0, 10.0) > far);
        assert_eq!(delivery_time(-100.0, 0.0), 0.0);
    }
}
