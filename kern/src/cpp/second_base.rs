//! Erweiterung der Rust-Fassung (nicht in der C++-KI), zuschaltbar mit PAR.zweitbasis: eine zweite Basis an einem
//! entfernten Bakenfeld -- Kommandozentrale und Schmelze (ueber die BuildingGroup der KI), dann Wachtuerme, Fahrzeugfabrik
//! und auf Wunsch eine Strukturfabrik; die Mine baut ein Robo-Miner, die Erzroute legt erz() an (naechste Mine zur Schmelze).
//! Ob es sich lohnt, entscheidet der Ertrag im Planungshorizont gegen die Kosten -- keine feste Regel.
//! Second base at a distant beacon field, decided by yield over the horizon against cost and risk.
use std::cell::RefCell;

use super::terrain::Terrain;
use super::*;

#[derive(Clone, Copy, Debug, Default)]
pub struct Sb {
    /// 0 pruefen, 1 Kommandozentrale und Schmelze aufgezeichnet, 2 Kommandozentrale steht (Tuerme, Fabriken, Mine)
    pub phase: i32,
    pub x: i32,
    pub y: i32,
    pub beacon: Id,
    pub since: i32,
    pub next: i32,
    pub towers: i32,
    pub factory: i32,
    pub structure: i32,
    pub miner_since: i32,
    /// Missionsmodus: Aussenposten per Befehl (Groesse 1-3; 0 = automatische Zweitbasis) und seine Baken
    pub size: i32,
    pub beacons: [Id; 6],
    pub nb: usize,
    /// letzte Meldung "wartet auf Erz" (Tick)
    pub notified: i32,
    /// Groesse 4 (unabhaengige Basis): eigene BuildingGroup und ihre Einheiten (Strukturfabrik, Fahrzeugfabrik, ConVecs,
    /// Earthworker, Robo-Miner), letzter Earthworker-Auftrag
    pub group: Id,
    pub sf: Id,
    pub vf: Id,
    pub cv: [Id; 2],
    pub ew: Id,
    pub ew_since: i32,
    pub rm: Id,
    pub truck_since: i32,
    /// Platz des gerade gebauten Gebaeudes (oben links, -1 = keiner), Index der Zweitbasis, letzter Bausatz-Auftrag
    pub px: i32,
    pub py: i32,
    pub k: usize,
    pub kit_since: [i32; 2],
    /// eigene Fahrzeuge der Basis, daheim neu gebaut: hoechste Einheitennummer beim Auftrag (0 = keiner offen)
    pub cv_wait: [i32; 2],
    pub ew_wait: i32,
    /// Tuerme in der Basis (zusaetzlich zu denen an den Zugaengen)
    pub inside: i32,
    /// ihre Spinne (Reparatur; Plymouth, PAR spinnen)
    pub spider: Id,
    /// Erz, auf das ihr naechster Bau wartet (vorgemerkt: Vorrang vor der Hauptbasis), Tick der Meldung
    pub demand: i32,
    pub demand_since: i32,
    /// eigene Wache (FightGroup) aus der eigenen Fahrzeugfabrik, letzter Auftrag
    pub guard: Group,
    pub guard_since: i32,
    /// Groesse 4: ihr Eintrag in `z.basen` (Basen als Instanzen, 0 = keiner) und der naechste Schritt ihrer Bauliste
    pub nr: usize,
    pub build_next: i32,
    /// geteilte Gruppe (op2-ki#31): seit wann die Basis mit ihrem naechsten Bau auf eine leere Gruppe wartet (0 = wartet nicht)
    pub group_wait: i32,
    /// befohlene Basis: Auftragsnummer N der Mission (modus::setzePosten, status 200+N; 0 = keine)
    pub job: i32,
    /// Bauweise (op2-ki#9): letzte Entscheidung "selbststaendig lohnt" (0 = noch keine, 1 = beliefert, 2 = selbststaendig)
    pub itself: i32,
    /// letzter Kraftwerk-Auftrag der selbststaendigen Basis (Tick)
    pub strength_since: i32,
    /// Robo-Miner fuer ihre Mine bestellt (Tick des Auftrags/Wunschs, 0 = keiner): der danach neue gehoert ihr
    /// (Zuordnung::bestellt), die Startbasis nimmt ihn nicht fuer eigene Baken (op2-ki#9 Stufe 2)
    pub rm_wait: i32,
    /// Kommandozentrale der stehenden Basis verloren (op2-ki#12): Tick, an dem der Verlust bemerkt wurde (0 = keiner); bleibt
    /// bis die neue Kommandozentrale steht oder die Basis aufgegeben ist
    pub loss: i32,
    /// erwarteter Nutzwert der Gruendung (Gruendungsplaner, Erzwert im Horizont; 0 = keiner): Ertrag im Restwert, solange die
    /// Basis noch keinen gemessenen Wert hat (op2-ki#36, verlustSchritt)
    pub expected: f64,
    /// Risiko auf dem Weg (op2-ki#25): so oft brach der Wachhund der geteilten Gruppe einen Auftrag dieser Basis ab (der
    /// Bausatz kam nicht an) -- geht in die Rechnung der Bauweise (bauweiseRechnen)
    pub aborts: i32,
    /// Strukturfabrik per Konvoi in Etappen (op2-ki#25, lieferSchritt): 0 keiner, 1 Bausatz laden (ConVec 2), 2 Konvoi faehrt,
    /// 3 am Ort bauen; Tick des Beginns
    pub deliver: i32,
    pub deliver_since: i32,
    /// Gebaeude, das der Konvoi bringt (op2-ki#40, ferne Zweitbasis mit geteilter Gruppe: lieferFern); 0 = die Strukturfabrik
    /// der Bauweise (op2-ki#25, Was::Konvoi); -1 = keine Lieferung offen, ihr ConVec 2 bleibt aber bei ihr (keine Gruppe nimmt
    /// ihn, liefertKonvoi) und bringt den naechsten Bausatz.
    pub deliver_typ: i32,
}

/// Umkreis (Kacheln) einer unabhaengigen Basis: was sie selbst baut und zaehlt
pub const BASE_RADIUS: i32 = 30;
/// Ihr Gebiet bis zum Rand (gebietAuto: Zugaenge bis 16 Kacheln hinter der Bebauung): Einheiten darin gehoeren ihr
/// (Zuordnung::gebiet), Mauern darin baut ihre Gruppe (gruppeAm)
pub const AREA_RADIUS: i32 = BASE_RADIUS + 16;

/// Die BuildingGroup fuer einen Auftrag bei (x, y): die Gruppe der Basis, in deren Gebiet er liegt (unabhaengige zweite Basis
/// ab Phase 1), sonst die der Startbasis -- gleich welche Basis gerade im Zustand steht. Nur noch fuer Auftraege, die eine Basis
/// fuer eine andere aufzeichnet (Mauern an den Zugaengen aller Basen, mauer.rs) und die Gruendung; sonst baut jede Basis
/// mit ihrer eigenen Gruppe (z.bau).
/// Die automatische Zweitbasis mit eigener Gruppe (zweitGruppe, op2-ki#15 Teil 5) bekommt die Auftraege, die naeher an ihr als
/// an der Startbasis liegen (Umkreis BASIS_UMKREIS, wie Zuordnung::naechsteZweit); mit geteilter Gruppe ist es ohnehin die der
/// Startbasis.
pub fn group_at(z: &State, x: i32, y: i32) -> Id {
    for k in 0..MAX_SB {
        let s = zb(z.player, k);
        let r = AREA_RADIUS;
        // beliefert (op2-ki#9 Stufe 4, keine eigene Gruppe): die Gruppe der Startbasis baut fuer sie (unten)
        if s.size == 4 && s.group != 0 && s.phase >= 1 && wrap_dx(x - s.x).pow(2) + (y - s.y).pow(2) <= r * r {
            let g = if s.nr > 0 { base_group(z, s.nr) } else { s.group };
            if g != 0 { return g; }
        }
    }
    let a0 = base_num(z);
    let (sx, sy) = if a0 == 0 { (z.bx, z.by) } else { (z.bases[a0].bx, z.bases[a0].by) };
    let d0 = wrap_dx(x - sx).pow(2) + (y - sy).pow(2);
    let mut best: Option<(i32, Id)> = None;
    for k in 0..MAX_SB {
        let s = zb(z.player, k);
        if s.size != 0 || s.group == 0 || s.nr == 0 || s.nr >= MAX_BASES { continue; }
        let d = wrap_dx(x - s.x).pow(2) + (y - s.y).pow(2);
        if d > BASE_RADIUS * BASE_RADIUS || d >= d0 || best.is_some_and(|(b, _)| b <= d) { continue; }
        let g = base_group(z, s.nr);
        if g != 0 { best = Some((d, g)); }
    }
    best.map(|(_, g)| g).unwrap_or_else(|| base_group(z, 0))
}

/// Zuordnung Einheit -> Basis (Basen als Instanzen, Schritt 6.3, DOKU/basis-instanz.md): Basis 0 ist die Startbasis,
/// die unabhaengige zweite Basis k (Missionsmodus, Aussenposten Groesse 4) hat ihren Eintrag `nr` in `z.basen`. Eine Momentaufnahme der Zweitbasen
/// eines Spielers; daraus lesen die Sicht einer Basis (basiswelt.rs, `Sicht::Basis`) und die spielerweiten Bereiche
/// (Lage, Personal, Kampf), wem eine Einheit gehoert. Automatische Zweitbasen (Groesse 0) laufen noch ueber die Bereiche
/// der Startbasis und gehoeren ihr (bis 6.4).
#[derive(Clone, Copy, Debug, Default)]
pub struct Mapping {
    pub player: i32,
    /// Versatz Engine -> Editor-Kacheln (wie edX/edY)
    ux: i32,
    uy: i32,
    /// Mitte der Startbasis (Editor-Kacheln)
    sx: i32,
    sy: i32,
    post: [Option<Post>; MAX_SB],
}

/// Hoechstens so viele Lastwagen je Zweitbasis in der Zuordnung (ihre Erz- und Seltenerz-Routen)
const SECOND_TRUCK: usize = 24;

#[derive(Clone, Copy, Debug, Default)]
struct Post {
    x: i32,
    y: i32,
    /// ab dem Konvoi (Phase 2): was im Umkreis steht, gehoert ihr
    area: bool,
    /// eigene Einheiten: Strukturfabrik, Fahrzeugfabrik, Earthworker, Robo-Miner, Spinne, zwei ConVecs
    own: [Id; 7],
    /// bestellt, noch nicht zugeordnet: Auftrag offen fuer ConVec 1/2, Earthworker (neu ist, was nicht im Bestand beim
    /// Auftrag war, `bestandNeu`)
    cv_wait: [bool; 2],
    ew_wait: bool,
    /// Robo-Miner bestellt (automatische Zweitbasis, Zb::rmWarte)
    rm_wait: bool,
    k: usize,
    /// ihr Eintrag in z.basen
    nr: usize,
    /// automatische Zweitbasis (BASIS_ZWEIT, PAR zbInstanz): ihr gehoeren die Gebaeude, die naeher an ihr als an der Startbasis
    /// stehen (BASIS_UMKREIS), und die Lastwagen ihrer Routen (`lkw`, mitLkw); alle anderen Fahrzeuge bleiben bei der Startbasis
    second: bool,
    truck: [Id; SECOND_TRUCK],
    /// Aussenposten der Mission beliefert (op2-ki#9 Stufe 4, keine eigene Gruppe): ConVecs und Earthworker in ihrem Gebiet
    /// gehoeren der Startbasis (deren Gruppe baut fuer sie), ausser ihren eigenen
    shared: bool,
}

impl Mapping {
    /// Momentaufnahme fuer den Spieler von `z`
    pub fn from(z: &State) -> Mapping {
        let a0 = base_num(z);
        let (sx, sy) = if a0 == 0 { (z.bx, z.by) } else { (z.bases[a0].bx, z.bases[a0].by) };
        let mut a = Mapping { player: z.player, ux: z.ux, uy: z.uy, sx, sy, ..Mapping::default() };
        for k in 0..MAX_SB {
            let s = zb(z.player, k);
            if s.nr == 0 || s.nr >= MAX_BASES { continue; }
            if s.size == 0 {
                let b = &z.bases[s.nr];
                if s.phase >= 1 && b.kind == BASE_SECOND && b.founding == 1 {
                    // mit eigener Gruppe (zweitGruppe): ihre Strukturfabrik, ihr ConVec und Earthworker, auch bestellte
                    let has_group = s.group != 0;
                    a.post[k] = Some(Post { x: s.x, y: s.y, k, nr: s.nr, second: true,
                        // dazu der Robo-Miner, den sie an ihre Bake geschickt hat (sonst lenkte die Startbasis ihn auf eine eigene
                        // Mine um, op2-ki#9 gross_2 Seed 2)
                        // ConVec 2: der Konvoi mit dem Bausatz ihrer Strukturfabrik (op2-ki#25, lieferSchritt)
                        own: if has_group { [s.sf, 0, s.ew, s.rm, 0, s.cv[0], s.cv[1]] } else { [0, 0, 0, s.rm, 0, 0, s.cv[1]] },
                        cv_wait: [has_group && s.cv[0] == 0 && s.cv_wait[0] > 0, s.deliver > 0 && s.cv[1] == 0 && s.cv_wait[1] > 0],
                        ew_wait: has_group && s.ew == 0 && s.ew_wait > 0,
                        rm_wait: s.rm_wait > 0,
                        ..Post::default() });
                }
                continue;
            }
            if s.size != 4 { continue; }
            a.post[k] = Some(Post {
                x: s.x, y: s.y, area: s.phase >= 2,
                own: [s.sf, s.vf, s.ew, s.rm, s.spider, s.cv[0], s.cv[1]],
                cv_wait: [0, 1].map(|j| s.cv[j] == 0 && s.cv_wait[j] > 0),
                ew_wait: s.ew == 0 && s.ew_wait > 0,
                shared: s.group == 0,
                k, nr: s.nr, ..Post::default()
            });
        }
        a
    }
    /// Dazu die Lastwagen der Routen jeder automatischen Zweitbasis (ihre Erz- und Seltenerz-Gruppen)
    pub fn with_truck(mut self, world: &dyn World, z: &State) -> Mapping {
        let a0 = base_num(z);
        for p in self.post.iter_mut().flatten() {
            if !p.second { continue; }
            let (mi, mg, si, rare_grp) = if p.nr == a0 { (z.mines_id, z.mines_group, z.rare_mine_id, z.rare_group) }
                else { let b = &z.bases[p.nr]; (b.mines_id, b.mines_group, b.rare_mine_id, b.rare_group) };
            let mut n = 0;
            let groups: Vec<Group> = (0..4).filter(|&i| mi[i] != 0).map(|i| mg[i]).chain((0..2).filter(|&i| si[i] != 0).map(|i| rare_grp[i])).collect();
            for g in groups { for u in world.GroupEnumerator(g) { if n < SECOND_TRUCK && u != 0 && !p.truck[..n].contains(&u) { p.truck[n] = u; n += 1; } } }
        }
        self
    }
    fn all(&self) -> impl Iterator<Item = (usize, &Post)> { self.post.iter().enumerate().filter_map(|(k, p)| p.as_ref().map(|p| (k, p))) }
    /// Zweitbasis, der die Einheit ausdruecklich gehoert (ihre eigenen Einheiten; bei der automatischen Zweitbasis die
    /// Lastwagen ihrer Routen)
    pub fn own(&self, u: Id) -> Option<usize> {
        if u == 0 { return None; }
        self.all().find(|(_, p)| p.own.contains(&u) || (p.second && p.truck.contains(&u))).map(|(k, _)| k)
    }
    /// Zweitbasis, fuer die die Einheit (Typ `ty`) bestellt ist, aber noch nicht zugeordnet
    pub fn ordered(&self, ty: i32, u: Id) -> Option<usize> {
        let sp = self.player;
        self.all().find(|(_, p)| (ty == mapConVec && (0..2).any(|j| p.cv_wait[j] && inventory_new(sp, p.k, j, u)))
            || (ty == mapEarthworker && p.ew_wait && inventory_new(sp, p.k, 2, u))
            || (ty == mapRoboMiner && p.rm_wait && inventory_new(sp, p.k, 3, u))).map(|(k, _)| k)
    }
    /// Zweitbasis, in deren Gebiet (GEBIET_UMKREIS) die Editor-Kachel liegt (Aussenposten ab dem Konvoi)
    pub fn area(&self, x: i32, y: i32) -> Option<usize> {
        self.all().find(|(_, p)| p.area && wrap_dx(x - p.x).pow(2) + (y - p.y).pow(2) <= AREA_RADIUS * AREA_RADIUS).map(|(k, _)| k)
    }
    /// Automatische Zweitbasis, der ein Gebaeude an der Editor-Kachel gehoert: die naechste im Umkreis BASIS_UMKREIS, wenn sie
    /// naeher liegt als die Startbasis
    pub fn next_second(&self, x: i32, y: i32) -> Option<usize> {
        let d0 = wrap_dx(x - self.sx).pow(2) + (y - self.sy).pow(2);
        self.all().filter(|(_, p)| p.second).map(|(k, p)| (k, wrap_dx(x - p.x).pow(2) + (y - p.y).pow(2)))
            .filter(|&(_, d)| d <= BASE_RADIUS * BASE_RADIUS && d < d0).min_by_key(|&(_, d)| d).map(|(k, _)| k)
    }
    /// Die Basis der Einheit (Eintrag in z.basen): 0 = Startbasis, sonst die zweite Basis, der sie gehoert (eigene, bestellte,
    /// dann die in ihrem Gebiet; Gebaeude der automatischen Zweitbasis nach der naechsten Mitte)
    pub fn base_from(&self, world: &dyn World, u: Id) -> usize {
        if self.post.iter().all(|p| p.is_none()) { return 0; }
        let k = self.own(u).or_else(|| self.ordered(world.GetType(u), u)).or_else(|| {
            let lo = world.Location(u);
            let (x, y) = (lo.x - self.ux, lo.y - self.uy);
            let ty = world.GetType(u);
            let builder = ty == mapConVec || ty == mapEarthworker;
            self.area(x, y).filter(|&k| !(builder && self.post[k].map_or(false, |p| p.shared))).or_else(|| if world.IsBuilding(u) { self.next_second(x, y) } else { None })
        });
        k.and_then(|k| self.post[k].map(|p| p.nr)).unwrap_or(0)
    }
}

/// Gehoert die Einheit nicht der Startbasis (Zuordnung::basisVon)? Fuer die spielerweiten Bereiche, die alle Einheiten sehen
/// (Lage, Personal, Kampf): die Fabriken einer zweiten Basis bauen nur fuer sie, ihre Gebaeude legt die Rangliste nicht still,
/// ihre Wache nimmt die Kampffuehrung nicht als Streuner auf. Die Bereiche je Basis brauchen das nicht: sie sehen nur ihre
/// Einheiten (basiswelt.rs). Bestellte ConVecs/Earthworker nimmt keine andere Gruppe auf -- Einheiten aus einer Gruppe zu
/// holen liess das Original abstuerzen (0x42A13F im Gruppenbefehl).
/// Die automatische Zweitbasis (BASIS_ZWEIT) zaehlt hier nicht: ihre Fahrzeugfabrik baut wie bisher fuer alle (Lage, Fabrikgruppe),
/// ihre Gebaeude stehen in derselben Rangliste wie die der Startbasis.
pub fn not_start(world: &dyn World, z: &State, u: Id) -> bool {
    let k = Mapping::from(z).base_from(world, u);
    k != 0 && z.bases[k.min(MAX_BASES - 1)].kind == BASE_POST
}

/// Baut die automatische Zweitbasis `zweit` (Platz + 1, Basis.zweit) mit eigener BuildingGroup (zweitGruppe)?
pub fn own_group(sp: i32, second: i32) -> bool {
    second > 0 && (second as usize) <= MAX_SB && { let s = zb(sp, (second - 1) as usize); s.size == 0 && s.group != 0 }
}

/// Gehoert die Einheit einer unabhaengigen Basis? Dann nimmt die Hauptbasis sie nicht in ihre Gruppe und nutzt sie nicht.
pub fn belongs_base(z: &State, u: Id) -> bool {
    Mapping::from(z).own(u).is_some()
}

/// Hoechstzahl Zweitbasen je Spieler: MAX_BASEN ohne die Startbasis (Gruendungsplaner, PAR gpAnzahl wird darauf begrenzt)
pub const MAX_SB: usize = 7;
/// Ohne Gruendungsplaner (PAR gruendung = 0) wie bisher hoechstens 4 (PAR zbAnzahl wird darauf begrenzt)
pub const MAX_SB_ALT: usize = 4;

thread_local! {
    pub static SB: RefCell<[[Sb; MAX_SB]; 8]> = RefCell::new([[Sb::default(); MAX_SB]; 8]);
    /// Bakenfelder ohne Platz fuer die Kommandozentrale: (Bake, gesperrt bis Tick) je Spieler
    static LOCK: RefCell<[Vec<(Id, i32)>; 8]> = RefCell::new(Default::default());
    /// Fahrzeuge des Spielers beim Auftrag fuer ConVec 1, ConVec 2, Earthworker, Robo-Miner einer Zweitbasis (je Spieler und Platz)
    static INVENTORY: RefCell<[[[Vec<Id>; 4]; MAX_SB]; 8]> = RefCell::new(Default::default());
    /// Aufgegebene Basen (op2-ki#12): Mitte je Spieler -- ihre Gebaeude sind stillgelegt und werden nicht wieder eingeschaltet,
    /// bis wieder eine eigene Kommandozentrale in ihrem Gebiet steht
    static GIVEN_UP: RefCell<[Vec<(i32, i32)>; 8]> = RefCell::new(Default::default());
}
pub fn reset_second_base() { super::founding::reset_founding(); SB.with(|z| *z.borrow_mut() = [[Sb::default(); MAX_SB]; 8]); LOCK.with(|s| *s.borrow_mut() = Default::default()); INVENTORY.with(|b| *b.borrow_mut() = Default::default()); CONVOY.with(|k| *k.borrow_mut() = Default::default()); GIVEN_UP.with(|a| *a.borrow_mut() = Default::default()); RARE_ORDER.with(|b| *b.borrow_mut() = [(0, 0); 8]); }

/// Bestand beim Auftrag merken (j: 0/1 ConVec, 2 Earthworker). Neu bestellt ist, was danach auftaucht -- nicht "hoehere
/// Einheitennummer": die Sim vergibt freie Nummern neu (cm03 mit Testposten: der bestellte ConVec bekam Nummer 18, die
/// Hauptbasis nahm ihn, der Aussenposten bestellte 300 000 Ticks lang neue).
fn inventory_remember(world: &mut dyn World, sp: i32, k: usize, j: usize) {
    // alle Fahrzeuge des Spielers, auch wenn eine Basis mit ihrer Sicht bestellt (zweitGruppe)
    let v = super::base_world::without_sight(|| world.PlayerVehicleEnum(sp));
    INVENTORY.with(|b| b.borrow_mut()[(sp & 7) as usize][k][j] = v);
}
/// Gab es die Einheit beim Auftrag j der Zweitbasis k noch nicht?
fn inventory_new(sp: i32, k: usize, j: usize, u: Id) -> bool { INVENTORY.with(|b| !b.borrow()[(sp & 7) as usize][k][j].contains(&u)) }
pub fn zb(sp: i32, k: usize) -> Sb { SB.with(|z| z.borrow()[(sp & 7) as usize][k]) }
fn set(sp: i32, k: usize, v: Sb) { SB.with(|z| z.borrow_mut()[(sp & 7) as usize][k] = v); }

/// Gehoert der ConVec zum Konvoi der Strukturfabrik einer Basis (op2-ki#25, lieferSchritt) -- als ihr ConVec 2 oder dafuer
/// bestellt (neu seit dem Auftrag)? Dann nimmt ihn keine BuildingGroup auf.
pub fn delivers_convoy(sp: i32, u: Id) -> bool {
    if u == 0 { return false; }
    SB.with(|z| z.borrow()[(sp & 7) as usize].iter().any(|s| (s.deliver > 0 && (s.cv[1] == u || (s.cv[1] == 0 && s.cv_wait[1] > 0 && inventory_new(sp, s.k.min(MAX_SB - 1), 1, u))))
        // Liefer-ConVec der fernen Zweitbasis zwischen zwei Lieferungen (op2-ki#40): bleibt bei ihr, nicht in die Gruppe
        || (s.size == 0 && s.group == 0 && s.deliver_typ < 0 && s.cv[1] == u)))
}

/// Wartet die automatische Zweitbasis `zweit` (Basis.zweit, ab 1) auf ihre Kommandozentrale (Phase 1: Gruendung oder Neubau)?
/// Nur dann zeichnet die Startbasis sie in einer neuen Gruppe wieder auf (bau::gruppe ccWiederAufzeichnen, op2-ki#25) -- ein
/// liegengebliebener Platz einer Basis, deren Kommandozentrale schon steht, gaebe sonst eine zweite (gross_1 Seed 4)
pub fn waits_on_command_center(sp: i32, nr: usize, second: i32) -> bool {
    if second <= 0 || second as usize > MAX_SB { return false; }
    let s = zb(sp, (second - 1) as usize);
    s.phase == 1 && s.nr == nr && s.size == 0
}

/// Fuer Tests: Phase der Zweitbasis `zweit` (ab 1) setzen, mit ihrem Eintrag `nr`
#[cfg(test)]
pub fn test_phase(sp: i32, second: i32, nr: usize, phase: i32) {
    let k = (second - 1) as usize;
    let mut s = zb(sp, k); s.phase = phase; s.nr = nr; set(sp, k, s);
}

/// Der Wachhund der geteilten Gruppe hat einen Auftrag der Basis `nr` (Eintrag in z.basen) abgebrochen (bau::bauGruppe):
/// mitzaehlen als Risiko auf dem Weg (op2-ki#25)
pub fn abort_remember(sp: i32, nr: usize) {
    if nr == 0 { return; }
    SB.with(|z| { for s in z.borrow_mut()[(sp & 7) as usize].iter_mut() { if s.nr == nr && s.phase >= 1 { s.aborts += 1; } } });
}

/// Gebaeude ueber die BuildingGroup an der Zweitbasis aufzeichnen: Platz mit den Regeln von platzWaehlen, aber um (sx, sy).
fn record_at(world: &mut dyn World, z: &mut State, typ: i32, sx: i32, sy: i32, why: &str) -> bool {
    record_in(world, z, typ, sx, sy, why, None)
}

