//! Wissen und Parameter: Parametertext lesen (parameterLaden), Ergebnis/Punkte, Verluste zaehlen, Langzeitwissen laden/speichern.
use super::*;
use super::super::*;
use super::{SCORE_TICK, SCAN_CYCLE, B_COUNT, BUILDING, OreTypeCommon, Bar3, Bar2, VariantRandom, AI_MEASUREMENT};

/// C++: void wissenPfad(char* out, int n, const char* datei)  (op2_ki.hpp:6762)
// Abweichung: der Ordner (op2::log::kiPath) kommt aus welt.dateiLesen/dateiSchreiben -- hier nur der Dateiname.
pub fn knowledge_path(world: &mut dyn World, out: &mut String, n: i32, file: &str) {
    *out = file.to_string();
}

/// Stellschraube nach Namen (fuer parameterLaden und Befehle der Mission, befehl.rs)
/// Stellschrauben, die es nicht mehr gibt (2026-11-29 aufgeraeumt): fest eingebaut mit dem Wert des Spielstands
/// (paarung, turmNetz, ... zielTreue, lernen = 0, kampfModell = 1) oder als Versuch verworfen (lkwJeMine, schwachAussen,
/// parallel als Schalter -- der Befehl parallel=1 bleibt --, bauGleichzeitig) oder ohne Wirkung (versuch, versuchWert);
/// Stufe 2: nie eingeschaltete Messschalter (moralBau ... panzerModell, truppPlan/-Risiko/-Min/-Abwehr; der Handpfad
/// von truppAbwehr heisst jetzt aussenWache).
/// Steht einer in einer Parameterdatei, wird er still angenommen und ignoriert.
pub const ABOLISHED: [&str; 51] = ["paarung", "turmNetz", "wissArbeit", "forschungVorrang", "fabrikWirtschaft", "seltenNutzen", "fabrikLaeuft", "abwehrRueckkehr", "turmRoehre", "bauReihe", "tempoWert", "panzerKlasse", "vorausBau", "eroeffFolge", "mineSeite", "startBaken", "marschSammeln", "schmelzeEroeff", "medVorrang", "wohnVorrang", "bauAbbruch", "forschKampf", "zielTreue", "lernen", "lkwJeMine", "schwachAussen", "parallel", "bauGleichzeitig", "kampfModell", "versuch", "versuchWert", "moralBau", "platzErreichbar", "bauStau", "schmelzeRisiko", "lkwWechsel", "sparFrist", "startSchmelze", "lueckeKlug", "wissAusbau", "kigaNachLynx", "schmelzeSpaet", "moralStill", "faktorNeu", "truppPlan", "truppRisiko", "truppMin", "truppAbwehr", "panzerModell", "minerVorrang", "engTurmFaktor"];

