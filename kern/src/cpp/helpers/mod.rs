//! Hilfen fuer alle Bereiche: Grundflaechen, Namen, Meldungen (melde/selten), Lage erheben, Karte, Plaetze, Kampfwerte, Turmnetz.
//! C++-KI op2_ki.hpp Zeilen 375-1205, uebertragen nach Rust (siehe UEBERSETZUNG.md).
use super::*;

mod map;
mod site;
mod strength;
pub use map::*;
pub use site::*;
pub use strength::*;

/// C++: Groesse grundflaeche(int typ)  (op2_ki.hpp:377)
pub fn footprint(world: &mut dyn World, typ: i32) -> Size {
    let (w, h) = match typ {
        mapCommandCenter => (3, 2),
        mapStructureFactory => (4, 3),
        mapVehicleFactory => (4, 3),
        mapTokamak => (2, 2),
        mapMHDGenerator => (2, 2),
        mapSolarPowerArray => (3, 2),
        mapCommonOreSmelter => (4, 3),
        mapRareOreSmelter => (4, 3),
        mapCommonOreMine => (2, 1),
        mapRareOreMine => (2, 1),
        mapCommonStorage => (1, 2),
        mapRareStorage => (1, 2),
        mapAgridome => (3, 2),
        mapResidence => (2, 2),
        mapReinforcedResidence => (3, 2),
        mapAdvancedResidence => (3, 3),
        mapBasicLab => (2, 2),
        mapStandardLab => (3, 2),
        mapAdvancedLab => (3, 3),
        mapMedicalCenter => (2, 2),
        mapNursery => (2, 2),
        mapUniversity => (2, 2),
        mapRecreationFacility => (2, 2),
        mapForum => (2, 2),
        mapDIRT => (3, 2),
        mapGarage => (3, 2),
        mapConsumerFactory => (3, 3),
        mapGuardPost => (1, 1),
        mapLightTower => (1, 1),
        mapGORF => (3, 2),
        mapRobotCommand => (2, 2),
        mapObservatory => (2, 2),
        mapMeteorDefense => (2, 2),
        mapTradeCenter => (2, 2),
        mapSpaceport => (5, 4),
        _ => (2, 2),
    };
    Size { w, h }
}

/// C++: const char* name(int typ)  (op2_ki.hpp:418)
pub fn name(world: &mut dyn World, typ: i32) -> &'static str {
    match typ {
        mapCommandCenter => "CommandCenter", mapStructureFactory => "StructureFactory",
        mapVehicleFactory => "VehicleFactory", mapTokamak => "Tokamak",
        mapMHDGenerator => "MHDGenerator", mapSolarPowerArray => "SolarPowerArray",
        mapCommonOreSmelter => "CommonOreSmelter", mapRareOreSmelter => "RareOreSmelter",
        mapCommonOreMine => "CommonOreMine", mapRareOreMine => "RareOreMine",
        mapCommonStorage => "CommonStorage", mapRareStorage => "RareStorage",
        mapAgridome => "Agridome", mapResidence => "Residence",
        mapReinforcedResidence => "ReinforcedResidence", mapAdvancedResidence => "AdvancedResidence",
        mapBasicLab => "BasicLab", mapStandardLab => "StandardLab",
        mapAdvancedLab => "AdvancedLab", mapMedicalCenter => "MedicalCenter",
        mapNursery => "Nursery", mapUniversity => "University",
        mapRecreationFacility => "RecreationFacility", mapForum => "Forum",
        mapDIRT => "DIRT", mapGarage => "Garage",
        mapConsumerFactory => "ConsumerFactory", mapGuardPost => "GuardPost",
        mapLightTower => "LightTower", mapGORF => "GORF",
        mapRobotCommand => "RobotCommand", mapObservatory => "Observatory",
        mapMeteorDefense => "MeteorDefense", mapTradeCenter => "TradeCenter",
        mapConVec => "ConVec", mapCargoTruck => "CargoTruck",
        mapRoboMiner => "RoboMiner", mapRoboSurveyor => "RoboSurveyor",
        mapRoboDozer => "RoboDozer", mapEarthworker => "Earthworker",
        mapScout => "Scout", mapRepairVehicle => "RepairVehicle",
        mapEvacuationTransport => "EvacuationTransport",
        mapLynx => "Lynx", mapPanther => "Panther",
        mapTiger => "Tiger", mapMiningBeacon => "MiningBeacon",
        mapSpaceport => "Spaceport", mapSULV => "SULV",
        mapEDWARDSatellite => "EDWARDSatellite", mapArachnidFactory => "ArachnidFactory",
        mapSpider => "Spider", mapScorpion => "Scorpion",
        mapEMPMissile => "EMPMissile",
        mapLaser => "Laser", mapMicrowave => "Microwave", mapRailGun => "RailGun",
        mapEMP => "EMP", mapRPG => "RPG", mapAcidCloud => "AcidCloud",
        mapESG => "ESG", mapThorsHammer => "ThorsHammer", mapStickyfoam => "Stickyfoam",
        mapStarflare => "Starflare", mapSupernova => "Supernova", mapEnergyCannon => "EnergyCannon",
        mapNone => "-",
        _ => "?",
    }
}

