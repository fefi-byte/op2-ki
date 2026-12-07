//! Hauptablauf: start() beim Missionsstart, schritt() je TAKT (Reihenfolge aller Bereiche), Buchfuehrung (Ziel, Verluste, Sieg, Zufluss).
use super::*;
use super::super::*;
use super::super::base_world::for_each_base_in;
use super::{SCORE_TICK, SCAN_CYCLE, B_COUNT, BUILDING, OreTypeCommon, Bar3, Bar2, VariantRandom, AI_MEASUREMENT};

/// C++: void start(Zustand& z, int spieler, LOCATION ursprung, int breite, int hoehe, int x, int y, bool ausruestung, int ziel = 1, int startStufe = 0, int zi  (op2_ki.hpp:7016)
// Einmal in InitProc. `ursprung` = Engine-Koordinate der Editor-Kachel (0,0), z.B. MkXY(1, 1).
// `ziel`: 1 = EDWARD-Satellit ins All schicken (Standard), 0 = nur die Kolonie aufbauen.
// `startStufe`: Umfang der Startausruestung (siehe startausruestung()).
pub fn start(world: &mut dyn World, z: &mut State, player: i32, origin: Loc, width: i32, height: i32, x: i32, y: i32, equipment: bool, target: i32, start_stage: i32, target_value: i32) {
    z.sites = [Site::default(); 48];
    z.tubes = [Tube::default(); 48];
    z.active = 1; z.player = player;
    z.bases = [Base::null(); MAX_BASES]; z.count_bases = 0; z.active_base = 0;   // nur die Startbasis (Schritt 6.1)
    super::super::mode::reset(z);
    super::super::order::reset(z);
    parameter_load(world, z);                             // Stellschrauben (Standard oder KI-Parameter-P<n>.txt)
    super::super::mode::apply(world, z);              // Missionsmodus: Stufe und Rolle auf den Parametersatz
    z.ux = origin.x; z.uy = origin.y;
    z.width = width; z.height = height;
    set_wrap(width);                                   // Weltkarte: Umlauf in x (op2-ki#50)
    z.bx = x; z.by = y;
    z.next_step = world.Tick() + step_offset(player); z.next_trace = 0;   // Versatz je Spieler (op2-ki#47)
    // DoResearch nimmt den Tabellenindex. DoResearch takes the table index.
    z.research_mode = 1; z.research_lab = 0;
    z.kit_typ = 0; z.veh_typ = 0; z.count_sites = 0; z.count_tubes = 0;
    z.kit_pause_until = 0; z.veh_pause_until = 0;
    for i in 0..8 { z.kit_locked_typ[i] = 0; z.kit_locked_until[i] = 0; }
    for i in 0..32 { z.messages_since[i] = 0; }
    for i in 0..MAX_MINES { z.mines_id[i] = 0; z.smelter_id[i] = 0; }
    z.beacon_target = 0; z.beacon_miner = 0; z.beacon_since = 0; z.miner_since = 0; z.count_beacons = 0;
    z.miner_path = 1; z.mines_seen = 0; z.mines_build_at = 0;
    z.kb_n = 0; z.kb_status = 0;
    for i in 0..8 { z.lock_beacon[i] = 0; z.lock_until[i] = 0; }
    z.load_convec = 0; z.load_since = 0;
    z.target = target; z.target_reached = 0;
    // Missionsmodus: Ziel aus der Mission (Parameter missionZiel, spaeter Editor-Befehl), z.B. 1 Satellit -> Raumhafen
    if par(player).mission_target > 0.0 { z.target = par(player).mission_target as i32; }
    z.space_step = 0; z.space_since = 0; z.space_attempts = 0; z.space_job = 0;
    for i in 0..2 { z.rare_mine_id[i] = 0; z.rare_smelter_id[i] = 0; }
    z.rare_beacon = 0; z.rare_beacon_since = 0; z.rare_miner = 0; z.rare_miner_since = 0;
    z.build_at = 0; z.next_connection = 0;
    z.count_parked = 0; z.next_work = 0; z.count_empty = 0;
    z.tech_notified = [0; 512]; z.next_tech_check = 0;
    z.morale_free = 0; z.next_distribution = 0; z.factory_still = 0;
    for i in 0..MAX_VF { z.factory_still_w[i] = 0; z.factory_inside[i] = 0; }
    super::super::registration::reset(z);
    z.next_scan = 0; z.enemy_army = 0; z.enemy_near = 0; z.enemy_bld = 0; z.enemy_x = 0; z.enemy_y = 0;
    z.enemy_best_value = 0; z.enemy_best_typ = 0; z.enemy_best_weapon = 0;
    for i in 0..4 { z.res_started[i] = 0; }
    z.emp_rocket = 0; z.emp_job = 0; z.emp_job_since = 0; z.emp_start = 0; z.emp_target_x = 0; z.emp_target_y = 0;
    z.deployment_x = 0; z.deployment_y = 0; z.deployment_since = 0;
    z.enemy_factories = 0; z.enemy_wt = 0; z.own_army = 0; z.target_count_army = 0; z.threat = 0;
    z.last_attack = 0; z.attacks = 0; z.enemy_notified = 0; z.guard_at = 0; z.guard_count = 0;
    z.strongest_attack = 0; z.own_bld = 0;
    z.enemy_pos_n = 0; z.enemy_min_d2 = 1 << 30; z.enemy_nx = 0; z.enemy_ny = 0; z.own_mobile = 0; z.own_wt_value = 0;
    z.combat_mode = 0; z.combat_mode_since = 0; z.attack_start = 0;
    z.attack_sectors = 0; z.next_forecast = 0;
    z.meas_ore = 0; z.meas_rare = 0; z.meas_tick = 0; z.inflow_ore = 0.0; z.inflow_rare = 0.0;
    for i in 0..8 { z.waves[i] = 0; }
    z.cnt_waves = 0; z.wave_tip = 0; z.ore_surplus = 0; z.wave_start = 0; z.waves_distance = 0;
    z.enemy_en_route = 0; z.enemy_growth = 0.0; z.enemy_army_before = 0; z.tower_share = par(z.player).tower_share; z.reserve = par(z.player).reserve_start; z.wave_own_start = 0; z.wave_own_min = 0; z.run_num = 0; z.next_save = 0;
    z.ore_per_route_learned = 0.0; z.loss_sum = 0; z.max_mov = 0; z.survived = 0; z.enemy_destroyed = 0;
    z.morale_sum = 0.0; z.morale_n = 0;
    z.second_smelter_tick = 0; z.lynx_free_since = 0; z.victory_tick = 0; z.defeat_tick = 0; z.loss_building = 0; z.loss_units = 0; z.enemy_had_base = 0;
    z.cnt_enemy_id = 0; z.cnt_own_id = 0; z.destroyed_value = 0; z.lost_value = 0; z.rated = 0; z.destroyed_home = 0; z.lost_home = 0;
    z.lab_wish = 0; z.lab_value = 0; z.lab_for = 0; z.next_lab_check = 0;
    for i in 0..4 { z.lab_benefit[i] = 0; }
    z.last_combat_veh = 0; z.last_build = 0; z.combat_demand_since = 0; z.build_urge_since = 0; z.group_wait = 0; z.next_check = 0; z.combat_running = 0;
    z.gather_at = 0; z.attack_at = 0; z.factory_at = 0; z.factory_vf = 0;
    z.attack2_at = 0; z.reserve_at = 0; z.reserve_target = 0; z.reserve_place = -2; z.reserve_since = 0;
    z.target_veh = 0; z.target_weapon = 0; z.guard_target = 0; z.gather_target = 0; z.groups_demand = 0; z.combat_veh_count = 0;
    z.attack_kind = 0; z.attack_wish = 0; z.attack_destroyed_start = 0; z.attack_lost_start = 0; z.last_attack_start = 0;
    z.bal_start = 0; z.bal_n = 0; z.bal_fn = 0; z.bal_back = 0; z.bal_back_ore = 0; z.hunt_target = 0; z.hunt_since = 0; z.hunt_cycle = 0;
    z.target_emp = 0; z.bal_over = 0; z.spider_cycle = 0; for i in 0..8 { z.spider_target[i] = 0; z.spider_id[i] = 0; }
    z.gar_on = 0; z.gar_on_since = 0; z.gar_out = 0; z.gar_out_since = 0; z.gar_count = 0; for i in 0..6 { z.gar_bay[i] = 0; z.gar_free[i] = 0; }
    z.bal_e = 0; z.bal_d = 0; z.bal_army = 0; z.bal_contact = 0; z.bal_first = 0; z.bal_after = -1; z.bal_k_tick = 0;
    for i in 0..6 { z.bal_k[i] = -1; } for i in 0..3 { z.bal_k2[i] = -1; } z.bal_group = 0; z.bal_destroyed_home = 0; z.bal_lost_home = 0;
    for i in 0..3 { z.attack_quote[i] = 1.0; }
    z.attrit_distance = par(z.player).attrit_distance as i32; z.attack_target = 0; z.enemy_potential = 0;
    for i in 0..6 { z.outer_id[i] = 0; z.outer_x[i] = 0; z.outer_y[i] = 0; z.outer_attack[i] = 0; z.outer_at[i] = 0; }
    z.start_ore = world.Ore(player); z.start_rare = world.RareOre(player);
    let mut p = Buffer::default();
    p.f(&format!("{{\"t\":{},\"art\":\"start\",\"p\":{},\"breite\":{},\"hoehe\":{},\"bx\":{},\"by\":{},\"ux\":{},\"uy\":{},\"eden\":{},\"ziel\":{},\"startStufe\":{}}}",
        world.Tick(), player, width, height, x, y, z.ux, z.uy, if world.IsEden(player) { 1 } else { 0 }, target, start_stage));
    p.write(world);
    z.target_value = if target_value > 0 { target_value } else { 500 };
    { notify(world, z, "lernen", mapNone, z.bx, z.by, "Langzeit-Wissen aus (lernen=0) -- Lauf mit festen Parametern"); }
    if equipment {
        start_equipment(world, z, x, y, start_stage);
        // PAR startBaken (2026-11-21): die Baken vor der Startbasis erfassen -- sonst kennt platzFrei sie noch nicht und setzt ein
        // Gebaeude auf den Minenplatz (ml2_31 Platz 1: Robo-Miner kam nie an die Bake, keine Mine, Platz 1 verlor 16 von 16)
        if start_stage >= 3 { super::ore::beacons_capture(world, z, 0); }
        if start_stage >= 3 { base_build_up(world, z); }
        beacons_secure(world, z);
    }
}

