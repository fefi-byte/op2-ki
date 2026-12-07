//! Personal: Arbeiter-Rangliste (arbeitErheben), Stilllegen/Einschalten (arbeit), Leerlauf, gesperrte Bausaetze.
use super::*;
use super::super::*;
use super::{BUILDING, TECH_SPACEFLIGHT, B_TARGET};

/// Vorhaben der letzten Bauwahl (g_vorhaben[sp][0..g_nVorhaben[sp]]) und g_vorhabenTick[sp].
pub(super) fn project_list(sp: usize) -> (i32, Vec<Claim>) {
    let tick = g_project_tick.with(|v| v.borrow()[sp]);
    let n = g_n_project.with(|v| v.borrow()[sp]).max(0) as usize;
    let list = g_project.with(|v| v.borrow()[sp][..n.min(MAX_PROJECT)].to_vec());
    (tick, list)
}

/// Personal ueber alle Basen (op2-ki#10, Plan 01.12.): Prioritaet eines Gebaeudes = rang(typ) x Gewicht seiner Basis
/// (zwecke::personalGewicht, Startbasis 1). Basis eines Gebaeudes = die Kommandozentrale, an deren Roehrennetz es haengt
/// (netzBasen), sonst die naechste Basis am Ort (im Bau, Bausaetze, ausserhalb des Netzes). Mit nur einer Basis (alle
/// Gewichte 1) bleibt jeder Rang, wie er ist.
pub(super) struct BaseRank { net: Option<Vec<i8>>, g: [f64; MAX_BASES], equal: bool }

impl BaseRank {
    /// `netz`: Netz je Basis (netzBasen), falls schon gerechnet; sonst rechnet `neu` es nur, wenn ein Gewicht nicht 1 ist
    pub fn new(world: &mut dyn World, z: &State, l: &Situation, net: Option<Vec<i8>>) -> BaseRank {
        let s = par(z.player).personal_span;
        let mut g = [1.0f64; MAX_BASES];
        for k in 0..count_bases(z) { g[k] = super::super::purposes::personal_weight(z, k, s); }
        // Personal-Bilanz ueber alle Basen (op2-ki#28): fehlt dem Kolonie-Sockel der Startbasis Personal, zaehlen stehende
        // Aussenposten nur mit dem Mindestgewicht -- auch befohlene (zwecke::personalGewicht hebt sie sonst auf 1)
        if count_bases(z) > 1 && s > 0.0 && base_without_personal(world, z, l) {
            for k in 1..count_bases(z) { if z.bases[k].founding == 1 { g[k] = g[k].min(1.0 - s); } }
        }
        let equal = g.iter().all(|&x| x == 1.0);
        let net = if net.is_none() && !equal { Some(net_bases(world, z)) } else { net };
        BaseRank { net, g, equal }
    }
    /// Basis an der Editor-Kachel (x, y)
    fn base_at(z: &State, x: i32, y: i32) -> usize { super::super::purposes::next_base(z, x, y) }
    /// Basis des Gebaeudes u: Netz seiner Flaeche, sonst die naechste am Ort
    pub fn base(&self, world: &mut dyn World, z: &State, u: Id) -> usize {
        let typ = world.GetType(u);
        let lo = world.Location(u);
        let (ex, ey) = (ed_x(world, z, lo), ed_y(world, z, lo));
        if let Some(n) = &self.net {
            let r = rectangle_around(world, typ, ex, ey);
            if let Some(k) = net_base_from(z, n, &r) { return k.min(MAX_BASES - 1); }
        }
        Self::base_at(z, ex, ey)
    }
    /// Gewicht der Basis k
    pub fn weight(&self, k: usize) -> f64 { self.g[k.min(MAX_BASES - 1)] }
    fn times(r: i32, g: f64) -> i32 { if g == 1.0 { r } else { (r as f64 * g).round() as i32 } }
    /// Rang r (des Typs) fuer das Gebaeude u
    pub fn rank(&self, world: &mut dyn World, z: &State, u: Id, r: i32) -> i32 {
        if self.equal { return r; }
        let k = self.base(world, z, u);
        Self::times(r, self.weight(k))
    }
    /// Rang r fuer einen Bau an der Editor-Kachel (x, y) (Bausatz unterwegs, Platz)
    pub fn rank_at(&self, z: &State, x: i32, y: i32, r: i32) -> i32 {
        if self.equal { return r; }
        Self::times(r, self.weight(Self::base_at(z, x, y)))
    }
    /// Liegt das fertige Gebaeude ausserhalb jedes Netzes (bekommt nie Personal)? Nur mit Netz.
    pub fn outside(&self, world: &mut dyn World, z: &State, u: Id, typ: i32) -> bool {
        match &self.net {
            Some(n) if has_trim(world, typ) && typ != mapCommandCenter => {
                let lo = world.Location(u);
                let (ex, ey) = (ed_x(world, z, lo), ed_y(world, z, lo));
                let r = rectangle_around(world, typ, ex, ey);
                net_base_from(z, n, &r).is_none()
            }
            _ => false,
        }
    }
}

/// Kolonie-Sockel der Startbasis ohne Personal (op2-ki#28)? Wohnhaus (nur wenn der Wohnraum gebraucht wird, Rang ueber dem
/// Ueberschuss-Rang), Kindergarten oder Medizinisches Zentrum steht fertig und eingeschaltet da, aber ohne Arbeiter bzw.
/// Wissenschaftler, oder es ist geparkt (Grund 0), wird aber wieder gebraucht (Rang >= 50). Die Engine besetzt Wohnhaeuser fast zuletzt (Ressourcen-Prioritaet 27 von 33): mit drei Basen auf ~30
/// Arbeitern blieben die Haeuser daheim leer, der Wohnraum fiel auf 0, Moral und Geburten brachen ein, die Kolonie starb
/// (cAuto26Selten im Original).
/// Gebaeude des Kolonie-Sockels: Wohnraum, Kindergarten, Medizin (op2-ki#28)
fn is_base(typ: i32) -> bool {
    matches!(typ, t if t == mapResidence || t == mapReinforcedResidence || t == mapAdvancedResidence || t == mapNursery || t == mapMedicalCenter)
}