// Zelltypen (siehe mapview/celltypes.py)
/// C++: bool zelleBebaubar(int c)  (op2_ki.hpp:458)
pub fn cell_buildable(world: &mut dyn World, c: i32) -> bool { c == 0 || c == 2 || c == 3 || c == 4 || c == 5 || c == 7 || c == 21 }

/// C++: bool zelleRoehre(int c)  (op2_ki.hpp:459)
pub fn cell_tube(world: &mut dyn World, c: i32) -> bool { c >= 26 && c <= 31 }

/// C++: bool zelleBefahrbar(int c)  (op2_ki.hpp:460)
pub fn cell_passable(world: &mut dyn World, c: i32) -> bool { cell_buildable(world, c) || c == 22 || cell_tube(world, c) }

/// C++: int eigeneKostenT(const Zustand& z, const tb::Tech& t)  (op2_ki.hpp:463)
pub fn own_cost_t(world: &mut dyn World, z: &State, t: &tb::Tech) -> i32 { super::research::own_cost(world, z, t) }   // aus der Welt (GetTechInfo)

/// C++: void hinweis(const Zustand& z, const char* wo)  (op2_ki.hpp:465)
/// Wegmarke fuer das Crash-Log (op2::crash::g_hinweis) -- weggelassen (UEBERSETZUNG.md), leerer Aufruf.
pub fn hint(world: &mut dyn World, z: &State, place: &str) { profile::mark(place); }

/// Zeitmessung je KI-Abschnitt (nur Rust, nicht Teil der C++-KI): an mit OP2KI_PROFIL=1. Jede hinweis-Marke schliesst den
/// vorigen Abschnitt; "ende" schliesst ohne neuen. bericht() liefert die Summen.
pub mod profile {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::time::{Duration, Instant};
    thread_local! {
        static AT: bool = std::env::var("OP2KI_PROFIL").is_ok_and(|v| v == "1");
        static OPEN: RefCell<Option<(Instant, String)>> = const { RefCell::new(None) };
        static SUM: RefCell<HashMap<String, (Duration, u64)>> = RefCell::new(HashMap::new());
    }
    pub fn an() -> bool { AT.with(|a| *a) }
    pub fn mark(place: &str) {
        if !an() { return; }
        let now = Instant::now();
        OPEN.with(|o| {
            let mut o = o.borrow_mut();
            if let Some((t0, name)) = o.take() {
                SUM.with(|s| { let mut s = s.borrow_mut(); let e = s.entry(name).or_default(); e.0 += now - t0; e.1 += 1; });
            }
            if place != "ende" { *o = Some((now, place.to_string())); }
        });
    }
    /// Abschnitt innerhalb eines anderen (op2-ki#47): misst bis zum Ende des Blocks und setzt danach den aeusseren Abschnitt
    /// fort (hinweis() wuerde den Rest des Aufrufers dem inneren Namen zuschlagen). Ohne OP2KI_PROFIL ohne Wirkung.
    pub struct Scope(Option<String>);
    pub fn scope(place: &str) -> Scope {
        if !an() { return Scope(None); }
        let prev = OPEN.with(|o| o.borrow().as_ref().map(|e| e.1.clone()));
        mark(place);
        Scope(Some(prev.unwrap_or_else(|| "ende".to_string())))
    }
    impl Drop for Scope { fn drop(&mut self) { if let Some(p) = self.0.take() { mark(&p); } } }
    /// (Abschnitt, Gesamtzeit, Aufrufe), absteigend nach Zeit.
    pub fn report() -> Vec<(String, Duration, u64)> {
        let mut v: Vec<_> = SUM.with(|s| s.borrow().iter().map(|(k, v)| (k.clone(), v.0, v.1)).collect());
        v.sort_by(|a, b| b.1.cmp(&a.1)); v
    }
}