/// C++: void messung(Zustand& z)  (op2_ki.hpp:7103)
// Nur im Messbuild (-DKI_MESSUNG): ein fertiges Agridome bei Tick ~9000 stilllegen (DoIdle) und bei
// ~10600 wieder einschalten (DoUnIdle).
pub fn measurement(world: &mut dyn World, z: &mut State) {
    let mut id = MEASUREMENT_ID.with(|s| *s.borrow());
    let t = world.Tick();
    if id == 0 && t >= 9000 {
        for u in world.PlayerBuildingEnum(z.player, mapAgridome) {
            if world.GetCurAction(u) != moDone || world.IsBusy(u) { continue; }
            id = u;
            MEASUREMENT_ID.with(|s| *s.borrow_mut() = id);
            let lo = world.Location(u);
            let (lx, ly) = (ed_x(world, z, lo), ed_y(world, z, lo));
            let txt = format!("vor DoIdle: Aktion {}, Strom {}, Arbeiter {}, stillgelegt {}",
                world.GetCurAction(u), if world.HasPower(u) { 1 } else { 0 }, if world.HasWorkers(u) { 1 } else { 0 }, world.GetNumIdleBuildings(z.player));
            notify(world, z, "messung", mapAgridome, lx, ly, &txt);
            world.DoIdle(u);
            break;
        }
        return;
    }
    if id == 0 { return; }
    let u: Id = id;
    if !world.IsLive(u) { return; }
    if t % 200 == 3 || (t >= 10600 && t < 10620) {
        let lo = world.Location(u);
        let (lx, ly) = (ed_x(world, z, lo), ed_y(world, z, lo));
        let txt = format!("Agridome {}: Aktion {}, beschaeftigt {}, Strom {}, Arbeiter {}, stillgelegt {}, Arbeiter frei {}",
            id, world.GetCurAction(u), if world.IsBusy(u) { 1 } else { 0 }, if world.HasPower(u) { 1 } else { 0 }, if world.HasWorkers(u) { 1 } else { 0 },
            world.GetNumIdleBuildings(z.player), world.GetNumAvailableWorkers(z.player));
        notify(world, z, "messung", mapAgridome, lx, ly, &txt);
    }
    if t >= 10600 && t < 10620 {
        world.DoUnIdle(u);
        let lo = world.Location(u);
        let (lx, ly) = (ed_x(world, z, lo), ed_y(world, z, lo));
        notify(world, z, "messung", mapAgridome, lx, ly, "DoUnIdle gegeben");
    }
}