pub(super) fn base_without_personal(world: &mut dyn World, z: &State, l: &Situation) -> bool {
    let sp = z.player;
    for &typ in [mapResidence, mapReinforcedResidence, mapAdvancedResidence, mapNursery, mapMedicalCenter].iter() {
        let (wrk, sci) = (world.GetWorkersRequired(typ, sp), world.GetScientistsRequired(typ, sp));
        if wrk <= 0 && sci <= 0 { continue; }
        let living = typ == mapResidence || typ == mapReinforcedResidence || typ == mapAdvancedResidence;
        if living && rank(world, z, l, typ) < 50 { continue; }   // Ueberschuss: ein leeres Haus fehlt niemandem
        for u in world.PlayerBuildingEnum(sp, typ) {
            if world.GetCurAction(u) != moDone { continue; }
            // stillgelegt: zaehlt nur, wenn die Arbeiter-Rangliste es geparkt hat (Grund 0) und es wieder gebraucht wird
            let still = world.IsBusy(u);
            if still && !((0..z.count_parked as usize).any(|i| z.parked[i] == u && z.parked_reason[i] == 0) && rank(world, z, l, typ) >= 50) { continue; }
            if still || (wrk > 0 && !world.HasWorkers(u)) || (sci > 0 && !world.HasScientists(u)) {
                let lo = world.Location(u);
                if BaseRank::base_at(z, ed_x(world, z, lo), ed_y(world, z, lo)) == 0 { return true; }
            }
        }
    }
    false
}