/// Wie aufzeichnenBei, aber nur ein Platz hoechstens `umkreis` Kacheln von (sx, sy): sonst wird er gesperrt und nichts
/// aufgezeichnet (die Zweitbasis bekam ihre Schmelze sonst an einem Stutzen daheim, mp4_05 Seed 1)
fn record_in(world: &mut dyn World, z: &mut State, typ: i32, sx: i32, sy: i32, why: &str, radius: Option<i32>) -> bool {
    let (bx, by) = (z.bx, z.by);
    z.bx = sx; z.by = sy;
    let i = site_choose(world, z, typ);
    z.bx = bx; z.by = by;
    if i < 0 { return false; }
    let iu = i as usize;
    let g = footprint(world, typ);
    let (px0, py0) = (z.sites[iu].x0 as i32, z.sites[iu].y0 as i32);
    if let Some(r) = radius {
        let (cx, cy) = (px0 + g.w / 2, py0 + g.h / 2);
        if wrap_dx(cx - sx).pow(2) + (cy - sy).pow(2) > r * r {
            z.sites[iu].state = P_LOCKED;
            notify(world, z, "warte", typ, cx, cy, &format!("Zweitbasis: Platz {},{} liegt nicht an ihr (Mitte {},{}) -- nicht aufgezeichnet", cx, cy, sx, sy));
            return false;
        }
    }
    let place = engine(world, z, px0 + g.w / 2, py0 + g.h / 2);
    world.RecordBuilding(group_at(z, px0, py0), place, typ, mapNone);
    let t = world.Tick();
    { let p = &mut z.sites[iu]; p.state = P_TRIP; p.since = t; p.convec = 0; }
    notify(world, z, "bau", typ, px0, py0, &format!("Zweitbasis: {} (Platz {}x{}, Mitte {},{})", why, g.w, g.h, px0 + g.w / 2, py0 + g.h / 2));
    true
}

/// Gebaeude einer Basis (Aussenposten der Mission, automatische Zweitbasis) in ihren Plaetzen: wie aufzeichnenBei, aber ohne
/// den Bebauungsplan der Startbasis -- grosse Gebaeude (Schmelze, Fahrzeugfabrik) nahm platzWaehlen sonst aus dem Plan daheim
/// (ml4_05: Schmelze des Postens bei 34,120 statt am Posten; mp4_05 Seed 1). Nur im Umkreis BASIS_UMKREIS (op2-ki#9 Stufe 4):
/// ein Platz weiter weg zaehlte nicht als offen (nahOffen), die Bauliste zeichnete alle 400 Ticks neu auf (cm03 beliefert:
/// Fahrzeugfabrik 106-mal, zuletzt bei der Startbasis)
fn base_at(world: &mut dyn World, z: &mut State, typ: i32, sx: i32, sy: i32, why: &str) -> bool {
    super::planning::without_plan(true);
    let ok = record_in(world, z, typ, sx, sy, why, Some(BASE_RADIUS));
    super::planning::without_plan(false);
    ok
}
fn post_at(world: &mut dyn World, z: &mut State, typ: i32, sx: i32, sy: i32, why: &str) -> bool { base_at(world, z, typ, sx, sy, why) }
fn second_at(world: &mut dyn World, z: &mut State, typ: i32, sx: i32, sy: i32, why: &str) -> bool { base_at(world, z, typ, sx, sy, why) }

/// Wachturm der Zweitbasis: zum Feind hin, 4-7 Kacheln vor der Mitte, Linie quer, freies Schussfeld.
fn tower_at(world: &mut dyn World, z: &mut State, sx: i32, sy: i32) -> bool {
    let mut there = [Rectangle::default(); 160];
    let n_obstacles = obstacles(world, z, &mut there, 160);
    let (mut ux, mut uy) = (0.0f64, 0.0f64);
    enemy_direction(world, z, sx, sy, &mut ux, &mut uy);
    const OFFSET: [i32; 7] = [0, 1, -1, 2, -2, 3, -3];
    for r in 4..=7 {
        for v in OFFSET {
            let x = (sx as f64 + ux * r as f64 - uy * v as f64 * 2.0 + 0.5) as i32;
            let y = (sy as f64 + uy * r as f64 + ux * v as f64 * 2.0 + 0.5) as i32;
            let mut g: &'static str = "";
            if !site_free(world, z, x, y, 1, 1, &there, n_obstacles, &mut g) || !field_of_fire_free(world, z, &there, n_obstacles, x, y, ux, uy) { continue; }
            let i = site_entry(world, z, mapGuardPost, x, y);
            if i < 0 { return false; }
            let place = engine(world, z, x, y);
            let weapon = own_weapon(world, z);
            world.RecordBuilding(group_at(z, x, y), place, mapGuardPost, weapon);
            // Missionsmodus: keine Mauerstuecke an jedem Turm -- die Mauern kommen an die Zugaenge (mauer.rs)
            if !super::mode::behavior_of(z).walls_at_accesses { wall_beside(world, z, x, y); }
            let t = world.Tick();
            { let p = &mut z.sites[i as usize]; p.state = P_TRIP; p.since = t; p.convec = 0; }
            notify(world, z, "bau", mapGuardPost, x, y, "Zweitbasis: Wachturm zum Feind hin");
            return true;
        }
    }
    false
}

/// Ertrag einer Bake gegen eine volle 3-Balken-Erzbake (nach Balken, Seltenerz doppelt)
pub fn beacon_revenue(world: &mut dyn World, z: &State, b: Id) -> f64 {
    let mut bb = b;
    let bars = beacons_bars(world, z, &mut bb, None);      // 1..3 (unvermessen: 2)
    let f = match bars { 3 => 1.0, 2 => 0.8, _ => 0.6 };
    if world.GetOreType(b) == 1 { 2.0 * f } else { f }
}

/// Ist die Bake fuer eine Gruendung gesperrt (kein Platz fuer die Kommandozentrale, 20000 Ticks)?
pub fn locked(sp: i32, beacon: Id, t: i32) -> bool { LOCK.with(|s| s.borrow()[(sp & 7) as usize].iter().any(|&(bk, until)| bk == beacon && until > t)) }

/// Bestes Bakenfeld fuer eine Zweitbasis: (Nutzen, x, y, Bake). Nutzen = Mehrertrag im Horizont / Kosten.
fn beacon_field(world: &mut dyn World, z: &State, l: &Situation) -> Option<(f64, i32, i32, Id)> {
    let _prof = super::helpers::profile::scope("ki::raster/bakenfeld");   // op2-ki#47
    let p = par(z.player);
    let enemy = super::expansion::enemy_base(world, z)?;
    let (b, h) = (z.width, z.height);
    let mut cells = vec![0i32; (b * h) as usize];
    for y in 0..h { for x in 0..b { let lo = engine(world, z, x, y); cells[(y * b + x) as usize] = world.GetCellType(lo); } }
    let g = Terrain::new(&cells, b, h, (z.bx, z.by), enemy, 0.4, 1, 0, 0);
    // Baken: ueber alle Einheitennummern wie bakeSuchen
    let until = world.highest_unit();
    let mut beacons: Vec<(Id, i32, i32)> = Vec::new();
    for id in 1..=until.max(0) {
        if !world.IsLive(id) || world.GetType(id) != mapMiningBeacon { continue; }
        let lo = world.Location(id);
        if mine_on(world, lo) { continue; }
        beacons.push((id, ed_x(world, z, lo), ed_y(world, z, lo)));
    }
    for &(gx, gy) in &[(z.bx, z.by)] { let _ = (gx, gy); }
    let rare_ok = has_tech(world, z, TECH_RARE_ORE);
    let cost = world.GetOreCost(mapCommandCenter, z.player) + world.GetOreCost(mapCommonOreSmelter, z.player)
        + (p.sb_towers as i32) * (world.GetOreCost(mapGuardPost, z.player) + 450)
        + if p.sb_factory > 0.0 { world.GetOreCost(mapVehicleFactory, z.player) } else { 0 }
        + if p.sb_structure > 0.0 { world.GetOreCost(mapStructureFactory, z.player) } else { 0 }
        + 2 * world.GetOreCost(mapCargoTruck, z.player) + world.GetOreCost(mapRoboMiner, z.player);
    let mut best: Option<(f64, i32, i32, Id)> = None;
    for &(id, x, y) in &beacons {
        if world.GetOreType(id) == 1 && !rare_ok { continue; }
        let t = world.Tick();
        if LOCK.with(|sp| sp.borrow()[(z.player & 7) as usize].iter().any(|&(bk, until)| bk == id && until > t)) { continue; }
        // Feld einer bestehenden Zweitbasis: tabu
        if (0..MAX_SB).any(|k| { let s = zb(z.player, k); s.phase > 0 && wrap_dx(s.x - x).pow(2) + (s.y - y).pow(2) <= 12 * 12 }) { continue; }
        let i = (y * b + x) as usize;
        let (dist_own, dist_enemy) = (g.d_own[i], g.d_enemy[i]);
        if dist_own < 0 || (dist_own as f64) < p.sb_min_path { continue; }
        if dist_enemy >= 0 && (dist_enemy as f64) < p.sb_enemy_distance * dist_own as f64 { continue; }
        // Ertrag: eine gesaettigte Route (1400 je 1000 Ticks) je Bake im Feld (hoechstens 2), gewichtet nach Balken/Erzart,
        // gegen das, was dieselbe Bake von der Hauptbasis aus braechte (lange Lastwagenfahrt, lastwagenFuerAbstand).
        let mut revenue = 0.0; let mut n = 0;
        for &(id2, x2, y2) in &beacons {
            if n >= 2 || wrap_dx(x2 - x).abs() > 8 || (y2 - y).abs() > 8 { continue; }
            if world.GetOreType(id2) == 1 && !rare_ok { continue; }
            let d = g.d_own[(y2 * b + x2) as usize].max(1) as f64;
            let per_truck_far = 500.0 * 1000.0 / (300.0 + 60.0 * d);
            let far = (per_truck_far * 2.0).min(1400.0);            // zwei Lastwagen von daheim
            revenue += (1400.0 - far).max(0.0) * beacon_revenue(world, z, id2);
            n += 1;
        }
        let benefit = revenue * p.horizon / 1000.0 / cost.max(1) as f64;
        if best.is_none_or(|bb| benefit > bb.0) { best = Some((benefit, x, y, id)); }
    }
    let _ = l;
    best
}

/// Ein Schritt der Zweitbasen (aus ki::schritt, nach der Bau-Wahl): laufende weiterfuehren, eine neue beginnen, solange
/// weniger als zbAnzahl stehen und die Lage es erlaubt.
pub fn step(world: &mut dyn World, z: &mut State, l: &Situation) {
    let p = par(z.player);
    // Missionsmodus (Nutzer 2026-11-22): die zweite Basis kommt per Trigger an einen vorgegebenen Ort; die automatische
    // Zweitbasis ist dort aus
    if let Some(po) = super::mode::post_take(world, z) { post_begin(world, z, &po); }
    // Gruendungsplaner (op2-ki#7): auch im Missionsmodus (ein Befehl geht vor, gruendung=0 oder zweitbasis=0 schaltet ab);
    // keine feste Zahl, gpAnzahl ist nur Obergrenze fuer Tests
    let planner = p.founding >= 0.5;
    let auto = p.second_base > 0.0 && (planner || !super::mode::behavior_of(z).post_only_on_order);
    let count = if planner { (p.gp_count.max(0.0) as usize).min(MAX_SB) } else { (p.sb_count.max(0.0) as usize).min(MAX_SB_ALT) };
    // Index des Platzes (op2-ki#40): bei der automatischen Zweitbasis war er nie gesetzt (immer 0) -- alle teilten sich Konvoi
    // (KONVOI) und Bestand beim Fahrzeugauftrag (BESTAND), und Zuordnung::bestellt (Index k) sah einen leeren Bestand
    SB.with(|zz| for (k, s) in zz.borrow_mut()[(z.player & 7) as usize].iter_mut().enumerate() { s.k = k; });
    // Robo-Miner, den sie an ihre Bake geschickt hat (Zb.rm, gehoert ihr in der Zuordnung): ist er zur Mine geworden oder
    // verloren, vergessen (op2-ki#42). Sonst hielt sie die Nummer fest, die Engine vergab sie spaeter an einen neuen Robo-Miner,
    // und der gehoerte dann ihr -- die Startbasis sah ihn nicht und wartete bis zum Ende auf einen fuer ihre Seltenerz-Mine
    // (+haeufig gross_4 Seed 2 P1).
    SB.with(|zz| for s in zz.borrow_mut()[(z.player & 7) as usize].iter_mut() {
        if s.rm != 0 && (!world.IsLive(s.rm) || world.GetType(s.rm) != mapRoboMiner || world.OwnerID(s.rm) != z.player) { s.rm = 0; }
    });
    let active = (0..MAX_SB).filter(|&k| zb(z.player, k).phase > 0 || zb(z.player, k).size > 0).count();
    for k in 0..MAX_SB {
        let s = zb(z.player, k);
        if s.phase > 0 || s.size > 0 { site_step(world, z, l, k); }
    }
    if auto && active < count {
        if let Some(k) = (0..MAX_SB).find(|&k| zb(z.player, k).phase == 0 && zb(z.player, k).size == 0) {
            // Ereignis-Takt des Planers (op2-ki#7 Stufe 4): Basis verloren, Bakenfeld frei geworden -> gleich pruefen statt nach TAKT
            if planner {
                if let Some(e) = super::founding::event(world, z) {
                    let mut s = zb(z.player, k);
                    if s.next > world.Tick() {
                        s.next = world.Tick(); set(z.player, k, s);
                        notify(world, z, "zweitbasis", mapCommandCenter, z.bx, z.by, &format!("Gruendungsplaner: {} -- gleich pruefen", e));
                    }
                }
            }
            site_step(world, z, l, k);
        }
    }
}

/// Steht die Basis auf Platz s (Kommandozentrale fertig im Umkreis)?
fn cc_stands(world: &mut dyn World, z: &State, s: &Sb) -> bool { near_done(world, z, s, mapCommandCenter).is_some() }

/// Rueckmeldung zur befohlenen Basis N (status 200+N, op2-ki#7 Stufe 4): 0 kein solcher Befehl, 1 unterwegs (angenommen,
/// Gruendung laeuft), 2 steht (unabhaengige Basis: selbststaendig, Kommandozentrale steht; kleiner Aussenposten:
/// Kommandozentrale steht), 3 verloren (stand schon, Kommandozentrale zerstoert), 4 verworfen (kein Platz frei)
pub fn ordered_base(world: &mut dyn World, z: &State, n: i32) -> i32 {
    if n <= 0 { return 0; }
    if let Some(st) = super::mode::post_status(z, n) { return st; }
    let Some(s) = (0..MAX_SB).map(|k| zb(z.player, k)).find(|s| s.size > 0 && s.job == n) else { return 0 };
    let done = if s.size == 4 { 5 } else { 2 };
    if s.phase < done { 1 } else if cc_stands(world, z, &s) { 2 } else { 3 }
}

/// Befohlene unabhaengige Basen, die stehen (status 10: selbststaendig und Kommandozentrale steht)
pub fn ordered_stand(world: &mut dyn World, z: &State) -> i32 {
    (0..MAX_SB).map(|k| zb(z.player, k)).filter(|s| s.size == 4 && s.phase >= 5).filter(|s| cc_stands(world, z, s)).count() as i32
}

/// Zahl der stehenden Basen mit Startbasis (status 11): fertige Kommandozentralen, naeher als BASIS_UMKREIS beieinander zaehlen
/// als eine Basis
pub fn bases_number(world: &mut dyn World, z: &State) -> i32 {
    let mut places: Vec<(i32, i32)> = Vec::new();
    for u in world.PlayerBuildingEnum(z.player, mapCommandCenter) {
        if !world.IsLive(u) || world.GetCurAction(u) == moObjWait { continue; }
        let lo = world.Location(u); let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
        if !places.iter().any(|&(a, b)| wrap_dx(a - x).pow(2) + (b - y).pow(2) <= BASE_RADIUS * BASE_RADIUS) { places.push((x, y)); }
    }
    places.len() as i32
}

/// Aussenposten-Auftrag der Mission beginnen: Kommandozentrale und Schmelze am Ort aufzeichnen, Baken zuordnen (vorgegebene:
/// die Bake hoechstens 3 Kacheln vom Punkt; keine vorgegeben: alle im Umkreis von 8 Kacheln)
fn post_begin(world: &mut dyn World, z: &mut State, po: &super::mode::Post) {
    let Some(k) = (0..MAX_SB).find(|&k| zb(z.player, k).phase == 0 && zb(z.player, k).size == 0) else {
        super::mode::post_rejected(z, po.job);
        notify(world, z, "zweitbasis", mapCommandCenter, po.x, po.y, "Aussenposten: alle Plaetze belegt -- Auftrag verworfen"); return;
    };
    let mut beacons = [0 as Id; 6]; let mut nb = 0usize;
    let until = highest_unit(world);
    let mut all: Vec<(Id, i32, i32)> = Vec::new();
    for id in 1..=until {
        let u: Id = id;
        if !world.IsLive(u) || world.GetType(u) != mapMiningBeacon { continue; }
        let lo = world.Location(u); all.push((u, ed_x(world, z, lo), ed_y(world, z, lo)));
    }
    if po.beacons.is_empty() {
        for &(u, x, y) in all.iter() { if nb < 6 && wrap_dx(x - po.x).pow(2) + (y - po.y).pow(2) <= 64 { beacons[nb] = u; nb += 1; } }
    } else {
        for &(bx, by) in po.beacons.iter() {
            if let Some(&(u, _, _)) = all.iter().filter(|b| wrap_dx(b.1 - bx).abs() <= 3 && (b.2 - by).abs() <= 3).min_by_key(|b| wrap_dx(b.1 - bx).pow(2) + (b.2 - by).pow(2)) {
                if nb < 6 { beacons[nb] = u; nb += 1; }
            } else { notify(world, z, "zweitbasis", mapMiningBeacon, bx, by, "Aussenposten: keine Bake an diesem Punkt"); }
        }
    }
    // Phase 0 mit Groesse: der Platz ist dem Auftrag reserviert; aufgezeichnet wird, sobald das Erz fuer Kommandozentrale und
    // Schmelze da ist (sonst entsteht der Bausatz nicht, und der Wachhund bricht den Auftrag nach bauAbbruch ab)
    let t = world.Tick();
    let mut s = Sb { phase: 0, x: po.x, y: po.y, beacon: beacons[0], since: t, next: t, size: po.size, beacons, nb, k, px: -1, py: -1, job: po.job, ..Sb::default() };
    // Groesse 4: eine Basis wie jede andere (Basen als Instanzen, Schritt 6.4) -- ihr Eintrag in z.basen gleich jetzt: ab hier
    // gehoeren ihr ihre bestellten Fahrzeuge und alles in ihrem Gebiet (Zuordnung), ihre Bereiche laufen ab der Selbststaendigkeit
    if po.size == 4 {
        let Some(nr) = new_base(z, BASE_POST, po.x, po.y, k as i32 + 1) else {
            super::mode::post_rejected(z, po.job);
            notify(world, z, "zweitbasis", mapCommandCenter, po.x, po.y, "Aussenposten: keine Basis mehr frei -- Auftrag verworfen"); return;
        };
        s.nr = nr;
        // Zweck aus dem Missionsbefehl (op2-ki#8): basis=x,y,zweck gibt ihn vor (Mindestgewicht), ohne Zweck entscheidet die KI;
        // ein Aussenposten alter Art (aussenposten=) steht an einem Bakenfeld -> Erz
        super::purposes::purpose_preset(z, nr, po.purpose);
    }
    set(z.player, k, s);
    notify(world, z, "zweitbasis", mapCommandCenter, po.x, po.y, &format!("Aussenposten {} der Mission angenommen bei {},{} (Groesse {}, {} Baken)", k + 1, po.x, po.y, po.size, nb));
}

/// Befohlene Basen nacheinander (op2-ki#24): ein Posten in Phase 0 ist erst am Zug, wenn kein anderer mehr Erz fuer seine
/// Bausaetze bindet (Phase 1) und kein frueherer Befehl noch wartet. Gleichzeitig vorgemerkt waren zwei Befehle 10 600 Erz bei
/// einem Lager von 10 000 (editor#7, cm03 im Original): der Kindergarten wartete dauerhaft, die Kolonie schrumpfte.
pub fn post_at_turn(sp: i32, k: usize) -> bool {
    (0..MAX_SB).filter(|&j| j != k).map(|j| (j, zb(sp, j))).all(|(j, o)| o.size <= 0 || !(o.phase == 1 || (o.phase == 0 && j < k)))
}

/// Missionsmodus, Vorrang des Aussenpostens (Nutzer 2026-11-22): wartet ein befohlener Posten auf sein Erz, die Kosten
/// (Kommandozentrale + Schmelze) -- sie werden vorgemerkt, und neue Kampffahrzeuge warten ohne akute Bedrohung
/// Auch nach dem Aufzeichnen (Phase 1), bis die Bausaetze bezahlt sind: sonst nahm die Armee das Erz, die Strukturfabrik
/// konnte den Bausatz nicht bauen und der Wachhund brach ab (ml4_05: Erz 247 nach 6000 Ticks).
pub fn post_waits(world: &mut dyn World, z: &State, l: &Situation) -> Option<i32> {
    let mut sum = 0;
    for k in 0..MAX_SB {
        let s = zb(z.player, k);
        if s.size == 4 {
            let cc = world.GetOreCost(mapCommandCenter, z.player);
            // beliefert (op2-ki#9 Stufe 4): ohne Strukturfabrik im Konvoi
            let sf = if s.itself == 1 { 0 } else { world.GetOreCost(mapStructureFactory, z.player) };
            match s.phase {
                // ohne Seltenerz fuer die ConVecs wartet er (op2-ki#26) -- dann haelt er kein Erz fest
                0 => if post_at_turn(z.player, k) && l.rare >= convec_rare(world, z.player, &s) { sum += cc + sf },
                1 => sum += sf + if l.kits_in_game[mapCommandCenter as usize] == 0 && !near_present(world, z, &s, mapCommandCenter) { cc } else { 0 },
                2 => if l.kits_in_game[mapStructureFactory as usize] == 0 && !near_present(world, z, &s, mapStructureFactory) { sum += sf },
                // selbststaendig (Nutzer 2026-11-22: "die Basis stand lange ohne etwas zu machen -- Erzmangel, das haette ich gern
                // als Vorrang"): was ihr naechster Bau braucht, bleibt der Hauptbasis vorenthalten (frisch gemeldet, 3000 Ticks)
                _ => if s.demand > 0 && (world.Tick() - s.demand_since) < par(z.player).sb_priority as i32 { sum += s.demand },
            }
            continue;
        }
        if s.size <= 0 || s.phase > 1 { continue; }
        let smelter = if s.nb > 0 && world.GetOreType(s.beacons[0]) == 1 && kit_possible(world, z, mapRareOreSmelter) { mapRareOreSmelter } else { mapCommonOreSmelter };
        if s.phase == 0 {
            if !post_at_turn(z.player, k) { continue; }
            sum += world.GetOreCost(mapCommandCenter, z.player) + if s.nb > 0 { world.GetOreCost(smelter, z.player) } else { 0 };
            continue;
        }
        let near = |world: &mut dyn World, typ: i32| world.PlayerBuildingEnum(z.player, typ).into_iter().any(|u| {
            let lo = world.Location(u); (ed_x(world, z, lo) - s.x).pow(2) + (ed_y(world, z, lo) - s.y).pow(2) <= 144 });
        if l.kits_in_game[mapCommandCenter as usize] == 0 && !near(world, mapCommandCenter) { sum += world.GetOreCost(mapCommandCenter, z.player); }
        if s.nb > 0 && l.kits_in_game[smelter as usize] == 0 && !near(world, smelter) { sum += world.GetOreCost(smelter, z.player); }
    }
    if sum > 0 { Some(sum) } else { None }
}

/// Bereit fuer eine neue Zweitbasis? None = ja, sonst der Grund. Die Hauptbasis steht (Fahrzeugfabrik, Armee hat ihr
/// Soll, kein Bauplatz offen), Erz ist uebrig und genug Arbeiter sind frei (Nutzer 2026-11-19).
fn ready(world: &mut dyn World, z: &State, l: &Situation) -> Option<String> {
    let p = par(z.player);
    let mut g: Vec<String> = Vec::new();
    if l.bld[mapCommonOreSmelter as usize] < 1 || l.bld[mapCommonOreMine as usize] < 1 { g.push("daheim fehlt Mine oder Schmelze".into()); }
    if l.vf == 0 { g.push("noch keine Fahrzeugfabrik".into()); }
    if z.target_count_army <= 0 || (z.own_army as f64) < p.sb_army * z.target_count_army as f64 { g.push(format!("Armee {} unter {:.0} % ihres Solls {}", z.own_army, p.sb_army * 100.0, z.target_count_army)); }
    if z.threat as f64 >= p.sb_threat || z.enemy_army as f64 > p.sb_enemy * z.own_army as f64 { g.push(format!("Bedrohung {}, Feindarmee {} gegen eigene {}", z.threat, z.enemy_army, z.own_army)); }
    let open = (0..z.count_sites.max(0) as usize).filter(|&i| z.sites[i].state == P_TRIP || z.sites[i].state == P_BUILDS).count();
    if open as f64 > p.sb_open { g.push(format!("{} Bauplaetze daheim noch offen", open)); }
    let cost = (world.GetOreCost(mapCommandCenter, z.player) + world.GetOreCost(mapCommonOreSmelter, z.player)) as f64;
    if p.sb_surplus >= 0.5 && z.ore_surplus == 0 { g.push("kein Erzueberschuss".into()); }
    if (l.ore as f64) < p.sb_ore * cost { g.push(format!("Erz {} unter {:.0}", l.ore, p.sb_ore * cost)); }
    let workers = world.GetWorkersRequired(mapCommandCenter, z.player) + world.GetWorkersRequired(mapCommonOreSmelter, z.player)
        + if p.sb_factory > 0.0 { world.GetWorkersRequired(mapVehicleFactory, z.player) } else { 0 };
    if (l.wrk_free as f64) < p.sb_workers * workers as f64 { g.push(format!("nur {} von {:.0} Arbeitern frei", l.wrk_free, p.sb_workers * workers as f64)); }
    if g.is_empty() { None } else { Some(g.join("; ")) }
}

/// Zweitbasis am Ort (mx, my) mit Bake gruenden: Eintrag in z.basen (zbInstanz) oder Kommandozentrale + Schmelze ueber die
/// Gruppe der Startbasis aufzeichnen; ohne Platz fuer die Kommandozentrale das Feld 20000 Ticks sperren
fn found_at(world: &mut dyn World, z: &mut State, s: &mut Sb, k: usize, mx: i32, my: i32, beacon: Id, t: i32) {
    let p = par(z.player);
    s.expected = 0.0;
    if p.sb_instance >= 0.5 {
        if second_found(world, z, s, k, mx, my, beacon) {
            s.phase = 1; s.x = mx; s.y = my; s.beacon = beacon; s.since = t;
        } else {
            LOCK.with(|sp| sp.borrow_mut()[(z.player & 7) as usize].push((beacon, t + 20000)));
            notify(world, z, "zweitbasis", mapCommandCenter, mx, my, &format!("Zweitbasis: kein Platz fuer die Kommandozentrale bei {},{} -- Feld 20000 Ticks gesperrt", mx, my));
        }
    } else if record_at(world, z, mapCommandCenter, mx, my, "Kommandozentrale") {
        record_at(world, z, mapCommonOreSmelter, mx, my, "Schmelze");
        s.phase = 1; s.x = mx; s.y = my; s.beacon = beacon; s.since = t;
    } else {
        // kein Platz fuer die Kommandozentrale: dieses Feld eine Weile meiden
        LOCK.with(|sp| sp.borrow_mut()[(z.player & 7) as usize].push((beacon, t + 20000)));
        notify(world, z, "zweitbasis", mapCommandCenter, mx, my, &format!("Zweitbasis: kein Platz fuer die Kommandozentrale bei {},{} -- Feld 20000 Ticks gesperrt", mx, my));
    }
}