// Techs fuer das Raumfahrtziel / techs for the space goal
pub const TECH_SPACEFLIGHT: i32 = 5405;   // Space Program: Spaceport, SULV, EDWARD
pub const TECH_RARE_ORE: i32 = 5110;   // Rare Ore Processing: Seltenerz-Mine, -Schmelze, -Lager

// Eine Entscheidung mit Begruendung. `was`: bau, kit, fahrzeug, forschung, mine, roehre, warte, fehler, info
/// C++: void melde(const Zustand& z, const char* was, int typ, int x, int y, const char* fmt, ...)  (op2_ki.hpp:551)
pub fn notify(world: &mut dyn World, z: &State, what: &str, typ: i32, x: i32, y: i32, text: &str) {
    // char warum[400] + vsnprintf: hoechstens 399 Zeichen
    let mut end = text.len().min(399);
    while !text.is_char_boundary(end) { end -= 1; }
    let why = &text[..end];
    let mut p = Buffer::default();
    p.f(&format!("{{\"t\":{},\"art\":\"entscheid\",\"p\":{},\"was\":", world.Tick(), z.player));
    p.str(what);
    p.f(",\"typ\":"); p.str(name(world, typ));
    p.f(&format!(",\"x\":{},\"y\":{},\"warum\":", x, y));
    p.str(why);
    p.raw("}");
    p.write(world);
}

// Wiederkehrende Meldung hoechstens alle `abstand` Ticks (z.B. "warte auf Erz")
/// C++: bool selten(Zustand& z, int kanal, int abstand)  (op2_ki.hpp:567)
pub fn rare(world: &mut dyn World, z: &mut State, channel: i32, distance: i32) -> bool {
    let t = world.Tick();
    if channel < 0 || channel >= 32 { return true; }
    let k = channel as usize;
    if z.messages_since[k] != 0 && t - z.messages_since[k] < distance { return false; }
    z.messages_since[k] = t;
    true
}

// Alle Gebaeudetypen, die die KI zaehlt (PlayerBuildingEnum braucht einen Typ).
pub const BUILDING: [i32; 38] = [
    mapCommandCenter, mapStructureFactory, mapVehicleFactory, mapTokamak, mapMHDGenerator, mapSolarPowerArray,
    mapCommonOreSmelter, mapRareOreSmelter, mapCommonOreMine, mapRareOreMine, mapCommonStorage, mapRareStorage,
    mapAgridome, mapResidence, mapReinforcedResidence, mapAdvancedResidence, mapBasicLab, mapStandardLab,
    mapAdvancedLab, mapMedicalCenter, mapNursery, mapUniversity, mapRecreationFacility, mapForum, mapDIRT,
    mapGarage, mapConsumerFactory, mapGuardPost, mapLightTower, mapGORF, mapRobotCommand, mapObservatory,
    mapMeteorDefense, mapTradeCenter, mapArachnidFactory, mapSpaceport, mapGeothermalPlant, mapMagmaWell,
];

// enum Mittel (M_ARB..M_SELTEN), struct Anspruch, MAX_ANSPR, MAX_VORHABEN, g_vorhaben: stehen in zustand.rs / globale.rs.

// Summe der Ansprueche auf ein Mittel mit mindestens diesem Rang. Das eigene Vorhaben (gleicher Typ) zaehlt nicht mit.
/// C++: int beansprucht(const Lage& l, int m, int abRang, int ohneVorhaben = -1)  (op2_ki.hpp:627)
pub fn claimed(world: &mut dyn World, l: &Situation, m: i32, ab_rank: i32, without_project: i32) -> i32 {
    let mut s = 0;
    for i in 0..l.n_claim as usize {
        let a = &l.claim[i];
        if a.rank < ab_rank || (a.project && a.typ == without_project) { continue; }
        s += a.amount[m as usize];
    }
    s
}