/// C++: void arbeitErheben(const Zustand& z, Lage& l)  (op2_ki.hpp:2266)
pub fn work_survey(world: &mut dyn World, z: &State, l: &mut Situation) {
    let br = BaseRank::new(world, z, &*l, None);
    for &t in BUILDING.iter() {
        let list = world.PlayerBuildingEnum(z.player, t);
        let r0 = rank(world, z, l, t);
        let wrk = world.GetWorkersRequired(t, z.player);
        let sci = world.GetScientistsRequired(t, z.player);
        if wrk <= 0 && sci <= 0 { continue; }
        for u in list {
            let r = br.rank(world, z, u, r0);
            // Im Bau: braucht sein Personal, sobald es steht (Anspruch). Under construction: claims its staff.
            if world.GetCurAction(u) == moObjWait {
                let rn = rank_new(world, z, l, t, l.bld[t as usize] - 1);
                let rn = br.rank(world, z, u, rn);
                claim_in_addition(world, l, t, rn, wrk, sci, 0, 0, false);
                continue;
            }
            if world.GetCurAction(u) != moDone || world.IsBusy(u) { continue; } // im Bau, stillgelegt oder arbeitet
            if wrk > 0 && !world.HasWorkers(u) {
                l.wrk_missing += wrk;
                if t < 128 { l.unoccupied[t as usize] += 1; }
                claim_in_addition(world, l, t, r, wrk, 0, 0, 0, false);
                continue;
            }
            if sci > 0 && !world.HasScientists(u) {
                l.sci_missing += sci;
                if t < 128 { l.unoccupied[t as usize] += 1; }
                claim_in_addition(world, l, t, r, 0, sci, 0, 0, false);
                continue;
            }
            if wrk > 0 {
                for i in 0..=10 { if r < i * 10 { l.wrk_idleable[i as usize] += wrk; } }
            }
        }
    }
    // Bausaetze unterwegs zum Bauplatz (schon bezahlt): Personal. Kits on the way: their staff.
    for i in 0..z.count_sites as usize {
        let q = z.sites[i];
        if q.state != P_TRIP && q.state != P_BUILDS { continue; }
        let typ = q.typ as i32;
        let rn = rank_new(world, z, l, typ, l.bld[typ as usize]);
        let rn = br.rank_at(z, q.x0 as i32, q.y0 as i32, rn);
        let a = world.GetWorkersRequired(typ, z.player);
        let w = world.GetScientistsRequired(typ, z.player);
        claim_in_addition(world, l, typ, rn, a, w, 0, 0, false);
    }
    // (Bausaetze zu Plaetzen anderer Basen mit eigener Bauliste meldeten hier probeweise auch ihr Personal an -- im Pruefstand
    // weniger Erz, 858 -> 837 je 1000 Ticks, weil Wissenschaftler frueher gebunden waren; nicht uebernommen, op2-ki#10)
    // Vorhaben der letzten Bauwahl und Weck-Wunsch (Fahrzeugfabrik, Strukturfabrik). Plans and wake wishes.
    let sp = (z.player & 7) as usize;
    {
        let (vt, list) = project_list(sp);
        if world.Tick() - vt < 6000 {
            for a in list.iter() {
                claim_in_addition(world, l, a.typ, a.rank, a.amount[M_WRK], a.amount[M_SCI], a.amount[M_ORE], a.amount[M_RARE], true);
            }
        }
    }
    if let Some((n, r)) = super::super::registration::workers_wish(world, z) {
        claim_in_addition(world, l, -2, r, n, 0, 0, 0, false);
    }
    // Erwartete erste Fahrzeugfabrik: Arbeiter und Erz, sobald der Weg zum Lynx begonnen hat (sonst bildete die Uni die Arbeiter
    // aus, bevor die Bauwahl die Fabrik ueberhaupt pruefte -- Eden 2026-11-09: Uni 20 Ticks nach Forschungsbeginn, Fabrik erst 18000).
    // Expected first vehicle factory: its workers and ore are claimed as soon as the way to the Lynx has begun.
    if factory_expected(world, z, l) {
        let mut already = false;
        let (vt, list) = project_list(sp);
        if world.Tick() - vt < 6000 { for a in list.iter() { if a.typ == mapVehicleFactory { already = true; } } }
        if !already {
            let rg = rank(world, z, l, mapVehicleFactory);
            let wrk = world.GetWorkersRequired(mapVehicleFactory, z.player);
            let ore = world.GetOreCost(mapVehicleFactory, z.player);
            let rare_cost = world.GetRareOreCost(mapVehicleFactory, z.player);
            claim_in_addition(world, l, mapVehicleFactory, rg, wrk, 0, ore, rare_cost, true);
        }
    }
    // Erwartete Seltenerz-Schmelze: Arbeiter und Erz; solange das Erz fehlt, warten neue Kampffahrzeuge (Fabrikgruppe haelt ihr Soll).
    // Expected rare-ore smelter: its workers and ore; while ore is short, new combat vehicles wait.
    if rare_expected(world, z, l) {
        let mut already = false;
        let (vt, list) = project_list(sp);
        if world.Tick() - vt < 6000 { for a in list.iter() { if a.typ == mapRareOreSmelter { already = true; } } }
        if !already {
            let rg = rank(world, z, l, mapRareOreSmelter);
            let wrk = world.GetWorkersRequired(mapRareOreSmelter, z.player);
            let ore = world.GetOreCost(mapRareOreSmelter, z.player);
            let rare_cost = world.GetRareOreCost(mapRareOreSmelter, z.player);
            claim_in_addition(world, l, mapRareOreSmelter, rg, wrk, 0, ore, rare_cost, true);
        }
        l.rare_saves = l.ore < world.GetOreCost(mapRareOreSmelter, z.player);
    }
    // Neues Modell: lohnende Erzschmelze -- Arbeiter und Erz vormerken; solange das Erz fehlt, warten neue Kampffahrzeuge.
    if par(z.player).ore_expansion >= 0.5 {
        let bal = super::planning::balance(world, z, l);
        let ore_pick = super::planning::ore_choice(world, z, l, &bal);
        if ore_pick.typ == mapCommonOreSmelter && ore_pick.benefit >= par(z.player).smelter_benefit {
            let rg = rank(world, z, l, mapCommonOreSmelter);
            let wrk = world.GetWorkersRequired(mapCommonOreSmelter, z.player);
            let ore = world.GetOreCost(mapCommonOreSmelter, z.player);
            claim_in_addition(world, l, mapCommonOreSmelter, rg, wrk, 0, ore, 0, true);
            l.ore_saves = l.ore < ore;
        }
    }
    // Bauwuensche der Zweitbasen (Erz-Rangliste ueber alle Basen, op2-ki#9 Stufe 3)
    super::super::registration::ore_wishes_enter(world, z, l);
    // vormerkungen liest nur l.geb (nicht die Ausgabefelder): Kopie der Lage als Eingabe
    let copy = l.clone();
    let (mut prev_ore, mut prev_rare, mut vf) = (l.before_ore, l.before_rare, l.before_for);
    reservations(world, z, &copy, &mut prev_ore, &mut prev_rare, &mut vf);
    l.before_ore = prev_ore; l.before_rare = prev_rare; l.before_for = vf;
    // Missionsmodus: ein befohlener Aussenposten hat Vorrang -- seine Kosten sind vorgemerkt (Verteidigung unter Druck darf
    // trotzdem darauf zugreifen, bauwahl waehle)
    // Nie mehr vormerken, als das Lager neben dem teuersten Kolonie-Bau fasst (op2-ki#24): 10 600 vorgemerkt bei erzMax 10 000
    // hielten den Kindergarten dauerhaft fest (editor#7, cm03 im Original). Der Rest zaehlt nur fuer den Lager-Wunsch.
    if let Some(k) = super::super::second_base::post_waits(world, z, l) {
        let mut v = k;
        if l.ore_max > 0 {
            let reserve = [mapNursery, mapUniversity, mapResidence, mapMedicalCenter, mapAgridome].iter().map(|&t| world.GetOreCost(t, z.player)).max().unwrap_or(0);
            v = k.min((l.ore_max - reserve - l.before_ore).max(0));
            l.before_over += k - v;
        }
        super::super::registration::ore_reserve(l, v, "Aussenposten der Mission", false);
    }
    // Missionsmodus: offene Roehren vormerken -- die BuildingGroup baut eine Roehre nur mit Erz, und ohne Roehre bekam die
    // Fahrzeugfabrik kein Personal (keine Lastwagen, kein Erz: cm03 stand 200 000 Ticks still)
    if par(z.player).tubes_priority > 0.0 {
        let n = (0..z.count_tubes.max(0) as usize).filter(|&i| z.tubes[i].state == 1).count() as i32;
        if n > 0 { let k = n * world.GetOreCost(mapTube, z.player).max(1); super::super::registration::ore_reserve(l, k, "offene Roehren", true); }
    }
}