/// C++: void schritt(Zustand& z)  (op2_ki.hpp:7139)
// Jeden AIProc-Aufruf; arbeitet intern im Takt. (Der Hook fremdSchritt entfaellt hier.)
/// Ein KI-Schritt (alle TAKT Ticks): Lage erheben, Gegner scannen, Buchfuehrung, dann die Bereiche der Reihe nach --
/// Arbeit, Fahrzeuge, Kampf, Garage, Reparatur, Erz, Bebauungsplan, Roehren, Forschung, Ausbildung, Raumfahrt, Spur.
/// Rust 2026-11-18: Buchfuehrung in eigene Funktionen (Verhalten gleich).
pub fn step(world: &mut dyn World, z: &mut State) {
    if z.active == 0 { return; }
    let t = world.Tick();
    // Gefechtsfuehrung (Rust): jeder AIProc-Aufruf, solange gekaempft wird
    g_strength_player.with(|v| v.set(z.player));
    let role = super::super::roles::active(z);   // die Bereiche laufen ueber die aktive Rolle (rollen.rs)
    role.battle(world, z);
    if t < z.next_step { return; }
    z.next_step = t + CYCLE;
    hint(world, z, "ki::anfang");
    super::super::net_source::once_notify(world, z);    // Herkunft + Hash von Netzen und Parametern (op2-ki#32)
    g_strength_player.with(|v| v.set(z.player));
    // Moral freigeben: der Codegen setzt am Ende von InitProc ForceMoraleGood fuer alle Spieler.
    morale_release(world, z);
    let mut l = Situation::default();
    hint(world, z, "ki::erhebe"); survey(world, z, &mut l);
    super::expansion::world_view(world, z, &l);   // Messung (Rust), einmal je Spieler beim ersten Schritt
    start_stock_store(world, z, &mut l);
    hint(world, z, "ki::karteScannen"); map_scan(world, z);          // Gegner-Lagebild (alle SCAN_TAKT Ticks)
    target_check(world, z, &l, t);
    statistics(world, z, &l, t);
    losses_and_victory(world, z, t);
    score_and_save(world, z, t);
    inflow_measure(world, z, &l, t);
    hint(world, z, "ki::arbeitErheben"); work_survey(world, z, &mut l);      // nach dem letzten erhebe(): Arbeiter-Rangliste und Vormerkungen
    z.ore_surplus = if balance(world, z, &l).bottleneck_ore <= 0 { 1 } else { 0 };
    // Bereiche ueber die Rolle (Standard = bisheriger Code, Reihenfolge unveraendert). Was einer Basis gehoert, laeuft je
    // Basis (zustand/basis.rs) nach ihren Bereichsstufen und sieht die Welt durch ihre BasisWelt (basiswelt.rs): mit mehreren
    // Basen nur ihre Einheiten (Schritt 6.3/6.4). Personal, Kampf und das Gruenden sind spielerweit; die Mauern an den
    // Zugaengen plant die Startbasis fuer alle Basen (sieht dafuer alles).
    let off = Stage::Off;
    // Lage je Basis (op2-ki#15): mit einer automatischen Zweitbasis zaehlt jede Basis ihre eigenen Gebaeude (lageJeBasis)
    for_each_base_in(world, z, |world, z, _| if stages_active(z).build != off { let base_sit = situation_per_base(world, z, &l); role.build(world, z, base_sit.as_ref().unwrap_or(&l)) });
    role.personal(world, z, &l, t);
    for_each_base_in(world, z, |world, z, _| if stages_active(z).vehicles != off { let base_sit = situation_per_base(world, z, &l); role.vehicles(world, z, base_sit.as_ref().unwrap_or(&l)) });
    role.combat(world, z, &l);
    for_each_base_in(world, z, |world, z, _| {
        let st = stages_active(z);
        if st.repair == off && st.ore == off { return; }
        let base_sit = situation_per_base(world, z, &l); let base_sit = base_sit.as_ref().unwrap_or(&l);
        if st.repair != off { role.repair(world, z, base_sit); }
        if st.ore != off { role.ore(world, z, base_sit); }
    });
    role.second_base(world, z, &l);
    for_each_base_in(world, z, |world, z, _| {
        let st = stages_active(z);
        if st.defense != off { super::super::base_world::without_sight(|| role.defense(world, z)); }
        if st.colony == off && st.tubes == off && st.special_buildings == off { return; }
        let base_sit = situation_per_base(world, z, &l); let base_sit = base_sit.as_ref().unwrap_or(&l);
        if st.colony != off { role.colony(world, z, base_sit); }
        if st.tubes != off { role.tubes(world, z, base_sit); }
        if st.special_buildings != off { role.special_buildings(world, z); }
    });
    super::order::step(world, z, &l);   // Befehle der Mission: Fahrzeuge der Phase, Phase fertig, Angriffsstand
    role.research(world, z, &l);
    role.spaceflight(world, z, &l);
    if t >= z.next_trace {
        z.next_trace = t + TRACE_CYCLE;
        // Zwecke je Basis (op2-ki#8): nur Gewichte fuer Personal/Verteidigung/Aufgabe, aendern hier nichts am Spiel
        hint(world, z, "ki::zwecke"); super::super::purposes::purposes_compute(world, z); super::super::purposes::trace_bases(world, z);
        hint(world, z, "ki::spur"); trace(world, z, &l);
        data::situation(world, z, &l);   // Datensammler (OP2KI_DATEN), nur beobachten
        if world.Tick() % 1000 < TRACE_CYCLE { hint(world, z, "ki::lkwDiagnose"); truck_diagnose(world, z); }
    }
    if AI_MEASUREMENT { measurement(world, z); }
    hint(world, z, "ende");
    // op2::crash::g_hinweis = nullptr entfaellt
}