// Hoechster Rang, der ein Mittel beansprucht (-1 = keiner).
/// C++: int hoechsterAnspruch(const Lage& l, int m)  (op2_ki.hpp:637)
pub fn highest_claim(world: &mut dyn World, l: &Situation, m: i32) -> i32 {
    let mut r = -1;
    for i in 0..l.n_claim as usize {
        if l.claim[i].amount[m as usize] > 0 && l.claim[i].rank > r { r = l.claim[i].rank; }
    }
    r
}

/// C++: void anspruchDazu(Lage& l, int typ, int rang, int arb, int wiss, int erz, int selten, bool vorhaben = false)  (op2_ki.hpp:642)
pub fn claim_in_addition(world: &mut dyn World, l: &mut Situation, typ: i32, rank: i32, wrk: i32, sci: i32, ore: i32, rare: i32, project: bool) {
    if l.n_claim >= MAX_CLAIM as i32 || (wrk <= 0 && sci <= 0 && ore <= 0 && rare <= 0) { return; }
    let a = &mut l.claim[l.n_claim as usize];
    l.n_claim += 1;
    a.typ = typ; a.rank = rank; a.project = project;
    a.amount[M_WRK] = if wrk > 0 { wrk } else { 0 };
    a.amount[M_SCI] = if sci > 0 { sci } else { 0 };
    a.amount[M_ORE] = if ore > 0 { ore } else { 0 };
    a.amount[M_RARE] = if rare > 0 { rare } else { 0 };
}

/// C++: void erhebe(const Zustand& z, Lage& l)  (op2_ki.hpp:649)
pub fn survey(world: &mut dyn World, z: &State, l: &mut Situation) {
    l.bld = [0; 128];
    l.veh = [0; 128];
    l.kits_in_game = [0; 128];
    l.in_build = [0; 128];
    l.cc = 0; l.sf = 0; l.vf = 0; l.vf_count = 0; l.vf_running = 0; l.kits_factory = 0; l.n_claim = 0; l.rare_saves = false; l.ore_saves = false;
    let p = z.player;
    for &t in BUILDING.iter() {
        for u in world.PlayerBuildingEnum(p, t) {
            if t >= 0 && t < 128 { l.bld[t as usize] += 1; }
            if t >= 0 && t < 128 && world.GetCurAction(u) == moObjWait { l.in_build[t as usize] += 1; }   // im Bau (Lauf 13 gemessen: Aktion 6)
            if t == mapCommandCenter && l.cc == 0 { l.cc = u; }
            if t == mapStructureFactory {
                if l.sf == 0 && !super::second_base::not_start(&*world, z, u) { l.sf = u; }
                for bay in 0..6 {
                    let k = world.GetFactoryCargo(u, bay);
                    if k > 0 && k < 128 { l.kits_in_game[k as usize] += 1; l.kits_factory += 1; }
                }
            }
            // Missionsmodus: die Fahrzeugfabrik einer unabhaengigen zweiten Basis baut nur fuer sie
            // (auch bevor die Basis sie als ihre eintraegt: im Umkreis der Basis -- sonst rutschte sie kurz in die Liste der
            // Hauptbasis, in deren Fabrikgruppe, und die Hauptfabrik wurde als "weitere" stillgelegt)
            let foreign = t == mapVehicleFactory && super::second_base::not_start(&*world, z, u);
            if t == mapVehicleFactory && l.vf == 0 && !foreign { l.vf = u; }
            if t == mapVehicleFactory && l.vf_count < MAX_VF as i32 && !foreign { l.vfs[l.vf_count as usize] = u; l.vf_count += 1; }
            if t == mapVehicleFactory && world.HasPower(u) && world.HasWorkers(u) { l.vf_running += 1; }
        }
    }
    {
        for u in world.PlayerVehicleEnum(p) {
            let t = world.GetType(u);
            if t >= 0 && t < 128 { l.veh[t as usize] += 1; }
            if t == mapConVec {
                let k = world.GetCargo(u);
                if k > 0 && k < 128 { l.kits_in_game[k as usize] += 1; }
            }
        }
    }
    l.ore = world.Ore(p);
    l.ore_max = world.GetMaxOre(p);
    l.food = world.FoodStored(p);
    l.food_net = world.GetNetFoodProduction(p);
    l.power_free = world.GetAmountPowerAvailable(p);
    l.people = world.Kids(p) + world.Workers(p) + world.Scientists(p);
    l.living_space = world.GetTotalResidenceCapacity(p);
    l.sci = world.GetNumAvailableScientists(p);
    l.rare = world.RareOre(p);
    l.rare_max = world.GetMaxRareOre(p);
    l.wrk_free = world.GetNumAvailableWorkers(p);
    l.sci_free = world.GetNumAvailableScientists(p);
    l.wrk_idleable = [0; 11];
    l.before_ore = 0; l.before_rare = 0; l.before_for = "-"; l.before_over = 0;
    l.wrk_missing = 0; l.sci_missing = 0;
    l.unoccupied = [0; 128];
    l.med_cap = world.GetTotalMedCenterCapacity(p);
    l.leisure_cap = world.GetTotalRecreationFacilityCapacity(p);
    l.forum_cap = world.GetTotalForumCapacity(p);
    // DIRT-Abdeckung und GORF selbst erheben (keine HFL-Abfrage): angeschlossen = alle Gebaeude ausser Tuermen, Minen, Kraftwerken
    {
        let mut dirt = 0; let mut connected = 0; l.gorf_running = 0;
        for &t in BUILDING.iter() {
            for u in world.PlayerBuildingEnum(p, t) {
                if !world.IsLive(u) { continue; }
                let running = world.HasPower(u) && (world.HasWorkers(u) || world.GetWorkersRequired(t, p) == 0);
                if t == mapDIRT && running { dirt += 1; }
                if t == mapGORF && running { l.gorf_running = 1; }
                if t != mapGuardPost && t != mapCommonOreMine && t != mapRareOreMine && t != mapTokamak && t != mapLightTower && t != mapMagmaWell { connected += 1; }
            }
        }
        l.connected = connected;
        l.dirt_coverage = if connected > 0 { if dirt * 10 * 100 / connected > 100 { 100 } else { dirt * 10 * 100 / connected } } else { 100 };
    }
}