// Rust-Erweiterung (neues Modell): Erz, das beim Stilllegen von u verfaellt. Die Engine zaehlt nur laufende Schmelzen und
// Lager zur Lagergroesse (colony 0x472xxx: max = laufende Schmelzen x Lager + laufende Tanks x Lager) und kappt den Vorrat
// darauf -- eine stillgelegte einzige Schmelze loescht den ganzen Vorrat. Anteil je laufendem Lagergebaeude gleich verteilt.
pub fn ore_loss_at_still(world: &mut dyn World, z: &State, l: &Situation, u: Id) -> i32 {
    let typ = world.GetType(u);
    let (group, stock, max): (&[i32], i32, i32) = match typ {
        t if t == mapCommonOreSmelter || t == mapCommonStorage => (&[mapCommonOreSmelter, mapCommonStorage], l.ore, l.ore_max),
        t if t == mapRareOreSmelter || t == mapRareStorage => (&[mapRareOreSmelter, mapRareStorage], l.rare, l.rare_max),
        _ => return 0,
    };
    let mut n = 0;
    for &gt in group.iter() {
        for v in world.PlayerBuildingEnum(z.player, gt) {
            if world.IsLive(v) && world.GetCurAction(v) == moDone && !world.IsBusy(v) && world.HasPower(v) && world.HasWorkers(v) { n += 1; }
        }
    }
    if n == 0 { return 0; }
    let rest = max - max / n;
    if stock > rest { stock - rest } else { 0 }
}

// Arbeiter-Rangliste / worker ranking (alle 200 Ticks, eine Aenderung je Runde):
// - Ein wichtiges Gebaeude steht fertig, aber ohne Arbeiter -> das unwichtigste laufende stilllegen (DoIdle).
// - Sonst, wenn Arbeiter frei sind -> das wichtigste stillgelegte wieder einschalten (DoUnIdle).
// Idle the least important running building for a more important unstaffed one; unidle when workers free up.
/// C++: void arbeit(Zustand& z, const Lage& l)  (op2_ki.hpp:2328)
/// Wer im Personalvergleich fehlt bzw. Opfer waere: wichtigstes fertiges Gebaeude ohne Arbeiter (fehlt) bzw. ohne
/// Wissenschaftler (fehltWiss), unwichtigstes laufendes mit Arbeitern (opfer), samt Rang
pub(super) struct Personal { missing: Id, victim: Id, missing_sci: Id, r_missing: i32, r_victim: i32 }

/// C++: void arbeit(Zustand& z, const Lage& l). Je 200 Ticks hoechstens eine Massnahme. Rust 2026-11-18 aufgeteilt (Verhalten gleich).
pub fn work(world: &mut dyn World, z: &mut State, l: &Situation) {
    let t = world.Tick();
    if t < z.next_work || standard_people(world, l) { return; }
    z.next_work = t + 200;
    let sp = z.player;
    park_list_clean_up(world, z);
    if kindergarten_brake(world, z, l) { return; }
    if stuck_wake(world, z, l, sp) { return; }   // Rang x Gewicht dort mit eigenem BasisRang (selten gebraucht)
    // Strommangel: ein wichtiges Gebaeude steht ohne Strom, ein unwichtigeres laeuft -> das unwichtigere abschalten.
    // Power shortage: idle a lesser consumer.
    // Neues Modell: Anschluss aus dem Roehrennetz; ein Gebaeude ausserhalb bekommt nie Personal (Arbeiter nur im Netz einer
    // Kommandozentrale), Stilllegen fuer es waere reiner Verlust. Lager, deren Stilllegen Erz vernichtet, sind keine Opfer.
    let nb = net_bases(world, z);
    let br = BaseRank::new(world, z, l, Some(nb));
    if power_redistribute(world, z, l, sp, &br) { return; }
    let Personal { missing, victim, missing_sci, r_missing, r_victim } = personal_survey(world, z, l, sp, &br);
    if sci_for_building(world, z, sp, missing, missing_sci) { return; }
    // Arbeiter-Wunsch (z.B. Fahrzeugfabrik fuer den Seltenerz-Miner) wie ein fehlendes Gebaeude behandeln
    let wish = super::super::registration::workers_wish(world, z).is_some_and(|(n, _)| l.wrk_free < n);
    if wish_idle(world, z, missing, wish, victim, r_victim) { return; }
    // ein geparktes Sockel-Gebaeude (op2-ki#28) bekommt keine einspringenden Wissenschaftler: erst DoUnIdle, dafuer muessen Arbeiter frei sein
    if !is_parked(world, z, missing) && sci_as_workers(world, z, l, sp, missing) { return; }
    if for_missing_idle(world, z, missing, victim, r_missing, r_victim) { return; }
    if missing != 0 || wish || l.wrk_free <= 0 || z.count_parked == 0 { return; }
    parked_wake(world, z, l, sp, &br);
}

