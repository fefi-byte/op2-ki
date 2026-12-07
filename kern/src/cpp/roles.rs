//! Rollen (Rollen-Umbau Schritt 2, DOKU/bereiche.md): eine Rolle ist ein Typ, der den Trait `Rolle` erfuellt. Jede
//! Bereichsmethode hat als Standard den bisherigen Code; eine Rolle ueberschreibt nur, was sie anders macht -- ganz
//! (eigene Methode) oder ueber Werte und Verhaltensmerkmale. Der Takt (ablauf/schritt.rs) ruft die Bereiche nur noch
//! ueber die aktive Rolle auf, in unveraenderter Reihenfolge. Lage, Buchfuehrung und die Befehle der Mission bleiben im Takt.
//!
//! Neue Rolle: Typ anlegen, `impl Rolle`, in `nach` eintragen (Nummer = Befehl/Parameter `rolle`).
use super::*;
use super::mode::Behavior;
use super::state::Parameter;

pub trait Role {
    /// Name fuer Meldungen und die Spur
    fn name(&self) -> &'static str;

    // ---- Profil -------------------------------------------------------------------------------------------------
    /// Werte auf den Parametersatz (nach der Stufe, vor dem Missionsmodus)
    fn values(&self, _q: &mut Parameter) {}
    /// Verhaltensmerkmale (nach dem Missionsmodus)
    fn behavior(&self, _v: &mut Behavior) {}
    /// Darf die KI von sich aus angreifen? (ausser Befehl, Parameter eigeneAngriffe und Schonfrist)
    fn own_attacks(&self, _z: &State, _t: i32) -> bool { true }
    /// Gegenstoss nach einer abgewehrten Welle?
    fn counterattack(&self) -> bool { false }

