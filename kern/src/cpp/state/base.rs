//! Basen als Instanzen (Rollen-Umbau Schritt 6.1, DOKU/basis-instanz.md): alles, was einer Basis gehoert, in einer
//! Struktur `Basis`; ein Spieler hat bis zu MAX_BASEN Basen, die Startbasis ist Basis 0.
//!
//! Die gerade bearbeitete Basis steht in den Feldern des Zustands (`z.bx`, `z.plaetze`, ...) -- so laeuft der
//! Fachcode unveraendert. Basis 0 steht dort immer, ausserhalb der Schleife auch; die anderen liegen in `z.basen[k]` und
//! werden fuer ihren Durchgang in den Zustand getauscht (`fuerJedeBasis`). Spielerweit (nicht je Basis): Lager, Arbeiter
//! und ihre Rangliste (Personal), Forschung, Raumfahrt, Kampf, Feindlage, bekannte Baken.
//! Erzeugt aus den Typen in spieler.rs (Feldliste in dieser Datei pflegen, Tausch und Test folgen ihr).
use super::*;

/// Hoechstens so viele Basen je Spieler (Startbasis eingeschlossen)
pub const MAX_BASES: usize = 8;

/// Art einer Basis: welche Bereiche auf ihr laufen und wie weit (`stufen`)
pub const BASE_START: i32 = 0;
/// Aussenposten der Mission Groesse 4 (unabhaengige zweite Basis, zweitbasis.rs): eigene BuildingGroup, Bauplaetze,
/// Erzrouten, Reparatur und Roehren; was er baut, sagt seine eigene Bauliste (zweitbasis::postenBau)
pub const BASE_POST: i32 = 1;
/// Automatische Zweitbasis (Mehrspieler, PAR zweitbasis, Groesse 0) mit PAR zbInstanz: eigene Mitte, Plaetze, Bauliste
/// (zweitbasis::zweitBau), Erzrouten und Roehren; ohne eigene Strukturfabrik baut sie mit der BuildingGroup der Startbasis
/// (geteilte Gruppe, `geteilt`). Ihr gehoeren die Gebaeude, die naeher an ihr als an der Startbasis stehen, und die
/// Lastwagen ihrer Routen; die anderen Fahrzeuge (ConVecs, Earthworker, Kampffahrzeuge) bleiben bei der Startbasis.
pub const BASE_SECOND: i32 = 2;

/// Wie weit ein Bereich auf einer Basis laeuft
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    /// laeuft nicht
    Off,
    /// nur halten, was die Basis hat (Bau: Plaetze und Gruppe nachfuehren, Neues nur aus der Bauliste ihrer Art;
    /// Erz: nur die Routen; Roehren: nur Anschluesse)
    Hold,
    /// wie die Startbasis
    Full,
}

/// Bereichsstufen einer Basis (Reihenfolge wie im Takt)
#[derive(Clone, Copy, Debug)]
pub struct Stages { pub build: Stage, pub vehicles: Stage, pub repair: Stage, pub ore: Stage, pub defense: Stage, pub colony: Stage, pub tubes: Stage, pub special_buildings: Stage }

impl Stages {
    pub const FULL: Stages = Stages { build: Stage::Full, vehicles: Stage::Full, repair: Stage::Full, ore: Stage::Full, defense: Stage::Full, colony: Stage::Full, tubes: Stage::Full, special_buildings: Stage::Full };
    pub const OFF: Stages = Stages { build: Stage::Off, vehicles: Stage::Off, repair: Stage::Off, ore: Stage::Off, defense: Stage::Off, colony: Stage::Off, tubes: Stage::Off, special_buildings: Stage::Off };
}

/// Bereichsstufen einer Basis ausser der Startbasis aus ihrer Lage (op2-ki#21; vorher je Art): was sie baut, waehlt ihre
/// Bauwahl (Bau Halten: Gruppe und Plaetze nachfuehren, Neues aus zweitbasis::basisWahl), Erz nur ihre Routen, Roehren nur
/// Anschluesse; ihre Fahrzeuge bestellt sie selbst (Fabrik-Pool), Mauern an ihren Zugaengen plant die Startbasis (mauer.rs),
/// keinen Bebauungsplan, keine Sonderbauten. Reparatur nur selbststaendig (eigene Gruppe mit eigenen ConVecs, Spinne);
/// beliefert repariert die Startbasis ihre Gebaeude mit (garage::gebaeudeSchaeden).
pub fn stages(supplied: bool) -> Stages {
    Stages { build: Stage::Hold, vehicles: Stage::Off, repair: if supplied { Stage::Off } else { Stage::Full }, ore: Stage::Hold,
        defense: Stage::Off, colony: Stage::Off, tubes: Stage::Hold, special_buildings: Stage::Off }
}