/// Moral freigeben: der Codegen setzt am Ende von InitProc ForceMoraleGood fuer alle Spieler
pub(super) fn morale_release(world: &mut dyn World, z: &mut State) {
    // PAR moralFest: die feste Moral der Mission (ForceMoraleGood, 75) bleibt -- wie die Mehrspieler-Option "stabile Moral"
    if z.morale_free == 0 && (super::planning::morale_fixed_active(world, z) || par(z.player).morale_hold >= 0.5) { z.morale_free = 1; notify(world, z, "info", mapNone, z.bx, z.by, "Moral bleibt fest auf 75 (stabile Moral wie im Mehrspieler)"); return; }
    if z.morale_free == 0 {
        world.FreeMoraleLevel(z.player);
        z.morale_free = 1;
        let ml = world.MoraleLevel(z.player);
        notify(world, z, "info", mapNone, z.bx, z.by, &format!("Moral freigegeben (FreeMoraleLevel), Stufe jetzt {}", ml));
        // (tempo::faktor-Meldung entfaellt)
    }
}

/// Startvorrat einlagern, sobald es Lagerplatz gibt (siehe Zustand::startErz); danach Lage neu erheben
pub(super) fn start_stock_store(world: &mut dyn World, z: &mut State, l: &mut Situation) {
    if z.start_ore > 0 && l.ore_max > 0 {
        let new = if z.start_ore < l.ore_max { z.start_ore } else { l.ore_max };
        if new > l.ore { world.SetOre(z.player, new); }
        notify(world, z, "info", mapCommonOreSmelter, z.bx, z.by, &format!("Startvorrat eingelagert: {} Erz (Lager {})", new, l.ore_max));
        z.start_ore = 0;
        hint(world, z, "ki::erhebe"); survey(world, z, l);
    }
    if z.start_rare > 0 && l.rare_max > 0 {
        let new = if z.start_rare < l.rare_max { z.start_rare } else { l.rare_max };
        if new > l.rare { world.SetRareOre(z.player, new); }
        notify(world, z, "info", mapRareOreSmelter, z.bx, z.by, &format!("Startvorrat eingelagert: {} Seltenerz (Lager {})", new, l.rare_max));
        z.start_rare = 0;
        hint(world, z, "ki::erhebe"); survey(world, z, l);
    }
}