pub fn field<'a>(q: &'a mut Parameter, name: &str) -> Option<&'a mut f64> {
    Some(match name {
        "reaktion" => &mut q.reaction, "horizont" => &mut q.horizon, "ueberlegenheit" => &mut q.superiority,
        "fabrikGewinn" => &mut q.factory_gain, "reserveStart" => &mut q.reserve_start, "reserveLernrate" => &mut q.reserve_learning_rate,
        "reserveRueckgang" => &mut q.reserve_decline, "reserveMax" => &mut q.reserve_max, "turmAnteil" => &mut q.tower_share,
        "zermuerbAbstand" => &mut q.attrit_distance, "schmelzeNutzen" => &mut q.smelter_benefit, "wohnraumGrenze" => &mut q.living_space_limit,
        "freischaltWert" => &mut q.unlock_value,
        "nahRadius" => &mut q.near_radius, "heimHalten" => &mut q.home_hold, "steigerung" => &mut q.increase, "vorsorge" => &mut q.precaution,
        "seltenGewinn" => &mut q.rare_gain, "schmelzenJeMine" => &mut q.smelters_per_mine, "empSchwelle" => &mut q.emp_threshold,
        "risikoAnteil" => &mut q.risk_share, "angriffMarge" => &mut q.attack_marge, "rueckzugAb" => &mut q.retreat_ab,
        
        "gelaende" => &mut q.terrain,
        "engMin" => &mut q.eng_min,
        "engMax" => &mut q.eng_max,
        "engBreite" => &mut q.eng_width,
        "engTuerme" => &mut q.eng_towers,
        "engHinter" => &mut q.eng_behind,
        "zweitbasis" => &mut q.second_base,
        "zbMinWeg" => &mut q.sb_min_path,
        "zbNutzen" => &mut q.sb_benefit,
        "zbTuerme" => &mut q.sb_towers,
        "zbFabrik" => &mut q.sb_factory,
        "zbStruktur" => &mut q.sb_structure, "personalSpanne" => &mut q.personal_span, "bedarfJeBasis" => &mut q.demand_per_base,
        "zbFeindAbstand" => &mut q.sb_enemy_distance,
        "engDringlichkeit" => &mut q.eng_urgency,
        "engMauerBreite" => &mut q.eng_wall_width,
        "zbArmee" => &mut q.sb_army, "zbInstanz" => &mut q.sb_instance, "zbAnzahl" => &mut q.sb_count, "zbOffen" => &mut q.sb_open, "zbBedrohung" => &mut q.sb_threat, "zbFeind" => &mut q.sb_enemy, "zbErz" => &mut q.sb_ore, "zbArbeiter" => &mut q.sb_workers, "zbUeberschuss" => &mut q.sb_surplus,
        "gruendung" => &mut q.founding, "gpRisiko" => &mut q.gp_risk, "gpAnzahl" => &mut q.gp_count, "gpAnlaesse" => &mut q.gp_occasions,
        "platzFern" => &mut q.site_far,
        "roehreKachel" => &mut q.tube_tile,
        "vorplan" => &mut q.preplan, "wehrlos" => &mut q.defenseless, "welle" => &mut q.wave, "turmOhneNetz" => &mut q.tower_without_net, "mauerLinie" => &mut q.wall_line, "mauerLaenge" => &mut q.wall_length, "torBreite" => &mut q.gate_width, "torAbstand" => &mut q.gate_distance, "mauerSchub" => &mut q.wall_push, "zugangMauer" => &mut q.access_wall, "zmAbstand" => &mut q.zm_distance, "zmKlein" => &mut q.zm_small, "zmMax" => &mut q.zm_max, "zmHinter" => &mut q.zm_behind, "zmSchild" => &mut q.zm_shield, "fwAufruest" => &mut q.fw_upgrades, "fwFahrt" => &mut q.fw_trip, "fwWert" => &mut q.fw_value, "fwVorlauf" => &mut q.fw_lead_time, "fwNach" => &mut q.fw_after, "fwBedrohung" => &mut q.fw_threat, "fwVorrang" => &mut q.fw_priority, "eroeffLabor" => &mut q.open_lab, "eroeffAus" => &mut q.open_off, "turmStueckAus" => &mut q.tower_piece_off, "eroeffBis" => &mut q.open_until, "eroeffWarten" => &mut q.open_wait, "wacheRand" => &mut q.guard_rand, "wacheMax" => &mut q.guard_max, "seltenOhne" => &mut q.rare_without, "geleit" => &mut q.escort, "panzerFrueh" => &mut q.armor_early, "marschHeil" => &mut q.march_heal, "aufmarschFeind" => &mut q.deployment_enemy, "moralFest" => &mut q.morale_fixed, "moralHalten" => &mut q.morale_hold, "vorrat" => &mut q.stock, "missionsModus" => &mut q.missions_mode, "stufe" => &mut q.stage, "rolle" => &mut q.role, "eigeneAngriffe" => &mut q.own_attacks, "schonfrist" => &mut q.grace_period, "ueberlegMin" => &mut q.superior_min, "testAngriff" => &mut q.test_attack, "testStaerke" => &mut q.test_strength, "testPosten" => &mut q.test_post, "testPostenX" => &mut q.test_post_x, "testPostenY" => &mut q.test_post_y, "testPostenGroesse" => &mut q.test_post_size, "testBakeX" => &mut q.test_beacon_x, "testBakeY" => &mut q.test_beacon_y, "minenUmkreis" => &mut q.mines_radius, "minenJeSorte" => &mut q.mines_per_sort, "wacheVorBasis" => &mut q.guard_before_base, "wachePatrouille" => &mut q.guard_patrol, "wachePatrouilleTakt" => &mut q.guard_patrol_cycle, "bezirke" => &mut q.districts, "gebietAuto" => &mut q.area_auto, "kernLuft" => &mut q.core_air, "roehrenVorrang" => &mut q.tubes_priority, "roehreAnNetz" => &mut q.tube_at_net, "kigaBremse" => &mut q.kindergarten_brake, "kigaAus" => &mut q.kindergarten_off, "kigaAn" => &mut q.kindergarten_at, "missionZiel" => &mut q.mission_target, "raumhafen" => &mut q.spaceport, "spinnen" => &mut q.spiders, "aufstieg" => &mut q.rise, "mhd" => &mut q.mhd, "solar" => &mut q.solar, "zbWache" => &mut q.sb_guard, "zbWacheDruck" => &mut q.sb_guard_pressure, "zbVorrang" => &mut q.sb_priority, "marschEtappe" => &mut q.march_leg, "marschRadius" => &mut q.march_radius, "marschAnteil" => &mut q.march_share, "sparBedrohung" => &mut q.save_threat, "laserTuerme" => &mut q.laser_towers, "laserTurmAnteil" => &mut q.laser_tower_share, "laserKeinAngriff" => &mut q.laser_no_attack, "panzerBis" => &mut q.armor_until, "geleitRadius" => &mut q.escort_radius, "geleitMax" => &mut q.escort_max, "geleitUeber" => &mut q.escort_over, "fabrikErz" => &mut q.factory_ore, "fabrikAuslastung" => &mut q.factory_utilization, "schwachstelle" => &mut q.weak_spot, "zugang" => &mut q.access, "zugangGruppen" => &mut q.access_groups, "aussenWache" => &mut q.outer_guard, "wertungTick" => &mut q.score_tick, "missionen" => &mut q.missions, "missionHorizont" => &mut q.mission_horizon, "missionMax" => &mut q.mission_max, "missionRueck" => &mut q.mission_back, "missionUeberleg" => &mut q.mission_superior, "missionSieg" => &mut q.mission_victory, "missionLernen" => &mut q.mission_learn, "missionKorrUeberfall" => &mut q.mission_corr_raid, "missionKorrHalten" => &mut q.mission_corr_hold, "missionKorrEntscheidung" => &mut q.mission_corr_decision, "missionKorrAbwehr" => &mut q.mission_corr_defense, "parallelUmweg" => &mut q.parallel_detour, "parallelAbstand" => &mut q.parallel_distance, "parallelTiefe" => &mut q.parallel_depth, "moralWert" => &mut q.morale_value, "erzAusbau" => &mut q.ore_expansion,
        "turmVorne" => &mut q.tower_forward, "turmAbstand" => &mut q.tower_distance, "turmFront" => &mut q.tower_front, "turmUeberMauer" => &mut q.tower_over_wall,
        "gefecht" => &mut q.battle, "gefechtRadius" => &mut q.battle_radius, "gefechtSpiel" => &mut q.battle_game, "schaumAnteil" => &mut q.foam_share, "gefechtStellung" => &mut q.battle_position, "gefechtSperre" => &mut q.battle_lock, "gefechtAbstand" => &mut q.battle_distance, "gefechtAbstandSperre" => &mut q.battle_distance_lock,
        "gefechtReichweitePlus" => &mut q.battle_range_plus, "gefechtBedrohungWert" => &mut q.battle_threat_value, "gefechtTurmGewicht" => &mut q.battle_tower_weight, "gefechtAusweich" => &mut q.battle_evade, "gefechtBesser" => &mut q.battle_better, "gefechtRueckzugSchaden" => &mut q.battle_retreat_damage, "gefechtZielStrafe" => &mut q.battle_target_penalty, "gefechtStuetzeStrafe" => &mut q.battle_support_penalty, "gefechtWeg" => &mut q.battle_path, "vorplanWachstum" => &mut q.preplan_growth,
        "vorplanRadius" => &mut q.preplan_radius, "vorplanDicht" => &mut q.preplan_dense,
        
        "sonde" => &mut q.probe,

        _ => return None,
    })
}