/// Alles, was einer Basis gehoert
#[derive(Clone, Copy, bytemuck::Zeroable)]
#[repr(C)]
pub struct Base {
    /// Art (BASIS_*): nur noch der Gruendungsweg (Startbasis, Aussenposten der Mission, automatische Zweitbasis). Eine Rolle je
    /// Basis gibt es nicht (op2-ki#8): die Persoenlichkeit gilt spielerweit, die Basis hat Zwecke.
    pub kind: i32,
    /// Zwecke (op2-ki#8, zwecke.rs): Wert je Zweck (Erz, Platz, Front, Zuflucht) in Erzwert im Planungshorizont, Zuschlag aus
    /// der Missionsvorgabe (nicht in `zweck`, `zwecke::zwecke` rechnet ihn dazu), Bedrohung am Ort (0..1), erste Messung (Tick, 0 = noch nie), vorgegebener Zweck
    /// aus dem Missionsbefehl (ZWECK_* + 1, 0 = keiner). Nicht getauscht: liegen fuer alle Basen in `z.basen[k]`.
    pub purpose: [f64; 4],
    pub purpose_min: f64,
    pub threat: f64,
    pub purpose_since: i32,
    pub purpose_preset: i32,
    /// Anlass der Gruendung durch den Gruendungsplaner (op2-ki#7, gruendung.rs): ihr erster Zweck (ZWECK_* + 1, 0 = keiner)
    pub occasion: i32,
    /// Auftrag der Startbasis fuer einen spielerweiten Bau (Modus A, op2-ki#21 basiswahl.rs): Typ (0 = keiner) und Tick. Die
    /// Startbasis waehlt ihn mit der spielerweiten Lage; gebaut wird an der Basis mit dem hoechsten Zweck Platz. Nicht getauscht.
    pub job_typ: i32,
    pub job_since: i32,
    /// Gruendung: 0 = noch in Gruendung (ihre Bereiche laufen nicht, die Gruendung fuehrt zweitbasis.rs), 1 = selbststaendig;
    /// `zweit` = Platz der Zweitbasis + 1, die sie gegruendet hat (0 = keine)
    pub founding: i32,
    pub second: i32,
    // Mitte
    pub bx: i32,
    pub by: i32,
    // Bau: Bausaetze, BuildingGroup, Plaetze, Roehren, Startvorrat, Laden an der Strukturfabrik
    pub next_connection: i32,
    pub kit_typ: i32,
    pub kit_since: i32,
    pub kit_locked_typ: [i32; 8],
    pub kit_locked_until: [i32; 8],
    pub kit_pause_until: i32,
    pub build: Group,
    pub build_at: i32,
    pub sites: [Site; 48],
    pub count_sites: i32,
    pub tubes: [Tube; 48],
    pub count_tubes: i32,
    pub stock_start: i32,
    pub stock_cv: i32,
    pub stock_site: i32,
    pub stock_since: i32,
    pub load_convec: i32,
    pub load_since: i32,
    // Fahrzeugfabrik
    pub veh_typ: i32,
    pub veh_since: i32,
    pub veh_pause_until: i32,
    pub factory_still: i32,
    pub factory_still_w: [i32; 4],
    pub econ_priority: i32,
    pub veh_vf: Id,
    // Erz: Minen, Schmelzen, Routen, Baken, Miner, Lastwagen
    pub mines_id: [i32; 4],
    pub smelter_id: [i32; 4],
    pub mines_group: [Group; 4],
    pub beacon_target: i32,
    pub beacon_miner: i32,
    pub beacon_since: i32,
    pub miner_since: i32,
    pub miner_before: i32,
    pub truck_before_beacon: i32,
    pub truck_before: [i32; 2],
    pub beacons_x: [i32; 4],
    pub beacons_y: [i32; 4],
    pub count_beacons: i32,
    pub lock_beacon: [i32; 8],
    pub lock_until: [i32; 8],
    pub miner_path: i32,
    pub mines_seen: i32,
    pub mines_build_at: i32,
    pub mines_build: Group,
    // Seltenerz
    pub rare_mine_id: [i32; 2],
    pub rare_smelter_id: [i32; 2],
    pub rare_group: [Group; 2],
    pub rare_beacon: i32,
    pub rare_beacon_since: i32,
    pub rare_miner: i32,
    pub rare_miner_since: i32,
    // Garage
    pub gar_bay: [i32; 6],
    pub gar_free: [i32; 6],
    pub gar_on: i32,
    pub gar_on_since: i32,
    pub gar_out: i32,
    pub gar_out_since: i32,
    pub gar_count: i32,
}

