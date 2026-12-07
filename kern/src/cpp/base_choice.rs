//! Bauwahl je Basis aus ihrer Lage (op2-ki#21, Mehrbasen 2b): statt fester Baulisten je Art (frueher `zweitAuftrag` der
//! automatischen Zweitbasis und `postenSchritt`/POSTEN_LEBEN des Aussenpostens) sammelt jede Basis ausser der Startbasis ihre
//! Bedarfe als Kandidaten mit Nutzen (Rang wie planung::rang, aus ihrer Lage angepasst) und baut den wichtigsten, den das Erz
//! nach der Rangliste ueber alle Basen erlaubt (zweitbasis::zweitErz). Die Startbasis waehlt weiter mit planung::bauWahl.
//!
//! Welche Bedarfe je Basis und welche spielerweit gedeckt werden, sagt PAR `bedarfJeBasis` (Nutzerentscheid 01.12.):
//! - Modus A (0, Standard) "Kolonie spielerweit": Wohnraum, Nahrung, Labore/Forschung, Moral (Krankenhaus, Uni, Freizeit),
//!   Raumfahrt deckt der Spieler als Ganzes (die Startbasis waehlt mit der spielerweiten Lage); gebaut wird dort, wo der Zweck
//!   Platz (zwecke.rs) am hoechsten ist -- ist das eine andere Basis, bekommt sie den Bau als Auftrag (`Basis.auftragTyp`).
//!   Je Basis: Schmelzen/Minen, Tuerme, Garage, Strom (nur selbststaendige Basen mit eigener Strukturfabrik, op2-ki#9),
//!   Fahrzeug- und Strukturfabrik (Bauweise).
//! - Modus B (1) "alles je Basis": dazu deckt jede Basis Wohnraum, Nahrung und Moral fuer ihre Leute selbst. OP2 fuehrt die
//!   Bevoelkerung spielerweit; die Leute einer Basis werden aus den Arbeitern und Wissenschaftlern geschaetzt, die ihre
//!   Gebaeude brauchen (`leuteDerBasis`).
use super::*;
fn ix(t: i32) -> usize { (t.max(0) as usize).min(127) }

/// Was ein Kandidat aufzeichnet
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Was {
    /// Gebaeude im Umkreis der Basis (zweitbasis::basisBei)
    At,
    /// Wachturm zum Feind hin (zweitbasis::turmBei)
    Tower,
    /// Wachturm am Zugang ihres Gebiets (mauer::zugangTurmBei), Ort
    Access(i32, i32),
    /// Strukturfabrik per Konvoi in Etappen statt ueber die geteilte Gruppe (op2-ki#25, zweitbasis::lieferSchritt)
    Convoy,
}

/// Ein Bedarf der Basis: Typ, Nutzen (Rang, groesser = wichtiger), Erz fuer die Rechnung der Bauweise (Bauvolumen), Text
#[derive(Clone, Debug)]
pub struct Candidate { pub typ: i32, pub benefit: f64, pub ore: f64, pub what: Was, pub text: String }

impl Candidate {
    pub fn new(typ: i32, benefit: f64, ore: f64, what: Was, text: impl Into<String>) -> Candidate { Candidate { typ, benefit, ore, what, text: text.into() } }
}

/// Wichtigste zuerst; bei gleichem Nutzen bleibt die Reihenfolge des Einsammelns
pub fn sort(k: &mut Vec<Candidate>) { k.sort_by(|a, b| b.benefit.partial_cmp(&a.benefit).unwrap_or(std::cmp::Ordering::Equal)); }

/// Modus B "alles je Basis" (PAR bedarfJeBasis)?
pub fn mode_b(z: &State) -> bool { par(z.player).demand_per_base >= 0.5 }

/// Bedarf, den im Modus A der Spieler als Ganzes deckt (Kolonie: Wohnraum, Nahrung, Labore, Moral, Raumfahrt)
pub fn player_wide(typ: i32) -> bool {
    matches!(typ, mapResidence | mapReinforcedResidence | mapAdvancedResidence | mapAgridome | mapBasicLab | mapStandardLab | mapAdvancedLab
        | mapMedicalCenter | mapUniversity | mapNursery | mapRecreationFacility | mapForum | mapDIRT | mapGORF | mapSpaceport)
}

/// Bedarf, den im Modus B jede Basis fuer ihre Leute selbst deckt (Wohnraum, Nahrung, Moral ohne Uni/Kindergarten/Labore)
pub fn life_per_base(typ: i32) -> bool {
    matches!(typ, mapResidence | mapReinforcedResidence | mapAdvancedResidence | mapAgridome | mapMedicalCenter | mapRecreationFacility | mapDIRT)
}

/// Wohnarten (gezaehlt wird jede)
pub const LIVING: [i32; 3] = [mapResidence, mapReinforcedResidence, mapAdvancedResidence];