/// Bevoelkerungsziel bzw. Gegner vernichtet: Ziel erreicht
pub(super) fn target_check(world: &mut dyn World, z: &mut State, l: &Situation, t: i32) {
    if z.target_reached == 0 && z.target == 2 && z.target_value > 0 && l.people >= z.target_value {
        z.target_reached = t;
        notify(world, z, "ziel", mapResidence, z.bx, z.by, &format!("ZIEL ERREICHT: {} Einwohner (Ziel {})", l.people, z.target_value));
        world.log_line(&format!("Aufbau-KI Spieler {}: ZIEL ERREICHT -- {} Einwohner (Tick {})", z.player, l.people, t));
    }
    if z.target_reached == 0 && z.target == 3 && z.enemy_notified != 0 && z.enemy_bld == 0 {
        z.target_reached = t;
        notify(world, z, "ziel", mapNone, z.bx, z.by, "ZIEL ERREICHT: Gegner vernichtet");
        world.log_line(&format!("Aufbau-KI Spieler {}: ZIEL ERREICHT -- Gegner vernichtet (Tick {})", z.player, t));
    }
}

/// Einmal je 200 Ticks: hoechste Bevoelkerung, zweite Schmelze, Moral-Mittel, Feind vernichtet
pub(super) fn statistics(world: &mut dyn World, z: &mut State, l: &Situation, t: i32) {
    if t % 200 < CYCLE {                                    // einmal je 200 Ticks (Versatz-unabhaengig, Duell 8)
        if l.people > z.max_mov { z.max_mov = l.people; }
        if z.second_smelter_tick == 0 && l.bld[mapCommonOreSmelter as usize] >= 2 { z.second_smelter_tick = t; }
        z.morale_sum += morale_number(world, z) as f64; z.morale_n += 1;
        if z.enemy_destroyed == 0 && z.enemy_notified != 0 && z.enemy_bld == 0 { z.enemy_destroyed = t; }
    }
}