impl Base {
    /// Leere Basis (alles 0, wie der Zustand selbst angelegt wird)
    /// Ohne unsafe: `Zeroable` prueft beim Bauen, dass jedes Feld mit Nullen gueltig ist (op2-ki#34).
    pub fn null() -> Base {
        bytemuck::Zeroable::zeroed()
    }
}

impl State {
    /// Basisfelder des Zustands mit denen von `b` tauschen
    pub fn base_swap(&mut self, b: &mut Base) {
        std::mem::swap(&mut self.bx, &mut b.bx);
        std::mem::swap(&mut self.by, &mut b.by);
        std::mem::swap(&mut self.next_connection, &mut b.next_connection);
        std::mem::swap(&mut self.kit_typ, &mut b.kit_typ);
        std::mem::swap(&mut self.kit_since, &mut b.kit_since);
        std::mem::swap(&mut self.kit_locked_typ, &mut b.kit_locked_typ);
        std::mem::swap(&mut self.kit_locked_until, &mut b.kit_locked_until);
        std::mem::swap(&mut self.kit_pause_until, &mut b.kit_pause_until);
        std::mem::swap(&mut self.build, &mut b.build);
        std::mem::swap(&mut self.build_at, &mut b.build_at);
        std::mem::swap(&mut self.sites, &mut b.sites);
        std::mem::swap(&mut self.count_sites, &mut b.count_sites);
        std::mem::swap(&mut self.tubes, &mut b.tubes);
        std::mem::swap(&mut self.count_tubes, &mut b.count_tubes);
        std::mem::swap(&mut self.stock_start, &mut b.stock_start);
        std::mem::swap(&mut self.stock_cv, &mut b.stock_cv);
        std::mem::swap(&mut self.stock_site, &mut b.stock_site);
        std::mem::swap(&mut self.stock_since, &mut b.stock_since);
        std::mem::swap(&mut self.load_convec, &mut b.load_convec);
        std::mem::swap(&mut self.load_since, &mut b.load_since);
        std::mem::swap(&mut self.veh_typ, &mut b.veh_typ);
        std::mem::swap(&mut self.veh_since, &mut b.veh_since);
        std::mem::swap(&mut self.veh_pause_until, &mut b.veh_pause_until);
        std::mem::swap(&mut self.factory_still, &mut b.factory_still);
        std::mem::swap(&mut self.factory_still_w, &mut b.factory_still_w);
        std::mem::swap(&mut self.econ_priority, &mut b.econ_priority);
        std::mem::swap(&mut self.veh_vf, &mut b.veh_vf);
        std::mem::swap(&mut self.mines_id, &mut b.mines_id);
        std::mem::swap(&mut self.smelter_id, &mut b.smelter_id);
        std::mem::swap(&mut self.mines_group, &mut b.mines_group);
        std::mem::swap(&mut self.beacon_target, &mut b.beacon_target);
        std::mem::swap(&mut self.beacon_miner, &mut b.beacon_miner);
        std::mem::swap(&mut self.beacon_since, &mut b.beacon_since);
        std::mem::swap(&mut self.miner_since, &mut b.miner_since);
        std::mem::swap(&mut self.miner_before, &mut b.miner_before);
        std::mem::swap(&mut self.truck_before_beacon, &mut b.truck_before_beacon);
        std::mem::swap(&mut self.truck_before, &mut b.truck_before);
        std::mem::swap(&mut self.beacons_x, &mut b.beacons_x);
        std::mem::swap(&mut self.beacons_y, &mut b.beacons_y);
        std::mem::swap(&mut self.count_beacons, &mut b.count_beacons);
        std::mem::swap(&mut self.lock_beacon, &mut b.lock_beacon);
        std::mem::swap(&mut self.lock_until, &mut b.lock_until);
        std::mem::swap(&mut self.miner_path, &mut b.miner_path);
        std::mem::swap(&mut self.mines_seen, &mut b.mines_seen);
        std::mem::swap(&mut self.mines_build_at, &mut b.mines_build_at);
        std::mem::swap(&mut self.mines_build, &mut b.mines_build);
        std::mem::swap(&mut self.rare_mine_id, &mut b.rare_mine_id);
        std::mem::swap(&mut self.rare_smelter_id, &mut b.rare_smelter_id);
        std::mem::swap(&mut self.rare_group, &mut b.rare_group);
        std::mem::swap(&mut self.rare_beacon, &mut b.rare_beacon);
        std::mem::swap(&mut self.rare_beacon_since, &mut b.rare_beacon_since);
        std::mem::swap(&mut self.rare_miner, &mut b.rare_miner);
        std::mem::swap(&mut self.rare_miner_since, &mut b.rare_miner_since);
        std::mem::swap(&mut self.gar_bay, &mut b.gar_bay);
        std::mem::swap(&mut self.gar_free, &mut b.gar_free);
        std::mem::swap(&mut self.gar_on, &mut b.gar_on);
        std::mem::swap(&mut self.gar_on_since, &mut b.gar_on_since);
        std::mem::swap(&mut self.gar_out, &mut b.gar_out);
        std::mem::swap(&mut self.gar_out_since, &mut b.gar_out_since);
        std::mem::swap(&mut self.gar_count, &mut b.gar_count);
    }
}