/// C++: void parameterLaden(Zustand& z)  (op2_ki.hpp:6772)
// Parameter aus logs/KI-Parameter-P<n>.txt (name=wert je Zeile, # = Kommentar). Unbekannte Namen werden gemeldet.
/// Spielstand der oeffentlichen Fassung: "name=wert" je Zeile, "eden:"/"ply:" nur fuer die Fraktion
const SPIELSTAND: &str = "lernen=0\nreaktion=15000.0000\nhorizont=9233.9408\nueberlegenheit=1.2702\nfabrikGewinn=0.8052\nreserveStart=0.8000\nreserveLernrate=0.4760\nreserveRueckgang=1.0000\nreserveMax=4.0000\nturmAnteil=0.8000\nzermuerbAbstand=2000.0000\nschmelzeNutzen=1.4966\nwohnraumGrenze=98.0000\nfreischaltWert=0.5160\nnahRadius=40.0000\nheimHalten=1.6362\nsteigerung=1.5000\nvorsorge=57.4926\nschmelzenJeMine=2.0000\ngefecht=1.5\npaarung=1\nturmNetz=1\nwissArbeit=1\nfabrikErz=1\nforschungVorrang=1\nfabrikWirtschaft=1\nseltenNutzen=1\nfabrikLaeuft=1\nabwehrRueckkehr=1\nzweitbasis=1\nparallel=0\nturmRoehre=1\nbauReihe=1\nforschKampf=10\neden:tf_5401=0.3\ntempoWert=1\npanzerKlasse=1\neden:panzerFrueh=3\nmedVorrang=1\nbauAbbruch=8000\neden:sparBedrohung=200\nvorausBau=1\nzielTreue=1.5\nschmelzeEroeff=1\ngelaende=1\nmarschSammeln=1\nwohnVorrang=3\nstartBaken=1\nmineSeite=1\neroeffFolge=1\n";