/// Verluste zaehlen (auch nach der Wertung: die Angriffsquoten lernen daraus); Sieg/Niederlage, wenn Kommandozentrale und
/// Strukturfabrik weg sind
pub(super) fn losses_and_victory(world: &mut dyn World, z: &mut State, t: i32) {
    if t % SCAN_CYCLE < CYCLE {
        hint(world, z, "ki::verlusteZaehlen");
        // Abweichung (Borrow): z als Kopie fuer die Lesezugriffe (spieler, bx, by, ux, uy -- werden hier nicht veraendert)
        let zk: State = *z;
        losses_count(world, &mut z.enemy_id, &mut z.enemy_value, &mut z.enemy_pos, &mut z.cnt_enemy_id, &mut z.destroyed_value, &mut z.destroyed_home, true, &zk, None, None);
        let zk: State = *z;
        losses_count(world, &mut z.own_id, &mut z.own_value, &mut z.own_pos, &mut z.cnt_own_id, &mut z.lost_value, &mut z.lost_home, false, &zk,
            Some(&mut z.loss_building), Some(&mut z.loss_units));
        // Sieg/Niederlage: Kommandozentrale und Strukturfabrik weg. Einmal gesetzt, bleibt es.
        if t <= score_tick(z.player) {
            let mut enemy_base = false;
            let mut own_base = false;
            for q in 0..world.NoPlayers() {
                let f = q != z.player && !world.IsAlliedTo(z.player, q);
                if !f && q != z.player { continue; }
                let mut present = false;
                for u in world.PlayerBuildingEnum(q, mapCommandCenter) { if world.IsLive(u) { present = true; } }
                for u in world.PlayerBuildingEnum(q, mapStructureFactory) { if world.IsLive(u) { present = true; } }
                if f { enemy_base = enemy_base || present; } else { own_base = present; }
            }
            if enemy_base { z.enemy_had_base = 1; }
            if z.victory_tick == 0 && z.defeat_tick == 0 && z.enemy_had_base != 0 && !enemy_base {
                z.victory_tick = t; outcome_write(world, z); notify(world, z, "lernen", mapNone, z.bx, z.by, &format!("SIEG bei Tick {}", t));
            }
            if z.victory_tick == 0 && z.defeat_tick == 0 && t > 500 && !own_base {
                z.defeat_tick = t; outcome_write(world, z); notify(world, z, "lernen", mapNone, z.bx, z.by, &format!("NIEDERLAGE bei Tick {}", t));
            }
        }
    }
}