/// Nummer der gerade bearbeiteten Basis (Index fuer Speicher je Basis, z. B. Bebauungsplan, Wegefeld, Bezirke)
pub fn base_num(z: &State) -> usize { (z.active_base.max(0) as usize).min(MAX_BASES - 1) }

/// Mitte der Basis k, gleich ob sie gerade im Zustand steht oder nicht (Basis 0 liegt waehrend des Durchgangs einer anderen
/// in z.basen[aktive])
pub fn base_middle(z: &State, k: usize) -> (i32, i32) {
    let a = base_num(z);
    if k == a { (z.bx, z.by) } else if k == 0 { (z.bases[a].bx, z.bases[a].by) } else { let b = &z.bases[k.min(MAX_BASES - 1)]; (b.bx, b.by) }
}

/// Anzahl der Basen (mindestens die Startbasis)
pub fn count_bases(z: &State) -> usize { (z.count_bases.max(1) as usize).min(MAX_BASES) }

/// Bereichsstufen der gerade bearbeiteten Basis: Startbasis voll, eine Basis in Gruendung aus, sonst aus ihrer Lage (beliefert
/// oder selbststaendig, `stufen`)
pub fn stages_active(z: &State) -> Stages {
    let k = base_num(z);
    if k == 0 { return Stages::FULL; }
    let b = &z.bases[k];
    if b.founding == 0 { Stages::OFF } else { stages(shared_kind(z, k)) }
}

/// Wird Basis k (nicht die Startbasis) beliefert, baut sie also mit der Gruppe der Startbasis? (op2-ki#9)
pub fn supplied(z: &State, k: usize) -> bool { k != 0 && k < count_bases(z) && shared_kind(z, k) }

/// Neue Basis anlegen (Art, Mitte, Platz der Zweitbasis + 1). Nur ausserhalb der Basis-Schleife (Startbasis im Zustand).
/// None = Liste voll.
pub fn new_base(z: &mut State, kind: i32, x: i32, y: i32, second: i32) -> Option<usize> {
    let k = count_bases(z);
    if k >= MAX_BASES || z.active_base != 0 { return None; }
    let mut b = Base::null();
    b.kind = kind; b.bx = x; b.by = y; b.second = second; b.miner_path = 1;
    z.bases[k] = b;
    z.count_bases = k as i32 + 1;
    Some(k)
}

/// `f` mit Basis k im Zustand (ausserhalb der Basis-Schleife, Startbasis im Zustand), danach zurueck
pub fn with_base<R>(z: &mut State, k: usize, f: impl FnOnce(&mut State) -> R) -> R {
    if k == 0 || k >= count_bases(z) || z.active_base != 0 { return f(z); }
    let mut b = z.bases[k]; z.base_swap(&mut b); z.bases[k] = b;
    z.active_base = k as i32;
    let r = f(z);
    z.active_base = 0;
    let mut b = z.bases[k]; z.base_swap(&mut b); z.bases[k] = b;
    r
}