    // ---- Bereiche des Takts (Reihenfolge wie in schritt) --------------------------------------------------------
    /// Gefechtsfuehrung, jeder AIProc-Aufruf (vor dem Takt)
    fn battle(&self, world: &mut dyn World, z: &mut State) { super::battle::lead(world, z); }
    /// Bau: Bausaetze, Bauauftraege der BuildingGroup
    /// Stufe Halten (Aussenposten): nur die Gruppe, ihre Plaetze und die Bauliste der Basis, keine Startbausaetze
    fn build(&self, world: &mut dyn World, z: &mut State, l: &Situation) {
        let full = stages_active(z).build == Stage::Full;
        if full { super::build::stock_check(world, z); }   // Bausaetze zu Spielbeginn? vor dem ersten Bauauftrag
        hint(world, z, "ki::bauGruppe"); build_group(world, z, l);
        if full { hint(world, z, "ki::vorrat"); super::build::stock_build_up(world, z); }   // Bausaetze, die schon in den Buchten liegen
    }
    /// Personal: Arbeiter-Rangliste, Leerlauf
    fn personal(&self, world: &mut dyn World, z: &mut State, l: &Situation, t: i32) {
        hint(world, z, "ki::arbeit"); work(world, z, l);            // Arbeiter-Rangliste: stilllegen / einschalten
        if t % 200 < CYCLE { hint(world, z, "ki::leerlauf"); idle(world, z, l); }   // untaetige Gebaeude bei Personalmangel stilllegen
    }
    /// Fahrzeugfabrik: was gebaut wird
    fn vehicles(&self, world: &mut dyn World, z: &mut State, l: &Situation) { hint(world, z, "ki::fahrzeuge"); vehicles(world, z, l); }
    /// Kampf: Rahmen (Takt, Stufe), Truppenfuehrung, Kampfplanung, Kamera, EMP-Rakete
    fn combat(&self, world: &mut dyn World, z: &mut State, l: &Situation) {
        hint(world, z, "ki::kampfFuehrung");
        if let Some(t) = super::combat::combat_start(world, z) {
            let mut troop_sit = self.troop(world, z, l, t);
            self.combat_planning(world, z, l, t, &mut troop_sit);
            super::combat::combat_end(z);
        }
        super::combat::camera(world, z);
        hint(world, z, "ki::empRakete"); emp_rocket_build(world, z, l);     // Plymouth: EMP-Rakete im Raumhafen
    }
    /// Truppenfuehrung: Gruppen, Sollzahlen, Reserve, Geleit, Rueckzug, laufenden Angriff fortfuehren
    fn troop(&self, world: &mut dyn World, z: &mut State, l: &Situation, t: i32) -> super::combat::TroopSituation {
        super::combat::troop_command(world, z, l, t)
    }
    /// Kampfplanung: Missionen oder neuer Angriff (Auftrag, Basisangriff, Zermuerben)
    fn combat_planning(&self, world: &mut dyn World, z: &mut State, l: &Situation, t: i32, troop_sit: &mut super::combat::TroopSituation) {
        super::combat::combat_planning(world, z, l, t, troop_sit);
    }
    /// Reparatur: Garage, Gebaeude
    fn repair(&self, world: &mut dyn World, z: &mut State, l: &Situation) {
        hint(world, z, "ki::garage"); garage_flow(world, z, l);
        hint(world, z, "ki::reparatur"); repair(world, z, l);          // beschaedigte Gebaeude reparieren
    }
    /// Erz: Seltenerz, Minen, Routen, Lastwagen
    /// Stufe Halten (Aussenposten): nur die Routen, seine Mine baut seine Bauliste
    fn ore(&self, world: &mut dyn World, z: &mut State, l: &Situation) {
        if stages_active(z).ore == Stage::Hold { hint(world, z, "ki::erzRouten"); super::ore::only_routes(world, z, l); return; }
        hint(world, z, "ki::seltenErz"); rare_ore(world, z, l);          // vor erz(): reserviert den Robo-Miner fuer Seltenerz
        hint(world, z, "ki::erz"); ore(world, z, l);
    }
    /// Zweite Basis
    fn second_base(&self, world: &mut dyn World, z: &mut State, l: &Situation) { super::second_base::step(world, z, l); }
    /// Verteidigung: Mauern an Paessen und Zugaengen
    fn defense(&self, world: &mut dyn World, z: &mut State) {
        super::expansion::pass_walls(world, z);
        if !super::order::script(z) { super::wall::access_step(world, z); }   // nur mit PAR.zugangMauer
    }
    /// Kolonie: Bebauungsplan
    fn colony(&self, world: &mut dyn World, z: &mut State, l: &Situation) { hint(world, z, "ki::vorplan"); super::preplan::plan(world, z, l); }
    /// Roehren: Anschluss ueber die BuildingGroup, Roehrenachsen der Bezirke
    fn tubes(&self, world: &mut dyn World, z: &mut State, l: &Situation) {
        hint(world, z, "ki::anschluss"); connection(world, z, l);
        if stages_active(z).tubes == Stage::Full { super::districts::tubes_step(world, z); }   // Missionsmodus (PAR bezirke); Aussenposten: nur Anschluesse
    }
    /// Sonderbauten: Raumhafen-Festung, Spinnen je Basis (Missionsmodus)
    fn special_buildings(&self, world: &mut dyn World, z: &mut State) {
        if !super::order::script(z) { super::districts::fortress_step(world, z); }
        // Spinnen fuer alle Basen verteilen: sieht alle Spinnen und Spinnenfabriken des Spielers
        if !super::order::script(z) { super::base_world::without_sight(|| super::second_base::spiders_step(world, z)); }
    }
    /// Forschung: Vorhersage, Laborbedarf, Selbstpruefung, Themen, Ausbildung, Wissenschaftler
    fn research(&self, world: &mut dyn World, z: &mut State, l: &Situation) {
        hint(world, z, "ki::vorhersageMelden"); forecast_notify(world, z, l);   // Techbaum-Vorhersage in die Spur (alle 10000 Ticks)
        hint(world, z, "ki::laborBedarf"); lab_demand(world, z, l);        // fehlt der Forschung ein Labor? (alle 1000 Ticks)
        hint(world, z, "ki::selbstpruefung"); self_check(world, z, l);   // Widersprueche erkennen (alle 2000 Ticks)
        hint(world, z, "ki::forschung"); research(world, z, l);
        hint(world, z, "ki::ausbildung"); training(world, z, l);        // Uni: Wissenschaftler ausbilden
        hint(world, z, "ki::wissenschaftlerVerteilen"); scientists_distribute(world, z, l);   // laufende Forschungen
    }
    /// Raumfahrt: EDWARD, Solarsatellit
    fn spaceflight(&self, world: &mut dyn World, z: &mut State, l: &Situation) {
        hint(world, z, "ki::raumfahrt"); spaceflight(world, z, l); solar_satellite(world, z, l);
    }
}