pub fn parameter_load(world: &mut dyn World, z: &mut State) {
    let sp = (z.player & 7) as usize;
    let mut q = Parameter::default();
    let save = |q: &Parameter| PAR_TABLE.with(|p| p.borrow_mut()[sp] = *q);
    save(&q);
    tech_factors.with(|t| t.borrow_mut()[sp].clear());
    let mut file = format!("KI-Parameter-P{}.txt", z.player);
    let mut path = String::new();
    knowledge_path(world, &mut path, 600, &file);
    let f = world.file_read(&path);
    // Spielstand (oeffentliche Fassung): die gelernten Grundwerte und die Standard-Stellschrauben der Entwicklung
    // (daten/mission_param.txt + werkzeug/schleife/standard.txt) kommen zuerst -- Mission und Datei ueberschreiben einzelne Werte
    let text = PARAMETER_TEXT.with(|t| t.borrow()[sp].clone());
    let text = Some(format!("{}{}", SPIELSTAND, text.unwrap_or_default()));
    if f.is_none() && text.is_none() { return; }
    // naechste Zeile aus der Datei (fgets, 200) oder aus dem eingebauten Text
    // (Rust: erst der eingebaute Text, dann die Datei -- die Datei ueberschreibt einzelne Werte, statt den Satz zu ersetzen)
    let mut lines: Vec<String> = {
        let b = text.as_deref().unwrap_or("").as_bytes();
        let mut v = Vec::new();
        let mut pos = 0;
        while pos < b.len() {
            let a = pos;
            while pos < b.len() && b[pos] != b'\n' && pos - a < 200 - 2 { pos += 1; }
            let mut s = String::from_utf8_lossy(&b[a..pos]).into_owned();
            if pos < b.len() && b[pos] == b'\n' { pos += 1; }
            s.push('\n');
            v.push(s);
        }
        v
    };
    if let Some(ft) = &f { lines.extend(fgets_lines(ft, 200)); }
    let mut n = 0;
    for line in lines.iter() {
        if line.starts_with('#') || line.starts_with('\n') { continue; }
        // sscanf(zeile, "%63[^=]=%lf", name, &w) == 2
        let eq_pos = match line.find('=') { Some(i) => i, None => continue };
        if eq_pos == 0 || eq_pos > 63 { continue; }
        let mut name = &line[..eq_pos];
        // Fraktions-Praefix (Nutzer 2026-11-19: Eden anders spielen): "eden:name=wert" nur fuer Eden, "ply:name=wert" nur
        // fuer Plymouth -- beide Seiten koennen denselben Text bekommen
        if let Some(rest) = name.strip_prefix("eden:") { if !world.IsEden(z.player) { continue; } name = rest; }
        else if let Some(rest) = name.strip_prefix("ply:") { if world.IsEden(z.player) { continue; } name = rest; }
        let w = match scan_f64(&line[eq_pos..], "=") { Some(w) => w, None => continue };
        if let Some(id) = name.strip_prefix("tf_").and_then(|s| s.trim().parse::<i32>().ok()) {
            tech_factors.with(|t| t.borrow_mut()[sp].insert(id, w.max(0.0)));
            n += 1;
            continue;
        }
        let mut known = false;
        if let Some(slot) = field(&mut q, name) { *slot = w; known = true; n += 1; }
        else if ABOLISHED.contains(&name) { known = true; n += 1; }   // fest eingebaut oder verworfen: Wert ohne Wirkung
        save(&q);
        if !known { notify(world, z, "info", mapNone, z.bx, z.by, &format!("Parameter unbekannt: {}", name)); }
    }
    if f.is_none() { file = "eingebaut (Mission)".to_string(); } else if text.is_some() { file = format!("eingebaut (Mission) + {}", file); }
    // Grenzen, damit kein Satz die KI lahmlegt / sane bounds
    fn limit(v: &mut f64, lo: f64, hi: f64) { if *v < lo { *v = lo; } if *v > hi { *v = hi; } }
    limit(&mut q.reaction, 1000.0, 30000.0); limit(&mut q.horizon, 2000.0, 80000.0); limit(&mut q.superiority, 0.5, 4.0);
    limit(&mut q.factory_gain, 0.2, 1.0); limit(&mut q.reserve_start, 0.5, 4.0); limit(&mut q.reserve_learning_rate, 0.0, 2.0);
    limit(&mut q.reserve_decline, 0.5, 1.0); limit(&mut q.reserve_max, 1.0, 6.0); limit(&mut q.tower_share, 0.0, 1.0);
    limit(&mut q.attrit_distance, 1000.0, 60000.0); limit(&mut q.smelter_benefit, 0.1, 10.0); limit(&mut q.living_space_limit, 50.0, 99.0);
    limit(&mut q.unlock_value, 0.0, 2.0);
    limit(&mut q.near_radius, 8.0, 60.0); limit(&mut q.home_hold, 0.0, 4.0); limit(&mut q.increase, 1.0, 2.0); limit(&mut q.precaution, 0.0, 100.0);
    limit(&mut q.rare_gain, 0.0, 5.0); limit(&mut q.smelters_per_mine, 0.5, 2.0); limit(&mut q.emp_threshold, 0.1, 5.0);
    limit(&mut q.battle_evade, 1.0, 5.0); limit(&mut q.battle_better, 0.0, 1.0); limit(&mut q.battle_retreat_damage, 0.05, 1.0); limit(&mut q.battle_lock, 4.0, 400.0);
    limit(&mut q.tower_forward, 1.0, 20.0); limit(&mut q.tower_distance, 1.0, 5.0); limit(&mut q.tower_front, 1.0, 10.0); limit(&mut q.tower_over_wall, 0.5, 3.0);
    save(&q);
    notify(world, z, "lernen", mapNone, z.bx, z.by, &format!("{} Parameter aus {} geladen (reaktion {:.0}, ueberlegenheit {:.2}, reserveStart {:.2}, lernen {:.0})",
        n, file, q.reaction, q.superiority, q.reserve_start, 0.0));
}