/// Lage je Basis (Basen als Instanzen, op2-ki#15): hat der Spieler eine automatische Zweitbasis als Eintrag in `z.basen`
/// (BASIS_ZWEIT, PAR zbInstanz), zaehlt jede Basis in den Bereichen je Basis (Bau, Fahrzeuge, Reparatur, Erz, Kolonie, Roehren)
/// nur ihre eigenen Gebaeude (`geb`, `imBau` durch ihre BasisWelt). Sonst zaehlte die Startbasis z. B. die Seltenerz-Schmelze
/// der Zweitbasis mit, baute keine eigene und legte ihre Seltenerz-Mine an deren Bake (mp2_11 Seed 2). Spielerweit bleiben
/// Lager, Arbeiter, Fahrzeuge, Bausaetze und die Fahrzeugfabriken (die der Zweitbasis baut fuer alle, Lage der Startbasis).
/// None = keine getrennte Lage (nur eine Basis oder nur Aussenposten): die spielerweite gilt.
pub fn situation_per_base(world: &mut dyn World, z: &State, l: &Situation) -> Option<Situation> {
    if !(1..count_bases(z)).any(|j| z.bases[j].kind == BASE_SECOND && z.bases[j].founding == 1) { return None; }
    let mut base_sit = l.clone();
    base_sit.bld = [0; 128]; base_sit.in_build = [0; 128];
    for &t in BUILDING.iter() {
        if t < 0 || t >= 128 { continue; }
        if t == mapVehicleFactory { base_sit.bld[t as usize] = l.bld[t as usize]; base_sit.in_build[t as usize] = l.in_build[t as usize]; continue; }
        for u in world.PlayerBuildingEnum(z.player, t) {
            base_sit.bld[t as usize] += 1;
            if world.GetCurAction(u) == moObjWait { base_sit.in_build[t as usize] += 1; }
        }
    }
    // Seltenerz-Minen: die der Basis mit der naechsten Seltenerz-Schmelze (op2-ki#29, erz::seltenMinenDerBasis), nicht die in
    // ihrem Gebiet -- sonst zaehlte die Startbasis die Mine im Gebiet einer belieferten Basis nicht und baute immer neue
    {
        let t = mapRareOreMine as usize;
        let m = super::ore::rare_mines_the_base(world, z.player);
        base_sit.bld[t] = m.len() as i32;
        base_sit.in_build[t] = m.iter().filter(|&&u| world.GetCurAction(u) == moObjWait).count() as i32;
    }
    // Bedarfe je Basis (op2-ki#21, PAR bedarfJeBasis): im Modus A deckt der Spieler die Kolonie als Ganzes -- fuer ihre Typen
    // gelten die spielerweiten Zahlen, dazu die offenen Plaetze der anderen Basen (Auftraege der Startbasis dort)
    if !super::base_choice::mode_b(z) {
        for t in 0..128i32 {
            if !super::base_choice::player_wide(t) { continue; }
            base_sit.bld[t as usize] = l.bld[t as usize];
            base_sit.in_build[t as usize] = l.in_build[t as usize] + open_other(z, t);
        }
    } else if base_num(z) == 0 {
        // Modus B: die Startbasis deckt Wohnraum, Nahrung und Moral nur fuer ihre eigenen Leute (die anderen Basen fuer ihre)
        let mut people = 0;
        for k in 1..count_bases(z) {
            let b = &z.bases[k];
            if b.founding != 1 { continue; }
            let (bx, by) = super::state::base_middle(z, k);
            people += super::base_choice::people_the_base(world, z, l, bx, by, super::second_base::BASE_RADIUS);
        }
        base_sit.people = (l.people - people).max(0);
        // Kapazitaeten der eigenen Gebaeude: Anteil der eigenen an allen (die Lage zaehlt sie spielerweit)
        let share = |own: i32, all: i32, cap: i32| if all > 0 { cap * own.min(all) / all } else { cap };
        let w0: i32 = super::base_choice::LIVING.iter().map(|&t| base_sit.bld[t as usize]).sum();
        let living: i32 = super::base_choice::LIVING.iter().map(|&t| l.bld[t as usize]).sum();
        base_sit.living_space = share(w0, living, l.living_space);
        base_sit.med_cap = share(base_sit.bld[mapMedicalCenter as usize], l.bld[mapMedicalCenter as usize], l.med_cap);
        base_sit.leisure_cap = share(base_sit.bld[mapRecreationFacility as usize], l.bld[mapRecreationFacility as usize], l.leisure_cap);
    }
    Some(base_sit)
}