/// Ein Schritt fuer die Zweitbasis auf Platz k
fn site_step(world: &mut dyn World, z: &mut State, l: &Situation, k: usize) {
    let p = par(z.player);
    let t = world.Tick();
    let mut s = zb(z.player, k);
    // Strukturfabrik per Konvoi (op2-ki#25): beim Laden kurz takten (der fertige Bausatz wird gleich umgeladen), sonst mit
    // dem Schritt der Basis
    if s.deliver > 0 && (s.deliver == 1 || t >= s.next) {
        // Kommandozentrale der fernen Zweitbasis per Konvoi (op2-ki#40): Gruendung und Neubau, Phase 1
        let cc_convoy = s.size == 0 && s.deliver_typ == mapCommandCenter && s.phase >= 1;
        if s.nr > 0 && (cc_convoy || (s.loss == 0 && ((s.size == 0 && s.phase >= 2) || (s.size == 4 && s.phase >= 5)))) { deliver_step(world, z, l, &mut s); }
        else { s.deliver = 0; s.cv[1] = 0; s.cv_wait[1] = 0; s.deliver_typ = 0; }
        set(z.player, k, s);
    }
    if t < s.next { return; }
    s.next = t + 400;
    if s.size == 4 { let s2 = base_step(world, z, l, s); set(z.player, k, s2); return; }
    match s.phase {
        0 if p.founding >= 0.5 => {
            s.next = t + super::founding::CYCLE;
            match super::founding::plan(world, z, l) {
                Err(reason) => {
                    let s1 = rare(world, z, 28, 20000);
                    if s1 || super::founding::notify_after_event(z.player) { notify(world, z, "zweitbasis", mapCommandCenter, z.bx, z.by, &format!("Zweitbasis {} wartet: {}", k + 1, reason)); }
                }
                Ok(w) => {
                    super::founding::notify_after_event(z.player);
                    let (x, y, beacon) = (w.x, w.y, w.beacon);
                    let d = ((wrap_dx(z.bx - x).pow(2) + (z.by - y).pow(2)) as f64).sqrt().max(1.0);
                    // am Bakenfeld 5 Kacheln zur eigenen Basis hin (die Mine braucht ihren Platz); ohne Bake (Platz, Zuflucht, Front,
                    // op2-ki#23) genau am Ort
                    let (mx, my) = if beacon == 0 { (x, y) } else { (wrap_x((x as f64 + wrap_dx(z.bx - x) as f64 / d * 5.0) as i32), (y as f64 + (z.by - y) as f64 / d * 5.0) as i32) };
                    notify(world, z, "zweitbasis", mapCommandCenter, mx, my, &format!("Zweitbasis {} gegruendet -- {}", k + 1, w.text));
                    // ohne den Bebauungsplan der Startbasis (wie postenBei): sonst nahm platzWaehlen die Kommandozentrale aus dem
                    // Plan daheim und fand nach einem abgebrochenen Auftrag keinen Platz mehr (gross_1 Seed 1 ab Tick 128 823)
                    super::planning::without_plan(true);
                    found_at(world, z, &mut s, k, mx, my, beacon, t);
                    super::planning::without_plan(false);
                    // ohne Bake: den Ort sperren, wenn die Kommandozentrale dort keinen Platz fand (die Sperre der Baken greift nicht)
                    if beacon == 0 && s.phase == 0 { super::founding::place_lock(z.player, mx, my, t + 20000); }
                    // der Anlass ist der erste Zweck der Basis (op2-ki#8); als Eintrag in z.basen merken
                    if s.phase == 1 && s.nr > 0 && s.nr < MAX_BASES { z.bases[s.nr].occasion = w.occasion as i32 + 1; s.expected = w.utility; }
                }
            }
        }
        0 => {
            if let Some(reason) = ready(world, z, l) {
                if rare(world, z, 28, 20000) { notify(world, z, "zweitbasis", mapCommandCenter, z.bx, z.by, &format!("Zweitbasis {} wartet: {}", k + 1, reason)); }
                set(z.player, k, s); return;
            }
            s.next = t + 2000;
            if let Some((benefit, x, y, beacon)) = beacon_field(world, z, l) {
                if benefit >= p.sb_benefit {
                    // Mitte der Zweitbasis: 4 Kacheln neben der Bake, zur eigenen Basis hin (die Mine braucht ihren Platz)
                    let d = ((wrap_dx(z.bx - x).pow(2) + (z.by - y).pow(2)) as f64).sqrt().max(1.0);
                    let (mx, my) = (wrap_x((x as f64 + wrap_dx(z.bx - x) as f64 / d * 5.0) as i32), (y as f64 + (z.by - y) as f64 / d * 5.0) as i32);
                    notify(world, z, "zweitbasis", mapCommandCenter, mx, my, &format!("Zweitbasis {} bei Bake {},{} (Nutzen {:.2} >= {:.2})", k + 1, x, y, benefit, p.sb_benefit));
                    found_at(world, z, &mut s, k, mx, my, beacon, t);
                } else if rare(world, z, 31, 20000) {
                    notify(world, z, "zweitbasis", mapNone, x, y, &format!("Zweitbasis lohnt nicht: bestes Bakenfeld {},{} Nutzen {:.2} < {:.2}", x, y, benefit, p.sb_benefit));
                }
            }
        }
        1 => {
            // warten, bis die Kommandozentrale steht; nach langer Zeit ohne Erfolg wieder pruefen
            let mut cc = false;
            let mut in_build = false;
            // Neubau nach Verlust (op2-ki#12): der alte Platz ist oft noch belegt (Truemmer), die neue Kommandozentrale steht
            // einige Kacheln daneben (gesehen 6-7) -- im Umkreis NEUBAU_UMKREIS suchen
            let r2 = if s.loss > 0 { NEW_BUILD_RADIUS * NEW_BUILD_RADIUS } else { 36 };
            for u in world.PlayerBuildingEnum(z.player, mapCommandCenter) {
                let lo = world.Location(u); let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
                if wrap_dx(x - s.x).pow(2) + (y - s.y).pow(2) <= r2 { if world.GetCurAction(u) != moObjWait { cc = true; } else { in_build = true; } }
            }
            // Basen als Instanzen: ihr Platz liegt in ihren eigenen Plaetzen
            // die Kommandozentrale kommt per Konvoi (op2-ki#40): zaehlt als offen
            let second_open = s.size == 0 && s.nr > 0 && s.nr < MAX_BASES && s.deliver > 0 && s.deliver_typ == mapCommandCenter || s.size == 0 && s.nr > 0 && s.nr < MAX_BASES && {
                let b = &z.bases[s.nr];
                (0..b.count_sites.max(0) as usize).any(|i| b.sites[i].typ as i32 == mapCommandCenter && (b.sites[i].state == P_TRIP || b.sites[i].state == P_BUILDS))
            };
            // die Kommandozentrale kommt per Konvoi (op2-ki#40): erst nach der Lieferung zaehlt eine im Umkreis -- sonst hielt der
            // Neubau die einer Nachbarbasis (NEUBAU_UMKREIS) fuer seine und begann gleich wieder von vorn
            let cc_convoy = s.size == 0 && s.deliver > 0 && s.deliver_typ == mapCommandCenter;
            // die 30 000-Ticks-Grenze gilt nicht, solange der Konvoi faehrt: er hat seine eigene Geduld (LIEFER_GEDULD); bricht er
            // ab, ist nichts mehr offen, und die Gruendung wird neu geprueft (unten)
            let deadline = !cc_convoy && t - s.since > 30000;
            if cc && !cc_convoy {
                s.phase = 2; notify(world, z, "zweitbasis", mapCommandCenter, s.x, s.y, "Kommandozentrale der Zweitbasis steht");
                // op2-ki#12: Neubau fertig; eine aufgegebene Basis an diesem Ort bekommt ihre Gebaeude zurueck
                s.loss = 0; given_up_free(world, z, s.x, s.y);
            }
            else if s.size == 0 && s.nr > 0 && s.loss > 0 && ((!second_open && !in_build && t - s.since > 1000) || deadline) {
                // Neubau der Kommandozentrale abgebrochen (Wachhund der geteilten Gruppe) oder nach 30 000 Ticks nicht da
                // (op2-ki#12): neu rechnen und neu aufzeichnen (verlustSchritt); ist der Verlust schon NEUBAU_GEDULD Ticks her,
                // die Basis aufgeben
                if t - s.loss > NEW_BUILD_PATIENCE { give_up(world, z, k, &mut s, "Neubau der Kommandozentrale kam nicht zustande"); }
                else { s.phase = 2; notify(world, z, "zweitbasis", mapCommandCenter, s.x, s.y, "Zweitbasis: Neubau der Kommandozentrale abgebrochen -- neu pruefen"); }
            }
            else if s.size == 0 && s.nr > 0 && !second_open && !in_build && t - s.since > 1000 {
                // Auftrag abgebrochen (Wachhund der geteilten Gruppe): neu pruefen statt 30 000 Ticks zu warten
                s.phase = 0;
                if s.nr < MAX_BASES { z.bases[s.nr].founding = 0; z.bases[s.nr].count_sites = 0; }
                notify(world, z, "zweitbasis", mapCommandCenter, s.x, s.y, "Zweitbasis: Bauauftrag der Kommandozentrale abgebrochen -- neu pruefen");
            }
            else if deadline {
                s.phase = 0;
                // ihr Eintrag in z.basen ruht (keine Bereiche, keine Einheiten), bis sie neu gegruendet wird
                if s.nr > 0 && s.nr < MAX_BASES { z.bases[s.nr].founding = 0; z.bases[s.nr].count_sites = 0; }
                notify(world, z, "zweitbasis", mapCommandCenter, s.x, s.y, "Zweitbasis kam nicht zustande -- neu pruefen");
            }
        }
        // Basen als Instanzen (PAR zbInstanz): ihre Bauliste laeuft in der Basis-Schleife (zweitBau); hier nur der Verlust der
        // Kommandozentrale (op2-ki#12: Neubau nach Nutzen oder Aufgabe)
        _ if s.size == 0 && s.nr > 0 => { loss_step(world, z, l, k, &mut s); }
        _ => {
            // Zweitbasis alter Art (zbInstanz=0, ohne Eintrag in z.basen): Tuerme, Fabriken, Mine -- je Schritt hoechstens ein
            // neuer Auftrag. (Aussenposten der Mission kleinerer Groesse gibt es seit op2-ki#21 nicht mehr.)
            let (target_count_towers, with_factory, with_structure) = (p.sb_towers, p.sb_factory > 0.0, p.sb_structure > 0.0);
            if (s.towers as f64) < target_count_towers && l.ore >= 700 {
                if tower_at(world, z, s.x, s.y) { s.towers += 1; set(z.player, k, s); return; }
            }
            if with_factory && s.factory == 0 && kit_possible(world, z, mapVehicleFactory) && l.ore >= world.GetOreCost(mapVehicleFactory, z.player) {
                if record_at(world, z, mapVehicleFactory, s.x, s.y, "Fahrzeugfabrik") { s.factory = 1; set(z.player, k, s); return; }
            }
            if with_structure && s.structure == 0 && l.ore >= world.GetOreCost(mapStructureFactory, z.player) {
                if record_at(world, z, mapStructureFactory, s.x, s.y, "Strukturfabrik") { s.structure = 1; set(z.player, k, s); return; }
            }
            // Mine: freier Robo-Miner an die Bake, sonst einen in einer Fahrzeugfabrik bauen lassen
            let bl = world.Location(s.beacon);
            if s.beacon != 0 && world.IsLive(s.beacon) && !mine_on(world, bl) {
                let typ = if world.GetOreType(s.beacon) == 1 { mapRareOreMine } else { mapCommonOreMine };
                let miner = world.PlayerVehicleEnum(z.player).into_iter().find(|&u| world.GetType(u) == mapRoboMiner && !world.IsBusy(u) && world.GetCurAction(u) == moDone);
                if let Some(m) = miner {
                    if t - s.miner_since > 3000 {
                        let corner = super::ore::mines_corner(world, z, bl); world.DoBuild(m, typ, corner);
                        s.miner_since = t;
                        let (bx2, by2) = (ed_x(world, z, bl), ed_y(world, z, bl));
                        notify(world, z, "zweitbasis", typ, bx2, by2, &format!("Robo-Miner {} baut die Mine der Zweitbasis", m));
                    }
                } else if t - s.miner_since > 3000 && affordable(world, z.player, l, mapRoboMiner) {
                    let vf = l.vfs.iter().copied().take(l.vf_count.max(0) as usize).find(|&v| v != 0 && !world.IsBusy(v) && world.HasPower(v) && world.HasWorkers(v));
                    if let Some(v) = vf {
                        world.DoProduce(v, mapRoboMiner, mapNone);
                        s.miner_since = t;
                        notify(world, z, "zweitbasis", mapRoboMiner, s.x, s.y, "Robo-Miner fuer die Zweitbasis in Auftrag");
                    }
                }
            }
        }
    }
    set(z.player, k, s);
}

/// Umkreis (Kacheln) um die Mitte, in dem nach einem Verlust die neue Kommandozentrale als Neubau zaehlt (op2-ki#12)
const NEW_BUILD_RADIUS: i32 = 12;
/// So lange (Ticks nach dem Verlust) versucht die Basis den Neubau nach Abbruechen erneut, dann gibt sie auf (op2-ki#12)
const NEW_BUILD_PATIENCE: i32 = 30000;

/// Neubau der Kommandozentrale nach Nutzen (op2-ki#12, Plan 01.12.), reine Rechnung in Erzwert im Horizont: Restwert der
/// Basis = `ertrag` (Basiswert aus den Zwecken, op2-ki#8) + `gebaeude` (Erzwert der stehenden Gebaeude ohne Kommandozentrale:
/// ohne sie stehen sie still, an anderer Stelle muessten sie neu gebaut werden). Kosten = Kommandozentrale `cc` + Fahrt (der
/// Ertrag fehlt, bis der Bausatz da ist: ertrag x fahrt / horizont). Risiko = Verlustchance am Ort x (Kosten + Restwert), wie
/// im Gruendungsplaner. Neubau, wenn der Restwert groesser ist als Kosten + Risiko. Ergebnis: (lohnt, Restwert, Kosten + Risiko).
pub fn new_build_pays_off(revenue: f64, building: f64, cc: f64, trip: f64, horizon: f64, chance: f64) -> (bool, f64, f64) {
    let rest = revenue.max(0.0) + building.max(0.0);
    let cost = cc + revenue.max(0.0) * (trip / horizon.max(1.0)).clamp(0.0, 1.0);
    let risk = chance.clamp(0.0, 1.0) * (cost + rest);
    (rest > cost + risk, rest, cost + risk)
}

/// Ertrag im Restwert des Neubaus (op2-ki#36): der gemessene Wert der Basis (Zwecke), solange sie noch keinen hat (keine
/// Route laeuft, junge Gruendung) der Nutzwert, mit dem der Gruendungsplaner sie gegruendet hat
pub fn new_build_revenue(measured: f64, expected: f64) -> f64 { if measured > 0.0 { measured } else { expected.max(0.0) } }

/// Gebaeude der Basis `nr` (ohne Kommandozentrale): die ihr nach zwecke::naechsteBasis gehoeren (naechste Basis im Gebiet)
fn base_building(world: &mut dyn World, z: &State, nr: usize) -> Vec<Id> {
    let mut off = Vec::new();
    for &typ in BUILDING.iter() {
        if typ == mapCommandCenter { continue; }
        for u in world.PlayerBuildingEnum(z.player, typ) {
            if !world.IsLive(u) { continue; }
            let lo = world.Location(u);
            if super::purposes::next_base(z, ed_x(world, z, lo), ed_y(world, z, lo)) == nr { off.push(u); }
        }
    }
    off
}

/// Verlust der Kommandozentrale einer stehenden automatischen Zweitbasis (op2-ki#12, Plan 01.12.; laeuft mit der Startbasis
/// im Zustand, Phase 2). Steht keine Kommandozentrale mehr an ihrer Mitte: Neubau, wenn der Restwert Kosten + Risiko
/// uebersteigt (neubauLohnt; ein Missionsbefehl -- befohlene Basis -- baut immer neu), sonst aufgeben. Der Bausatz kommt in
/// die gemeinsame Erz-Rangliste (zweitErz) und wird ueber die Gruppe der Startbasis gebaut: eine eigene Strukturfabrik der
/// Basis haengt ohne Kommandozentrale an keinem Netz und kann nichts bauen.
fn loss_step(world: &mut dyn World, z: &mut State, l: &Situation, k: usize, s: &mut Sb) {
    let t = world.Tick();
    let nr = s.nr;
    if nr >= count_bases(z) || z.bases[nr].kind != BASE_SECOND || z.bases[nr].founding != 1 { return; }
    let r2 = if s.loss > 0 { NEW_BUILD_RADIUS * NEW_BUILD_RADIUS } else { 36 };
    let present = world.PlayerBuildingEnum(z.player, mapCommandCenter).into_iter().any(|u| { let lo = world.Location(u);
        world.IsLive(u) && (ed_x(world, z, lo) - s.x).pow(2) + (ed_y(world, z, lo) - s.y).pow(2) <= r2 });
    if present { s.loss = 0; return; }
    let p = par(z.player);
    let sp = z.player;
    if s.loss == 0 { s.loss = t; }
    // Restwert, Kosten, Risiko
    // junge Gruendung (op2-ki#36): ohne laufende Route ist ihr gemessener Wert 0 -- dann der Nutzwert, mit dem der Planer sie
    // gegruendet hat (sonst Restwert ~0, kein Neubau, und der Planer gruendete sie danach an derselben Stelle neu)
    let measured = super::purposes::base_value(z, nr);
    let revenue = new_build_revenue(measured, s.expected);
    let bld = base_building(world, z, nr);
    let mut building = 0.0;
    for &u in &bld {
        let ty = world.GetType(u);
        building += (world.GetOreCost(ty, sp) + 2 * world.GetRareOreCost(ty, sp)) as f64;
        if ty == mapGuardPost { let wpn = world.GetWeapon(u); if wpn > 0 && wpn < 128 { building += world.GetOreCost(wpn, sp) as f64; } }
    }
    let cc = world.GetOreCost(mapCommandCenter, sp) as f64;
    let trip = (((wrap_dx(s.x - z.bx).pow(2) + (s.y - z.by).pow(2)) as f64).sqrt()) * 1.3 * CV_TICKS_PER_TILE;
    let (enemy, defense) = super::planning::forces_at(world, z, s.x, s.y);
    let threat = z.bases[nr].threat.clamp(0.0, 1.0);
    let chance = 1.0 - (1.0 - threat) * (1.0 - enemy / (enemy + defense + 1.0));
    let (pays_off, rest, cost) = new_build_pays_off(revenue, building, cc, trip, p.horizon, chance);
    let ordered = s.job > 0;
    let text = format!("Restwert {:.0} (Ertrag {:.0}{} + {} Gebaeude {:.0}) {} Kosten + Risiko {:.0} (Kommandozentrale {:.0}, Fahrt {:.0} Ticks, Verlustchance {:.0} %: Feind {:.0}, Abwehr {:.0}, Bedrohung {:.2}){}",
        rest, revenue, if measured > 0.0 || revenue <= 0.0 { "" } else { " erwartet" }, bld.len(), building, if pays_off { ">" } else { "<=" }, cost, cc, trip, chance * 100.0, enemy, defense, threat,
        if ordered && !pays_off { " -- Befehl der Mission: trotzdem neu" } else { "" });
    if !pays_off && !ordered {
        give_up(world, z, k, s, &format!("Neubau lohnt nicht: {}", text));
        return;
    }
    // Neubau: der Bausatz wartet in der gemeinsamen Erz-Rangliste
    if !kit_possible(world, z, mapCommandCenter) || !second_ore(world, z, l, s, mapCommandCenter, 0) {
        if t - s.notified > 4000 {
            s.notified = t;
            notify(world, z, "zweitbasis", mapCommandCenter, s.x, s.y, &format!("Zweitbasis {}: Kommandozentrale verloren, Neubau lohnt -- wartet auf Erz ({})", k + 1, text));
        }
        return;
    }
    cc_new_build(world, z, k, s, &text);
}

/// Neue Kommandozentrale fuer die Basis (op2-ki#12): eigene Gruppe aufloesen (ihre Strukturfabrik haengt an keinem Netz mehr;
/// ConVec und Earthworker werden frei), dann wie bei der Gruendung mit der Gruppe der Startbasis aufzeichnen (Phase 1; steht
/// sie, geht es in Phase 2 weiter, bricht der Auftrag ab, wird die Basis aufgegeben). Kein Platz: aufgeben.
fn cc_new_build(world: &mut dyn World, z: &mut State, k: usize, s: &mut Sb, text: &str) {
    let nr = s.nr;
    let (g0, at0) = (z.build, z.build_at);
    let (x, y) = (s.x, s.y);
    if s.group != 0 {
        with_base(z, nr, |z| {
            if z.build_at != 0 { let g = z.build; world.Destroy(g); }
            for i in 0..z.count_sites.max(0) as usize { if z.sites[i].state == P_TRIP || z.sites[i].state == P_BUILDS { z.sites[i].state = P_FREE; } }
            z.build = g0; z.build_at = at0;
        });
        s.group = 0; s.sf = 0; s.cv = [0; 2]; s.ew = 0; s.cv_wait = [0; 2]; s.ew_wait = 0; s.itself = 0;
    } else if far_ab(z, x, y) {
        // fern (op2-ki#40): die neue Kommandozentrale kommt per Konvoi, die geteilte Gruppe bleibt wie sie ist; ihr Liefer-ConVec
        // bringt sie, wenn er noch lebt (bei einer laufenden Lieferung ist er frei geworden: platzSchritt)
        if s.deliver_typ >= 0 || (s.cv[1] != 0 && !(world.IsLive(s.cv[1]) && world.GetType(s.cv[1]) == mapConVec)) { s.cv[1] = 0; s.cv_wait[1] = 0; }
        s.deliver = 1; s.deliver_since = world.Tick(); s.deliver_typ = mapCommandCenter; s.px = -1;
        s.phase = 1; s.since = world.Tick();
        notify(world, z, "zweitbasis", mapCommandCenter, x, y, &format!("Zweitbasis {}: Kommandozentrale verloren -- Neubau per Konvoi (fern): {}", k + 1, text));
        return;
    } else {
        // offene Auftraege der Basis in der geteilten Gruppe (die Gruppe baut der Reihe nach): verwerfen, damit die
        // Kommandozentrale zuerst kommt
        let open = { let b = &z.bases[nr]; (0..b.count_sites.max(0) as usize).any(|i| b.sites[i].state == P_TRIP || b.sites[i].state == P_BUILDS) };
        if open && base_num(z) == 0 && z.build_at != 0 {
            // alle offenen Plaetze in der Gruppe vorher frei, auch Kommandozentralen anderer Gruendungen (die behielte
            // geteiltAufloesen sonst, op2-ki#25, und zeichnete sie vor dem Neubau wieder auf): der Neubau kommt zuerst
            let g = z.build;
            for j in 1..count_bases(z) {
                let b = &mut z.bases[j];
                if b.build_at == 0 || b.build != g { continue; }
                for i in 0..b.count_sites.max(0) as usize { if b.sites[i].state == P_TRIP || b.sites[i].state == P_BUILDS { b.sites[i].state = P_FREE; } }
            }
            shared_reject(world, z);
        }
        z.bases[nr].build = z.build; z.bases[nr].build_at = z.build_at;
        if z.build_at == 0 { return; }   // die Startbasis legt im naechsten Schritt eine neue Gruppe an, dann aufzeichnen
    }
    super::planning::without_plan(true);
    let ok = with_base(z, nr, |z| {
        let mut bw = super::base_world::BaseWorld::new(&mut *world, super::base_world::Sight::Base(nr, Mapping::from(z)));
        second_at(&mut bw, z, mapCommandCenter, x, y, "Kommandozentrale (Neubau)")
    });
    super::planning::without_plan(false);
    if !ok {
        give_up(world, z, k, s, &format!("kein Platz fuer die neue Kommandozentrale ({})", text));
        return;
    }
    s.phase = 1; s.since = world.Tick();
    notify(world, z, "zweitbasis", mapCommandCenter, x, y, &format!("Zweitbasis {}: Kommandozentrale verloren -- Neubau: {}", k + 1, text));
}