/// PAR kigaBremse (Missionsmodus; Nutzer 2026-11-22: "Bei Ueberschuss einfach Kindergarten abschalten"): leben mehr als 95 %
/// so viele Menschen wie Wohnraum da ist oder sinkt die Nahrung, werden die Kindergaerten stillgelegt (geparkt, Grund 3);
/// unter 85 % und ohne Nahrungsverlust wieder ein. Vorher wuchs die Bevoelkerung ueber Wohnraum und Nahrung hinaus und
/// verhungerte (cm03: 1745 Menschen bei 1400 Wohnplaetzen, Nahrung -440).
pub(super) fn kindergarten_brake(world: &mut dyn World, z: &mut State, l: &Situation) -> bool {
    if par(z.player).kindergarten_brake < 0.5 { return false; }
    // erst, wenn die Basis steht (mindestens 100 Wohnplaetze): am Anfang gibt es keinen Wohnraum, und ohne Kindergarten waechst
    // keine Generation nach -- die Kolonie starb aus
    // Nutzer 2026-11-22: "Sobald mehr als 20 Arbeiter frei sind, soll der Kindergarten ausgestellt werden, und erst wieder
    // angehen, wenn die freien Arbeiter unter 15 fallen." Dazu bleibt er aus, solange mehr Menschen als Wohnplaetze da sind
    // oder die Nahrung sinkt und knapp wird (sonst Hungersnot).
    let (m, w) = (l.people, l.living_space);
    let tight = m >= w || (l.food_net < 0 && l.food < m * 20);
    let (off, on_at) = super::super::mode::kindergarten_thresholds(z);   // Parameter kigaAus/kigaAn, im Editor per Befehl einstellbar
    let over = w >= 100 && (l.wrk_free > off || tight);
    let under = w < 100 || (l.wrk_free < on_at && !tight);
    if over && (z.count_parked as usize) < 16 {
        if let Some(u) = world.PlayerBuildingEnum(z.player, mapNursery).into_iter().find(|&u| world.GetCurAction(u) == moDone && !world.IsBusy(u)) {
            world.DoIdle(u);
            let n = z.count_parked as usize; z.parked[n] = u; z.parked_reason[n] = 3; z.count_parked += 1;
            let lo = world.Location(u); let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
            notify(world, z, "arbeit", mapNursery, x, y, &format!("Kindergarten stillgelegt: {} Arbeiter frei, {} Menschen bei {} Wohnplaetzen, Nahrung netto {}", l.wrk_free, m, w, l.food_net));
            return true;
        }
    }
    if under {
        if let Some(i) = (0..z.count_parked as usize).find(|&i| z.parked_reason[i] == 3) {
            let u = z.parked[i];
            world.DoUnIdle(u);
            let n = z.count_parked as usize - 1;
            z.parked[i] = z.parked[n]; z.parked_reason[i] = z.parked_reason[n]; z.count_parked -= 1;
            let lo = world.Location(u); let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
            notify(world, z, "arbeit", mapNursery, x, y, &format!("Kindergarten wieder ein: {} Arbeiter frei, {} Menschen bei {} Wohnplaetzen", l.wrk_free, m, w));
            return true;
        }
    }
    false
}

/// Liste bereinigen: zerstoerte oder schon wieder laufende Gebaeude entfernen
pub(super) fn park_list_clean_up(world: &mut dyn World, z: &mut State) {
    let mut k = 0usize;
    for i in 0..z.count_parked as usize {
        let u: Id = z.parked[i];
        if world.IsLive(u) && world.IsBusy(u) && world.GetCurAction(u) == moDone {
            z.parked_reason[k] = z.parked_reason[i]; z.parked[k] = z.parked[i]; k += 1;
        }
    }
    z.count_parked = k as i32;
}

/// Haengende Stilllegungen: ein Gebaeude steht stillgelegt da, ohne dass die KI es geparkt hat. Erneut einschalten.
/// Stuck idle: re-issue DoUnIdle for buildings idle without being parked by the AI.
pub(super) fn stuck_wake(world: &mut dyn World, z: &mut State, l: &Situation, sp: i32) -> bool {
    for &typ in BUILDING.iter() {
        // Nur Gebaeude, die Strom UND Personal brauchen. Only buildings needing power and staff.
        if world.GetPowerRequired(typ, sp) <= 0 || (world.GetWorkersRequired(typ, sp) <= 0 && world.GetScientistsRequired(typ, sp) <= 0) { continue; }
        for u in world.PlayerBuildingEnum(sp, typ) {
            if world.GetCurAction(u) != moDone || !world.IsBusy(u) || world.HasPower(u) || world.HasWorkers(u) { continue; }
            if u == z.factory_still { continue; }
            let mut further_still = false;
            for i in 0..MAX_VF { if z.factory_still_w[i] == u { further_still = true; } }
            if further_still { continue; }
            let mut parked_here = false;
            for i in 0..z.count_parked as usize { if z.parked[i] == u { parked_here = true; } }
            if parked_here { continue; }
            // Basis aufgegeben (op2-ki#12): stillgelegt lassen, bis dort wieder eine Kommandozentrale steht
            if super::super::second_base::given_up_still(world, z, u) { continue; }
            let r0 = rank(world, z, l, typ);
            let br = BaseRank::new(world, z, l, None);
            let rr = br.rank(world, z, u, r0);
            if l.wrk_free - claimed(world, l, M_WRK as i32, rr + 1, -1) < world.GetWorkersRequired(typ, sp) { continue; } // DoUnIdle wirkt nur mit genug Arbeitern
            world.DoUnIdle(u);
            let lo = world.Location(u);
            let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
            notify(world, z, "arbeit", typ, x, y, "hing stillgelegt (nicht geparkt) -- erneut eingeschaltet");
            return true;
        }
    }
    false
}

/// Strommangel: ein wichtiges Gebaeude steht ohne Strom, ein unwichtigeres laeuft -> das unwichtigere abschalten
pub(super) fn power_redistribute(world: &mut dyn World, z: &mut State, l: &Situation, sp: i32, br: &BaseRank) -> bool {
    if z.count_parked < 16 {
        let (mut without, mut path): (Id, Id) = (0, 0);
        let (mut r_without, mut r_path) = (-1, 1000);
        for &typ in BUILDING.iter() {
            if world.GetPowerRequired(typ, sp) <= 0 || typ == mapCommandCenter { continue; }
            let r0 = rank(world, z, l, typ);
            for u in world.PlayerBuildingEnum(sp, typ) {
                if !world.IsLive(u) || world.GetCurAction(u) != moDone || world.IsBusy(u) { continue; }
                let r = br.rank(world, z, u, r0);
                if !world.HasPower(u) { if r > r_without { r_without = r; without = u; } }
                else if r < r_path && typ != mapGuardPost && !(ore_loss_at_still(world, z, l, u) > 0) { r_path = r; path = u; } // Tuerme halten die Kolonie, sie bleiben an
            }
        }
        if without != 0 && path != 0 && r_path + 5 < r_without {
            world.DoIdle(path);
            let n = z.count_parked as usize;
            z.parked_reason[n] = 0;
            z.parked[n] = path; z.count_parked += 1;
            let wt = world.GetType(path);
            let lo = world.Location(path);
            let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
            let ot = world.GetType(without);
            let on = name(world, ot);
            notify(world, z, "arbeit", wt, x, y, &format!("stillgelegt (Rang {}) -- Strom fuer {} (Rang {})", r_path, on, r_without));
            return true;
        }
    }
    false
}