/// Offene Plaetze (aufgezeichnet, noch nicht stehend) des Typs an den anderen Basen als der gerade bearbeiteten (op2-ki#21)
pub fn open_other(z: &State, typ: i32) -> i32 {
    let a = base_num(z);
    let mut n = 0;
    for k in 0..count_bases(z) {
        if k == a { continue; }
        // die Felder von Basis k: Basis 0 liegt waehrend des Durchgangs einer anderen in z.basen[a]
        let b = if k == 0 { &z.bases[a] } else { &z.bases[k] };
        for i in 0..b.count_sites.max(0) as usize {
            let q = b.sites[i];
            if q.typ as i32 == typ && (q.state == P_TRIP || q.state == P_BUILDS) { n += 1; }
        }
    }
    n
}

/// Befehlsprotokoll (nur Rust, Diagnose): mit OP2KI_BEFEHLE=<Datei> haengt jeder Fahrbefehl "Tick Befehl Einheit x y" an.
/// Im Original (Wine) als Windows-Pfad angeben (Z:\...).
pub fn order_log(t: i32, what: &str, u: i32, x: i32, y: i32) {
    use std::io::Write;
    thread_local! {
        static FILE: std::cell::RefCell<Option<std::fs::File>> = std::cell::RefCell::new(
            std::env::var("OP2KI_BEFEHLE").ok().and_then(|p| std::fs::OpenOptions::new().create(true).append(true).open(p).ok()));
    }
    FILE.with(|d| if let Some(f) = d.borrow_mut().as_mut() { let _ = writeln!(f, "{t} {what} {u} {x} {y}"); });
}

/// Wie befehl_log, beliebige Argumente: "Tick Name a b c...".
pub fn order_log2(t: i32, what: &str, a: &[i32]) {
    let mut s = String::new();
    for v in a { s.push(' '); s.push_str(&v.to_string()); }
    order_log_line(&format!("{t} {what}{s}"));
}
pub fn order_log_line(z: &str) {
    use std::io::Write;
    thread_local! {
        static FILE: std::cell::RefCell<Option<std::fs::File>> = std::cell::RefCell::new(
            std::env::var("OP2KI_BEFEHLE").ok().and_then(|p| std::fs::OpenOptions::new().create(true).append(true).open(p).ok()));
    }
    FILE.with(|d| if let Some(f) = d.borrow_mut().as_mut() { let _ = writeln!(f, "{z}"); });
}