/// BuildingGroup der Basis k, gleich ob sie gerade im Zustand steht oder nicht
pub fn base_group(z: &State, k: usize) -> Group {
    let a = base_num(z);
    if k == a { z.build } else if k == 0 { z.bases[a].build } else { z.bases[k.min(MAX_BASES - 1)].build }
}

/// Die Felder der Basis j, gleich ob sie gerade im Zustand steht (dann `None`) oder in `z.basen` liegt
fn base_fields(z: &mut State, j: usize) -> Option<&mut Base> {
    let a = base_num(z);
    if j == a { None } else if j == 0 { Some(&mut z.bases[a]) } else { Some(&mut z.bases[j.min(MAX_BASES - 1)]) }
}

/// Baut die gerade bearbeitete Basis mit der BuildingGroup der Startbasis (Zweitbasis ohne eigene Strukturfabrik)?
/// Sobald sie eine eigene Strukturfabrik hat, baut sie mit ihrer eigenen Gruppe (zweitbasis::zweitGruppe, op2-ki#15 Teil 3).
pub fn shared(z: &State) -> bool {
    let k = base_num(z);
    k != 0 && shared_kind(z, k)
}

/// Baut Basis k (nicht die Startbasis) mit der Gruppe der Startbasis? Zweitbasis ohne eigene Gruppe, Aussenposten der Mission
/// beliefert (op2-ki#9 Stufe 4: Groesse 4 ohne eigene Strukturfabrik)
pub fn shared_kind(z: &State, k: usize) -> bool {
    let b = &z.bases[k.min(MAX_BASES - 1)];
    (b.kind == BASE_SECOND && !super::super::second_base::own_group(z.player, b.second))
        || (b.kind == BASE_POST && super::super::second_base::post_shared(z.player, b.second))
}

/// Ist die gerade bearbeitete Basis eine automatische Zweitbasis (BASIS_ZWEIT, mit geteilter oder eigener Gruppe)? Sie baut
/// keine eigenen Lastwagen fuer ihre Routen ausser in ihrer Fabrik und nimmt freie des Spielers (erz::lkwKandidaten).
pub fn is_second(z: &State) -> bool {
    let k = base_num(z);
    k != 0 && z.bases[k].kind == BASE_SECOND
}

/// Die anderen Basen, die dieselbe BuildingGroup wie die gerade bearbeitete nutzen (fuer die Startbasis: die Zweitbasen
/// mit geteilter Gruppe)
fn co_builder(z: &State) -> Vec<usize> {
    if base_num(z) != 0 || z.build_at == 0 { return Vec::new(); }
    (1..count_bases(z)).filter(|&j| (z.bases[j].kind == BASE_SECOND || z.bases[j].kind == BASE_POST) && z.bases[j].build_at != 0 && z.bases[j].build == z.build).collect()
}

/// Kennzeichen (Platz.raster) eines Platzes, den der Konvoi einer fernen Zweitbasis baut (op2-ki#40, zweitbasis::lieferFern):
/// er liegt nicht in der geteilten Gruppe -- zaehlt dort nicht als offen, der Wachhund bricht ihn nicht ab, und die Gruppe
/// aufloesen gibt ihn nicht frei
pub const SITE_CONVOY: i16 = 2;
/// Offen in der geteilten Gruppe (aufgezeichnet, noch nicht stehend, nicht per Konvoi)?
fn in_group_open(q: &Site) -> bool { (q.state == P_TRIP || q.state == P_BUILDS) && q.raster != SITE_CONVOY }

/// Offene Plaetze (aufgezeichnet, noch nicht stehend) der Mitbauer in der geteilten Gruppe: alle (typ < 0) oder einer Sorte.
/// Die Gruppe baut nacheinander, also zaehlen sie fuer die Startbasis mit (wie frueher in ihren eigenen Plaetzen).
pub fn shared_open(z: &State, typ: i32) -> i32 {
    let mut n = 0;
    for j in co_builder(z) {
        let b = &z.bases[j];
        for i in 0..b.count_sites.max(0) as usize {
            let q = b.sites[i];
            if (typ < 0 || q.typ as i32 == typ) && in_group_open(&q) { n += 1; }
        }
    }
    n
}