/// C++: void ergebnisSchreiben(Zustand& z)  (op2_ki.hpp:6825)
// Ergebnis eines Optimierer-Laufs: logs/KI-Ergebnis-P<n>.txt (eine Zeile, wird ueberschrieben).
pub fn outcome_write(world: &mut dyn World, z: &mut State) {
    let file = format!("KI-Ergebnis-P{}.txt", z.player);
    let mut path = String::new();
    knowledge_path(world, &mut path, 600, &file);
    let lp = run_points(world, z);
    let colony_alive = if l_colony_alive(world, z) { 1 } else { 0 };
    let text = format!("tick={} punkte={} zielArt={} ziel={} zerstoert={} verloren={} maxBew={} kolonie={} sieg={} niederlage={} verlustGeb={} verlustEinh={} schmelze2={}\n",
        world.Tick(), lp, z.target, z.target_reached, z.destroyed_value, z.lost_value, z.max_mov,
        colony_alive, z.victory_tick, z.defeat_tick, z.loss_building, z.loss_units, z.second_smelter_tick);
    world.file_write(&path, &text);
}

/// C++: int laufPunkte(const Zustand& z)  (op2_ki.hpp:6849)
// Wertung eines Laufs bis WERTUNG_TICK. Ziel 3: Sieg/Niederlage je frueher desto mehr, dazu gedeckelt +-1000
// Zerstoerung gegen Verluste. Ziel 2: Anteil am Bevoelkerungsziel. Ziel 1: Satellit. Immer: Verluste, Kolonie +200.
pub fn run_points(world: &mut dyn World, z: &State) -> i32 {
    let mut p = 0;
    if z.target == 3 {
        let mut k = z.destroyed_value / 10 - z.loss_units / 40 - z.loss_building / 5;
        if k > 1000 { k = 1000; } if k < -1000 { k = -1000; }
        let time_value = |t: i32| { let score_t = score_tick(z.player); let rest = if score_t - t > 0 { score_t - t } else { 0 }; 2000 + (8000.0 * rest as f64 / SCORE_TICK as f64) as i32 };
        if z.victory_tick != 0 { return time_value(z.victory_tick) + k; }
        if z.defeat_tick != 0 { return -time_value(z.defeat_tick) + k; }
        return k;
    }
    if z.target == 2 {
        // Bevoelkerung: Anteil am Ziel, dazu die selbst angerichtete Zerstoerung und Verluste nur halb so schwer.
        let share = if z.target_value > 0 { if z.max_mov * 1000 / z.target_value > 1000 { 1000 } else { z.max_mov * 1000 / z.target_value } } else { 0 };
        p += share + z.destroyed_value / 10;
        if z.target_reached != 0 { p += (score_tick(z.player) - z.target_reached) / 200; }
        p += z.lost_value / 40;                       // gleicht den allgemeinen Abzug (/20) auf /40 aus
    } else {
        if z.target_reached != 0 { p += 1000 - z.target_reached / 200; }
        p += z.max_mov;
    }
    p -= z.lost_value / 20;
    if l_colony_alive(world, z) { p += 200; }
    p
}