/// Wichtigstes fertiges Gebaeude ohne Arbeiter (bzw. ohne Wissenschaftler) und unwichtigstes laufendes mit Arbeitern
pub(super) fn personal_survey(world: &mut dyn World, z: &mut State, l: &Situation, sp: i32, br: &BaseRank) -> Personal {
    let (mut missing, mut victim, mut missing_sci): (Id, Id, Id) = (0, 0, 0);
    let (mut r_missing, mut r_victim, mut r_missing_sci) = (-1, 1000, -1);
    for &typ in BUILDING.iter() {
        let wrk_n = world.GetWorkersRequired(typ, sp);
        let sci_n = world.GetScientistsRequired(typ, sp);
        if wrk_n <= 0 && sci_n <= 0 { continue; }
        let r0 = rank(world, z, l, typ);
        for u in world.PlayerBuildingEnum(sp, typ) {
            if world.GetCurAction(u) != moDone || world.IsBusy(u) { continue; } // im Bau, stillgelegt oder arbeitet
            let outside = br.outside(world, z, u, typ);
            // Rang x Gewicht der Basis (op2-ki#10): ersetzt den Sonderweg der zweiten Basis (+30 und nie stilllegen, aus cm03)
            let r = br.rank(world, z, u, r0);
            if wrk_n > 0 && !world.HasWorkers(u) { if r > r_missing && !outside { r_missing = r; missing = u; } }
            else if sci_n > 0 && !world.HasScientists(u) { if r > r_missing_sci && !outside { r_missing_sci = r; missing_sci = u; } }
            else if wrk_n > 0 && r < r_victim && typ != mapCommandCenter && !(ore_loss_at_still(world, z, l, u) > 0) { r_victim = r; victim = u; }
        }
    }
    // Geparkter Kolonie-Sockel der Startbasis (op2-ki#28): ein Haus, das als Ueberschuss stillgelegt wurde, ist wieder noetig,
    // aber die freien Arbeiter reichen nicht zum Wecken (geparktesWecken weckt nur mit freien Arbeitern) -- es zaehlt wie ein
    // fertiges Gebaeude ohne Arbeiter, damit ein unwichtigeres laufendes Platz macht. Danach weckt geparktesWecken es.
    for i in 0..z.count_parked as usize {
        if z.parked_reason[i] != 0 { continue; }
        let u: Id = z.parked[i];
        let typ = world.GetType(u);
        if !is_base(typ) { continue; }
        let wrk_n = world.GetWorkersRequired(typ, sp);
        if wrk_n <= 0 || l.wrk_free >= wrk_n || world.GetPowerRequired(typ, sp) > l.power_free { continue; }
        let lo = world.Location(u);
        if BaseRank::base_at(z, ed_x(world, z, lo), ed_y(world, z, lo)) != 0 { continue; }
        let r0 = rank(world, z, l, typ);
        let r = br.rank(world, z, u, r0);
        if r >= 50 && r > r_missing { r_missing = r; missing = u; }
    }
    Personal { missing, victim, missing_sci, r_missing, r_victim }
}

/// Gebaeude ohne Wissenschaftler: die unwichtigste laufende Forschung gibt welche ab (Personal geht vor Forschung)
pub(super) fn sci_for_building(world: &mut dyn World, z: &mut State, sp: i32, missing: Id, missing_sci: Id) -> bool {
    if missing_sci != 0 && missing == 0 {
        let mut source: Id = 0;
        let (mut g_q, mut a_q) = (99, 0);
        let lab_types = [mapBasicLab, mapStandardLab, mapAdvancedLab];
        for &lt in lab_types.iter() {
            for lab in world.PlayerBuildingEnum(sp, lt) {
                if !world.IsLive(lab) { continue; } // gerade zerstoert
                let cur_topic = world.GetLabCurrentTopic(lab);
                let cnt = world.GetLabScientistCount(lab);
                if cur_topic <= 0 || cnt <= 1 { continue; }
                let i2 = if cur_topic < world.GetTechCount() { cur_topic } else { tech_index(world, cur_topic) };
                let g = if i2 >= 0 { let id = super::research::tech_info(world, i2).id; topic_group(world, id) } else { 0 };
                if g < g_q || (g == g_q && cnt > a_q) { g_q = g; a_q = cnt; source = lab; }
            }
        }
        if source != 0 {
            let ft = world.GetType(missing_sci);
            let mut give = world.GetScientistsRequired(ft, sp);
            if give > a_q - 1 { give = a_q - 1; }
            world.SetLabScientistCount(source, a_q - give);
            world.RecalculateValues(sp);
            let lo = world.Location(missing_sci);
            let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
            notify(world, z, "arbeit", ft, x, y, &format!("ohne Wissenschaftler -- Forschung im Labor gibt {} ab (Personal vor Forschung)", give));
            return true;
        }
    }
    false
}