/// Basis aufgeben (op2-ki#12, Plan 01.12.: nur nach Verlust der Kommandozentrale, wenn der Neubau nicht lohnt). Fahrzeuge
/// werden frei und gehen dorthin, wo sie gebraucht werden: Lastwagen ihrer Routen und Robo-Miner nimmt die naechste Basis,
/// die einen braucht (lkwKandidaten, Erz-Bereiche), ConVec und Earthworker der eigenen Gruppe die Startbasis, die Basis-Wache
/// geht in die Wache zurueck (basisWachbar). Gebaeude bleiben stehen und werden stillgelegt (Personal und Strom frei, keine
/// Selbstzerstoerung); sie werden nicht wieder eingeschaltet, bis wieder eine eigene Kommandozentrale in ihrem Gebiet steht
/// (aufgegebenStill). Der Eintrag ruht (Plaetze, Routen, Gruppe, Zwecke leer); offene Auftraege in der geteilten Gruppe
/// verwirft die Startbasis mit der Gruppe, Bausaetze auf ConVecs zeichnet sie fuer sich auf. Der Platz wird bei der naechsten
/// Gruendung wiederverwendet; der Gruendungsplaner bewertet den Ort ohne Gedaechtnis wie jeden anderen.
fn give_up(world: &mut dyn World, z: &mut State, k: usize, s: &mut Sb, why: &str) {
    let nr = s.nr;
    let sp = z.player;
    let bld = base_building(world, z, nr);
    let own = s.group != 0;
    let mut truck = 0;
    let open_shared = with_base(z, nr, |z| {
        let mut open = false;
        for i in 0..z.count_sites.max(0) as usize {
            if z.sites[i].state == P_TRIP || z.sites[i].state == P_BUILDS { open = true; z.sites[i].state = P_FREE; }
        }
        if own && z.build_at != 0 { let g = z.build; world.Destroy(g); }
        z.build_at = 0; z.count_sites = 0;
        for i in 0..MAX_MINES {
            if z.mines_id[i] == 0 { continue; }
            for v in world.GroupEnumerator(z.mines_group[i]) { if world.IsLive(v) && world.GetType(v) == mapCargoTruck { world.RemoveUnit(z.mines_group[i], v); truck += 1; } }
            z.mines_id[i] = 0; z.smelter_id[i] = 0;
        }
        for i in 0..2 {
            if z.rare_mine_id[i] == 0 { continue; }
            for v in world.GroupEnumerator(z.rare_group[i]) { if world.IsLive(v) && world.GetType(v) == mapCargoTruck { world.RemoveUnit(z.rare_group[i], v); truck += 1; } }
            z.rare_mine_id[i] = 0; z.rare_smelter_id[i] = 0;
        }
        open && !own
    });
    // offene Auftraege in der geteilten Gruppe: die Gruppe der Startbasis verwerfen (wie beim Haengen, bau/gruppe.rs) -- sonst
    // brachte ein ConVec den Bausatz noch an die aufgegebene Basis
    if open_shared && base_num(z) == 0 && z.build_at != 0 { shared_reject(world, z); }
    // Gebaeude stilllegen: alle fertigen, die Strom oder Personal brauchen, ausser Tuermen (sie halten das Gebiet); aus den
    // Listen der Rangliste und der Fabriken nehmen (sonst schaltete die Startbasis sie wieder ein)
    let mut still = 0;
    for &u in &bld {
        let ty = world.GetType(u);
        if ty == mapGuardPost || world.GetCurAction(u) == moObjWait { continue; }
        if world.GetPowerRequired(ty, sp) <= 0 && world.GetWorkersRequired(ty, sp) <= 0 && world.GetScientistsRequired(ty, sp) <= 0 { continue; }
        world.DoIdle(u); still += 1;
        let mut i = 0;
        while i < z.count_parked.max(0) as usize {
            if z.parked[i] == u { let n = z.count_parked as usize - 1; z.parked[i] = z.parked[n]; z.parked_reason[i] = z.parked_reason[n]; z.count_parked -= 1; } else { i += 1; }
        }
        if z.factory_still == u { z.factory_still = 0; }
        for j in 0..z.factory_still_w.len() { if z.factory_still_w[j] == u { z.factory_still_w[j] = 0; } }
    }
    GIVEN_UP.with(|a| { let v = &mut a.borrow_mut()[(sp & 7) as usize]; if !v.contains(&(s.x, s.y)) { v.push((s.x, s.y)); } });
    // der Eintrag ruht, bis er bei der naechsten Gruendung wiederverwendet wird
    { let b = &mut z.bases[nr]; b.founding = 0; b.count_sites = 0; b.build_at = 0; b.purpose = [0.0; 4]; b.purpose_since = 0; b.purpose_min = 0.0; }
    let rm = s.rm;
    s.phase = 0; s.loss = 0; s.next = world.Tick();
    s.group = 0; s.sf = 0; s.cv = [0; 2]; s.ew = 0; s.cv_wait = [0; 2]; s.ew_wait = 0; s.rm = 0; s.rm_wait = 0;
    s.towers = 0; s.factory = 0; s.structure = 0; s.itself = 0; s.strength_since = 0; s.demand = 0;
    notify(world, z, "zweitbasis", mapCommandCenter, s.x, s.y, &format!("Zweitbasis {} aufgegeben: {} -- {} Gebaeude stillgelegt, {} Lastwagen{}{} frei{}",
        k + 1, why, still, truck, if own { ", ConVec/Earthworker" } else { "" }, if rm != 0 { ", Robo-Miner" } else { "" },
        if open_shared { "; offene Auftraege verworfen" } else { "" }));
}

/// Die geteilte Gruppe der Startbasis verwerfen (Startbasis im Zustand; wie beim Haengen, bau/gruppe.rs): offene Plaetze aller
/// Mitbauer frei, Gruppe zerstoert -- die Startbasis legt im naechsten Schritt eine neue an, Bausaetze auf ConVecs zeichnet sie
/// neu auf (op2-ki#12)
fn shared_reject(world: &mut dyn World, z: &mut State) {
    for i in 0..z.count_sites.max(0) as usize { if z.sites[i].state == P_TRIP || z.sites[i].state == P_BUILDS { z.sites[i].state = P_FREE; } }
    shared_dissolve(z, None);
    let g = z.build; world.Destroy(g); z.build_at = 0;
    if super::mode::behavior_of(z).tubes_care {
        for i in 0..z.count_tubes.max(0) as usize { if z.tubes[i].state == 1 { z.tubes[i].state = 2; } }
    }
    notify(world, z, "zweitbasis", mapCommandCenter, z.bx, z.by, "Geteilte BuildingGroup verworfen (offene Auftraege einer Basis ohne Kommandozentrale) -- neu");
}

/// Ist das Gebaeude `u` stillgelegt, weil seine Basis aufgegeben ist (op2-ki#12)? Liegt es im Gebiet einer aufgegebenen Basis
/// und steht dort keine eigene Kommandozentrale, bleibt es aus (haengendeWecken schaltet es nicht wieder ein).
pub fn given_up_still(world: &mut dyn World, z: &State, u: Id) -> bool {
    let list = GIVEN_UP.with(|a| a.borrow()[(z.player & 7) as usize].clone());
    if list.is_empty() { return false; }
    let lo = world.Location(u);
    let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
    let g2 = AREA_RADIUS * AREA_RADIUS;
    let Some(&(ax, ay)) = list.iter().find(|&&(ax, ay)| wrap_dx(x - ax).pow(2) + (y - ay).pow(2) <= g2) else { return false; };
    !super::base_world::without_sight(|| world.PlayerBuildingEnum(z.player, mapCommandCenter)).into_iter().any(|c| {
        let cl = world.Location(c);
        world.IsLive(c) && world.GetCurAction(c) != moObjWait && (ed_x(world, z, cl) - ax).pow(2) + (ed_y(world, z, cl) - ay).pow(2) <= g2 })
}

/// Eine neue Kommandozentrale steht bei (x, y): aufgegebene Basen in ihrem Gebiet sind wieder belebt -- ihre Gebaeude gehoeren
/// der neuen Basis (Zuordnung nach der naechsten Mitte), die Rangliste schaltet sie nach Personal wieder ein (haengendeWecken)
fn given_up_free(world: &mut dyn World, z: &mut State, x: i32, y: i32) {
    let g2 = AREA_RADIUS * AREA_RADIUS;
    let mut free = 0;
    GIVEN_UP.with(|a| { let v = &mut a.borrow_mut()[(z.player & 7) as usize]; let n = v.len();
        v.retain(|&(ax, ay)| wrap_dx(x - ax).pow(2) + (y - ay).pow(2) > g2); free = n - v.len(); });
    if free > 0 { notify(world, z, "zweitbasis", mapCommandCenter, x, y, "Kommandozentrale steht wieder: Gebaeude der aufgegebenen Basis gehoeren ihr, werden nach Personal eingeschaltet"); }
}

/// Automatische Zweitbasis als Eintrag in `z.basen` gruenden (PAR zbInstanz, Basen als Instanzen): Art BASIS_ZWEIT, Mitte (mx, my),
/// Gruppe der Startbasis (geteilt); Kommandozentrale und Schmelze kommen in ihre eigenen Plaetze, ohne den Bebauungsplan der
/// Startbasis (frueher nahm platzWaehlen die Schmelze oft aus dem Plan daheim: mp4_05 Seed 1, Schmelze 45 Kacheln von der
/// Zweitbasis). false = kein Platz fuer die Kommandozentrale.
fn second_found(world: &mut dyn World, z: &mut State, s: &mut Sb, k: usize, mx: i32, my: i32, beacon: Id) -> bool {
    let nr = if s.nr > 0 { s.nr } else {
        match new_base(z, BASE_SECOND, mx, my, k as i32 + 1) { Some(n) => n, None => {
            notify(world, z, "zweitbasis", mapCommandCenter, mx, my, "Zweitbasis: keine Basis mehr frei"); return false; } }
    };
    let mut b = Base::null();
    b.kind = BASE_SECOND; b.bx = mx; b.by = my; b.second = k as i32 + 1; b.miner_path = 1; b.founding = 1;
    b.build = z.build; b.build_at = z.build_at;
    z.bases[nr] = b;
    s.nr = nr; s.towers = 0; s.factory = 0; s.structure = 0; s.itself = 0; s.strength_since = 0; s.aborts = 0; s.deliver = 0; s.deliver_typ = 0;
    s.group = 0; s.sf = 0; s.cv = [0; 2]; s.ew = 0; s.cv_wait = [0; 2]; s.ew_wait = 0;
    // die Plaetze waehlt sie schon mit ihrer Sicht; die Schmelze erst, wenn die Kommandozentrale steht (zweitBau): die Gruppe
    // baut nacheinander, und die wartende Schmelze brach der Wachhund ab (wie beim Aussenposten der Mission)
    // fern (op2-ki#40): die Kommandozentrale kommt per Konvoi, nicht ueber die geteilte Gruppe; der Platz wird am Ort gewaehlt
    if far_ab(z, mx, my) {
        if s.deliver_typ >= 0 { s.cv[1] = 0; s.cv_wait[1] = 0; }
        s.deliver = 1; s.deliver_since = world.Tick(); s.deliver_typ = mapCommandCenter; s.px = -1;
        notify(world, z, "zweitbasis", mapCommandCenter, mx, my, &format!("Zweitbasis: Kommandozentrale per Konvoi (fern, Mitte {},{})", mx, my));
        return true;
    }
    let before = *s;
    set(z.player, k, Sb { phase: 1, x: mx, y: my, beacon, ..*s });
    let ok = with_base(z, nr, |z| {
        let mut bw = super::base_world::BaseWorld::new(&mut *world, super::base_world::Sight::Base(nr, Mapping::from(z)));
        second_at(&mut bw, z, mapCommandCenter, mx, my, "Kommandozentrale")
    });
    set(z.player, k, before);
    if !ok { z.bases[nr].founding = 0; z.bases[nr].count_sites = 0; }
    ok
}

/// Bauliste der automatischen Zweitbasis (Basis-Art BASIS_ZWEIT, Bereich Bau auf Stufe Halten, PAR zbInstanz): laeuft in der
/// Basis-Schleife mit ihr im Zustand (z.bx = ihre Mitte, z.plaetze = ihre Plaetze, z.bau = die Gruppe der Startbasis) und sieht
/// ihre Gebaeude. Was fehlt, aus ihrer Lage: Schmelze, Wachtuerme (zbTuerme), Fahrzeugfabrik (zbFabrik), Strukturfabrik
/// (zbStruktur), Mine an ihrer Bake. Je 400 Ticks hoechstens ein Auftrag (wie zuvor in platzSchritt).
pub fn second_build(world: &mut dyn World, z: &mut State, l: &Situation) {
    let nr = base_num(z);
    let second_nr = z.bases[nr].second;
    if nr == 0 || second_nr <= 0 { return; }
    let k = (second_nr - 1) as usize;
    let mut s = zb(z.player, k);
    let t = world.Tick();
    if s.size != 0 || s.nr != nr || s.phase < 2 || t < s.build_next { return; }
    // Kommandozentrale verloren (op2-ki#12): die Bauliste ruht bis zum Neubau -- sonst stand ein neuer Turm in der geteilten
    // Gruppe vor der Kommandozentrale und hielt sie auf, bis der Wachhund beide abbrach
    if s.loss > 0 { return; }
    s.build_next = t + 400;
    let before = s.group;
    let s = second_group(world, z, l, s);
    // eigene Gruppe eben aufgeloest (Strukturfabrik verloren): z.bau zeigt noch auf die zerstoerte Gruppe -- erst im naechsten
    // Schritt bauen, dann mit der Gruppe der Startbasis (bauGruppe -> geteiltUebernehmen). Sonst landete der Neubau in der
    // zerstoerten Gruppe und hing, bis die Startbasis ihn abbrach (op2-ki#20, Eingriff zweitSF).
    if before != 0 && s.group == 0 { set(z.player, k, s); return; }
    let s2 = second_step(world, z, l, s);
    set(z.player, k, s2);
}

/// Eigene BuildingGroup der automatischen Zweitbasis (op2-ki#15 Teil 3, wie beim Aussenposten): sobald ihre eigene
/// Strukturfabrik und Fahrzeugfabrik fertig stehen und kein Auftrag offen ist, legt sie eine eigene Gruppe an (Warteplatz
/// unter ihrer Mitte) und nimmt die Strukturfabrik hinein; ihr ConVec und ihr Earthworker kommen neu aus ihrer Fabrik
/// (bestellt, die Startbasis nimmt sie nicht -- ConVecs aus einer Gruppe holen liess das Original abstuerzen). Faellt ihre
/// Strukturfabrik weg, loest sie die Gruppe auf, gibt ConVec und Earthworker frei (die Startbasis nimmt sie auf) und baut
/// wieder mit der Gruppe der Startbasis (geteilt).
fn second_group(world: &mut dyn World, z: &mut State, l: &Situation, mut s: Sb) -> Sb {
    let t = world.Tick();
    let sp = z.player;
    if s.group == 0 {
        if near_open(z, &s, 0) { return s; }
        let Some(sf) = near_done(world, z, &s, mapStructureFactory) else { return s; };
        // ihre Fahrzeugfabrik muss stehen, aber nicht frei sein: stillgelegt (keine Arbeiter, "keine neuen Fahrzeuge noetig")
        // bekam sie frueher nie eine eigene Gruppe (op2-ki#9, gross_4 Seed 1); ConVec und Earthworker kommen dann per Wunsch
        if !super::build::ready(world, sf) || near_done(world, z, &s, mapVehicleFactory).is_none() { return s; }
        let g = world.CreateBuildingGroup(sp);
        let (mut rx, mut ry) = (s.x, s.y + 6);
        freer_waiting_site(world, z, &mut rx, &mut ry, 2, false);
        let (a, b) = (engine(world, z, rx - 3, ry - 1), engine(world, z, rx + 3, ry + 2));
        world.SetRect(g, Rect::new(a, b));
        world.SetTargCount(g, mapEarthworker, mapNone, 1);
        world.TakeUnit(g, sf);
        z.build = g; z.build_at = 1;
        let with = brought(world, &s);
        s.group = g; s.sf = sf; s.cv = [with, 0]; s.ew = 0; s.cv_wait = [0; 2]; s.ew_wait = 0;
        if with != 0 { world.TakeUnit(g, with); }
        notify(world, z, "zweitbasis", mapStructureFactory, s.x, s.y, &format!("Zweitbasis: eigene BuildingGroup mit Strukturfabrik {} (Warteplatz {},{})", sf, rx, ry));
        return s;
    }
    if s.sf == 0 || !world.IsLive(s.sf) || world.GetType(s.sf) != mapStructureFactory {
        // Strukturfabrik verloren: zurueck in die geteilte Gruppe; offene Plaetze frei (die Gruppe ist weg)
        if z.build_at != 0 { let g = z.build; world.Destroy(g); }
        z.build_at = 0;
        for i in 0..z.count_sites.max(0) as usize { if z.sites[i].state == P_TRIP || z.sites[i].state == P_BUILDS { z.sites[i].state = P_FREE; } }
        s.group = 0; s.sf = 0; s.cv = [0; 2]; s.ew = 0; s.cv_wait = [0; 2]; s.ew_wait = 0; s.itself = 0;
        notify(world, z, "zweitbasis", mapStructureFactory, s.x, s.y, "Zweitbasis: Strukturfabrik verloren -- eigene BuildingGroup aufgeloest, baut wieder mit der Gruppe der Startbasis");
        return s;
    }
    s.group = z.build;   // nach einem Abbruch legt bauGruppe eine neue an
    // ConVec und Earthworker: der eigene, sonst der bestellte (neu seit dem Auftrag), sonst in ihrer Fabrik bestellen
    for (j, typ) in [(0usize, mapConVec), (2usize, mapEarthworker)] {
        let (u, wait, since) = if j == 0 { (s.cv[0], s.cv_wait[0], s.kit_since[0]) } else { (s.ew, s.ew_wait, s.ew_since) };
        if u != 0 && world.IsLive(u) && world.GetType(u) == typ { continue; }
        let new = if wait > 0 { world.PlayerVehicleEnum(sp).into_iter().find(|&v| world.GetType(v) == typ && inventory_new(sp, s.k, j, v)) } else { None };
        if let Some(v) = new {
            if j == 0 { s.cv[0] = v; s.cv_wait[0] = 0; } else { s.ew = v; s.ew_wait = 0; }
            if !in_group(world, z.build, v) { world.TakeUnit(z.build, v); }
            notify(world, z, "zweitbasis", typ, s.x, s.y, &format!("{} {} gehoert der Zweitbasis", if j == 0 { "ConVec" } else { "Earthworker" }, v));
            continue;
        }
        if j == 0 { s.cv[0] = 0; } else { s.ew = 0; }
        if (wait == 0 || t - since > 8000) && vehicle_ore(world, z, l, &s, typ) {
            let w = highest_unit(world).max(1);
            inventory_remember(world, sp, s.k, j);
            let spot = match second_factory(world, z, &s, typ) {
                Some(v) => { world.DoProduce(v, typ, mapNone); "der naechsten Fabrik" }
                // die naechste Fabrik ist belegt oder keine laeuft: Wunsch an die Fahrzeugwahl (baut nach dem laufenden Auftrag
                // oder weckt eine Fabrik, erfuellt mit dem Auftrag)
                None => { super::registration::vehicle_request(world, z, typ, s.x, s.y); "Wunsch an die Fahrzeugwahl" }
            };
            if j == 0 { s.cv_wait[0] = w; s.kit_since[0] = t; } else { s.ew_wait = w; s.ew_since = t; }
            notify(world, z, "zweitbasis", typ, s.x, s.y, &format!("{} fuer die eigene Gruppe der Zweitbasis in Auftrag ({})", if j == 0 { "ConVec" } else { "Earthworker" }, spot));
            return s;
        }
        // Wunsch offen halten, bis das Fahrzeug da ist (er gilt WUNSCH_GILT Ticks und erlischt mit dem Auftrag)
        if wait > 0 && t - since < 3000 && second_factory(world, z, &s, typ).is_none() && super::registration::vehicle_wish(world, z).is_none() {
            super::registration::vehicle_request(world, z, typ, s.x, s.y);
        }
    }
    s
}

/// Erz-Rangliste ueber alle Basen (op2-ki#9 Stufe 3, Plan 01.12.): reicht das Erz fuer den Bau `typ` (Erz `erz`, 0 = Kosten
/// des Typs) der Zweitbasis nach allen Anspruechen der Basen mit mindestens ihrem Rang? Rang = Rang des Gebaeudes (wie die
/// Startbasis, planung::rang) x Gewicht aus dem Basiswert (op2-ki#8): Anteil der Basis am Wert aller Basen x Zahl der Basen,
/// begrenzt auf 0,8..1,2 -- eine wertvolle Basis geht bei gleichem Gebaeude vor, kein fester Vorrang der Startbasis. Ein
/// Missionsbefehl (befohlene Basis) geht vor (Rang 100). Reicht es nicht, meldet sie den Bau als Anspruch an
/// (anmeldung::erzWuenschen): die Startbasis haelt dann ihr Erz fuer unwichtigere Bauten zurueck.
fn second_ore(world: &mut dyn World, z: &State, l: &Situation, s: &Sb, typ: i32, ore: i32) -> bool {
    let r = super::planning::rank(world, z, l, typ);
    ore_after_rank(world, z, l, s, typ, ore, r)
}

/// Fahrzeugbestellung der Basis ueber die Erz-Rangliste (op2-ki#25): wie zweitErz, Rang = Rang des Gebaeudes, dem das
/// Fahrzeug dient (planung::fahrzeugRang); bisher reichte das Lager (`bezahlbar`). Fehlt Seltenerz, meldet es den Bedarf.
fn vehicle_ore(world: &mut dyn World, z: &State, l: &Situation, s: &Sb, typ: i32) -> bool {
    let rare_cost = world.GetRareOreCost(typ, z.player);
    if rare_cost > 0 && l.rare < rare_cost { rare_missing(z.player, world.Tick(), rare_cost); return false; }
    match super::planning::vehicle_rank(world, z, l, typ) {
        Some(r) => ore_after_rank(world, z, l, s, typ, 0, r),
        None => affordable(world, z.player, l, typ),
    }
}

/// Die Rechnung von zweitErz mit dem Rang `rangRoh` (vor dem Gewicht der Basis)
fn ore_after_rank(world: &mut dyn World, z: &State, l: &Situation, s: &Sb, typ: i32, ore: i32, rank_raw: i32) -> bool {
    let sp = z.player;
    let ore = if ore > 0 { ore } else { world.GetOreCost(typ, sp) };
    let rare_cost = world.GetRareOreCost(typ, sp);
    let n = count_bases(z);
    let weight = if n > 1 && s.nr < n { (super::purposes::base_share(z, s.nr) * n as f64).clamp(0.8, 1.2) } else { 1.0 };
    let rank = if s.job > 0 { 100 } else { (rank_raw as f64 * weight).round() as i32 };
    let without = super::registration::ore_wish_typ(s.nr);
    let free = l.ore - claimed(world, l, M_ORE as i32, rank, without);
    let free_sel = l.rare - claimed(world, l, M_RARE as i32, rank, without);
    if ore <= free && (rare_cost <= 0 || rare_cost <= free_sel) { super::registration::ore_wish_done(z, s.nr, typ); return true; }
    super::registration::ore_request(world, z, s.nr, typ, rank, ore, rare_cost);
    // Meldung nur, wenn das Erz ohne die Rangliste reichte, und hoechstens alle 4000 Ticks je Basis
    if l.ore >= ore && super::registration::ore_wish_notify(world, z, s.nr) {
        notify(world, z, "warte", typ, s.x, s.y, &format!("Zweitbasis: Erz {} frei nach Anspruechen ab Rang {} (Gewicht {:.2}), Bau braucht {} -- angemeldet", free, rank, weight, ore));
    }
    false
}

/// Wachtuerme der Zweitbasis: stehende im Umkreis und aufgezeichnete
fn second_towers(world: &mut dyn World, z: &State, s: &Sb) -> i32 {
    world.PlayerBuildingEnum(z.player, mapGuardPost).into_iter().filter(|&u| { let lo = world.Location(u);
        (ed_x(world, z, lo) - s.x).pow(2) + (ed_y(world, z, lo) - s.y).pow(2) <= BASE_RADIUS * BASE_RADIUS }).count() as i32
        + (0..z.count_sites.max(0) as usize).filter(|&i| z.sites[i].typ as i32 == mapGuardPost && (z.sites[i].state == P_TRIP || z.sites[i].state == P_BUILDS)).count() as i32
}

/// Fehlt der Zweitbasis ein Turm? Eigenes Turmsoll je Basis (op2-ki#11 Stufe 2, planung::basisTurmSoll: Anteil am Armee-Soll
/// nach Wert und Bedrohung der Basis gegen die Startbasis, Hoechstzahl wie daheim; beliefert, also ohne eigene Gruppe,
/// hoechstens 2). Mindestens ein Turm. Gezaehlt: Kampfwert der fertigen Tuerme im Umkreis + offene Plaetze mit WERT_WT.
/// PAR zbTuerme < 0: alter Weg (feste Zahl |zbTuerme|).
fn second_tower_missing(world: &mut dyn World, z: &State, l: &Situation, s: &Sb, towers: i32) -> bool {
    let p = par(z.player);
    if p.sb_towers < 0.0 { return (towers as f64) < -p.sb_towers; }
    let (target_count, highest) = super::planning::base_tower_target_count(world, z, l, s.nr, s.group == 0);
    if towers >= highest { return false; }
    if towers < 1 { return true; }
    let mut value = 0.0;
    for u in world.PlayerBuildingEnum(z.player, mapGuardPost) {
        let lo = world.Location(u);
        if !world.IsLive(u) || world.GetCurAction(u) == moObjWait || (ed_x(world, z, lo) - s.x).pow(2) + (ed_y(world, z, lo) - s.y).pow(2) > BASE_RADIUS * BASE_RADIUS { continue; }
        value += combat_value(world, u) as f64;
    }
    value += (0..z.count_sites.max(0) as usize).filter(|&i| z.sites[i].typ as i32 == mapGuardPost && (z.sites[i].state == P_TRIP || z.sites[i].state == P_BUILDS)).count() as f64 * VALUE_WT as f64;
    value < target_count
}

fn second_step(world: &mut dyn World, z: &mut State, l: &Situation, s: Sb) -> Sb {
    // ohne Schmelze (keine steht und keine ist aufgezeichnet) noch keine Mine und keine Lastwagen
    let without_smelter = ![mapCommonOreSmelter, mapRareOreSmelter].iter().any(|&st| near_present(world, z, &s, st) || near_open(z, &s, st));
    // ein Bau nach dem anderen (die geteilte Gruppe baut nacheinander; aufgezeichnete Plaetze warteten sonst hinter den
    // anderen, bis der Wachhund sie abbrach und die Gruppe der Startbasis neu anlegte)
    let mut s = s;
    // ferne Zweitbasis (op2-ki#40): ihre Gebaeude kommen per Konvoi und brauchen die Gruppe nicht -- dafuer nicht auf sie
    // warten; Tuerme gehen weiter durch die Gruppe und warten wie bisher (basisWahl mit gruppeFrei = false)
    let far = deliver_far(z, &s);
    if !near_open(z, &s, 0) {
        let at_turn = group_at_turn(world, z, &mut s);
        if at_turn || (far && s.deliver == 0) {
            match base_choice(world, z, l, s, false, at_turn) {
                (s2, Choice::Built) => { let mut s2 = s2; if at_turn { s2.group_wait = 0; } return s2; }
                (s2, _) => s = s2,
            }
        }
    }
    if without_smelter { return s; }
    second_vehicles(world, z, l, s)
}

/// Darf die Zweitbasis jetzt in der geteilten Gruppe aufzeichnen (op2-ki#31)? Die Gruppe baut der Reihe nach; zeichnete jede
/// Basis auf, sobald sie selbst nichts offen hatte, stand die Startbasis (sie wartet, bis die ganze Gruppe leer ist) mit ihren
/// eigenen Bauten dauernd hinten an -- gross_4 Seed 10: Seltenerz-Schmelze daheim 150 000 Ticks "Dringlichkeit 100, nichts
/// gebaut", Seltenerz 0. Jetzt: erst wenn keine andere Basis (auch die Startbasis) in der Gruppe etwas offen hat; die Startbasis
/// prueft jeden Takt, die Zweitbasis alle 400 Ticks, so kommt die Startbasis meist zuerst. Wartet die Zweitbasis schon
/// GRUPPE_WARTE Ticks, zeichnet sie trotzdem auf (sonst baute sie hinter einer Startbasis mit langer Bauliste nie).
/// Die Startbasis hat dieselbe Grenze hinter den Auftraegen der Zweitbasen (bau::bauGruppe, op2-ki#37).
/// Mit eigener Gruppe: immer.
fn group_at_turn(world: &mut dyn World, z: &State, s: &mut Sb) -> bool {
    if s.group != 0 || !shared(z) || shared_other_open(z) == 0 { s.group_wait = 0; return true; }
    let t = world.Tick();
    if s.group_wait == 0 { s.group_wait = t; }
    t - s.group_wait >= GROUP_WAIT
}
/// Hoechstens so lange wartet eine Zweitbasis in der geteilten Gruppe auf eine leere Gruppe (op2-ki#31): etwa ein Bau der
/// Startbasis mit Fahrt (Wachhund-Geduld 8000); ebenso die Startbasis hinter den Zweitbasen (op2-ki#37)
pub const GROUP_WAIT: i32 = 8000;