/// Leute einer Basis (Modus B): Arbeiter und Wissenschaftler, die ihre stehenden Gebaeude im Umkreis `r` um (x, y) brauchen.
/// OP2 fuehrt die Bevoelkerung spielerweit; mehr als die Kolonie hat, kann eine Basis nicht haben.
pub fn people_the_base(world: &mut dyn World, z: &State, l: &Situation, x: i32, y: i32, r: i32) -> i32 {
    let sp = z.player;
    let mut n = 0;
    for &typ in BUILDING.iter() {
        let staff = world.GetWorkersRequired(typ, sp) + world.GetScientistsRequired(typ, sp);
        if staff <= 0 { continue; }
        for u in world.PlayerBuildingEnum(sp, typ) {
            let lo = world.Location(u);
            if (ed_x(world, z, lo) - x).pow(2) + (ed_y(world, z, lo) - y).pow(2) <= r * r { n += staff; }
        }
    }
    n.min(l.people.max(0))
}

/// Gebaeude einer Sorte im Umkreis `r` um (x, y) (Wohnen: alle Wohnarten)
pub fn number_at(world: &mut dyn World, z: &State, typ0: i32, x: i32, y: i32, r: i32) -> i32 {
    let kinds: &[i32] = if LIVING.contains(&typ0) { &LIVING } else { std::slice::from_ref(&typ0) };
    let mut n = 0;
    for &a in kinds {
        for u in world.PlayerBuildingEnum(z.player, a) {
            let lo = world.Location(u);
            if (ed_x(world, z, lo) - x).pow(2) + (ed_y(world, z, lo) - y).pow(2) <= r * r { n += 1; }
        }
    }
    n
}

/// Leben einer Basis im Modus B: was ihren `leute` fehlt -- Wohnraum, Nahrung, Medizin, Freizeit, DIRT. Kapazitaeten je
/// Gebaeude aus der spielerweiten Lage (Mittel je stehendem Gebaeude), mindestens die Grundwerte des Spiels.
/// `zahl(typ)` = Gebaeude der Sorte an der Basis (stehend oder aufgezeichnet).
pub fn life_candidates(world: &mut dyn World, z: &State, l: &Situation, people: i32, number: &mut dyn FnMut(&mut dyn World, i32) -> i32) -> Vec<Candidate> {
    let mut k = Vec::new();
    if people <= 0 || standard_people(world, l) { return k; }
    let sp = z.player;
    let cost = |world: &mut dyn World, t: i32| world.GetOreCost(t, sp) as f64;
    let staff = |cap: i32, n: i32, min: i32| if n > 0 { (cap / n).max(min) } else { min };
    let houses = LIVING.iter().map(|&t| l.bld[ix(t)]).sum::<i32>();
    let living_kind = super::planning::living_typ(world, z, l);
    let living = number(world, mapResidence) * staff(l.living_space, houses, 25);
    if people + 10 > living && kit_possible(world, z, living_kind) {
        k.push(Candidate::new(living_kind, 72.0, cost(world, living_kind), Was::At, format!("Wohnraum fuer ihre Leute ({} auf {} Plaetzen)", people, living)));
    }
    // Nahrung: eine Agrarkuppel ernaehrt im Mittel so viele, wie die Kolonie je Kuppel hat (mindestens 40)
    let domes = number(world, mapAgridome);
    let per_dome = staff(l.people.max(0), l.bld[ix(mapAgridome)], 40);
    if people > domes * per_dome && kit_possible(world, z, mapAgridome) {
        k.push(Candidate::new(mapAgridome, if domes == 0 { 85.0 } else { 70.0 }, cost(world, mapAgridome), Was::At, format!("Nahrung fuer ihre Leute ({} auf {} Kuppeln)", people, domes)));
    }
    let med = number(world, mapMedicalCenter);
    if people >= 20 && people > med * staff(l.med_cap, l.bld[ix(mapMedicalCenter)], 50) && kit_possible(world, z, mapMedicalCenter) {
        k.push(Candidate::new(mapMedicalCenter, 70.0, cost(world, mapMedicalCenter), Was::At, format!("Medizin fuer ihre Leute ({})", people)));
    }
    let leisure = number(world, mapRecreationFacility);
    if people >= 30 && people > leisure * staff(l.leisure_cap, l.bld[ix(mapRecreationFacility)], 50) && kit_possible(world, z, mapRecreationFacility) {
        k.push(Candidate::new(mapRecreationFacility, 68.0, cost(world, mapRecreationFacility), Was::At, format!("Freizeit fuer ihre Leute ({})", people)));
    }
    let td = tech_for(world, mapDIRT);
    if has_tech(world, z, td) && number(world, mapDIRT) == 0 && people >= 20 && kit_possible(world, z, mapDIRT) {
        k.push(Candidate::new(mapDIRT, 60.0, cost(world, mapDIRT), Was::At, "DIRT fuer ihre Gebaeude"));
    }
    k
}