/// Fuer Wuensche (z.B. Fahrzeugfabrik fuer den Seltenerz-Miner) nur Unwichtiges stilllegen (Rang < 50)
pub(super) fn wish_idle(world: &mut dyn World, z: &mut State, missing: Id, wish: bool, victim: Id, r_victim: i32) -> bool {
    if missing == 0 && wish && victim != 0 && r_victim < 50 && r_victim + 5 < z.wish_rank && z.count_parked < 16 {
        world.DoIdle(victim);
        let n = z.count_parked as usize;
        z.parked_reason[n] = 0;
        z.parked[n] = victim; z.count_parked += 1;
        let ot = world.GetType(victim);
        let lo = world.Location(victim);
        let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
        notify(world, z, "arbeit", ot, x, y,
              &format!("stillgelegt (Rang {}), Arbeiter fuer einen Wunsch (Rang {}, {} Arbeiter)", r_victim, z.wish_rank, z.wish_workers));
        return true;
    }
    false
}

/// Rust (PAR wissArbeit, Nutzer 2026-11-17): fehlen einem Gebaeude Arbeiter, gibt die unwichtigste laufende Forschung
/// Wissenschaftler ab -- die Engine setzt freie Wissenschaftler selbst als Arbeiter ein. Erst danach wird stillgelegt.
pub(super) fn sci_as_workers(world: &mut dyn World, z: &mut State, l: &Situation, sp: i32, missing: Id) -> bool {
    if missing != 0 {
        let ft = world.GetType(missing);
        let need = world.GetWorkersRequired(ft, sp) - l.wrk_free.max(0) - l.sci_free.max(0);
        if need > 0 {
            let mut source: Id = 0;
            let (mut g_q, mut a_q) = (99, 0);
            for &lt in [mapBasicLab, mapStandardLab, mapAdvancedLab].iter() {
                for lab in world.PlayerBuildingEnum(sp, lt) {
                    if !world.IsLive(lab) { continue; }
                    let cur_topic = world.GetLabCurrentTopic(lab);
                    let cnt = world.GetLabScientistCount(lab);
                    if cur_topic <= 0 || cnt <= 1 { continue; }
                    let i2 = if cur_topic < world.GetTechCount() { cur_topic } else { tech_index(world, cur_topic) };
                    let g = if i2 >= 0 { let id = super::research::tech_info(world, i2).id; topic_group(world, id) } else { 0 };
                    if g < g_q || (g == g_q && cnt > a_q) { g_q = g; a_q = cnt; source = lab; }
                }
            }
            if source != 0 {
                let give = need.min(a_q - 1);
                world.SetLabScientistCount(source, a_q - give);
                world.RecalculateValues(sp);
                let lo = world.Location(missing);
                let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
                notify(world, z, "arbeit", ft, x, y, &format!("ohne Arbeiter -- Forschung gibt {} Wissenschaftler ab, die als Arbeiter einspringen (statt Stilllegen)", give));
                return true;
            }
        }
    }
    false
}

/// Fuer ein wichtigeres Gebaeude ohne Arbeiter das unwichtigste laufende stilllegen
pub(super) fn for_missing_idle(world: &mut dyn World, z: &mut State, missing: Id, victim: Id, r_missing: i32, r_victim: i32) -> bool {
    if missing != 0 && victim != 0 && r_victim + 5 < r_missing && z.count_parked < 16 {
        world.DoIdle(victim);
        let n = z.count_parked as usize;
        z.parked_reason[n] = 0;
        z.parked[n] = victim; z.count_parked += 1;
        let ot = world.GetType(victim);
        let lo = world.Location(victim);
        let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
        let ft = world.GetType(missing);
        let fname = name(world, ft);
        notify(world, z, "arbeit", ot, x, y, &format!("stillgelegt (Rang {}), Arbeiter fuer {} (Rang {})", r_victim, fname, r_missing));
        return true;
    }
    false
}

/// Wichtigstes stillgelegtes, das mit den freien Arbeitern laufen kann, wieder einschalten
pub(super) fn parked_wake(world: &mut dyn World, z: &mut State, l: &Situation, sp: i32, br: &BaseRank) {
    let (mut best, mut r_best) = (-1i32, -1);
    for i in 0..z.count_parked as usize {
        if z.parked_reason[i] != 0 { continue; } // Leerlauf: weckt der zustaendige Bereich
        let u: Id = z.parked[i];
        let ut = world.GetType(u);
        let r0 = rank(world, z, l, ut);
        let r = br.rank(world, z, u, r0);
        if world.GetPowerRequired(ut, sp) > l.power_free { continue; } // erst, wenn Strom da ist
        let free = l.wrk_free - claimed(world, l, M_WRK as i32, r + 1, -1);
        if world.GetWorkersRequired(ut, sp) <= free && r > r_best { r_best = r; best = i as i32; }
    }
    if best < 0 { return; }
    let b = best as usize;
    let u: Id = z.parked[b];
    world.DoUnIdle(u);
    let ut = world.GetType(u);
    let lo = world.Location(u);
    let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
    notify(world, z, "arbeit", ut, x, y, &format!("wieder eingeschaltet (Rang {}, {} Arbeiter frei)", r_best, l.wrk_free));
    z.count_parked -= 1;
    let n = z.count_parked as usize;
    z.parked[b] = z.parked[n]; z.parked_reason[b] = z.parked_reason[n];
}

/// C++: bool istGeparkt(const Zustand& z, int id)  (op2_ki.hpp:2479)
pub fn is_parked(world: &mut dyn World, z: &State, id: i32) -> bool {
    for i in 0..z.count_parked as usize { if z.parked[i] == id { return true; } }
    false
}