/// Ergebnis der Bauwahl je Basis
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Choice { Nothing, Built, Waits }

/// Bauwahl je Basis aus ihrer Lage (op2-ki#21, basiswahl.rs) fuer die automatische Zweitbasis und den Aussenposten der
/// Mission -- statt der Baulisten je Art. Sie sammelt ihre Bedarfe als Kandidaten mit Nutzen und zeichnet den wichtigsten auf,
/// den das Erz nach der Rangliste ueber alle Basen erlaubt (zweitErz); reicht es nicht, wartet sie darauf (angemeldet).
/// Je Basis (beide Modi): Schmelze an ihrer Bake, Kraftwerk (nur selbststaendig), Struktur- und Fahrzeugfabrik (Bauweise,
/// op2-ki#9), Wachtuerme zum Feind hin und an den Zugaengen, Garage, Spinnenfabrik (PAR spinnen); im Modus B dazu ihr Leben
/// (Wohnraum, Nahrung, Moral fuer ihre Leute); im Modus A spielerweite Bauten nur als Auftrag der Startbasis (`auftragTyp`).
/// `eigeneFahrzeuge`: die Basis baut Robo-Miner, Lastwagen und Wache in ihrer eigenen Fabrik (Aussenposten).
fn base_choice(world: &mut dyn World, z: &mut State, l: &Situation, mut s: Sb, own_vehicles: bool, group_free: bool) -> (Sb, Choice) {
    use super::base_choice::{Candidate, Was, sort};
    let p = par(z.player);
    let sp = z.player;
    let t = world.Tick();
    let cost = |world: &mut dyn World, typ: i32| world.GetOreCost(typ, sp) as f64;
    let who = if s.size == 4 { "Zweite Basis der Mission" } else { "Zweitbasis" };
    let mut k: Vec<Candidate> = Vec::new();
    // Schmelze an ihrer Bake (Seltenerz-Bake: Seltenerz-Schmelze, sobald erforscht); ohne lebende Bake keine
    let beacon = s.beacons[..s.nb.min(6)].iter().copied().find(|&b| world.IsLive(b)).or(Some(s.beacon).filter(|&b| b != 0 && world.IsLive(b)));
    if let Some(b) = beacon {
        let st = if world.GetOreType(b) == 1 { mapRareOreSmelter } else { mapCommonOreSmelter };
        if !near_present(world, z, &s, st) && !near_open(z, &s, st) {
            if kit_possible(world, z, st) { k.push(Candidate::new(st, 92.0, cost(world, st), Was::At, if st == mapRareOreSmelter { "Seltenerz-Schmelze an ihrer Bake" } else { "Schmelze an ihrer Bake" })); }
            else if t - s.notified >= 6000 { s.notified = t; notify(world, z, "zweitbasis", st, s.x, s.y, &format!("{} wartet auf die Forschung fuer die Seltenerz-Schmelze", who)); }
        }
    }
    // Wachturm zum Feind hin nach dem Turmsoll je Basis (op2-ki#11, zweitTurmFehlt: Anteil am Armee-Soll nach Wert und
    // Bedrohung; beliefert hoechstens 2 -- Nutzerentscheid op2-ki#21); einer je Schritt, stehende und aufgezeichnete zaehlen
    let towers = second_towers(world, z, &s);
    if second_tower_missing(world, z, l, &s, towers) { k.push(Candidate::new(mapGuardPost, 88.0, cost(world, mapGuardPost) + 450.0, Was::Tower, "Wachturm zum Feind hin")); }
    // Wachturm am Zugang in ihrem Bereich (ihre Gruppe baut ihn: gruppeAm; mit PAR gebietAuto ihr ganzes Gebiet)
    if l.ore >= 700 && (s.group != 0 || (s.size == 4 && p.area_auto >= 0.5)) {
        let r = if p.area_auto >= 0.5 { AREA_RADIUS } else { BASE_RADIUS };
        if let Some((x, y)) = super::wall::access_tower_at(world, z, s.x, s.y, r) {
            if group_at(z, x, y) == z.build { k.push(Candidate::new(mapGuardPost, 87.0, cost(world, mapGuardPost) + 450.0, Was::Access(x, y), "Wachturm am Zugang in ihrem Bereich")); }
        }
    }
    // Garage: wenn die Ersparnis an den beschaedigten Kampffahrzeugen an ihr die Baukosten erreicht (wie die Startbasis)
    if !near_present(world, z, &s, mapGarage) && !near_open(z, &s, mapGarage) && kit_possible(world, z, mapGarage) {
        let mut saving = 0.0f64;
        for v in super::base_world::without_sight(|| world.PlayerVehicleEnum(sp)) {
            if !world.IsLive(v) || !fighters(world, v) || world.GetType(v) == mapScorpion { continue; }
            let lo = world.Location(v);
            if (ed_x(world, z, lo) - s.x).pow(2) + (ed_y(world, z, lo) - s.y).pow(2) > BASE_RADIUS * BASE_RADIUS { continue; }
            let (ct, wt) = (world.GetType(v), world.GetWeapon(v));
            let hp = world.GetHitPoints(ct, sp);
            if hp > 0 { saving += 0.5 * (world.GetOreCost(ct, sp) + world.GetOreCost(wt, sp)) as f64 * world.GetDamage(v) as f64 / hp as f64; }
        }
        if saving >= cost(world, mapGarage) { k.push(Candidate::new(mapGarage, 65.0, cost(world, mapGarage), Was::At, format!("Garage -- beschaedigte Fahrzeuge an ihr, Ersparnis {} Erz", saving as i32))); }
    }
    // Spinnenfabrik (Missionsmodus, Plymouth, PAR spinnen): sie baut ihre Spinne selbst (Reparatur je Basis)
    if p.spiders >= 0.5 && !world.IsEden(sp) && !near_present(world, z, &s, mapArachnidFactory) && !near_open(z, &s, mapArachnidFactory) && kit_possible(world, z, mapArachnidFactory) {
        k.push(Candidate::new(mapArachnidFactory, 55.0, cost(world, mapArachnidFactory), Was::At, "Spinnenfabrik"));
    }
    // Leben: Modus B je Basis fuer ihre Leute; Modus A nur ein Auftrag der Startbasis (spielerweiter Bau, hier der meiste Platz)
    if super::base_choice::mode_b(z) {
        let people = super::base_choice::people_the_base(world, z, l, s.x, s.y, BASE_RADIUS);
        let (sx, sy) = (s.x, s.y);
        let open: Vec<i32> = (0..z.count_sites.max(0) as usize).filter(|&i| z.sites[i].state == P_TRIP || z.sites[i].state == P_BUILDS).map(|i| z.sites[i].typ as i32).collect();
        let zz: &State = z;
        let mut number = |world: &mut dyn World, typ: i32| super::base_choice::number_at(world, zz, typ, sx, sy, BASE_RADIUS)
            + open.iter().filter(|&&o| o == typ || (super::base_choice::LIVING.contains(&typ) && super::base_choice::LIVING.contains(&o))).count() as i32;
        k.extend(super::base_choice::life_candidates(world, zz, l, people, &mut number));
    }
    let nr = s.nr.min(MAX_BASES - 1);
    if s.nr > 0 && z.bases[nr].job_typ != 0 {
        let at = z.bases[nr].job_typ;
        if t - z.bases[nr].job_since > super::base_choice::JOB_APPLIES { z.bases[nr].job_typ = 0; }
        else if !near_open(z, &s, at) { let r = super::planning::rank(world, z, l, at) as f64; k.push(Candidate::new(at, r, cost(world, at), Was::At, "Auftrag der Startbasis (spielerweit, hier der meiste Platz)")); }
    }
    // Fahrzeugfabrik (PAR zbFabrik)
    let vf_missing = p.sb_factory > 0.0 && !near_present(world, z, &s, mapVehicleFactory) && !near_open(z, &s, mapVehicleFactory);
    // Bauweise (op2-ki#9): Bauvolumen = was sie gerade braucht (in Rangfolge), ohne Kraftwerk und Strukturfabrik
    sort(&mut k);
    let mut vol: Vec<f64> = k.iter().map(|c| c.ore).collect();
    if vf_missing { vol.push(cost(world, mapVehicleFactory)); }
    let itself = build_style(world, z, &mut s, vol, who);
    if vf_missing { k.push(Candidate::new(mapVehicleFactory, if itself || own_vehicles { 91.0 } else { 70.0 }, cost(world, mapVehicleFactory), Was::At, "Fahrzeugfabrik")); }
    if itself && s.group == 0 && s.deliver == 0 && !near_present(world, z, &s, mapStructureFactory) && !near_open(z, &s, mapStructureFactory) {
        // Risiko auf dem Weg (op2-ki#25): brach der Wachhund schon Auftraege dieser Basis ab, kommt ihre Strukturfabrik per
        // Konvoi in Etappen (eigener ConVec, Bausatz daheim geladen, wie die Gruendung des Aussenpostens) statt ueber die
        // geteilte Gruppe, deren ConVecs den Weg nicht schafften -- vor allem anderen (Nutzen 96): jeder andere Bau ginge ueber
        // eben diesen Weg (cm03 Posten 60,200: die Fahrzeugfabrik mit Nutzen 91 kam zuerst und brach immer wieder ab)
        if s.aborts > 0 { k.push(Candidate::new(mapStructureFactory, 96.0, cost(world, mapStructureFactory), Was::Convoy, format!("Strukturfabrik (selbststaendig, per Konvoi: {} Abbrueche auf dem Weg)", s.aborts))); }
        else { k.push(Candidate::new(mapStructureFactory, 90.0, cost(world, mapStructureFactory), Was::At, "Strukturfabrik (selbststaendig)")); }
    }
    // Kraftwerk: nur selbststaendig mit eigener Gruppe (Strom ist spielerweit; beliefert traegt die Startbasis ihren Bedarf)
    if s.group != 0 {
        if let Some((demand, own)) = power_plant_missing(world, z, &s) {
            k.push(Candidate::new(mapTokamak, 95.0, cost(world, mapTokamak), Was::At, format!("Kraftwerk (selbststaendig, Bedarf {} > eigener Strom {})", demand, own)));
        }
    }
    sort(&mut k);
    let far = deliver_far(z, &s);
    for c in k {
        // ferne Zweitbasis (op2-ki#40): Gebaeude an ihrem Ort per Konvoi; einer nach dem anderen. Was durch die Gruppe geht
        // (Tuerme), nur wenn sie am Zug ist (gruppeAmZug)
        let per_convoy = far && c.what == Was::At;
        if per_convoy && s.deliver > 0 { return (s, Choice::Waits); }
        if !per_convoy && !group_free { continue; }
        if !kit_possible(world, z, c.typ) { continue; }
        let ore = if c.typ == mapGuardPost { 700 } else { 0 };
        if !second_ore(world, z, l, &s, c.typ, ore) {
            s.demand = if ore > 0 { ore } else { world.GetOreCost(c.typ, sp) }; s.demand_since = t;
            if t - s.notified >= 6000 { s.notified = t; notify(world, z, "zweitbasis", c.typ, s.x, s.y, &format!("{} wartet auf Erz fuer {}: {} von {}", who, c.text, l.ore, s.demand)); }
            return (s, Choice::Waits);
        }
        let ok = match c.what {
            Was::At if per_convoy => {
                // der Konvoi laeuft im Schritt der Startbasis (platzSchritt -> lieferSchritt); ihr ConVec 2 bleibt, wenn er lebt
                // nur einen eigenen Liefer-ConVec weiter nutzen (lieferTyp -1: nie in einer Gruppe -- Einheiten aus einer Gruppe holen
                // liess das Original abstuerzen)
                if s.deliver_typ >= 0 || (s.cv[1] != 0 && !(world.IsLive(s.cv[1]) && world.GetType(s.cv[1]) == mapConVec)) { s.cv[1] = 0; s.cv_wait[1] = 0; }
                s.deliver = 1; s.deliver_since = t; s.deliver_typ = c.typ; s.px = -1;
                notify(world, z, "zweitbasis", c.typ, s.x, s.y, &format!("{}: {} per Konvoi (fern, Nutzen {:.0}, ConVec {})", who, c.text, c.benefit, s.cv[1]));
                true
            }
            Was::At => base_at(world, z, c.typ, s.x, s.y, &format!("{} ({}, Nutzen {:.0})", c.text, who, c.benefit)),
            Was::Convoy => {
                // der Konvoi laeuft im Schritt der Startbasis (platzSchritt -> lieferSchritt): dort steht ihre Strukturfabrik
                s.deliver = 1; s.deliver_since = t; s.cv[1] = 0; s.cv_wait[1] = 0; s.deliver_typ = 0;
                notify(world, z, "zweitbasis", mapStructureFactory, s.x, s.y, &format!("{}: {} (Nutzen {:.0})", who, c.text, c.benefit));
                true
            }
            Was::Tower => tower_at(world, z, s.x, s.y),
            Was::Access(x, y) => {
                let i = site_entry(world, z, mapGuardPost, x, y);
                if i >= 0 {
                    let place = engine(world, z, x, y);
                    let weapon = own_weapon(world, z);
                    world.RecordBuilding(z.build, place, mapGuardPost, weapon);
                    { let q = &mut z.sites[i as usize]; q.state = P_TRIP; q.since = t; q.convec = 0; }
                    notify(world, z, "bau", mapGuardPost, x, y, &format!("{}: Wachturm am Zugang in ihrem Bereich", who));
                }
                i >= 0
            }
        };
        // kein Platz fuer das Gebaeude (aufzeichnenIm sperrt ihn): im naechsten Schritt wieder dieser Bedarf an einem anderen
        // Platz, nicht der naechstwichtigere (sonst kam der Turm vor die Schmelze, ml2_11 Seed 2); ein Turm ohne Platz: weiter
        if !ok { if c.what == Was::At { return (s, Choice::Waits); } continue; }
        match c.typ {
            mapVehicleFactory => s.factory = 1,
            mapStructureFactory => s.structure = 1,
            mapGuardPost => s.towers += 1,
            mapTokamak => { s.itself = 2; s.strength_since = t; }
            _ => {}
        }
        if s.nr > 0 && z.bases[nr].job_typ == c.typ { z.bases[nr].job_typ = 0; }
        return (s, Choice::Built);
    }
    (s, Choice::Nothing)
}

/// Fahrweg eines ConVecs je Kachel (Ticks; wie die Lastwagen-Rechnung von gruendung.rs: 300 + 60 je Kachel hin und zurueck)
pub const CV_TICKS_PER_TILE: f64 = 30.0;
/// Strom eines Kraftwerks (Tokamak), mit dem die selbststaendige Basis ihren Bedarf deckt
const POWER_PLANT_POWER: i32 = 1000;

/// Lieferkosten (Erzwert im Horizont) der belieferten Bauweise: jeder Bau kommt als Bausatz von daheim; er steht eine
/// Fahrt (`fahrt` Ticks) spaeter, und die ConVecs daheim bringen einen nach dem anderen (je Bausatz hin und zurueck, auf
/// `convecs` verteilt). Ein Bau ist im Horizont seine Kosten wert (wie Bauwahl): Verzug d kostet erz x d / horizont.
pub fn deliver_cost(ore: &[f64], trip: f64, convecs: f64, horizon: f64) -> f64 {
    let round = 2.0 * trip / convecs.max(1.0);
    ore.iter().enumerate().map(|(i, &e)| e * (trip + i as f64 * round) / horizon.max(1.0)).sum()
}

/// Risiko auf dem Weg (op2-ki#25), Erzwert im Horizont wie `lieferKosten`: jeder abgebrochene Auftrag der Basis (`abbrueche`,
/// Wachhund der geteilten Gruppe) kostete die Geduld des Wachhunds (8000 Ticks + 150 je Kachel Luftlinie `luft` ueber 15). Je
/// stehendem Gebaeude (`gebaut`, mindestens 1) so viele Abbrueche -> so viel Verzug je kuenftigem Bau, zusaetzlich zur Fahrt.
/// Ergebnis: (Mehrkosten gegenueber `lieferKosten` ohne Verzug, Verzug je Bau in Ticks). Ohne Abbruch (0, 0).
pub fn path_risk(ore: &[f64], aborts: i32, built: i32, air: f64, trip: f64, convecs: f64, horizon: f64) -> (f64, f64) {
    if aborts <= 0 || ore.is_empty() { return (0.0, 0.0); }
    let patience = 8000.0 + (air - 15.0).max(0.0) * 150.0;
    let delay = patience * aborts as f64 / built.max(1) as f64;
    (deliver_cost(ore, trip + delay, convecs, horizon) - deliver_cost(ore, trip, convecs, horizon), delay)
}

/// Bauweise der Basis (op2-ki#9, Plan 01.12.): selbststaendig (eigene Strukturfabrik, ConVec, Earthworker, Kraftwerk),
/// sobald Fahrzeit der ConVecs x anstehendes Bauvolumen `vol` (Lieferkosten) + Risiko der Bausaetze auf dem Weg die Kosten
/// der Selbststaendigkeit uebersteigt; sonst beliefert die Startbasis. Das Bauvolumen kommt aus ihrer Bauwahl (op2-ki#21).
/// PAR zbStruktur: 0 = nie, 1 = nach dieser Rechnung, 2 = immer. Steht ihre Strukturfabrik schon oder ist sie aufgezeichnet:
/// true. Einmal selbststaendig (`s.selbst` 2) bleibt sie es, bis ihre Strukturfabrik verloren geht (sonst kippte die Rechnung
/// nach der Fahrzeugfabrik zurueck, gross_3 Seed 1).
fn build_style(world: &mut dyn World, z: &mut State, s: &mut Sb, vol: Vec<f64>, who: &str) -> bool {
    let p = par(z.player);
    if p.sb_structure < 0.5 { s.itself = 1; return false; }
    if p.sb_structure >= 1.5 || s.itself == 2 || near_present(world, z, s, mapStructureFactory) || near_open(z, s, mapStructureFactory) { return true; }
    build_style_compute(world, z, s, vol, who)
}

/// Bauweise des Aussenpostens der Mission bei der Gruendung (Groesse 4, op2-ki#9 Stufe 4): dieselbe Rechnung wie danach in
/// seiner Bauwahl (basisWahl), mit dem Bauvolumen, das er gleich braucht: Schmelze, Fahrzeugfabrik, Tuerme, im Modus B
/// (PAR bedarfJeBasis) dazu Nahrung, Wohnen und Medizin fuer seine Leute. Selbststaendig bringt der Konvoi die
/// Strukturfabrik gleich mit.
fn post_pays_off(world: &mut dyn World, z: &mut State, l: &Situation, s: &mut Sb) -> bool {
    let p = par(z.player);
    let sp = z.player;
    if p.sb_structure < 0.5 { s.itself = 1; return false; }
    if p.sb_structure >= 1.5 || s.itself == 2 || near_present(world, z, s, mapStructureFactory) { s.itself = 2; return true; }
    let cost = |world: &mut dyn World, typ: i32| world.GetOreCost(typ, sp) as f64;
    let mut ore: Vec<f64> = Vec::new();
    if s.nb > 0 && ![mapCommonOreSmelter, mapRareOreSmelter].iter().any(|&t| near_present(world, z, s, t)) { ore.push(cost(world, mapCommonOreSmelter)); }
    let towers = super::base_choice::number_at(world, z, mapGuardPost, s.x, s.y, BASE_RADIUS);
    for _ in towers..(p.sb_towers as i32) { ore.push(cost(world, mapGuardPost) + 450.0); }
    if !near_present(world, z, s, mapVehicleFactory) { ore.push(cost(world, mapVehicleFactory)); }
    if super::base_choice::mode_b(z) {
        for typ in [mapAgridome, super::planning::living_typ(world, z, l), mapMedicalCenter] {
            if kit_possible(world, z, typ) && super::base_choice::number_at(world, z, typ, s.x, s.y, BASE_RADIUS) == 0 { ore.push(cost(world, typ)); }
        }
    }
    build_style_compute(world, z, s, ore, "Zweite Basis der Mission")
}

/// Die Rechnung der Bauweise (op2-ki#9), fuer die automatische Zweitbasis und den Aussenposten der Mission: `erz` ist ihr
/// anstehendes Bauvolumen in Bau-Reihenfolge; dazu der erwartete Wiederaufbau. Lieferkosten + Risiko > Kosten der
/// Selbststaendigkeit: true. Merkt die Entscheidung in `s.selbst` (1 beliefert, 2 selbststaendig) und meldet jeden Wechsel.
fn build_style_compute(world: &mut dyn World, z: &mut State, s: &mut Sb, mut ore: Vec<f64>, who: &str) -> bool {
    let p = par(z.player);
    let sp = z.player;
    let cost = |world: &mut dyn World, typ: i32| world.GetOreCost(typ, sp) as f64;
    let threat = if s.nr > 0 && s.nr < MAX_BASES { z.bases[s.nr].threat.clamp(0.0, 1.0) } else { 0.0 };
    let mut standing = 0.0; let mut demand = 0; let mut built = 0;
    for &typ in super::helpers::BUILDING.iter() {
        let n = world.PlayerBuildingEnum(sp, typ).into_iter().filter(|&u| { let lo = world.Location(u);
            (ed_x(world, z, lo) - s.x).pow(2) + (ed_y(world, z, lo) - s.y).pow(2) <= BASE_RADIUS * BASE_RADIUS }).count();
        if n > 0 { standing += n as f64 * cost(world, typ); demand += n as i32 * world.GetPowerRequired(typ, sp); built += n as i32; }
    }
    if threat > 0.0 { ore.push(threat * standing); }
    // Fahrt von daheim (Luftlinie x 1,3 fuer Umwege), ConVecs des Spielers
    // Mitte der Startbasis: in der Basis-Schleife liegen ihre Felder in z.basen[aktive Basis] (basisTauschen), sonst in z;
    // z.basen[0] wird nie gefuellt (bis op2-ki#9 Stufe 4 rechnete die Fahrt darum ab der Kartenecke 0,0)
    let a = base_num(z);
    let (hx, hy) = if a == 0 { (z.bx, z.by) } else { (z.bases[a].bx, z.bases[a].by) };
    let air = ((wrap_dx(s.x - hx).pow(2) + (s.y - hy).pow(2)) as f64).sqrt();
    let path = air * 1.3;
    let trip = path * CV_TICKS_PER_TILE;
    let convecs = super::base_world::without_sight(|| world.PlayerVehicleEnum(sp)).into_iter().filter(|&u| world.GetType(u) == mapConVec).count() as f64;
    let deliver = deliver_cost(&ore, trip, convecs, p.horizon);
    // Risiko auf dem Weg (op2-ki#25): abgebrochene Auftraege dieser Basis (der Bausatz kam ueber weite oder verwinkelte Wege
    // nicht an) -- jeder Bau wartet im Mittel so viele vergebliche Versuche, wie bisher je stehendem Gebaeude abgebrochen wurden,
    // je die Geduld des Wachhunds lang (bau::bauGruppe: 8000 + 150 je Kachel ueber 15)
    let (path_risk, delay) = path_risk(&ore, s.aborts, built, air, trip, convecs, p.horizon);
    let sum: f64 = ore.iter().sum();
    let risk = p.gp_risk.max(0.0) * threat * sum;
    // Kosten der Selbststaendigkeit: Strukturfabrik, ConVec, Earthworker, ein Kraftwerk fuer ihren Bedarf (mit Strukturfabrik)
    let power = demand + world.GetPowerRequired(mapStructureFactory, sp);
    let itself = cost(world, mapStructureFactory) + cost(world, mapConVec) + cost(world, mapEarthworker)
        + if power > 0 { cost(world, mapTokamak) } else { 0.0 }
        + p.gp_risk.max(0.0) * threat * cost(world, mapStructureFactory);
    let pays_off = deliver + risk + path_risk > itself;
    let new = if pays_off { 2 } else { 1 };
    if s.itself != new {
        s.itself = new;
        let path = if s.aborts > 0 { format!(" + Weg-Risiko {:.0} ({} Abbrueche bei {} Gebaeuden, Verzug {:.0} Ticks je Bau)", path_risk, s.aborts, built, delay) } else { String::new() };
        notify(world, z, "zweitbasis", mapStructureFactory, s.x, s.y, &format!("{}: {} -- Lieferkosten {:.0} (Bauvolumen {:.0} Erz in {} Bauten, Fahrt {:.0} Ticks, {} ConVecs) + Risiko {:.0}{} {} Selbststaendig {:.0}",
            who, if pays_off { "selbststaendig" } else { "beliefert" }, deliver, sum, ore.len(), trip, convecs, risk, path, if pays_off { ">" } else { "<=" }, itself));
    }
    pays_off
}

/// Kraftwerk der selbststaendigen Basis (eigene Gruppe, Plan op2-ki#9 Strom): deckt sie ihren Strombedarf nicht mit ihren
/// eigenen Kraftwerken, fehlt eins -- (Bedarf, eigener Strom). Belieferte Basen bauen keins (Strom ist spielerweit, die
/// Startbasis traegt ihren Bedarf); verliert sie die Strukturfabrik, bleibt ihr Kraftwerk.
fn power_plant_missing(world: &mut dyn World, z: &State, s: &Sb) -> Option<(i32, i32)> {
    let sp = z.player;
    if near_open(z, s, mapTokamak) || !kit_possible(world, z, mapTokamak) { return None; }
    // erst mit ihrem ConVec: ohne ihn brach der Wachhund das Kraftwerk jedes Mal nach 8000 Ticks ab (12 grosse Partien)
    if !s.cv.iter().any(|&u| u != 0 && world.IsLive(u)) { return None; }
    // nach einem Auftrag, der nicht zum Kraftwerk fuehrte (abgebrochen: Strukturfabrik ohne Personal, ConVec verloren), 20 000
    // Ticks warten statt alle 8000 neu (gross_2 Seed 2: 9 Abbrueche hintereinander)
    if s.strength_since != 0 && world.Tick() - s.strength_since < 20000 { return None; }
    let r2 = BASE_RADIUS * BASE_RADIUS;
    let mut demand = 0; let mut own = 0;
    for &typ in super::helpers::BUILDING.iter() {
        for u in world.PlayerBuildingEnum(sp, typ) {
            let lo = world.Location(u);
            if (ed_x(world, z, lo) - s.x).pow(2) + (ed_y(world, z, lo) - s.y).pow(2) > r2 { continue; }
            demand += world.GetPowerRequired(typ, sp);
            if matches!(typ, mapTokamak | mapMHDGenerator | mapSolarPowerArray | mapGeothermalPlant) { own += POWER_PLANT_POWER; }
        }
    }
    if demand <= own { None } else { Some((demand, own)) }
}