/// Offene Plaetze der anderen Basen (auch der Startbasis) in derselben Gruppe wie die gerade bearbeitete Basis (op2-ki#31,
/// zweitbasis::gruppeAmZug); fuer die Startbasis selbst 0 (sie zaehlt die Mitbauer mit geteiltOffen)
pub fn shared_other_open(z: &State) -> i32 {
    let a = base_num(z);
    if a == 0 || z.build_at == 0 { return 0; }
    let g = z.build;
    let mut n = 0;
    for j in 0..count_bases(z) {
        if j == a { continue; }
        let b = if j == 0 { &z.bases[a] } else { &z.bases[j] };
        if b.build_at == 0 || b.build != g { continue; }
        for i in 0..b.count_sites.max(0) as usize {
            if in_group_open(&b.sites[i]) { n += 1; }
        }
    }
    n
}

/// Ist ein Auftrag eines Mitbauers offen, der vor Tick `seit` aufgezeichnet wurde (er steht in der Gruppe davor)? Fuer die
/// Wartegrenze der Startbasis (op2-ki#37, bau::bauGruppe)
pub fn shared_older_open(z: &State, since: i32) -> bool {
    co_builder(z).into_iter().any(|j| { let b = &z.bases[j];
        (0..b.count_sites.max(0) as usize).any(|i| { let q = b.sites[i]; in_group_open(&q) && q.since < since }) })
}

/// Haengt ein offener Platz eines Mitbauers? (Basis, Platz, seit) des ersten, der laenger als `geduld(x0, y0)` offen ist
pub fn shared_stuck(z: &State, t: i32, patience: impl Fn(i32, i32) -> i32) -> Option<(usize, usize, i32, i32, i32)> {
    for j in co_builder(z) {
        let b = &z.bases[j];
        for i in 0..b.count_sites.max(0) as usize {
            let q = b.sites[i];
            if in_group_open(&q) && t - q.since > patience(q.x0 as i32, q.y0 as i32) { return Some((j, i, q.typ as i32, q.x0 as i32, q.y0 as i32)); }
        }
    }
    None
}

/// Die geteilte Gruppe wird aufgeloest: offene Plaetze der Mitbauer freigeben (der haengende, falls angegeben, gesperrt),
/// ihre Gruppe vergessen (sie uebernehmen die neue der Startbasis). Offene Kommandozentralen einer Zweitbasis,
/// die auf sie wartet (Gruendung, Neubau: ccBleibt), bleiben offen: die Startbasis zeichnet sie in der neuen Gruppe gleich
/// wieder auf (bau::gruppe ccWiederAufzeichnen, op2-ki#25)
pub fn shared_dissolve(z: &mut State, stuck: Option<(usize, usize)>) {
    for j in co_builder(z) {
        let remains = cc_remains(z, j);
        let b = &mut z.bases[j];
        for i in 0..b.count_sites.max(0) as usize {
            if !in_group_open(&b.sites[i]) { continue; }
            if stuck == Some((j, i)) { b.sites[i].state = P_LOCKED; }
            else if !remains || b.sites[i].typ as i32 != crate::cpp::mapCommandCenter { b.sites[i].state = P_FREE; }
        }
        b.build_at = 0;
    }
}

/// Behaelt Basis j ihre offene Kommandozentrale, wenn die geteilte Gruppe aufgeloest wird (op2-ki#25)? Nur eine automatische
/// Zweitbasis, die auf sie wartet (Phase 1: Gruendung oder Neubau). Ein liegengebliebener Platz einer Basis, deren
/// Kommandozentrale schon steht, gaebe sonst eine zweite (gross_1 Seed 4); Aussenposten der Mission bekommen ihre per Konvoi.
pub fn cc_remains(z: &State, j: usize) -> bool {
    let b = &z.bases[j.min(MAX_BASES - 1)];
    b.kind == BASE_SECOND && crate::cpp::second_base::waits_on_command_center(z.player, j, b.second)
}

/// Zweitbasis mit geteilter Gruppe: die aktuelle Gruppe der Startbasis uebernehmen. false = die Startbasis hat (gerade) keine.
pub fn shared_take_over(z: &mut State) -> bool {
    if !shared(z) { return true; }
    let (g, at) = match base_fields(z, 0) { Some(b) => (b.build, b.build_at), None => (z.build, z.build_at) };
    z.build = g; z.build_at = at;
    at != 0
}