/// Wertung bei WERTUNG_TICK, Wissen alle 5000 Ticks speichern
pub(super) fn score_and_save(world: &mut dyn World, z: &mut State, t: i32) {
    if z.rated == 0 && t >= score_tick(z.player) {
        z.rated = 1;
        let lp = run_points(world, z);
        notify(world, z, "lernen", mapNone, z.bx, z.by, &format!("Wertung bei Tick {}: {} Punkte (Ziel {} {}, zerstoert {}, verloren {}, hoechstens {} Einwohner)",
            score_tick(z.player), lp, z.target, if z.target_reached != 0 { "erreicht" } else { "offen" }, z.destroyed_value, z.lost_value, z.max_mov));
        hint(world, z, "ki::wissenSpeichern"); outcome_write(world, z);
    }
    if t >= z.next_save && z.rated == 0 { hint(world, z, "ki::wissenSpeichern"); outcome_write(world, z); z.next_save = t + 5000; }
}

/// Zufluss messen: Netto-Aenderung des Vorrats je 1000 Ticks, gleitend gemittelt. Bei vollem Lager zaehlt die Messung nicht.
pub(super) fn inflow_measure(world: &mut dyn World, z: &mut State, l: &Situation, t: i32) {
    if t - z.meas_tick >= 200 {
        if z.meas_tick != 0 {
            let f = 1000.0 / (t - z.meas_tick) as f64;
            let delta = l.ore - z.meas_ore;
            let ds = l.rare - z.meas_rare;
            if l.ore < l.ore_max { z.inflow_ore = z.inflow_ore * 0.95 + delta as f64 * f * 0.05; }
            if l.rare < l.rare_max { z.inflow_rare = z.inflow_rare * 0.95 + ds as f64 * f * 0.05; }
        }
        z.meas_ore = l.ore; z.meas_rare = l.rare; z.meas_tick = t;
    }
}