/// Mine und Lastwagen der Zweitbasis (Fahrzeuge des Spielers, keine Bauauftraege)
fn second_vehicles(world: &mut dyn World, z: &mut State, l: &Situation, mut s: Sb) -> Sb {
    let sp = z.player;
    let t = world.Tick();
    // Mine: ein freier Robo-Miner des Spielers an ihre Bake (sie hat keine eigenen Fahrzeuge), sonst einen bauen lassen
    let bl = world.Location(s.beacon);
    // der zuletzt geschickte Robo-Miner ist noch unterwegs (weite Wege: frueher schickte sie nach 3000 Ticks den naechsten,
    // gross_1 Seed 1 zwei an dieselbe Bake, op2-ki#9)
    let en_route = s.rm != 0 && world.IsLive(s.rm) && world.GetType(s.rm) == mapRoboMiner && t - s.miner_since < 20000
        && (world.IsBusy(s.rm) || world.GetCurAction(s.rm) != moDone);
    if s.beacon != 0 && world.IsLive(s.beacon) && !mine_on(world, bl) && t - s.miner_since > 3000 && !en_route {
        let typ = if world.GetOreType(s.beacon) == 1 { mapRareOreMine } else { mapCommonOreMine };
        let all = super::base_world::without_sight(|| world.PlayerVehicleEnum(sp));
        let free = |world: &mut dyn World, u: Id| world.GetType(u) == mapRoboMiner && !world.IsBusy(u) && world.GetCurAction(u) == moDone;
        // zuerst der fuer sie bestellte (neu seit dem Auftrag), sonst ein freier, den keine andere Basis bestellt hat
        let ordered = if s.rm_wait > 0 { all.iter().copied().find(|&u| free(world, u) && inventory_new(sp, s.k, 3, u)) } else { None };
        let za = Mapping::from(z);
        let miner = ordered.or_else(|| all.iter().copied().find(|&u| free(world, u) && za.own(u).is_none() && za.ordered(mapRoboMiner, u).is_none()));
        if let Some(m) = miner {
            let corner = super::ore::mines_corner(world, z, bl); world.DoBuild(m, typ, corner);
            s.miner_since = t; s.rm = m; s.rm_wait = 0;
            let (bx2, by2) = (ed_x(world, z, bl), ed_y(world, z, bl));
            notify(world, z, "zweitbasis", typ, bx2, by2, &format!("Robo-Miner {} baut die Mine der Zweitbasis", m));
        } else if vehicle_ore(world, z, l, &s, mapRoboMiner) {
            // nach dem Auftrag gehoert der naechste neue Robo-Miner ihr (Zuordnung::bestellt), hoechstens 20 000 Ticks lang
            if s.rm_wait == 0 || t - s.rm_wait > 20000 { inventory_remember(world, sp, s.k, 3); s.rm_wait = t; }
            match second_factory(world, z, &s, mapRoboMiner) {
                Some(v) => {
                    world.DoProduce(v, mapRoboMiner, mapNone);
                    s.miner_since = t;
                    notify(world, z, "zweitbasis", mapRoboMiner, s.x, s.y, "Robo-Miner fuer die Zweitbasis in Auftrag (naechste Fabrik)");
                }
                // Wunsch an die Startbasis; danach warten wie nach einem eigenen Auftrag (der Wunsch erlischt mit dem Auftrag)
                None => { super::registration::vehicle_request(world, z, mapRoboMiner, s.x, s.y); s.miner_since = t; }
            }
        }
    }
    // Lastwagen fuer ihre Routen: fehlt einer und ist keiner frei, einen bauen lassen (in ihrer Fabrik, sonst in einer der
    // Startbasis) -- die Startbasis zaehlt die Routen aller Basen nur grob (Engpass), Seltenerz-Routen gar nicht
    if l.ore >= world.GetOreCost(mapCargoTruck, sp) {
        let mut missing = 0;
        for i in 0..MAX_MINES { if z.mines_id[i] != 0 && z.smelter_id[i] != 0 { missing += (super::ore::truck_target_count(world, z, i as i32) - world.TotalUnitCount(z.mines_group[i])).max(0); } }
        for i in 0..2 { if z.rare_mine_id[i] != 0 && z.rare_smelter_id[i] != 0 { missing += (2 - world.TotalUnitCount(z.rare_group[i])).max(0); } }
        if missing > 0 {
            let free = super::ore::truck_candidates(world, z, sp).into_iter().any(|u| world.IsLive(u) && !world.IsBusy(u) && !super::ore::truck_assigned(world, z, u));
            // op2-ki#27: auch das Seltenerz (mit Tech 5317 kostet er 100) -- fehlt es, meldet bezahlbar den Bedarf
            if !free && vehicle_ore(world, z, l, &s, mapCargoTruck) {
                match second_factory(world, z, &s, mapCargoTruck) {
                    Some(v) if t - s.truck_since > 2000 => {
                        world.DoProduce(v, mapCargoTruck, mapNone); s.truck_since = t;
                        notify(world, z, "zweitbasis", mapCargoTruck, s.x, s.y, &format!("Lastwagen fuer die Routen der Zweitbasis in Auftrag ({} fehlen)", missing));
                    }
                    Some(_) => {}
                    None if t - s.truck_since > 2000 => { super::registration::vehicle_request(world, z, mapCargoTruck, s.x, s.y); s.truck_since = t; }
                    None => {}
                }
            }
        }
    }
    s
}

/// Fabrik mit der kuerzesten Lieferzeit zu ihr (gemeinsamer Pool, anmeldung::fabrikFuer, op2-ki#9 Stufe 2), wenn sie gerade
/// frei ist -- sonst baut die Startbasis auf Wunsch (anmeldung::fahrzeugWuenschen) in derselben Fabrik nach deren Auftrag.
/// Vorher nahm sie irgendeine freie Fabrik des Spielers, auch die am anderen Ende der Karte.
fn second_factory(world: &mut dyn World, z: &State, s: &Sb, typ: i32) -> Option<Id> {
    match super::registration::factory_for(world, z, typ, s.x, s.y) { Some((v, true)) => Some(v), _ => None }
}

/// Steht (oder entsteht) ein Gebaeude der Sorte im Umkreis der Basis?
fn near_present(world: &mut dyn World, z: &State, s: &Sb, typ: i32) -> bool {
    world.PlayerBuildingEnum(z.player, typ).into_iter().any(|u| { let lo = world.Location(u); (ed_x(world, z, lo) - s.x).pow(2) + (ed_y(world, z, lo) - s.y).pow(2) <= BASE_RADIUS * BASE_RADIUS })
}
/// Fertiges Gebaeude der Sorte im Umkreis (nicht im Bau): seine Nummer
fn near_done(world: &mut dyn World, z: &State, s: &Sb, typ: i32) -> Option<Id> {
    world.PlayerBuildingEnum(z.player, typ).into_iter().find(|&u| { let lo = world.Location(u);
        (ed_x(world, z, lo) - s.x).pow(2) + (ed_y(world, z, lo) - s.y).pow(2) <= BASE_RADIUS * BASE_RADIUS && world.GetCurAction(u) != moObjWait })
}
/// Aufgezeichneter, noch nicht stehender Platz der Sorte im Umkreis (typ 0: irgendeiner)
fn near_open(z: &State, s: &Sb, typ: i32) -> bool {
    (0..z.count_sites.max(0) as usize).any(|i| { let q = z.sites[i];
        (typ == 0 || q.typ as i32 == typ) && (q.state == P_TRIP || q.state == P_BUILDS) && wrap_dx(q.x0 as i32 - s.x).pow(2) + (q.y0 as i32 - s.y).pow(2) <= BASE_RADIUS * BASE_RADIUS })
}

/// Einheit aus der Gruppe der Hauptbasis in die der zweiten Basis holen
fn fetch(world: &mut dyn World, z: &State, s: &Sb, u: Id) {
    if z.build_at != 0 && in_group(world, z.build, u) { world.RemoveUnit(z.build, u); }
    let g = if s.nr > 0 { base_group(z, s.nr) } else { s.group };
    if g != 0 { world.TakeUnit(g, u); }
}

/// Earthworker der zweiten Basis: einen freien holen (die Hauptbasis behaelt einen), sonst daheim einen bauen lassen
fn earthworker_maintain(world: &mut dyn World, z: &mut State, l: &Situation, s: &mut Sb) {
    let t = world.Tick();
    if s.ew != 0 && world.IsLive(s.ew) && world.GetType(s.ew) == mapEarthworker { return; }
    s.ew = 0;
    // der eigens gebaute (Nummer hoeher als beim Auftrag, in keiner Gruppe der Hauptbasis)
    if s.ew_wait > 0 {
        let new = world.PlayerVehicleEnum(z.player).into_iter().find(|&u| world.GetType(u) == mapEarthworker && inventory_new(z.player, s.k, 2, u) && !belongs_base(z, u)
            && !(z.build_at != 0 && in_group(world, z.build, u)));
        if let Some(u) = new {
            s.ew = u; s.ew_wait = 0;
            if s.phase >= 5 { fetch(world, z, s, u); }
            notify(world, z, "zweitbasis", mapEarthworker, s.x, s.y, &format!("Earthworker {} gehoert der zweiten Basis", u));
            return;
        }
    }
    if (s.ew_wait == 0 || t - s.ew_since > 8000) && vehicle_ore(world, z, l, s, mapEarthworker) {
        // Fabrik mit der kuerzesten Lieferzeit zu ihr, wenn frei (op2-ki#9 Stufe 2; vorher die erste freie daheim)
        let vf = match super::registration::factory_for(world, z, mapEarthworker, s.x, s.y) { Some((v, true)) => Some(v), _ => None };
        if let Some(v) = vf {
            s.ew_wait = highest_unit(world).max(1); inventory_remember(world, z.player, s.k, 2);
            world.DoProduce(v, mapEarthworker, mapNone); s.ew_since = t;
            notify(world, z, "zweitbasis", mapEarthworker, s.x, s.y, "Earthworker fuer die zweite Basis in Auftrag");
        }
    }
}

/// Missionsmodus, unabhaengige zweite Basis (Groesse 4, Nutzer 2026-11-22): Kommandozentrale und Strukturfabrik kommen als
/// Bausaetze von daheim, dazu ein Earthworker. Danach baut die Basis mit eigener BuildingGroup (ihre Strukturfabrik, zwei
/// ConVecs, der Earthworker) selbst: Kraftwerk, Schmelze, Fahrzeugfabrik, Mine mit Lastwagen, Tuerme; Roehren und
/// Zugangsmauern in ihrem Umkreis gehen ueber gruppeAm an sie. Phasen: 0 warten, 1 Kommandozentrale unterwegs,
/// 2 Strukturfabrik unterwegs, 3 selbststaendig.
fn base_step(world: &mut dyn World, z: &mut State, l: &Situation, mut s: Sb) -> Sb {
    let t = world.Tick();
    let p = z.player;
    let wait = |world: &mut dyn World, z: &mut State, s: &mut Sb, txt: String| {
        if t - s.notified >= 6000 { s.notified = t; notify(world, z, "zweitbasis", mapCommandCenter, s.x, s.y, &txt); }
    };
    // Earthworker: beliefert baut der der Startbasis ihre Roehren (Plan op2-ki#9), selbststaendig hat sie einen eigenen
    if s.phase >= 1 && s.group != 0 { earthworker_maintain(world, z, l, &mut s); }
    match s.phase {
        0 => {
            if attack_running(world, z) { wait(world, z, &mut s, format!("Zweite Basis wartet: Angriff auf die Basis (Bedrohung {})", z.threat)); return s; }
            if !post_at_turn(p, s.k) { wait(world, z, &mut s, "Zweite Basis wartet: ein frueherer Befehl wird zuerst gegruendet (nacheinander, op2-ki#24)".into()); return s; }
            // Bauweise (op2-ki#9 Stufe 4): einmal bei der Gruendung entscheiden -- selbststaendig bringt der Konvoi die
            // Strukturfabrik gleich mit (Variante 2), beliefert nur die Kommandozentrale
            if s.itself == 0 { post_pays_off(world, z, l, &mut s); }
            let supplied = s.itself == 1;
            let cost = world.GetOreCost(mapCommandCenter, p) + if supplied { 0 } else { world.GetOreCost(mapStructureFactory, p) };
            if l.ore < cost { wait(world, z, &mut s, format!("Zweite Basis wartet auf Erz: {} von {}", l.ore, cost)); return s; }
            // op2-ki#26: die ConVecs fuer die Bausaetze kosten (mit Tech 5317) Seltenerz -- ohne es kaeme keiner
            let rare_cost = convec_rare(world, p, &s);
            if l.rare < rare_cost { rare_missing(p, t, rare_cost); wait(world, z, &mut s, format!("Zweite Basis wartet auf Seltenerz: die ConVecs fuer die Bausaetze kosten {}, vorhanden {}", rare_cost, l.rare)); return s; }
            if supplied {
                s.phase = 1; s.since = t;
                notify(world, z, "zweitbasis", mapCommandCenter, s.x, s.y, "Zweite Basis (beliefert): Bausatz der Kommandozentrale in Auftrag (Erz vorgemerkt); den Rest liefert die Startbasis");
                return s;
            }
            if s.group == 0 {
                // die eigene Gruppe gleich anlegen (Auftraege im Umkreis gehen ab jetzt an sie); ihre Einheiten kommen erst am
                // Ort hinein -- die Wegsuche des Spiels findet ueber so weite Strecken keinen Weg, der Konvoi faehrt in Etappen
                let g = world.CreateBuildingGroup(p);
                let (mut rx, mut ry) = (s.x, s.y + 6);
                freer_waiting_site(world, z, &mut rx, &mut ry, 2, false);
                let (a, b) = (engine(world, z, rx - 3, ry - 1), engine(world, z, rx + 3, ry + 2));
                world.SetRect(g, Rect::new(a, b));
                world.SetTargCount(g, mapEarthworker, mapNone, 1);
                s.group = g;
                if s.nr > 0 { z.bases[s.nr].build = g; z.bases[s.nr].build_at = 1; }
            }
            s.phase = 1; s.since = t;
            notify(world, z, "zweitbasis", mapCommandCenter, s.x, s.y, "Zweite Basis: Bausaetze fuer Kommandozentrale und Strukturfabrik in Auftrag (Erz vorgemerkt)");
        }
        1 => {
            // beide Bausaetze laden: Kommandozentrale in ConVec 1, Strukturfabrik in ConVec 2
            // nacheinander (eine Strukturfabrik, ein Dock): erst die Kommandozentrale, dann die Strukturfabrik; beim Laden kurz
            // takten, damit der fertige Bausatz gleich umgeladen wird
            s.next = t + 40;
            let a = kit_load(world, z, l, &mut s, 0, mapCommandCenter);
            let b = a && (s.itself == 1 || kit_load(world, z, l, &mut s, 1, mapStructureFactory));
            if a && b {
                s.phase = 2; s.since = t;
                notify(world, z, "zweitbasis", mapConVec, s.x, s.y, &format!("Zweite Basis: Konvoi faehrt los (ConVecs {} und {}, Earthworker {})", s.cv[0], s.cv[1], s.ew));
            }
        }
        2 => {
            let mut veh: Vec<Id> = vec![s.cv[0]];
            if s.cv[1] != 0 { veh.push(s.cv[1]); }
            if s.ew != 0 { veh.push(s.ew); }
            if convoy(world, z, s.k, 0, &veh, (s.x, s.y + 3)) {
                notify(world, z, "zweitbasis", mapConVec, s.x, s.y, &format!("Zweite Basis: Konvoi angekommen nach {} Ticks", t - s.since));
                s.phase = 3; s.since = t;
            }
        }
        3 | 4 => {
            // am Ort bauen: erst die Kommandozentrale, dann die Strukturfabrik (sie braucht den Anschluss)
            let (typ, c) = if s.phase == 3 { (mapCommandCenter, s.cv[0]) } else { (mapStructureFactory, s.cv[1]) };
            if let Some(u) = near_done(world, z, &s, typ) {
                notify(world, z, "zweitbasis", typ, s.x, s.y, &format!("Zweite Basis: {} steht", build_name(typ)));
                if typ == mapStructureFactory { s.sf = u; }
                s.phase += 1; s.since = t; s.px = -1;
                if s.phase == 4 && s.itself == 1 {
                    // beliefert: keine Strukturfabrik; ihr ConVec geht an die Startbasis zurueck (deren Gruppe nimmt ihn auf),
                    // ihre Bauliste laeuft ab jetzt mit der Gruppe der Startbasis (geteilt, wie die Zweitbasis)
                    s.phase = 5; s.cv = [0; 2]; s.cv_wait = [0; 2];
                    if s.nr > 0 { z.bases[s.nr].build = z.build; z.bases[s.nr].build_at = z.build_at; z.bases[s.nr].founding = 1; }
                    s.build_next = t;
                    notify(world, z, "zweitbasis", mapCommandCenter, s.x, s.y, "Zweite Basis beliefert: baut mit der Gruppe der Startbasis, bis sich eine eigene Strukturfabrik lohnt");
                    return s;
                }
                if s.phase == 5 {
                    // selbststaendig: Strukturfabrik, ConVecs und Earthworker in die eigene Gruppe; ab jetzt laufen ihre Bereiche
                    // (Bau mit ihrer Bauliste, Erzrouten, Reparatur, Roehren) in der Basis-Schleife
                    let units = [s.sf, s.cv[0], s.cv[1], s.ew];
                    for &u in units.iter() { if u != 0 && world.IsLive(u) { fetch(world, z, &s, u); } }
                    if s.nr > 0 { z.bases[s.nr].founding = 1; }
                    s.build_next = t;
                    notify(world, z, "zweitbasis", mapStructureFactory, s.x, s.y, &format!("Zweite Basis selbststaendig: eigene BuildingGroup mit Strukturfabrik {}, ConVecs {} und {}, Earthworker {}", s.sf, s.cv[0], s.cv[1], s.ew));
                }
                return s;
            }
            if near_present(world, z, &s, typ) { return s; }   // im Bau
            if c == 0 || !world.IsLive(c) || world.GetCargo(c) != typ {
                // Bausatz verloren (ConVec zerstoert): neu
                s.phase = 1; s.since = t;
                notify(world, z, "zweitbasis", typ, s.x, s.y, &format!("Zweite Basis: Bausatz {} verloren -- neu", build_name(typ)));
                return s;
            }
            if s.px < 0 || t - s.since > 3000 {
                let Some((qx, qy)) = at_place_build(world, z, &s, typ, c, false) else { wait(world, z, &mut s, format!("Zweite Basis: kein Platz fuer {}", build_name(typ))); return s; };
                s.px = qx; s.py = qy; s.since = t;
            }
        }
        // selbststaendig: ihre Bereiche laufen in der Basis-Schleife (postenBau als Bauliste)
        _ => {}
    }
    s
}

/// Bausatz `typ` auf ConVec `c` am Ort der Basis bauen (Gruendung des Aussenpostens, Konvoi der Strukturfabrik op2-ki#25):
/// Platz am Ort (ohne den Bebauungsplan der Hauptbasis) in den Bauplaetzen der Basis -- ein frueherer Platz `s.px/s.py` ohne
/// Erfolg wird gesperrt --, dann der Bau an der Ecke rechts unten. Ergebnis: der Platz (oben links) oder None (kein Platz).
fn at_place_build(world: &mut dyn World, z: &mut State, s: &Sb, typ: i32, c: Id, convoy_site: bool) -> Option<(i32, i32)> {
    let t = world.Tick();
    let (px, py) = (s.px, s.py);
    let (sx, sy) = (s.x, s.y);
    let site = with_base(z, s.nr, |z| {
        if px >= 0 { // erster Versuch ohne Erfolg: Platz freigeben, anderer Platz
            if let Some(q) = (0..z.count_sites.max(0) as usize).find(|&i| z.sites[i].x0 as i32 == px && z.sites[i].y0 as i32 == py && z.sites[i].typ as i32 == typ) { z.sites[q].state = P_LOCKED; }
        }
        let (bx, by) = (z.bx, z.by);
        super::planning::without_plan(true);
        z.bx = sx; z.by = sy;
        let i = site_choose(world, z, typ);
        z.bx = bx; z.by = by;
        super::planning::without_plan(false);
        if i < 0 { return None; }
        let iu = i as usize;
        // nur in ihrem Umkreis (op2-ki#27, cAuto26Selten: die Strukturfabrik von Posten 2 kam an einen Stutzen von
        // Posten 1, 41 Kacheln weiter -- der Bausatz war weg, die Basis bestellte ihn endlos neu)
        let (qx, qy) = (z.sites[iu].x0 as i32, z.sites[iu].y0 as i32);
        if wrap_dx(qx - sx).pow(2) + (qy - sy).pow(2) > BASE_RADIUS * BASE_RADIUS { z.sites[iu].state = P_LOCKED; return None; }
        z.sites[iu].state = P_TRIP; z.sites[iu].since = t;
        // per Konvoi (op2-ki#40): nicht in der geteilten Gruppe -- zaehlt dort nicht als offen (zustand/basis.rs PLATZ_KONVOI)
        if convoy_site { z.sites[iu].raster = SITE_CONVOY; }
        Some((z.sites[iu].x0 as i32, z.sites[iu].y0 as i32))
    });
    let (qx, qy) = site?;
    let g = footprint(world, typ);
    let corner = engine(world, z, qx + g.w, qy + g.h);
    world.DoBuild(c, typ, corner);
    notify(world, z, "bau", typ, qx, qy, &format!("Zweite Basis: ConVec {} baut {} (Platz {}x{} bei {},{})", c, build_name(typ), g.w, g.h, qx, qy));
    Some((qx, qy))
}

/// ConVec, der die Strukturfabrik per Konvoi gebracht hat (op2-ki#25): gehoert ab der eigenen Gruppe als ihr ConVec dazu
fn brought(world: &mut dyn World, s: &Sb) -> Id {
    let c = s.cv[1];
    if s.deliver == 0 && c != 0 && world.IsLive(c) && world.GetType(c) == mapConVec { c } else { 0 }
}

/// Wie lange (Ticks) der Konvoi der Strukturfabrik hoechstens braucht, bevor die Basis neu rechnet (op2-ki#25)
const DELIVER_PATIENCE: i32 = 60000;

/// Strukturfabrik der selbststaendigen Basis per Konvoi in Etappen (op2-ki#25): laeuft im Schritt der Startbasis (platzSchritt,
/// dort steht die Strukturfabrik, die den Bausatz baut). Wie die Gruendung des Aussenpostens: eigener ConVec (2) holt den
/// Bausatz daheim (kitLaden), faehrt in Etappen entlang der Route (konvoi), baut am Ort (amOrtBauen). Steht sie, uebernimmt
/// die Basis sie mit dem ConVec in ihre eigene Gruppe (zweitGruppe bzw. postenSchritt). Bausatz unterwegs verloren: neu laden;
/// nach LIEFER_GEDULD Ticks ohne Erfolg: aufgeben (zaehlt als Abbruch, die Basis rechnet die Bauweise neu).
fn deliver_step(world: &mut dyn World, z: &mut State, l: &Situation, s: &mut Sb) {
    if s.deliver_typ > 0 { deliver_far_step(world, z, l, s); return; }
    let t = world.Tick();
    if near_done(world, z, s, mapStructureFactory).is_some() {
        notify(world, z, "zweitbasis", mapStructureFactory, s.x, s.y, &format!("Strukturfabrik per Konvoi steht nach {} Ticks", t - s.deliver_since));
        s.deliver = 0; s.px = -1; return;
    }
    if t - s.deliver_since > DELIVER_PATIENCE {
        notify(world, z, "zweitbasis", mapStructureFactory, s.x, s.y, &format!("Strukturfabrik per Konvoi kam nach {} Ticks nicht an -- neu rechnen", t - s.deliver_since));
        s.deliver = 0; s.px = -1; s.cv[1] = 0; s.cv_wait[1] = 0; s.aborts += 1;
        // die Rechnung der Bauweise neu (sonst haftet "selbststaendig" bis die Strukturfabrik steht)
        if s.group == 0 { s.itself = 0; }
        return;
    }
    let c = s.cv[1];
    let carries = c != 0 && world.IsLive(c) && world.GetCargo(c) == mapStructureFactory;
    match s.deliver {
        1 => {
            if kit_load(world, z, l, s, 1, mapStructureFactory) {
                s.deliver = 2;
                notify(world, z, "zweitbasis", mapConVec, s.x, s.y, &format!("Strukturfabrik per Konvoi: ConVec {} faehrt los", s.cv[1]));
            }
        }
        2 => {
            if !carries { s.deliver = 1; notify(world, z, "zweitbasis", mapStructureFactory, s.x, s.y, "Strukturfabrik per Konvoi: Bausatz verloren -- neu"); return; }
            if convoy(world, z, s.k, 1, &[c], (s.x, s.y + 3)) {
                notify(world, z, "zweitbasis", mapConVec, s.x, s.y, &format!("Strukturfabrik per Konvoi: angekommen nach {} Ticks", t - s.deliver_since));
                s.deliver = 3; s.px = -1;
            }
        }
        _ => {
            if near_present(world, z, s, mapStructureFactory) { return; }   // im Bau
            if !carries { s.deliver = 1; s.px = -1; notify(world, z, "zweitbasis", mapStructureFactory, s.x, s.y, "Strukturfabrik per Konvoi: Bausatz verloren -- neu"); return; }
            if s.px < 0 || t - s.kit_since[1] > 3000 {
                match at_place_build(world, z, s, mapStructureFactory, c, false) {
                    Some((qx, qy)) => { s.px = qx; s.py = qy; s.kit_since[1] = t; }
                    None => { if t - s.notified >= 6000 { s.notified = t; notify(world, z, "zweitbasis", mapStructureFactory, s.x, s.y, "Strukturfabrik per Konvoi: kein Platz am Ort"); } }
                }
            }
        }
    }
}

/// Ab dieser Entfernung (Kacheln, Mitte der Zweitbasis zur Mitte der Startbasis) bringt ein Konvoi die Gebaeude einer
/// Zweitbasis mit geteilter Gruppe (op2-ki#40, lieferFern)
pub const DELIVER_AB: i32 = 50;

/// Ferne Zweitbasis mit geteilter Gruppe (op2-ki#40)? Ihre Gebaeude (Was::Bei: Schmelze, Fabriken, Garage, Auftraege) kommen
/// per Konvoi mit ihrem eigenen ConVec 2 (lieferFernSchritt) statt ueber die Gruppe der Startbasis: deren ConVec holte jeden
/// Bausatz daheim und fuhr hin, die Gruppe baut der Reihe nach und war je Auftrag 6000-23 000 Ticks belegt (op2-ki#37: gross_3
/// Seed 4 +haeufig, die Seltenerz-Schmelze daheim kam 62 000 Ticks spaeter; gross_4 Seed 2 wurde sie gar nicht aufgezeichnet).
/// Tuerme und die Kommandozentrale (Gruendung, Neubau) gehen weiter durch die Gruppe.
pub fn deliver_far(z: &State, s: &Sb) -> bool {
    if s.size != 0 || s.group != 0 || s.nr == 0 || s.phase < 2 || s.loss > 0 { return false; }
    far_ab(z, s.x, s.y)
}

/// Liegt (x, y) mindestens LIEFER_AB Kacheln von der Mitte der Startbasis (gleich welche Basis gerade im Zustand steht)?
fn far_ab(z: &State, x: i32, y: i32) -> bool {
    let a = base_num(z);
    let (sx, sy) = if a == 0 { (z.bx, z.by) } else { (z.bases[a].bx, z.bases[a].by) };
    wrap_dx(x - sx).pow(2) + (y - sy).pow(2) >= DELIVER_AB * DELIVER_AB
}