/// Rust-Erweiterung (neues Modell): Gebaeude im Aufbau? Das Original meldet zur AIProc-Zeit dafuer Aktion 0 (= moDone,
/// gemessen an Mine und Grosslabor), der Rohbau sieht also aus wie ein fertiges, beschaedigtes Gebaeude. Erkennbar am
/// eigenen ConVec mit laufendem Baubefehl an der Bauecke unten rechts der Grundflaeche (Sim: Grosslabor 149..151 x 75..77,
/// ConVec auf 152,78), eine Kachel Spiel -- ein ConVec am Nachbargebaeude steht dort nicht (1 Kachel Abstand).
pub fn in_buildup(world: &mut dyn World, z: &State, b: Id, typ: i32) -> bool {
    let lo = world.Location(b);
    let (bx, by) = (ed_x(world, z, lo), ed_y(world, z, lo));
    let r = rectangle_around(world, typ, bx, by);
    let (ex, ey) = (r.x0 + r.w, r.y0 + r.h);
    for u in world.PlayerVehicleEnum(z.player) {
        if world.GetType(u) != mapConVec || !world.IsBusy(u) || world.GetLastCommand(u) != ctMoBuild { continue; }
        let l = world.Location(u);
        let (ux, uy) = (ed_x(world, z, l), ed_y(world, z, l));
        if wrap_dx(ux - ex).abs() <= 1 && (uy - ey).abs() <= 1 { return true; }
    }
    false
}

thread_local! {
    /// angeschlossene Wachtuerme je Spieler: (Tick der Rechnung, Turm-Ids)
    static TOWER_NET: std::cell::RefCell<std::collections::HashMap<i32, (i32, Vec<Id>)>> = std::cell::RefCell::new(std::collections::HashMap::new());
}
pub fn reset_tower_net() { TOWER_NET.with(|t| t.borrow_mut().clear()); }

/// Rust: haengt der Wachturm `u` im Roehrennetz einer Kommandozentrale seines Besitzers? Flutfuellung in Engine-Kacheln
/// von den Zentralen ueber Roehrenkacheln und Gebaeudeflaechen (4 Nachbarn), je Spieler alle 100 Ticks neu.
pub fn tower_connected(world: &mut dyn World, u: Id) -> bool {
    let p = world.OwnerID(u); let t = world.Tick();
    if let Some(ja) = TOWER_NET.with(|m| m.borrow().get(&p).filter(|e| t - e.0 < 100).map(|e| e.1.contains(&u))) { return ja; }
    use std::collections::{HashMap, HashSet};
    let mut area: HashMap<(i32, i32), bool> = HashMap::new();   // Kachel -> gehoert zu einer Zentrale
    let mut towers: Vec<(Id, i32, i32)> = Vec::new();
    for &typ in BUILDING.iter() {
        for b in world.PlayerBuildingEnum(p, typ) {
            if !world.IsLive(b) { continue; }
            let l = world.Location(b);
            if typ == mapGuardPost { towers.push((b, l.x, l.y)); }
            let r = rectangle_around(world, typ, l.x, l.y);
            for y in r.y0..r.y0 + r.h { for x in r.x0..r.x0 + r.w { let e = area.entry((x, y)).or_insert(false); if typ == mapCommandCenter { *e = true; } } }
        }
    }
    let mut net: HashSet<(i32, i32)> = area.iter().filter(|e| *e.1).map(|e| *e.0).collect();
    let mut q: Vec<(i32, i32)> = net.iter().cloned().collect();
    let mut k = 0;
    while k < q.len() && net.len() < 40000 {
        let (x, y) = q[k]; k += 1;
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let n = (x + dx, y + dy);
            if net.contains(&n) { continue; }
            let c = world.GetCellType(Loc::new(n.0, n.1));
            if area.contains_key(&n) || cell_tube(world, c) { net.insert(n); q.push(n); }
        }
    }
    let an: Vec<Id> = towers.iter().filter(|&&(_, x, y)| net.contains(&(x, y))).map(|e| e.0).collect();
    let ja = an.contains(&u);
    TOWER_NET.with(|m| m.borrow_mut().insert(p, (t, an)));
    ja
}