/// `f` fuer jede Basis, mit ihr im Zustand: Basis 0 wie sie ist, die anderen hinein- und wieder hinausgetauscht.
/// `z.aktiveBasis` sagt dem Fachcode, welche gerade dran ist.
pub fn for_each_base(z: &mut State, mut f: impl FnMut(&mut State, usize)) {
    for k in 0..count_bases(z) {
        if k > 0 { let mut b = z.bases[k]; z.base_swap(&mut b); z.bases[k] = b; }
        z.active_base = k as i32;
        f(z, k);
        z.active_base = 0;
        if k > 0 { let mut b = z.bases[k]; z.base_swap(&mut b); z.bases[k] = b; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn bytes(z: &State) -> Vec<u8> {
        unsafe { std::slice::from_raw_parts(z as *const State as *const u8, std::mem::size_of::<State>()).to_vec() }
    }
    #[test]
    fn swap_there_and_back() {
        let mut z = State::null();
        z.bx = 10; z.by = 20; z.count_sites = 3; z.sites[2].typ = 7; z.gar_count = 5; z.mines_id[1] = 99;
        z.count_bases = 2;
        z.bases[1].bx = 100; z.bases[1].count_sites = 1; z.bases[1].rare_miner = 42;
        let before = bytes(&z);
        let mut seen = Vec::new();
        for_each_base(&mut z, |z, k| { seen.push((k, z.bx, z.count_sites, z.rare_miner, z.active_base)); });
        assert_eq!(seen, vec![(0, 10, 3, 0, 0), (1, 100, 1, 42, 1)]);
        assert_eq!(bytes(&z), before, "nach der Schleife steht alles wieder wie vorher");
    }
    #[test]
    fn shared_group() {
        let mut z = State::null();
        z.build = 77; z.build_at = 1; z.count_sites = 1; z.sites[0].typ = 5; z.sites[0].state = P_TRIP;
        let k = new_base(&mut z, BASE_SECOND, 50, 50, 1).unwrap();
        z.bases[k].build = 77; z.bases[k].build_at = 1; z.bases[k].founding = 1;
        z.bases[k].count_sites = 3;
        z.bases[k].sites[0].typ = 9; z.bases[k].sites[0].state = P_TRIP;
        z.bases[k].sites[1].typ = 9; z.bases[k].sites[1].state = P_STANDS;
        z.bases[k].sites[2].typ = 4; z.bases[k].sites[2].state = P_BUILDS;
        z.bases[k].count_sites = 4; z.bases[k].sites[3].typ = crate::cpp::mapCommandCenter as i16; z.bases[k].sites[3].state = P_STANDS;
        // die Startbasis zaehlt die offenen Plaetze der Zweitbasis in ihrer Gruppe mit
        assert_eq!(shared_open(&z, -1), 2);
        assert_eq!(shared_open(&z, 9), 1);
        // op2-ki#31: aus Sicht der Zweitbasis zaehlen die offenen Plaetze der anderen in derselben Gruppe (hier die Startbasis)
        assert_eq!(shared_other_open(&z), 0, "die Startbasis selbst: 0");
        assert_eq!(with_base(&mut z, k, |z| shared_other_open(z)), 1);
        z.sites[0].state = P_STANDS;
        assert_eq!(with_base(&mut z, k, |z| shared_other_open(z)), 0);
        z.sites[0].state = P_TRIP;
        z.bases[k].sites[0].since = 0; z.bases[k].sites[2].since = 900;
        assert_eq!(shared_stuck(&z, 1000, |_, _| 500), Some((k, 0, 9, 0, 0)));
        assert_eq!(shared_stuck(&z, 1000, |_, _| 2000), None);
        // in der Basis-Schleife uebernimmt die Zweitbasis die Gruppe der Startbasis
        z.build = 78;
        let mut seen = Vec::new();
        for_each_base(&mut z, |z, j| { if j > 0 { seen.push((shared(z), shared_take_over(z), z.build)); } });
        assert_eq!(seen, vec![(true, true, 78)]);
        assert_eq!(shared_open(&z, -1), 2);
        // Gruppe aufgeloest: offene Plaetze frei (der haengende gesperrt), die Zweitbasis ohne Gruppe
        shared_dissolve(&mut z, Some((k, 0)));
        assert_eq!((z.bases[k].sites[0].state, z.bases[k].sites[1].state, z.bases[k].sites[2].state, z.bases[k].build_at), (P_LOCKED, P_STANDS, P_FREE, 0));
        assert_eq!(shared_open(&z, -1), 0);
        assert_eq!(z.sites[0].state, P_TRIP, "die eigenen Plaetze gibt bauGruppe selbst frei");
        // op2-ki#25: eine offene Kommandozentrale bleibt offen, wenn die Zweitbasis auf sie wartet (Phase 1) -- sonst frei
        z.bases[k].build = 78; z.bases[k].build_at = 1; z.bases[k].sites[3].state = P_TRIP; z.bases[k].sites[2].state = P_BUILDS;
        shared_dissolve(&mut z, None);
        assert_eq!((z.bases[k].sites[2].state, z.bases[k].sites[3].state, z.bases[k].build_at), (P_FREE, P_FREE, 0), "Phase 0: frei");
        let second_nr = z.bases[k].second;
        crate::cpp::second_base::test_phase(z.player, second_nr, k, 1);
        z.bases[k].build = 78; z.bases[k].build_at = 1; z.bases[k].sites[3].state = P_TRIP; z.bases[k].sites[2].state = P_BUILDS;
        shared_dissolve(&mut z, None);
        assert_eq!((z.bases[k].sites[2].state, z.bases[k].sites[3].state, z.bases[k].build_at), (P_FREE, P_TRIP, 0), "Phase 1: bleibt");
        crate::cpp::second_base::test_phase(z.player, second_nr, k, 0);
    }
    #[test]
    fn convoy_site_not_in_the_group() {
        // op2-ki#40: ein Platz, den der Konvoi einer fernen Zweitbasis baut, zaehlt in der geteilten Gruppe nicht als offen, haengt
        // nicht und bleibt beim Aufloesen der Gruppe offen
        let mut z = State::null();
        z.build = 77; z.build_at = 1;
        let k = new_base(&mut z, BASE_SECOND, 50, 50, 1).unwrap();
        z.bases[k].build = 77; z.bases[k].build_at = 1; z.bases[k].founding = 1;
        z.bases[k].count_sites = 2;
        z.bases[k].sites[0].typ = 9; z.bases[k].sites[0].state = P_TRIP; z.bases[k].sites[0].raster = SITE_CONVOY;
        z.bases[k].sites[1].typ = 4; z.bases[k].sites[1].state = P_TRIP; z.bases[k].sites[1].since = 500;
        assert_eq!(shared_open(&z, -1), 1);
        assert_eq!(shared_open(&z, 9), 0);
        assert!(shared_older_open(&z, 600));
        assert!(!shared_older_open(&z, 400), "der Konvoi-Platz (seit 0) zaehlt nicht");
        assert_eq!(shared_stuck(&z, 10000, |_, _| 100), Some((k, 1, 4, 0, 0)));
        shared_dissolve(&mut z, None);
        assert_eq!((z.bases[k].sites[0].state, z.bases[k].sites[1].state), (P_TRIP, P_FREE));
    }
    #[test]
    fn stages_off_the_situation() {
        // op2-ki#21: nicht mehr je Art -- beliefert ohne Reparatur (die Startbasis repariert mit), selbststaendig mit
        let b = stages(true); let s = stages(false);
        assert_eq!((b.build, b.repair, b.ore, b.colony), (Stage::Hold, Stage::Off, Stage::Hold, Stage::Off));
        assert_eq!((s.build, s.repair, s.ore, s.colony), (Stage::Hold, Stage::Full, Stage::Hold, Stage::Off));
        let mut z = State::null();
        let k = new_base(&mut z, BASE_SECOND, 50, 50, 1).unwrap();
        // in Gruendung: alles aus; die Startbasis: alles voll
        for_each_base(&mut z, |z, j| { let st = stages_active(z); if j == 0 { assert_eq!(st.colony, Stage::Full); } else { assert_eq!(st.build, Stage::Off); } });
        z.bases[k].founding = 1;
        for_each_base(&mut z, |z, j| if j == k { assert_eq!(stages_active(z).build, Stage::Hold); });
    }
    #[test]
    fn a_base_changes_nothing() {
        let mut z = State::null();
        z.bx = 7;
        let before = bytes(&z);
        let mut n = 0;
        for_each_base(&mut z, |z, k| { n += 1; assert_eq!((k, z.bx), (0, 7)); });
        assert_eq!(n, 1);
        assert_eq!(bytes(&z), before);
    }
}