/// Ist die Lieferung von `s` beim Laden dran (op2-ki#40)? Erst wenn ihr ConVec nahe am Dock ist (LADEN_NAH), und keine andere
/// Lieferung mit Vorrang dort laedt: Kommandozentralen zuerst, dann die aeltere (gleich alt: der kleinere Platz). Vorher faehrt
/// er heim (ein ConVec, der noch von der fernen Basis heimfuhr, hielt sonst alle anderen auf).
fn load_at_turn(world: &mut dyn World, z: &State, s: &Sb) -> bool {
    let sp = z.player;
    let (bx, by) = (z.bx, z.by);
    let near = |world: &mut dyn World, c: Id| c != 0 && world.IsLive(c) && { let lo = world.Location(c);
        (ed_x(world, z, lo) - bx).pow(2) + (ed_y(world, z, lo) - by).pow(2) <= LOAD_NEAR * LOAD_NEAR };
    if !near(world, s.cv[1]) { return true; }
    let rank = |o: &Sb| (if o.deliver_typ == mapCommandCenter { 0 } else { 1 }, o.deliver_since, o.k);
    let other: Vec<Sb> = SB.with(|zz| zz.borrow()[(sp & 7) as usize].iter().copied().filter(|o| o.k != s.k && o.deliver == 1 && o.deliver_typ > 0 && rank(o) < rank(s)).collect());
    !other.iter().any(|o| near(world, o.cv[1]))
}
/// Ab dieser Entfernung (Kacheln) zur Mitte der Startbasis gilt ein Liefer-ConVec als am Dock (ladenAmZug)
const LOAD_NEAR: i32 = 16;

/// Platz `px,py` (Typ `typ`, per Konvoi) der Basis `nr` auf den Zustand `neu` setzen
fn convoy_site_set(z: &mut State, nr: usize, typ: i32, px: i32, py: i32, new: i16, t: i32) {
    with_base(z, nr, |z| {
        for i in 0..z.count_sites.max(0) as usize {
            let q = &mut z.sites[i];
            if q.x0 as i32 == px && q.y0 as i32 == py && q.typ as i32 == typ && q.raster == SITE_CONVOY && (q.state == P_TRIP || q.state == P_BUILDS) { q.state = new; q.since = t; }
        }
    });
}

/// Ein Gebaeude der fernen Zweitbasis per Konvoi (op2-ki#40, lieferFern), im Schritt der Startbasis wie die Strukturfabrik
/// (lieferSchritt): ihr ConVec 2 holt den Bausatz daheim (kitLaden), faehrt in Etappen hin (konvoi) und baut am Ort
/// (amOrtBauen, Platz mit Kennzeichen PLATZ_KONVOI: zaehlt in der geteilten Gruppe nicht als offen). Steht es (im Bau oder
/// fertig), ist die Lieferung fertig; der ConVec bleibt bei ihr (lieferTyp -1) fuer die naechste. Nach LIEFER_GEDULD Ticks
/// ohne Erfolg: aufgeben (zaehlt als Abbruch), der ConVec wird frei.
fn deliver_far_step(world: &mut dyn World, z: &mut State, l: &Situation, s: &mut Sb) {
    let t = world.Tick();
    let typ = s.deliver_typ;
    let name = super::helpers::name(world, typ);
    if s.deliver == 3 && s.px >= 0 {
        let q = Site { x0: s.px as i16, y0: s.py as i16, typ: typ as i16, ..Site::default() };
        if stands_present(world, z, &q) {
            convoy_site_set(z, s.nr, typ, s.px, s.py, P_STANDS, t);
            notify(world, z, "zweitbasis", typ, s.px, s.py, &format!("{} per Konvoi steht nach {} Ticks (ConVec {} bleibt bei der Zweitbasis)", name, t - s.deliver_since, s.cv[1]));
            s.deliver = 0; s.deliver_typ = -1; s.px = -1;
            // Kommandozentrale: die Frist der Phase 1 (30 000 Ticks) fuer den Bau beginnt jetzt
            if typ == mapCommandCenter { s.since = t; }
            return;
        }
    }
    if t - s.deliver_since > DELIVER_PATIENCE {
        notify(world, z, "zweitbasis", typ, s.x, s.y, &format!("{} per Konvoi kam nach {} Ticks nicht an -- neu rechnen", name, t - s.deliver_since));
        if s.px >= 0 { convoy_site_set(z, s.nr, typ, s.px, s.py, P_FREE, t); }
        s.deliver = 0; s.deliver_typ = 0; s.px = -1; s.cv[1] = 0; s.cv_wait[1] = 0; s.aborts += 1;
        return;
    }
    let c = s.cv[1];
    let carries = c != 0 && world.IsLive(c) && world.GetCargo(c) == typ;
    match s.deliver {
        1 => {
            // je Spieler laedt nur eine Lieferung zugleich (die aelteste): zwei Liefer-ConVecs am selben Dock nahmen sich die
            // Bausaetze weg und warteten dann beide bis LIEFER_GEDULD (gross_4 Seed 2)
            let at_turn = carries || load_at_turn(world, z, s);
            // nicht dran und schon nah am Dock: anhalten (ein laufender Andock-Befehl fuehrte ihn sonst vor den anderen)
            if !at_turn && c != 0 && world.IsLive(c) && world.GetCurAction(c) != moDone && t - s.kit_since[1] > 200 {
                let lo = world.Location(c); world.DoMove(c, lo); s.kit_since[1] = t;
            }
            if kit_load_until(world, z, l, s, 1, typ, at_turn) {
                s.deliver = 2;
                notify(world, z, "zweitbasis", mapConVec, s.x, s.y, &format!("{} per Konvoi: ConVec {} faehrt los", name, s.cv[1]));
            }
        }
        2 => {
            if !carries { s.deliver = 1; notify(world, z, "zweitbasis", typ, s.x, s.y, &format!("{} per Konvoi: Bausatz verloren -- neu", name)); return; }
            if convoy(world, z, s.k, 1, &[c], (s.x, s.y + 3)) {
                notify(world, z, "zweitbasis", mapConVec, s.x, s.y, &format!("{} per Konvoi: angekommen nach {} Ticks", name, t - s.deliver_since));
                s.deliver = 3; s.px = -1;
            }
        }
        _ => {
            if !carries {
                if s.px >= 0 { convoy_site_set(z, s.nr, typ, s.px, s.py, P_FREE, t); }
                s.deliver = 1; s.px = -1; notify(world, z, "zweitbasis", typ, s.x, s.y, &format!("{} per Konvoi: Bausatz verloren -- neu", name)); return;
            }
            if s.px < 0 || t - s.kit_since[1] > 3000 {
                match at_place_build(world, z, s, typ, c, true) {
                    Some((qx, qy)) => { s.px = qx; s.py = qy; s.kit_since[1] = t; }
                    None => { if t - s.notified >= 6000 { s.notified = t; notify(world, z, "zweitbasis", typ, s.x, s.y, &format!("{} per Konvoi: kein Platz am Ort", name)); } }
                }
            }
        }
    }
}

/// Bauliste des selbststaendigen Aussenpostens (Basis-Art BASIS_POSTEN, Bereich Bau auf Stufe Halten): laeuft in der
/// Basis-Schleife mit der Basis im Zustand (z.bx = ihre Mitte, z.bau = ihre Gruppe, z.plaetze = ihre Plaetze) und sieht nur
/// ihre Einheiten. Kraftwerk, Schmelze, Fahrzeugfabrik, Mine (Robo-Miner) und Lastwagen, Wache, Tuerme, dann ihr Leben.
/// Je 400 Ticks ein Schritt, hoechstens ein Auftrag, und erst wenn keiner offen ist (die Gruppe baut nacheinander).
pub fn post_build(world: &mut dyn World, z: &mut State, l: &Situation) {
    let nr = base_num(z);
    let second_nr = z.bases[nr].second;
    if nr == 0 || second_nr <= 0 { return; }
    let k = (second_nr - 1) as usize;
    let mut s = zb(z.player, k);
    let t = world.Tick();
    if s.size != 4 || s.phase < 5 || t < s.build_next { return; }
    s.build_next = t + 400;
    // die Gruppe der Basis (nach einem Abbruch legt bauGruppe eine neue an); beliefert (gruppe 0) baut sie mit der der Startbasis
    if s.group != 0 { s.group = z.build; }
    let s2 = post_step(world, z, l, s);
    set(z.player, k, s2);
}

fn post_step(world: &mut dyn World, z: &mut State, l: &Situation, mut s: Sb) -> Sb {
    let t = world.Tick();
    let p = z.player;
    let wait = |world: &mut dyn World, z: &mut State, s: &mut Sb, txt: String| {
        if t - s.notified >= 6000 { s.notified = t; notify(world, z, "zweitbasis", mapCommandCenter, s.x, s.y, &txt); }
    };
    // Einheiten nachfuehren
    if s.sf != 0 && !world.IsLive(s.sf) { s.sf = 0; }
    if s.sf == 0 { if let Some(sf) = near_done(world, z, &s, mapStructureFactory) { s.sf = sf; } }   // die Gruppe der Basis nimmt sie auf (bauGruppe)
    if s.vf != 0 && !world.IsLive(s.vf) { s.vf = 0; }
    if s.vf == 0 { if let Some(vf) = near_done(world, z, &s, mapVehicleFactory) { s.vf = vf; } }
    // die Hauptbasis hatte sie stillgelegt, bevor sie hierher gehoerte (Mission cm03: kein Robo-Miner, keine Mine)
    if s.vf != 0 && t % 2000 < 400 && world.GetCurAction(s.vf) == moDone && !world.IsBusy(s.vf) && !world.HasWorkers(s.vf) { world.DoUnIdle(s.vf); }
    for i in 0..2 { if s.cv[i] != 0 && !world.IsLive(s.cv[i]) { s.cv[i] = 0; } }
    // Bauweise (op2-ki#9 Stufe 4): Strukturfabrik verloren -- eigene Gruppe aufloesen, wieder beliefert (wie die Zweitbasis,
    // zweitGruppe); bisher stand die Basis dann ohne Strukturfabrik in ihrer leeren Gruppe
    if s.group != 0 && s.sf == 0 && !near_present(world, z, &s, mapStructureFactory) {
        if z.build_at != 0 { let g = z.build; world.Destroy(g); }
        z.build_at = 0;
        for i in 0..z.count_sites.max(0) as usize { if z.sites[i].state == P_TRIP || z.sites[i].state == P_BUILDS { z.sites[i].state = P_FREE; } }
        s.group = 0; s.itself = 1; s.cv = [0; 2]; s.ew = 0; s.cv_wait = [0; 2]; s.ew_wait = 0;
        notify(world, z, "zweitbasis", mapStructureFactory, s.x, s.y, "Zweite Basis: Strukturfabrik verloren -- eigene BuildingGroup aufgeloest, wieder beliefert von der Startbasis");
        return s;
    }
    // beliefert: steht ihre Strukturfabrik (von der Startbasis geliefert), wird sie selbststaendig -- eigene Gruppe mit ihr
    if s.group == 0 && !near_open(z, &s, 0) {
        if let Some(sf) = near_done(world, z, &s, mapStructureFactory).filter(|&sf| super::build::ready(world, sf)) {
            let g = world.CreateBuildingGroup(p);
            let (mut rx, mut ry) = (s.x, s.y + 6);
            freer_waiting_site(world, z, &mut rx, &mut ry, 2, false);
            let (a, b) = (engine(world, z, rx - 3, ry - 1), engine(world, z, rx + 3, ry + 2));
            world.SetRect(g, Rect::new(a, b));
            world.SetTargCount(g, mapEarthworker, mapNone, 1);
            world.TakeUnit(g, sf);
            z.build = g; z.build_at = 1;
            let with = brought(world, &s);
            s.group = g; s.sf = sf; s.itself = 2; s.cv = [with, 0]; s.ew = 0; s.cv_wait = [0; 2]; s.ew_wait = 0;
            if with != 0 { world.TakeUnit(g, with); }
            notify(world, z, "zweitbasis", mapStructureFactory, s.x, s.y, &format!("Zweite Basis selbststaendig: eigene BuildingGroup mit Strukturfabrik {} (Warteplatz {},{})", sf, rx, ry));
            return s;
        }
    }
    // selbststaendig ohne ConVec (der Konvoi brachte zwei; spaeter selbststaendig oder beide verloren): einen bestellen
    if s.group != 0 && post_con_vec(world, z, l, &mut s) { return s; }
    // Zustand alle 6000 Ticks in die Spur
    if t % 6000 < 400 {
        let b = s.beacons[..s.nb].first().copied().unwrap_or(0);
        let bl = world.Location(b); let (bx, by) = (ed_x(world, z, bl), ed_y(world, z, bl));
        let (m, tk) = (mine_on(world, bl), near_present(world, z, &s, mapTokamak));
        let ot = world.GetOreType(b);
        notify(world, z, "zweitbasis", mapNone, s.x, s.y, &format!("Zweite Basis Stand: Bake {} bei {},{} Sorte {} Mine {} | Tokamak {} | Fabrik {} Miner {} | offen {}", b, bx, by, ot, m, tk, s.vf, s.rm, near_open(z, &s, 0)));
    }
    // je Schritt hoechstens ein Auftrag, und erst wenn keiner offen ist (die Gruppe baut nacheinander)
    if near_open(z, &s, 0) { return s; }
    // Bauwahl je Basis aus ihrer Lage (op2-ki#21): Kraftwerk, Schmelze, Struktur-/Fahrzeugfabrik, Tuerme, Garage, Spinnenfabrik,
    // im Modus B ihr Leben -- statt der festen Bauliste; wartet sie auf Erz fuer den wichtigsten Bedarf, in diesem Schritt nichts sonst
    let (s2, w) = base_choice(world, z, l, s, par(p).sb_guard > 0.0, true);
    s = s2;
    if w != Choice::Nothing { return s; }
    let beacon = s.beacons[..s.nb].iter().copied().find(|&b| world.IsLive(b));
    // Mine: Robo-Miner aus der eigenen Fabrik an die Bake
    if let Some(b) = beacon {
        let bl = world.Location(b);
        let st = if world.GetOreType(b) == 1 { mapRareOreSmelter } else { mapCommonOreSmelter };
        let smelter_present = near_done(world, z, &s, st).is_some();
        if smelter_present && !mine_on(world, bl) {
            let typ = if world.GetOreType(b) == 1 { mapRareOreMine } else { mapCommonOreMine };
            if s.rm != 0 && (!world.IsLive(s.rm) || world.GetType(s.rm) != mapRoboMiner) { s.rm = 0; }
            if s.rm == 0 {
                // ein neuer Robo-Miner an der eigenen Fabrik
                s.rm = world.PlayerVehicleEnum(p).into_iter().find(|&u| world.GetType(u) == mapRoboMiner && !world.IsBusy(u) && world.GetCurAction(u) == moDone && !belongs_base(z, u) && {
                    let lo = world.Location(u); (ed_x(world, z, lo) - s.x).pow(2) + (ed_y(world, z, lo) - s.y).pow(2) <= BASE_RADIUS * BASE_RADIUS }).unwrap_or(0);
            }
            if s.rm != 0 {
                if t - s.miner_since > 3000 && !world.IsBusy(s.rm) {
                    let corner = super::ore::mines_corner(world, z, bl); world.DoBuild(s.rm, typ, corner); s.miner_since = t;
                    let (mx, my) = (ed_x(world, z, bl), ed_y(world, z, bl));
                    notify(world, z, "zweitbasis", typ, mx, my, &format!("Robo-Miner {} baut die Mine der zweiten Basis", s.rm));
                }
            } else if s.vf != 0 && !world.IsBusy(s.vf) && t - s.miner_since > 3000 && vehicle_ore(world, z, l, &s, mapRoboMiner) {
                world.DoProduce(s.vf, mapRoboMiner, mapNone); s.miner_since = t;
                notify(world, z, "zweitbasis", mapRoboMiner, s.x, s.y, "Robo-Miner in der Fabrik der zweiten Basis");
            }
            return s;
        }
        // Lastwagen: zwei aus der eigenen Fabrik, sobald die Mine steht
        let own = [mapCommonOreMine, mapRareOreMine].iter().any(|&mt| world.PlayerBuildingEnum(p, mt).into_iter().any(|m| { let ml = world.Location(m); ml.x == bl.x && ml.y == bl.y }));
        if mine_on(world, bl) && !own { wait(world, z, &mut s, "Zweite Basis: auf ihrer Bake steht eine fremde Mine".into()); }
        if own && s.vf != 0 && !world.IsBusy(s.vf) && t - s.truck_since > 2000 {
            let n = world.PlayerVehicleEnum(p).into_iter().filter(|&u| world.GetType(u) == mapCargoTruck && {
                let lo = world.Location(u); (ed_x(world, z, lo) - s.x).pow(2) + (ed_y(world, z, lo) - s.y).pow(2) <= BASE_RADIUS * BASE_RADIUS }).count();
            if n < 2 && vehicle_ore(world, z, l, &s, mapCargoTruck) {
                world.DoProduce(s.vf, mapCargoTruck, mapNone); s.truck_since = t;
                notify(world, z, "zweitbasis", mapCargoTruck, s.x, s.y, &format!("Lastwagen {} in der Fabrik der zweiten Basis", n + 1));
                return s;
            }
        }
    }
    // Wache (Nutzer 2026-11-22: "die 2. Basis hatte keinerlei Fahrzeuge zur Verteidigung"): eigene Kampffahrzeuge aus der
    // eigenen Fabrik, bestes Fahrgestell und Waffe wie die Hauptbasis (aufstieg), vier -- sechs unter Bedrohung
    if par(p).sb_guard > 0.0 && s.vf != 0 && world.IsLive(s.vf) && near_done(world, z, &s, mapVehicleFactory).is_some() {
        if s.guard == 0 {
            s.guard = world.CreateFightGroup(p);
            let r = 6;
            let (a, b) = (engine(world, z, s.x - r, s.y - r), engine(world, z, s.x + r, s.y + r));
            world.SetRect(s.guard, Rect::new(a, b));
            world.DoGuardRect(s.guard);
        }
        let mut inside: Vec<Id> = world.GroupEnumerator(s.guard).into_iter().filter(|&u| world.IsLive(u)).collect();
        inside.dedup();
        // neue Kampffahrzeuge an der Basis ohne Gruppe aufnehmen
        for u in world.PlayerVehicleEnum(p) {
            if inside.contains(&u) || !world.IsLive(u) || !fighters(world, u) || world.GetCurAction(u) != moDone { continue; }
            let lo = world.Location(u);
            if (ed_x(world, z, lo) - s.x).pow(2) + (ed_y(world, z, lo) - s.y).pow(2) > 144 { continue; }
            if [z.guard, z.gather, z.attack, z.attack2, z.intervene].iter().any(|&g| g != 0 && in_group_g(world, g, u)) { continue; }
            world.TakeUnit(s.guard, u); inside.push(u);
            let ut = world.GetType(u);
            notify(world, z, "zweitbasis", ut, s.x, s.y, &format!("Wache der zweiten Basis: Fahrzeug {} ({} von ihr)", u, inside.len()));
        }
        let target_count = (if z.threat >= 50 { par(p).sb_guard_pressure } else { par(p).sb_guard }).max(0.0) as usize;
        if inside.len() < target_count && !world.IsBusy(s.vf) && world.GetCurAction(s.vf) == moDone && t - s.guard_since > 1500 {
            let veh = { let f = chassis_choice(world, z, l.rare); if f == 0 { mapLynx } else { f } };
            let rare_cost = world.GetRareOreCost(veh, p);
            let w = weapon_choice(world, z, veh, l.rare - rare_cost);
            let k = world.GetOreCost(veh, p) + world.GetOreCost(w, p);
            if unit_researched(world, z, veh) && l.ore >= k {
                world.DoProduce(s.vf, veh, w); s.guard_since = t;
                let (veh_name, weapon_name) = (name(world, veh), name(world, w));
                notify(world, z, "zweitbasis", veh, s.x, s.y, &format!("Wache der zweiten Basis: {} mit {} in Auftrag ({} von {})", veh_name, weapon_name, inside.len() + 1, target_count));
                return s;
            } else if l.ore < k { s.demand = k; s.demand_since = t; }
        }
    }
    s
}

/// ConVec der selbststaendigen zweiten Basis: hat sie keinen (mehr), den bestellten (neu seit dem Auftrag) aufnehmen, sonst in
/// ihrer Fabrik bauen oder per Wunsch an die Fahrzeugwahl (Fabrik-Pool der Startbasis). true = in diesem Schritt gehandelt.
fn post_con_vec(world: &mut dyn World, z: &mut State, l: &Situation, s: &mut Sb) -> bool {
    let t = world.Tick();
    let sp = z.player;
    if s.cv.iter().any(|&u| u != 0 && world.IsLive(u) && world.GetType(u) == mapConVec) { return false; }
    if s.cv_wait[0] > 0 {
        if let Some(v) = world.PlayerVehicleEnum(sp).into_iter().find(|&v| world.GetType(v) == mapConVec && inventory_new(sp, s.k, 0, v)) {
            s.cv[0] = v; s.cv_wait[0] = 0;
            if !in_group(world, z.build, v) { world.TakeUnit(z.build, v); }
            notify(world, z, "zweitbasis", mapConVec, s.x, s.y, &format!("ConVec {} gehoert der zweiten Basis", v));
            return true;
        }
    }
    if (s.cv_wait[0] == 0 || t - s.kit_since[0] > 8000) && vehicle_ore(world, z, l, s, mapConVec) {
        s.cv_wait[0] = highest_unit(world).max(1); inventory_remember(world, sp, s.k, 0); s.kit_since[0] = t;
        let spot = if s.vf != 0 && world.IsLive(s.vf) && !world.IsBusy(s.vf) && world.GetCurAction(s.vf) == moDone && world.HasWorkers(s.vf) {
            world.DoProduce(s.vf, mapConVec, mapNone); "eigene Fabrik"
        } else { super::registration::vehicle_request(world, z, mapConVec, s.x, s.y); "Wunsch an die Fahrzeugwahl" };
        notify(world, z, "zweitbasis", mapConVec, s.x, s.y, &format!("ConVec fuer die zweite Basis in Auftrag ({})", spot));
        return true;
    }
    false
}

/// Steht der Aussenposten der Mission `zweit` (Platz + 1, Basis.zweit) als eigene Basis -- Groesse 4, selbststaendig (ab Phase
/// 5)? Dann bekommt er Wachen und Hilfe bei Angriff nach derselben Rechnung wie die Zweitbasen (op2-ki#11, planung::basisWachbar).
pub fn post_stands(sp: i32, second: i32) -> bool {
    second > 0 && (second as usize) <= MAX_SB && { let s = zb(sp, (second - 1) as usize); s.size == 4 && s.phase >= 5 }
}

/// Beliefert die Startbasis den Aussenposten der Mission `zweit` (Platz + 1, Basis.zweit) -- Groesse 4 ohne eigene Gruppe?
pub fn post_shared(sp: i32, second: i32) -> bool {
    second > 0 && (second as usize) <= MAX_SB && { let s = zb(sp, (second - 1) as usize); s.size == 4 && s.group == 0 }
}

/// Laeuft gerade ein Angriff auf die Basis (Feind in den letzten 6000 Ticks im Umkreis)? Die Bedrohung allein reicht nicht:
/// eine groessere Feindarmee irgendwo hebt sie dauerhaft auf 65 (cm03: der Posten wartete 100 000 Ticks).
fn attack_running(world: &mut dyn World, z: &State) -> bool { z.last_attack != 0 && world.Tick() - z.last_attack < 6000 }

/// Konvoi der zweiten Basis: Etappen (Kacheln) je Weg, naechster Punkt, seit wann
#[derive(Clone, Default)]
struct Convoy { points: Vec<(i32, i32)>, i: usize, since: i32, target: (i32, i32), last: Vec<(Id, i32, i32)> }
/// Seltenerz, das ein Befehl oder die Zweitbasis gerade braucht und nicht hat (op2-ki#27): (Tick der letzten Meldung, Menge)
/// je Spieler. Die Startbasis baut dann die Seltenerz-Versorgung (Schmelze, Mine) mit hohem Rang (planung::seltenErwartet, rang).
thread_local! { static RARE_ORDER: RefCell<[(i32, i32); 8]> = RefCell::new([(0, 0); 8]); }
/// so lange gilt eine Meldung (Ticks); jeder abgelehnte Auftrag erneuert sie
const RARE_ORDER_APPLIES: i32 = 20000;
fn rare_missing(sp: i32, t: i32, amount: i32) {
    let t = t.max(1);
    RARE_ORDER.with(|b| { let e = &mut b.borrow_mut()[(sp & 7) as usize]; let m = if e.0 == t { e.1.max(amount) } else { amount }; *e = (t, m); });
}
/// Seltenerz, das ein Missionsbefehl oder die Zweitbasis in den letzten SELTEN_BEFEHL_GILT Ticks brauchte und nicht hatte
/// (0 = keins). Nur fuer die Startbasis: sie hat die Fahrzeugfabrik, die die Auftraege baut; eine zweite Schmelze im Posten
/// braeuchte erst einen ConVec, der selbst Seltenerz kostet.
pub fn rare_for_order(world: &mut dyn World, z: &State) -> i32 {
    if base_num(z) != 0 { return 0; }
    let t = world.Tick();
    RARE_ORDER.with(|b| { let e = b.borrow()[(z.player & 7) as usize]; if e.0 > 0 && t - e.0 < RARE_ORDER_APPLIES { e.1 } else { 0 } })
}

thread_local! { static CONVOY: RefCell<[[[Option<Convoy>; 2]; MAX_SB]; 8]> = RefCell::new(Default::default()); }