/// C++: int einheitWert(UnitEx u)  (op2_ki.hpp:6879)
// Erzwert einer Einheit (mit Waffe).
pub fn unit_value(world: &mut dyn World, u: Id) -> i32 {
    let ty = world.GetType(u);
    let mut w = world.GetOreCost(ty, 0);
    let weapon = if world.IsVehicle(u) || ty == mapGuardPost { world.GetWeapon(u) } else { mapNone };
    if weapon > 0 && weapon != mapNone && weapon < 128 { w += world.GetOreCost(weapon, 0); }
    if w > 0 { w } else { 100 }
}

/// C++: void verlusteZaehlen(int* ids, int* werte, int* pos, int& anz, int& summe, int& heim, bool feind, const Zustand& z, int* summeGeb = nullptr, int* summ  (op2_ki.hpp:6886)
// Zerstoerung zaehlen: was beim naechsten Scan fehlt, wurde zerstoert; der Erzwert wird summiert.
pub fn losses_count(world: &mut dyn World, ids: &mut [i32], values: &mut [i32], pos: &mut [i32], cnt: &mut i32, sum: &mut i32, home: &mut i32, enemy: bool, z: &State, sum_bld: Option<&mut i32>, sum_unit: Option<&mut i32>) {
    let mut sum_bld = sum_bld;
    let mut sum_unit = sum_unit;
    let mut new_id = [0i32; 192];
    let mut new_value = [0i32; 192];
    let mut new_pos = [0i32; 192];
    let mut n = 0usize;
    for p in 0..world.NoPlayers() {
        if if enemy { p == z.player || world.IsAlliedTo(z.player, p) } else { p != z.player } { continue; }
        for u in world.PlayerUnitEnum(p) {
            if n >= 192 { break; }
            if !world.IsLive(u) { continue; }
            let t = world.GetType(u);
            // Robo-Miner/GeoCon verwandeln sich in Minen -- kein Verlust
            if t == mapNone || t >= 128 || t == mapTube || t == mapWall || t == mapRoboMiner || t == mapGeoCon { continue; }
            let lo = world.Location(u);
            let (ex, ey) = (ed_x(world, z, lo), ed_y(world, z, lo));
            new_pos[n] = (ex & 0xffff) | ey.wrapping_shl(16);
            new_id[n] = u | (t << 16); new_value[n] = unit_value(world, u); n += 1;   // gleiche ID mit anderem Typ = neue Einheit
        }
        // Gebaeude ausdruecklich: in der Wertung 2026-11-07 blieb der Gebaeudeverlust trotz Niederlagen immer 0 (PlayerUnitEnum).
        for &gt in BUILDING {
            for g in world.PlayerBuildingEnum(p, gt) {
                if n >= 192 { break; }
                if !world.IsLive(g) { continue; }
                let id = g | (gt << 16);
                let mut already = false; for k in 0..n { if new_id[k] == id { already = true; } }
                if already { continue; }
                let lo = world.Location(g);
                let (ex, ey) = (ed_x(world, z, lo), ed_y(world, z, lo));
                new_pos[n] = (ex & 0xffff) | ey.wrapping_shl(16);
                new_id[n] = id; new_value[n] = unit_value(world, g); n += 1;
            }
        }
    }
    for i in 0..*cnt as usize {
        let mut present = false;
        for k in 0..n { if new_id[k] == ids[i] { present = true; break; } }
        if !present {
            *sum += values[i];
            if let Some(sum_b) = sum_bld.as_mut() {
                let typ = (ids[i] >> 16) & 0xffff;
                let mut bld = false;
                if typ != mapGuardPost { for &t in BUILDING { if t == typ { bld = true; } } }
                if bld { **sum_b += values[i]; } else if let Some(sum_u) = sum_unit.as_mut() { **sum_u += values[i]; }
            }
            let x = (pos[i] & 0xffff) as i16 as i32;
            let y = pos[i] >> 16;
            if distance2(world, x, y, z.bx, z.by) <= 25 * 25 { *home += values[i]; }      // an der eigenen Basis gefallen
        }
    }
    ids[..n].copy_from_slice(&new_id[..n]); values[..n].copy_from_slice(&new_value[..n]); pos[..n].copy_from_slice(&new_pos[..n]); *cnt = n as i32;
}