/// C++: void leerlaufWecken(Zustand& z, int id, const char* warum)  (op2_ki.hpp:2484)
pub fn idle_wake(world: &mut dyn World, z: &mut State, id: i32, why: &str) {
    for i in 0..z.count_parked as usize {
        if z.parked[i] != id { continue; }
        let u: Id = id;
        let ut = world.GetType(u);
        let needs = world.GetWorkersRequired(ut, z.player);
        if world.GetNumAvailableWorkers(z.player) < needs {
            // DoUnIdle wirkt nur mit genug freien Arbeitern -> Wunsch an die Rangliste, geparkt lassen
            super::super::registration::workers_request(world, z, needs, 70);
            return;
        }
        world.DoUnIdle(u);
        let ut2 = world.GetType(u);
        let lo = world.Location(u);
        let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
        notify(world, z, "arbeit", ut2, x, y, &format!("wieder eingeschaltet: {}", why));
        // Leerlauf-Zaehler zuruecksetzen (sonst gilt es sofort wieder als "seit langem untaetig")
        for j in 0..z.count_empty as usize {
            if z.empty_id[j] == id {
                z.count_empty -= 1;
                let n = z.count_empty as usize;
                z.empty_id[j] = z.empty_id[n]; z.empty_since[j] = z.empty_since[n];
                break;
            }
        }
        z.count_parked -= 1;
        let n = z.count_parked as usize;
        z.parked[i] = z.parked[n]; z.parked_reason[i] = z.parked_reason[n];
        return;
    }
}

/// C++: void leerlauf(Zustand& z, const Lage& l)  (op2_ki.hpp:2505)
pub fn idle(world: &mut dyn World, z: &mut State, l: &Situation) {
    if standard_people(world, l) { return; }
    let t = world.Tick();
    let shortage = l.wrk_free <= 0 || l.wrk_missing > 0 || l.sci_missing > 0;
    // Untaetige Gebaeude erfassen
    let mut ids = [0i32; 16];
    let mut since = [0i32; 16];
    let mut n = 0usize;
    let types = [mapBasicLab, mapStandardLab, mapAdvancedLab, mapStructureFactory, mapSpaceport];
    for &typ in types.iter() {
        for u in world.PlayerBuildingEnum(z.player, typ) {
            if world.GetCurAction(u) != moDone || world.IsBusy(u) || is_parked(world, z, u) { continue; } // arbeitet / im Bau / geparkt
            // Mit bekanntem Feind bleibt die Strukturfabrik an: Tuerme und Schmelzen muessen sofort nachgebaut werden koennen
            if typ == mapStructureFactory && z.threat > 0 { continue; }
            if typ == mapStructureFactory {
                let mut open = false;
                for i in 0..z.count_sites as usize { if z.sites[i].state == P_TRIP || z.sites[i].state == P_BUILDS { open = true; } }
                let mut kits = false;
                for bay in 0..6 { let k = world.GetFactoryCargo(u, bay); if k > 0 && k != mapNone { kits = true; } }
                if open || kits { continue; }
                // Auftraege der belieferten Zweitbasen in derselben Gruppe (op2-ki#35) brauchen ihre Bausaetze: nicht untaetig
                if shared_open(z, -1) > 0 { continue; }
            }
            if super::super::second_base::not_start(&*world, z, u) { continue; }   // Strukturfabrik der zweiten Basis
            // ein befohlener Posten wartet auf Bausaetze aus ihr (op2-ki#26)
            if typ == mapStructureFactory && super::super::second_base::needs_build_kit(z) { continue; }
            if typ == mapSpaceport && z.target == 1 && z.target_reached == 0 && has_tech(world, z, TECH_SPACEFLIGHT) { continue; } // gleich gebraucht
            if typ == mapSpaceport && !world.IsEden(z.player) && has_tech(world, z, 12201) { continue; } // baut EMP-Raketen
            if (typ == mapBasicLab || typ == mapStandardLab || typ == mapAdvancedLab) && world.GetLabCurrentTopic(u) > 0 { continue; }
            // Ein Labor, das die Forschung braucht, ist nicht "untaetig" -- es wartet auf Wissenschaftler
            if (typ == mapStandardLab || typ == mapAdvancedLab) && z.lab_benefit[if typ == mapAdvancedLab { 3 } else { 2 }] > 0 { continue; }
            // merke(u)
            if n < 16 {
                let mut s0 = t;
                for i in 0..z.count_empty as usize { if z.empty_id[i] == u { s0 = z.empty_since[i]; } }
                ids[n] = u; since[n] = s0; n += 1;
            }
        }
    }
    for i in 0..n { z.empty_id[i] = ids[i]; z.empty_since[i] = since[i]; }
    z.count_empty = n as i32;
    if !shortage || z.count_parked >= 16 { return; }
    for i in 0..n {
        if t - since[i] < IDLE_TICKS { continue; }
        let u: Id = ids[i];
        world.DoIdle(u);
        let g = z.count_parked as usize;
        z.parked_reason[g] = 1;
        z.parked[g] = u; z.count_parked += 1;
        let ut = world.GetType(u);
        let lo = world.Location(u);
        let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
        notify(world, z, "arbeit", ut, x, y, &format!("Leerlauf seit {} Ticks bei Personalmangel -- stillgelegt", t - since[i]));
        return; // eins je Runde
    }
}

/// C++: bool kitGesperrt(const Zustand& z, int typ)  (op2_ki.hpp:2556)
pub fn kit_locked(world: &mut dyn World, z: &State, typ: i32) -> bool {
    let t = world.Tick();
    for i in 0..8 { if z.kit_locked_typ[i] == typ && z.kit_locked_until[i] > t { return true; } }
    false
}

/// C++: void kitSperren(Zustand& z, int typ, int dauer)  (op2_ki.hpp:2561)
pub fn kit_lock(world: &mut dyn World, z: &mut State, typ: i32, duration: i32) {
    let mut free = 0usize;
    for i in 0..8 { if z.kit_locked_until[i] < z.kit_locked_until[free] { free = i; } }
    z.kit_locked_typ[free] = typ;
    z.kit_locked_until[free] = world.Tick() + duration;
}