/// Fahrzeuge in Etappen von 10 Kacheln zum Ziel (die Wegsuche des Spiels scheitert auf weite Strecken mit Felsen dazwischen;
/// cm03: der ConVec mit dem Bausatz stand 35 000 Ticks still). true = das erste ist angekommen.
fn convoy(world: &mut dyn World, z: &mut State, k: usize, w: usize, veh: &[Id], target: (i32, i32)) -> bool {
    let t = world.Tick();
    let sp = (z.player & 7) as usize;
    let living: Vec<Id> = veh.iter().copied().filter(|&u| u != 0 && world.IsLive(u)).collect();
    let Some(&first) = living.first() else { return false; };
    let lo = world.Location(first);
    let pos = (ed_x(world, z, lo), ed_y(world, z, lo));
    if wrap_dx(pos.0 - target.0).pow(2) + (pos.1 - target.1).pow(2) <= 9 { CONVOY.with(|m| m.borrow_mut()[sp][k][w] = None); return true; }
    let old = CONVOY.with(|m| m.borrow()[sp][k][w].clone());
    let mut m = match old {
        Some(m) if m.target == target => m,
        _ => {
            let rs = super::routes::routes(world, z, pos, target);
            let mut points: Vec<(i32, i32)> = Vec::new();
            if let Some(r) = rs.first() { let mut j = 10; while j + 5 < r.path.len() { points.push(r.path[j]); j += 10; } }
            points.push(target);
            notify(world, z, "zweitbasis", mapConVec, target.0, target.1, &format!("Konvoi zur zweiten Basis: {} Etappen von {},{}", points.len(), pos.0, pos.1));
            let m = Convoy { points, i: 0, since: t - 10000, target, last: Vec::new() };
            m
        }
    };
    let p = m.points[m.i.min(m.points.len() - 1)];
    let near = |world: &mut dyn World, z: &State, u: Id, q: (i32, i32), r: i32| { let lo = world.Location(u); (ed_x(world, z, lo) - q.0).pow(2) + (ed_y(world, z, lo) - q.1).pow(2) <= r * r };
    // weiter, wenn alle am Etappenpunkt sind (oder die Frist um ist); sonst stehengebliebene neu schicken
    let all = living.iter().all(|&u| near(world, z, u, p, 3));
    if (all || t - m.since > 1500) && m.i + 1 < m.points.len() && t - m.since > 200 {
        m.i += 1; m.since = t;
        let q = m.points[m.i];
        for &u in &living { let l = engine(world, z, q.0, q.1); world.DoMove(u, l); }
    } else {
        let q = m.points[m.i];
        for &u in &living {
            // ruhig oder seit dem letzten Schritt nicht bewegt (ein Andock- oder Warteauftrag haengt): neu schicken
            let lo = world.Location(u); let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
            let stands = m.last.iter().any(|e| e.0 == u && e.1 == x && e.2 == y);
            if (world.GetCurAction(u) == moDone || stands) && !near(world, z, u, q, 3) { let l = engine(world, z, q.0, q.1); world.DoMove(u, l); }
        }
        if t - m.since > 10000 { m.since = t; }
    }
    m.last = living.iter().map(|&u| { let lo = world.Location(u); (u, ed_x(world, z, lo), ed_y(world, z, lo)) }).collect();
    CONVOY.with(|x| x.borrow_mut()[sp][k][w] = Some(m));
    false
}

/// Bausatz fuer die zweite Basis in ConVec j laden: daheim einen ConVec holen, eine Strukturfabrik den Bausatz bauen lassen,
/// andocken und umladen. true = ConVec j traegt ihn.
fn kit_load(world: &mut dyn World, z: &mut State, l: &Situation, s: &mut Sb, j: usize, typ: i32) -> bool { kit_load_until(world, z, l, s, j, typ, true) }

/// kitLaden; `andocken` = false: nur den ConVec holen bzw. bestellen (die Lieferung wartet aufs Dock, op2-ki#40 ladenAmZug)
fn kit_load_until(world: &mut dyn World, z: &mut State, l: &Situation, s: &mut Sb, j: usize, typ: i32, dock: bool) -> bool {
    let t = world.Tick();
    let p = z.player;
    let mut c = s.cv[j];
    if c != 0 && (!world.IsLive(c) || world.GetType(c) != mapConVec) { c = 0; s.cv[j] = 0; }
    if c != 0 && world.GetCargo(c) == typ { return true; }
    if c == 0 {
        // ein eigens gebauter ConVec (Nummer hoeher als beim Auftrag, nie in der Gruppe der Hauptbasis): ConVecs aus der
        // Gruppe zu holen liess das Original abstuerzen (0x42A13F)
        let other = s.cv;
        let free = if s.cv_wait[j] > 0 { world.PlayerVehicleEnum(p).into_iter().find(|&u| world.GetType(u) == mapConVec && inventory_new(p, s.k, j, u) && !belongs_base(z, u)
            && !other.contains(&u) && !(z.build_at != 0 && in_group(world, z.build, u))) } else { None };
        let Some(u) = free else {
            // bestellen (neu, wenn der Auftrag nach 8000 Ticks nichts gebracht hat)
            if (s.cv_wait[j] == 0 || t - s.kit_since[j] > 8000) && vehicle_ore(world, z, l, s, mapConVec) {
                let vf = l.vfs.iter().copied().take(l.vf_count.max(0) as usize).find(|&v| v != 0 && !world.IsBusy(v) && world.HasPower(v) && world.HasWorkers(v));
                if let Some(v) = vf { s.cv_wait[j] = highest_unit(world).max(1); inventory_remember(world, p, s.k, j); world.DoProduce(v, mapConVec, mapNone); s.kit_since[j] = t;
                    notify(world, z, "zweitbasis", mapConVec, s.x, s.y, "ConVec fuer die zweite Basis in Auftrag"); }
                else if s.deliver_typ > 0 && j == 1 {
                    // Lieferung einer fernen Zweitbasis (op2-ki#40): keine Fabrik frei -- Wunsch an die Fahrzeugwahl (baut nach dem
                    // laufenden Auftrag), wie die eigene Gruppe (zweitGruppe); sonst wartete sie bis LIEFER_GEDULD
                    s.cv_wait[j] = highest_unit(world).max(1); inventory_remember(world, p, s.k, j); s.kit_since[j] = t;
                    super::registration::vehicle_request(world, z, mapConVec, s.x, s.y);
                    notify(world, z, "zweitbasis", mapConVec, s.x, s.y, "ConVec fuer die zweite Basis gewuenscht (keine Fabrik frei)");
                }
            }
            return false;
        };
        s.cv_wait[j] = 0;
        s.cv[j] = u; c = u;
        notify(world, z, "zweitbasis", mapConVec, s.x, s.y, &format!("ConVec {} holt den Bausatz {} fuer die zweite Basis", u, build_name(typ)));
    }
    if !dock { return false; }
    // Bausatz in einer Bucht daheim?
    let sfs: Vec<Id> = world.PlayerBuildingEnum(p, mapStructureFactory).into_iter().filter(|&u| !belongs_base(z, u) && world.GetCurAction(u) != moObjWait).collect();
    let mut bay: Option<(Id, i32)> = None;
    for &f in &sfs { for b in 0..6 { if world.GetFactoryCargo(f, b) == typ { bay = Some((f, b)); } } }
    // einmal je Thread lesen (wie OP2KI_PROFIL/OP2KI_KAMERA), nicht je Schritt -- Bufke, GitHub fefi-byte/op2-ki#2
    thread_local! { static AT: bool = std::env::var("OP2KI_ZB_DIAG").is_ok(); }
    if AT.with(|a| *a) && t % 2000 < 40 {
        let cl = world.Location(c);
        let d: Vec<String> = sfs.iter().map(|&f| { let dk = world.GetDockLocation(f); let b: Vec<i32> = (0..6).map(|b| world.GetFactoryCargo(f, b)).collect(); format!("SF {} dock {},{} busy {} bays {:?}", f, dk.x, dk.y, world.IsBusy(f), b) }).collect();
        let (action, cargo) = (world.GetCurAction(c), world.GetCargo(c));
        notify(world, z, "diagnose", typ, s.x, s.y, &format!("kitLaden {}: ConVec {} bei {},{} Aktion {} Ladung {} | {}", build_name(typ), c, cl.x, cl.y, action, cargo, d.join(" | ")));
    }
    if let Some((f, b)) = bay {
        let dock = world.GetDockLocation(f);
        let cl = world.Location(c);
        // einmal umladen und die Andock-Animation abwarten (jeder weitere Befehl startet sie neu -- im 40-Tick-Takt kam
        // der Bausatz nie an)
        if cl.x == dock.x && cl.y == dock.y { if t - s.kit_since[j] > 500 { world.DoTransferCargo(f, b); s.kit_since[j] = t; } }
        else if world.GetCurAction(c) == moDone || t - s.kit_since[j] > 3000 { world.DoDock(c, dock); s.kit_since[j] = t; }
        return false;
    }
    // sonst bauen lassen -- erst, wenn der eigene ConVec am Dock wartet: sonst nahm ein ConVec der Hauptbasis den fertigen
    // Bausatz aus der Bucht, und daheim entstand eine weitere Strukturfabrik (cm03: der Bausatz wurde viermal gebaut)
    let Some(&f) = sfs.iter().find(|&&f| world.HasPower(f) && world.HasWorkers(f)) else {
        // stillgelegt (Leerlauf, Rangliste): wecken -- ohne Arbeiter meldet leerlaufWecken den Wunsch an die Rangliste
        // (op2-ki#26: der ConVec haette sonst ewig am Dock gewartet)
        let parked: Vec<Id> = sfs.iter().copied().filter(|&f| super::build::is_parked(world, z, f)).collect();
        for f in parked { super::build::idle_wake(world, z, f, &format!("Bausatz {} fuer die zweite Basis", build_name(typ))); }
        return false;
    };
    let dock = world.GetDockLocation(f);
    let cl = world.Location(c);
    let at_dock = wrap_dx(cl.x - dock.x).abs() <= 1 && (cl.y - dock.y).abs() <= 1;
    if !at_dock { if world.GetCurAction(c) == moDone || t - s.kit_since[j] > 3000 { world.DoDock(c, dock); s.kit_since[j] = t; } return false; }
    if !world.IsBusy(f) && t - s.kit_since[j] > 1000 && l.ore >= world.GetOreCost(typ, p) {
        world.DoProduce(f, typ, mapNone); s.kit_since[j] = t;
        notify(world, z, "zweitbasis", typ, s.x, s.y, &format!("Strukturfabrik {} baut den Bausatz {} fuer die zweite Basis (ConVec {} wartet am Dock)", f, build_name(typ), c));
    }
    false
}

/// Name der Bausaetze der zweiten Basis (fuer Meldungen)
fn build_name(typ: i32) -> &'static str {
    if typ == mapCommandCenter { "Kommandozentrale" } else if typ == mapStructureFactory { "Strukturfabrik" } else { "Gebaeude" }
}

/// Missionsmodus, Plymouth (PAR spinnen): Spinnen aus der Spinnenfabrik der Hauptbasis -- zwei fuer die Hauptbasis, je eine fuer
/// jede selbststaendige zweite Basis; ihre Spinne faehrt in Etappen hinueber (Konvoi-Weg 1) und gehoert dann ihr.
/// Wartet eine zweite Basis auf ConVecs aus der Fahrzeugfabrik (Phase 1)? Dann darf die Fabrik nicht stillgelegt werden
/// (Mission cm03 mit Rolle defensiv: die Fabrik lag still, der Bausatz-Auftrag wartete 300 000 Ticks).
pub fn waits_on_vehicle(z: &State) -> bool {
    (0..MAX_SB).any(|k| { let s = zb(z.player, k); s.size == 4 && s.phase == 1 && (s.cv[0] == 0 || (s.itself != 1 && s.cv[1] == 0)) })
}

/// Braucht ein befohlener Posten (Groesse 4) noch Bausaetze aus der Strukturfabrik daheim (Phase 1)? Dann legt der Leerlauf
/// sie nicht still (op2-ki#26: die Fabrik lag still, als der ConVec am Dock auf den Bausatz wartete).
pub fn needs_build_kit(z: &State) -> bool {
    (0..MAX_SB).any(|k| { let s = zb(z.player, k); s.size == 4 && s.phase == 1 })
}

/// Erz UND Seltenerz fuer das Fahrzeug da? (op2-ki#26: nach Tech 5317 "Reinforced Vehicle Construction" kosten ConVec
/// 150 und Lastwagen 100 Seltenerz; ohne es nimmt die Fahrzeugfabrik im Original den Auftrag still nicht an -- der Posten
/// bestellte alle 8000 Ticks einen ConVec, der nie kam). Fehlt nur das Seltenerz, merkt es sich den Bedarf (op2-ki#27).
fn affordable(world: &mut dyn World, p: i32, l: &Situation, typ: i32) -> bool {
    if l.ore < world.GetOreCost(typ, p) { return false; }
    let rare_cost = world.GetRareOreCost(typ, p);
    if l.rare < rare_cost { rare_missing(p, world.Tick(), rare_cost); return false; }
    true
}

/// Seltenerz, das die ConVecs eines befohlenen Postens noch kosten (einer beliefert, zwei selbststaendig; nur die noch
/// nicht vorhandenen)
fn convec_rare(world: &mut dyn World, p: i32, s: &Sb) -> i32 {
    let n = if s.itself == 1 { 1 } else { 2 };
    let missing = (0..n).filter(|&j| s.cv[j] == 0).count() as i32;
    missing * world.GetRareOreCost(mapConVec, p)
}

pub fn spiders_step(world: &mut dyn World, z: &mut State) {
    if par(z.player).spiders < 0.5 || world.IsEden(z.player) { return; }
    let t = world.Tick();
    if t % 400 >= CYCLE { return; }
    let p = z.player;
    let spiders: Vec<Id> = world.PlayerVehicleEnum(p).into_iter().filter(|&u| world.GetType(u) == mapSpider && world.IsLive(u)).collect();
    let factories: Vec<Id> = world.PlayerBuildingEnum(p, mapArachnidFactory).into_iter()
        .filter(|&f| world.GetCurAction(f) == moDone && !world.IsBusy(f) && world.HasPower(f) && world.HasWorkers(f)).collect();
    let mut own_factory: Vec<Id> = Vec::new();   // Spinnenfabriken der zweiten Basen
    let mut without_factory = 0;
    for k in 0..MAX_SB {
        let mut s = zb(p, k);
        if s.size != 4 || s.phase < 5 { continue; }
        if s.spider != 0 && !spiders.contains(&s.spider) { s.spider = 0; }
        let near_post = |world: &mut dyn World, u: Id| { let lo = world.Location(u); (ed_x(world, z, lo) - s.x).pow(2) + (ed_y(world, z, lo) - s.y).pow(2) <= BASE_RADIUS * BASE_RADIUS };
        let all_af = world.PlayerBuildingEnum(p, mapArachnidFactory);
        let fac: Vec<Id> = all_af.into_iter().filter(|&f| near_post(world, f)).collect();
        own_factory.extend(fac.iter().copied());
        if s.spider == 0 && !fac.is_empty() {
            // eigene Fabrik: eine neue Spinne an der Basis nehmen, sonst dort bauen
            let new = spiders.iter().copied().find(|&u| !belongs_base(z, u) && near_post(world, u));
            if let Some(u) = new { s.spider = u; notify(world, z, "reparatur", mapSpider, s.x, s.y, &format!("Spinne {} aus der eigenen Fabrik gehoert der zweiten Basis", u)); }
            else if let Some(&f) = fac.iter().find(|f| factories.contains(f)) {
                if world.Ore(p) >= world.GetOreCost(mapSpider, p) + 300 {
                    world.DoProduce(f, mapSpider, mapNone);
                    notify(world, z, "reparatur", mapSpider, s.x, s.y, "Spinne in Auftrag in der Spinnenfabrik der zweiten Basis");
                }
            }
        } else if s.spider == 0 {
            without_factory += 1;
            // eine freie Spinne der Hauptbasis, wenn dort danach noch zwei bleiben
            let free: Vec<Id> = spiders.iter().copied().filter(|&u| !belongs_base(z, u) && !world.IsBusy(u) && world.GetCurAction(u) == moDone).collect();
            let home = spiders.iter().filter(|&&u| !belongs_base(z, u)).count();
            if home >= 3 { if let Some(&u) = free.first() { s.spider = u;
                notify(world, z, "reparatur", mapSpider, s.x, s.y, &format!("Spinne {} faehrt zur zweiten Basis", u)); } }
        }
        if s.spider != 0 {
            let lo = world.Location(s.spider);
            let far = (ed_x(world, z, lo) - s.x).pow(2) + (ed_y(world, z, lo) - s.y).pow(2) > 144;
            if far { convoy(world, z, k, 1, &[s.spider], (s.x, s.y + 2)); }
        }
        set(p, k, s);
    }
    // nachbauen in der Hauptbasis: zwei daheim, dazu je zweite Basis ohne eigene Fabrik eine
    let home = spiders.iter().filter(|&&u| !belongs_base(z, u)).count();
    let target_count = 2 + without_factory;
    if home >= target_count || world.Ore(p) < world.GetOreCost(mapSpider, p) + 300 { return; }
    if let Some(&af) = factories.iter().find(|f| !own_factory.contains(f)) {
        world.DoProduce(af, mapSpider, mapNone);
        let lo = world.Location(af); let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
        notify(world, z, "reparatur", mapSpider, x, y, &format!("Spinne in Auftrag ({} von {}: zwei fuer die Hauptbasis, eine je zweite Basis ohne Fabrik)", home + 1, target_count));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delivery_cost_the_build_style() {
        // ein Bau, eine Fahrt von 1000 Ticks, Horizont 20000: 5 % seines Werts
        assert!((deliver_cost(&[2000.0], 1000.0, 1.0, 20000.0) - 100.0).abs() < 1e-9);
        // der zweite wartet eine Runde (hin und zurueck) auf den ConVec; mit zwei ConVecs halb so lange
        assert!((deliver_cost(&[1000.0, 1000.0], 1000.0, 1.0, 20000.0) - (50.0 + 150.0)).abs() < 1e-9);
        assert!((deliver_cost(&[1000.0, 1000.0], 1000.0, 2.0, 20000.0) - (50.0 + 100.0)).abs() < 1e-9);
        // weiter weg -> teurer; nichts zu bauen -> nichts
        assert!(deliver_cost(&[1000.0; 4], 3000.0, 2.0, 20000.0) > deliver_cost(&[1000.0; 4], 1000.0, 2.0, 20000.0));
        assert_eq!(deliver_cost(&[], 3000.0, 2.0, 20000.0), 0.0);
    }
    #[test]
    fn path_risk_off_aborts() {
        // ohne Abbruch kein Risiko auf dem Weg (die Rechnung bleibt wie vor op2-ki#25)
        assert_eq!(path_risk(&[1000.0, 2000.0], 0, 3, 45.0, 1950.0, 3.0, 20000.0), (0.0, 0.0));
        // ein Abbruch bei einem Gebaeude, 45 Kacheln: Geduld 8000 + 30 x 150 = 12 500 Ticks Verzug je Bau
        let (r, v) = path_risk(&[2000.0], 1, 1, 45.0, 1000.0, 1.0, 20000.0);
        assert!((v - 12500.0).abs() < 1e-9);
        assert!((r - 2000.0 * 12500.0 / 20000.0).abs() < 1e-9);
        // mehr Gebaeude, die ankamen, verduennen den Abbruch; mehr Abbrueche erhoehen ihn
        assert!(path_risk(&[2000.0], 1, 4, 45.0, 1000.0, 1.0, 20000.0).0 < r);
        assert!(path_risk(&[2000.0], 3, 1, 45.0, 1000.0, 1.0, 20000.0).0 > r);
    }
    #[test]
    fn new_build_after_benefit() {
        // junge Gruendung ohne gemessenen Wert (op2-ki#36): der erwartete Nutzwert des Planers zaehlt; mit Messung die Messung
        assert_eq!(new_build_revenue(0.0, 24238.0), 24238.0);
        assert_eq!(new_build_revenue(5000.0, 24238.0), 5000.0);
        assert_eq!(new_build_revenue(0.0, 0.0), 0.0);
        assert!(new_build_pays_off(new_build_revenue(0.0, 24238.0), 0.0, 2800.0, 4400.0, 50000.0, 0.0).0);
        assert!(!new_build_pays_off(new_build_revenue(0.0, 0.0), 0.0, 2800.0, 4400.0, 50000.0, 0.0).0);
        // Restwert 10000 + 2300 Gebaeude gegen Kommandozentrale 2800 + Fahrt 5000 Ticks bei Horizont 50000: lohnt ohne Risiko
        let (ja, rest, k) = new_build_pays_off(10000.0, 2300.0, 2800.0, 5000.0, 50000.0, 0.0);
        assert!(ja); assert_eq!(rest, 12300.0); assert!((k - 3800.0).abs() < 1e-9);
        // frisch gegruendet, noch nichts gemessen und nichts gebaut: lohnt nicht (der Gruendungsplaner rechnet den Ort neu)
        assert!(!new_build_pays_off(0.0, 0.0, 2800.0, 5000.0, 50000.0, 0.0).0);
        // Feind am Ort: Verlustchance 60 % -> 12300 < 3800 + 0,6 x 16100
        assert!(!new_build_pays_off(10000.0, 2300.0, 2800.0, 5000.0, 50000.0, 0.6).0);
        // Fahrt laenger als der Horizont: hoechstens der ganze Ertrag
        let (_, _, k2) = new_build_pays_off(10000.0, 0.0, 2800.0, 1e9, 50000.0, 0.0);
        assert!((k2 - 12800.0).abs() < 1e-9);
    }

    #[test]
    fn post_gets_guard() {
        // op2-ki#11: der stehende Aussenposten der Mission (Groesse 4, ab Phase 5) kommt in dieselbe Rechnung wie die Zweitbasen,
        // vorher nicht; die Startbasis nie
        use super::super::planning::base_guardable;
        reset_second_base();
        let mut z = State::null();
        z.player = 1; z.bx = 20; z.by = 20;
        let k = new_base(&mut z, BASE_POST, 100, 100, 1).unwrap();
        set(1, 0, Sb { size: 4, phase: 3, x: 100, y: 100, nr: k, ..Sb::default() });
        assert!(!base_guardable(&z, k), "Posten im Aufbau");
        set(1, 0, Sb { size: 4, phase: 5, x: 100, y: 100, nr: k, ..Sb::default() });
        assert!(base_guardable(&z, k), "Posten steht");
        assert!(!base_guardable(&z, 0));
        reset_second_base();
    }
    #[test]
    fn post_supplied_with_the_group_the_start_base() {
        // op2-ki#9 Stufe 4: Aussenposten der Mission ohne eigene Gruppe baut mit der der Startbasis (geteilt), mit eigener nicht
        reset_second_base();
        let mut z = State::null();
        z.player = 1; z.bx = 20; z.by = 20; z.build = 77; z.build_at = 1;
        let k = new_base(&mut z, BASE_POST, 100, 100, 1).unwrap();
        z.bases[k].build = 77; z.bases[k].build_at = 1; z.bases[k].founding = 1;
        set(1, 0, Sb { size: 4, phase: 5, x: 100, y: 100, nr: k, group: 0, itself: 1, ..Sb::default() });
        assert!(post_shared(1, 1));
        assert_eq!(group_at(&z, 100, 100), 77, "beliefert: Auftraege an ihr gehen an die Gruppe der Startbasis");
        z.build = 78;
        let mut seen = Vec::new();
        for_each_base(&mut z, |z, j| { if j > 0 { seen.push((shared(z), shared_take_over(z), z.build)); } });
        assert_eq!(seen, vec![(true, true, 78)]);
        // selbststaendig: eigene Gruppe 55
        set(1, 0, Sb { size: 4, phase: 5, x: 100, y: 100, nr: k, group: 55, itself: 2, ..Sb::default() });
        z.bases[k].build = 55;
        assert!(!post_shared(1, 1));
        assert_eq!(group_at(&z, 100, 100), 55);
        let mut seen = Vec::new();
        for_each_base(&mut z, |z, j| { if j > 0 { seen.push((shared(z), z.build)); } });
        assert_eq!(seen, vec![(false, 55)]);
        reset_second_base();
    }
    #[test]
    fn mapping_the_second_bases() {
        reset_second_base();
        let mut z = State::null();
        z.player = 1;
        // Groesse 0 (automatische Zweitbasis): gehoert noch der Startbasis
        set(1, 0, Sb { size: 0, phase: 2, x: 10, y: 10, sf: 7, ..Sb::default() });
        // Groesse 4 im Konvoi: eigene Strukturfabrik 8, ConVec 2 bestellt (beim Auftrag gab es 45 und 51 schon nicht/doch)
        set(1, 2, Sb { size: 4, phase: 2, x: 100, y: 100, sf: 8, cv: [9, 0], cv_wait: [40, 50], k: 2, nr: 1, ..Sb::default() });
        INVENTORY.with(|b| { b.borrow_mut()[1][2][0] = vec![45]; b.borrow_mut()[1][2][1] = vec![45, 52]; });
        let a = Mapping::from(&z);
        assert_eq!(a.own(7), None);
        assert_eq!(a.own(8), Some(2));
        assert_eq!(a.own(9), Some(2));
        assert_eq!(a.own(0), None);
        assert_eq!(a.ordered(mapConVec, 51), Some(2));
        assert_eq!(a.ordered(mapConVec, 45), None, "ConVec 1 ist schon zugeordnet, sein Auftrag zaehlt nicht mehr");
        assert_eq!(a.ordered(mapConVec, 52), None, "52 gab es beim Auftrag schon");
        assert_eq!(a.ordered(mapEarthworker, 51), None);
        assert_eq!(a.area(110, 120), Some(2));
        assert_eq!(a.area(10, 10), None);
        assert!(belongs_base(&z, 8) && !belongs_base(&z, 7));
        // vor dem Konvoi kein Gebiet
        set(1, 2, Sb { size: 4, phase: 1, x: 100, y: 100, k: 2, nr: 1, ..Sb::default() });
        assert_eq!(Mapping::from(&z).area(100, 100), None);
        // ohne Basis-Eintrag (nr 0) zaehlt der Posten nicht
        set(1, 2, Sb { size: 4, phase: 2, x: 100, y: 100, sf: 8, ..Sb::default() });
        assert_eq!(Mapping::from(&z).own(8), None);
        // andere Spieler sehen nichts davon
        z.player = 2;
        assert_eq!(Mapping::from(&z).area(100, 100), None);
        reset_second_base();
    }
    #[test]
    fn mapping_the_automatic_second_base() {
        reset_second_base();
        let mut z = State::null();
        z.player = 1; z.bx = 10; z.by = 10;
        // ohne Eintrag (zbInstanz aus): gehoert der Startbasis
        set(1, 0, Sb { size: 0, phase: 2, x: 50, y: 10, ..Sb::default() });
        assert_eq!(Mapping::from(&z).next_second(50, 12), None);
        // mit Eintrag Art BASIS_ZWEIT: Gebaeude, die naeher an ihr als an der Startbasis stehen, im Umkreis BASIS_UMKREIS
        let nr = new_base(&mut z, BASE_SECOND, 50, 10, 1).unwrap();
        z.bases[nr].founding = 1;
        set(1, 0, Sb { size: 0, phase: 2, x: 50, y: 10, nr, ..Sb::default() });
        let a = Mapping::from(&z);
        assert_eq!(a.next_second(50, 12), Some(0));
        assert_eq!(a.next_second(35, 10), Some(0), "naeher an ihr (15) als an der Startbasis (25)");
        assert_eq!(a.next_second(25, 10), None, "naeher an der Startbasis");
        assert_eq!(a.next_second(50, 10 + BASE_RADIUS + 1), None, "ausserhalb ihres Umkreises");
        assert_eq!(a.area(50, 10), None, "kein Gebiet fuer alle Einheiten wie beim Aussenposten");
        assert_eq!(a.own(7), None);
        // in Gruendung (Eintrag ruht) oder vor der Gruendung (Phase 0): nichts
        z.bases[nr].founding = 0;
        assert_eq!(Mapping::from(&z).next_second(50, 12), None);
        z.bases[nr].founding = 1;
        set(1, 0, Sb { size: 0, phase: 0, x: 50, y: 10, nr, ..Sb::default() });
        assert_eq!(Mapping::from(&z).next_second(50, 12), None);
        reset_second_base();
    }
}