/// Die bisherige KI ohne Rolle
pub struct Standard;
impl Role for Standard { fn name(&self) -> &'static str { "keine" } }

/// Rolle aggressiv: verlangt weniger Ueberlegenheit, zermuerbt doppelt so oft, weniger Tuerme
pub struct Attacker;
impl Role for Attacker {
    fn name(&self) -> &'static str { "aggressiv" }
    fn values(&self, q: &mut Parameter) {
        q.superiority *= 0.85; q.superior_min = q.superior_min.min(0.85); q.attrit_distance *= 0.5; q.tower_share *= 0.6;
        q.attack_marge = q.attack_marge.min(-0.05);   // Zermuerben auch bei leicht negativer Bilanz
        q.gp_risk *= 0.6;                             // Gruendungsplaner (op2-ki#7): mutig
    }
}

/// Rolle defensiv: Tuerme an den Paessen und Wache am Pass; greift nur als Gegenstoss nach einer abgewehrten Welle an
pub struct Defender;
impl Role for Defender {
    fn name(&self) -> &'static str { "defensiv" }
    // der Turmanteil bleibt, damit fuer den Gegenstoss Fahrzeuge da sind
    // Gruendungsplaner (op2-ki#7): vorsichtig
    fn values(&self, q: &mut Parameter) { if q.terrain <= 0.0 { q.terrain = 1.0; } q.eng_towers = q.eng_towers.max(4.0); q.gp_risk *= 1.5; }
    fn own_attacks(&self, z: &State, t: i32) -> bool { super::mode::counterattack(z, t) }
    fn counterattack(&self) -> bool { true }
}

/// Rolle Kolonie: Ausbau statt Angriff -- Zweitbasen frueher und bis zu zwei, ein zweiter Vermesser erkundet die Baken
pub struct Colonist;
impl Role for Colonist {
    fn name(&self) -> &'static str { "Kolonie" }
    // halbe Armee genuegt, kein Erzueberschuss noetig, daheim duerfen noch zwei Plaetze offen sein
    fn values(&self, q: &mut Parameter) {
        q.second_base = q.second_base.max(1.0); q.sb_army = q.sb_army.min(0.5); q.sb_count = q.sb_count.max(2.0);
        q.sb_surplus = 0.0; q.sb_open = q.sb_open.max(2.0); q.sb_ore *= 0.5;
        // Gruendungsplaner (op2-ki#7): vorsichtig im Ort (Risiko 1,5), aber Ausbau zaehlt mehr als die Armee (Schwelle 0,75)
        q.gp_risk *= 1.5; if q.founding >= 0.5 { q.sb_benefit *= 0.75; }
    }
    fn behavior(&self, v: &mut Behavior) { v.scout = true; }
    fn own_attacks(&self, _z: &State, _t: i32) -> bool { false }
}

/// Rolle Pluenderer (Nr. 4, Probe fuer eine eigene Bereichsmethode): eigene Kampfplanung -- Ueberfaelle auf die am
/// schwaechsten bewachten Minen und Schmelzen mit kleineren Gruppen statt Basisangriff (kampf/pluendern.rs)
pub struct Plunderer;
impl Role for Plunderer {
    fn name(&self) -> &'static str { "Pluenderer" }
    fn combat_planning(&self, world: &mut dyn World, z: &mut State, l: &Situation, t: i32, troop_sit: &mut super::combat::TroopSituation) {
        super::combat::plunder(world, z, l, t, troop_sit);
    }
    /// Raubzug: nach dem zerstoerten Ziel das naechste Wirtschaftsziel oder heim, dann die Truppenfuehrung des Standards
    fn troop(&self, world: &mut dyn World, z: &mut State, l: &Situation, t: i32) -> super::combat::TroopSituation {
        super::combat::turn_continue(world, z);
        super::combat::troop_command(world, z, l, t)
    }
}

/// Rolle nach Nummer (Befehl/Parameter `rolle`): 1 aggressiv, 2 defensiv, 3 Kolonie, 4 Pluenderer, sonst die Standardrolle
pub fn after(nr: i32) -> &'static dyn Role {
    match nr {
        super::mode::ROLE_AGGRESSIVE => &Attacker,
        super::mode::ROLE_DEFENSIVE => &Defender,
        super::mode::ROLE_COLONY => &Colonist,
        4 => &Plunderer,
        _ => &Standard,
    }
}

/// Aktive Rolle des Spielers
pub fn active(z: &State) -> &'static dyn Role { after(super::mode::role(z)) }