/// Basis fuer einen spielerweiten Bau (Modus A): die gegruendete Basis mit dem hoechsten Zweck Platz, wenn er hoeher ist als
/// der der Startbasis und sie eine BuildingGroup hat (eigene oder die geteilte). None = die Startbasis baut selbst.
///
/// Mit den Anlaessen des Gruendungsplaners (op2-ki#23, PAR gpAnlaesse): zaehlt zum Platz einer Basis ihr Zweck Zuflucht (die
/// Kolonie weicht vor einer Belagerung dorthin aus), und solange daheim Bauwuensche an "kein Bauplatz" scheitern (Stau), bekommt
/// eine andere Basis den Bau auch mit weniger Platz als die Startbasis (daheim geht er ja nicht): zuerst eine aus dem Anlass
/// Platzmangel, sonst die mit dem meisten Platz -- so waechst auch eine Bergbau-Basis zur Kolonie (Plan op2-ki#7).
pub fn place_for_colony(z: &State, t: i32) -> Option<usize> {
    let n = count_bases(z);
    if n < 2 || base_num(z) != 0 { return None; }
    let occasions_on = super::founding::occasions(z.player);
    let site = |k: usize| z.bases[k].purpose[super::purposes::PURPOSE_SITE] + if occasions_on && k > 0 { z.bases[k].purpose[super::purposes::PURPOSE_REFUGE] } else { 0.0 };
    // die Startbasis steht im Zustand; ihre Zwecke liegen (nicht getauscht) in z.basen[0]
    let mut best = None; let mut value = site(0);
    if occasions_on && super::founding::jam(z.player, t).is_some() { value = f64::NEG_INFINITY; }
    let value0 = value;
    for k in 1..n {
        let b = &z.bases[k];
        if b.founding != 1 || b.second <= 0 { continue; }
        // Kommandozentrale verloren (op2-ki#12): ihre Bauliste ruht bis zum Neubau -- der Auftrag bliebe liegen
        if (b.second as usize) <= super::second_base::MAX_SB && super::second_base::zb(z.player, (b.second - 1) as usize).loss > 0 { continue; }
        // im Stau: eine Basis aus dem Anlass Platzmangel zuerst, sonst die mit dem meisten Platz
        let w = site(k) + if value0 == f64::NEG_INFINITY && b.occasion == super::founding::OCCASION_SITE as i32 + 1 { 1e12 } else { 0.0 };
        if w > value { value = w; best = Some(k); }
    }
    best
}

/// Wie lange ein Auftrag fuer einen spielerweiten Bau an einer anderen Basis gilt (Ticks), bis die Startbasis wieder selbst baut
pub const JOB_APPLIES: i32 = 8000;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mode_a_splits_the_demands() {
        for t in [mapResidence, mapAgridome, mapStandardLab, mapMedicalCenter, mapUniversity, mapRecreationFacility, mapSpaceport] { assert!(player_wide(t), "{t}"); }
        for t in [mapCommonOreSmelter, mapRareOreSmelter, mapGuardPost, mapGarage, mapTokamak, mapVehicleFactory, mapStructureFactory] { assert!(!player_wide(t), "{t}"); }
        // Modus B: Wohnen, Nahrung, Moral je Basis; Uni, Kindergarten, Labore, Raumfahrt bleiben spielerweit
        for t in [mapResidence, mapAgridome, mapMedicalCenter, mapRecreationFacility] { assert!(life_per_base(t)); }
        for t in [mapUniversity, mapNursery, mapStandardLab, mapSpaceport] { assert!(!life_per_base(t)); }
    }
    #[test]
    fn sort_after_benefit() {
        let mut k = vec![Candidate::new(1, 70.0, 0.0, Was::At, "a"), Candidate::new(2, 95.0, 0.0, Was::At, "b"), Candidate::new(3, 70.0, 0.0, Was::Tower, "c")];
        sort(&mut k);
        assert_eq!(k.iter().map(|c| c.typ).collect::<Vec<_>>(), vec![2, 1, 3]);
    }
    #[test]
    fn colony_at_the_base_with_the_most_site() {
        let mut z = State::null();
        z.bases[0].purpose[super::super::purposes::PURPOSE_SITE] = 5000.0;
        let k = new_base(&mut z, BASE_SECOND, 50, 50, 1).unwrap();
        z.bases[k].founding = 1;
        z.bases[k].purpose[super::super::purposes::PURPOSE_SITE] = 3000.0;
        assert_eq!(place_for_colony(&z, 0), None);
        z.bases[k].purpose[super::super::purposes::PURPOSE_SITE] = 6000.0;
        assert_eq!(place_for_colony(&z, 0), Some(k));
        z.bases[k].founding = 0;
        assert_eq!(place_for_colony(&z, 0), None, "in Gruendung nicht");
    }
}
