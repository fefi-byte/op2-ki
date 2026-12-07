//! Zustand eines KI-Spielers (alles, was zwischen den Schritten bleibt), Platz, Roehre, Anspruch.
use super::*;
use super::super::*;

/// Bauplatz (C++ struct Platz).
#[derive(Clone, Copy, Debug, Default, bytemuck::Zeroable)]
#[repr(C)]
pub struct Site {
    pub x0: i16,   // Grundflaeche oben links (Editor-Kacheln)
    pub y0: i16,   // Grundflaeche oben links (Editor-Kacheln)
    pub typ: i16,   // map_id
    pub state: i16,   // PlatzZustand
    pub convec: i32,   // unitID des ConVecs, der hier baut (0 = keiner)
    pub since: i32,   // Tick der letzten Aenderung
    pub attempts: i16,
    pub raster: i16,   // frei (frueher Rasterplatz), immer -1
}

/// Gerades Roehrenstueck (C++ struct Roehre).
#[derive(Clone, Copy, Debug, Default, bytemuck::Zeroable)]
#[repr(C)]
pub struct Tube {
    pub x1: i16,
    pub y1: i16,
    pub x2: i16,
    pub y2: i16,
    pub state: i16,   // 0 offen, 1 beauftragt, 2 fertig
    pub attempts: i16,
    pub since: i32,
}

/// Anspruch auf knappe Mittel (C++ struct Anspruch).
#[derive(Clone, Copy, Debug, Default)]
pub struct Claim { pub typ: i32, pub rank: i32, pub amount: [i32; 4], pub project: bool }

/// Zustand einer KI (C++ struct Zustand), wird mit Nullen angelegt wie g_save im Original.
#[derive(Clone, Copy, bytemuck::Zeroable)]
#[repr(C)]
pub struct State {
    pub active: i32,
    pub player: i32,
    pub ux: i32,   // Engine-Koordinate der Editor-Kachel (0,0)
    pub uy: i32,   // Engine-Koordinate der Editor-Kachel (0,0)
    pub width: i32,   // Kartengroesse in Kacheln
    pub height: i32,   // Kartengroesse in Kacheln
    pub bx: i32,   // Basismitte (Editor-Kacheln)
    pub by: i32,   // Basismitte (Editor-Kacheln)
    pub next_step: i32,
    pub next_trace: i32,
    pub next_connection: i32,
    pub research_mode: i32,   // 0: DoResearch mit techID, 1: mit Tabellenindex (kalibriert sich selbst)
    pub research_lab: i32,   // unitID des Labors, dessen Start geprueft wird
    pub research_value: i32,   // angefragtes Thema
    pub research_since: i32,
    pub kit_typ: i32,   // Bausatz, der gerade in der Fabrik entsteht (0 = keiner)
    pub kit_since: i32,
    pub kit_locked_typ: [i32; 8],   // Bausaetze, die die Fabrik (noch) nicht herstellt
    pub kit_locked_until: [i32; 8],
    pub kit_pause_until: i32,   // Fabrik hat den letzten Auftrag nicht angenommen -> kurz warten
    pub veh_typ: i32,   // Fahrzeug, das gerade in der Fahrzeugfabrik entsteht
    pub veh_since: i32,
    pub veh_pause_until: i32,
    pub messages_since: [i32; 32],   // Entprellung wiederkehrender Meldungen
    pub sites: [Site; 48],
    pub count_sites: i32,
    pub tubes: [Tube; 48],
    pub count_tubes: i32,
    pub mines_id: [i32; 4],   // unitID der Mine je MiningGroup (0 = frei)
    pub smelter_id: [i32; 4],
    pub mines_group: [Group; 4],
    pub beacon_target: i32,   // unitID der Bake, die als Naechstes erschlossen wird
    pub beacon_miner: i32,   // unitID des Miners, der gerade eine Mine baut
    pub beacon_since: i32,   // seit wann diese Bake das Ziel ist
    pub miner_since: i32,   // wann der Miner den Auftrag bekam
    /// Robo-Miner, der schon zur Bake faehrt, waehrend sie vermessen wird; Bake, zu der Lastwagen vorgefahren sind
    pub miner_before: i32,
    pub truck_before_beacon: i32,   // Bake, zu der schon Lastwagen vorgefahren sind
    pub truck_before: [i32; 2],   // die zur Mine vorgefahrenen Lastwagen (bis zur Zuteilung)
    pub beacons_x: [i32; 4],   // selbst angelegte Baken (Editor-Kacheln)
    pub beacons_y: [i32; 4],   // selbst angelegte Baken (Editor-Kacheln)
    pub count_beacons: i32,
    pub kb_x: [i16; 32],   // alle bekannten Baken (Editor-Kacheln) -- die Aufzaehler liefern keine, platzFrei braucht sie
    pub kb_y: [i16; 32],   // alle bekannten Baken (Editor-Kacheln) -- die Aufzaehler liefern keine, platzFrei braucht sie
    pub kb_n: i32,   // Anzahl, Tick der letzten Erfassung
    pub kb_status: i32,   // Anzahl, Tick der letzten Erfassung
    pub lock_beacon: [i32; 8],   // Baken, an denen keine Mine zustande kam, gesperrt bis Tick
    pub lock_until: [i32; 8],   // Baken, an denen keine Mine zustande kam, gesperrt bis Tick
    pub miner_path: i32,   // wie der Miner zum Bauen gebracht wird: 1 DoBuild, 2 BuildingGroup, 0 HFL
    pub mines_seen: i32,   // so viele Minen standen beim letzten Schritt
    pub mines_build_at: i32,
    pub mines_build: Group,   // Weg 2: die Spiel-KI setzt den Miner ein
    pub load_convec: i32,   // ConVec, der gerade an der Strukturfabrik laedt
    pub load_since: i32,   // ConVec, der gerade an der Strukturfabrik laedt
    pub target: i32,   // 0 = nur Kolonie, 1 = Satellit starten
    pub target_reached: i32,   // Tick, an dem der Satellit im All war (0 = noch nicht)
    pub space_step: i32,   // Ablauf am Spaceport, siehe raumfahrt()
    pub space_since: i32,
    pub space_attempts: i32,
    pub space_job: i32,   // was der Spaceport gerade herstellt (0 = nichts)
    pub rare_mine_id: [i32; 2],   // Seltenerz: Mine je MiningGroup
    pub rare_smelter_id: [i32; 2],
    pub rare_group: [Group; 2],
    pub rare_beacon: i32,   // Seltenerz-Bake, die erschlossen wird
    pub rare_beacon_since: i32,
    pub rare_miner: i32,
    pub rare_miner_since: i32,
    pub start_ore: i32,
    pub start_rare: i32,
    pub build: Group,
    pub build_at: i32,
    pub parked: [i32; 16],
    pub parked_reason: [i32; 16],   // 0 = Arbeiter-Rangliste, 1 = Leerlauf (nur der zustaendige Bereich weckt es)
    pub count_parked: i32,
    pub empty_id: [i32; 16],   // seit wann ein Gebaeude untaetig ist (Leerlauf-Regel)
    pub empty_since: [i32; 16],   // seit wann ein Gebaeude untaetig ist (Leerlauf-Regel)
    pub count_empty: i32,
    pub next_work: i32,
    pub morale_free: i32,   // FreeMoraleLevel schon aufgerufen?
    pub tech_notified: [u8; 512],   // abgeschlossene Forschung fuer die Spur
    pub next_tech_check: i32,   // abgeschlossene Forschung fuer die Spur
    pub factory_still: i32,   // unitID der Fahrzeugfabrik, die die KI mangels Bedarf stillgelegt hat
    pub factory_still_w: [i32; 4],   // weitere Fahrzeugfabriken, die mangels Kampfbedarf stillgelegt sind
    pub wish_workers: i32,
    pub wish_rank: i32,
    pub wish_since: i32,
    pub next_distribution: i32,   // Wissenschaftler umverteilen (wissenschaftlerVerteilen)
    pub next_scan: i32,
    pub enemy_army: i32,
    pub enemy_near: i32,
    pub enemy_bld: i32,
    pub enemy_x: i32,
    pub enemy_y: i32,
    pub enemy_factories: i32,
    pub enemy_wt: i32,
    pub enemy_best_value: i32,   // staerkstes gesehenes Feindfahrzeug (Qualitaet)
    pub enemy_best_typ: i32,   // staerkstes gesehenes Feindfahrzeug (Qualitaet)
    pub enemy_best_weapon: i32,   // staerkstes gesehenes Feindfahrzeug (Qualitaet)
    pub res_started: [i32; 4],   // gestartete Themen je Bereich (Kolonie, Ziel, Kampf, Wirtschaft) -- Kuchen anteilig
    pub emp_rocket: i32,
    pub emp_job: i32,
    pub emp_job_since: i32,
    pub emp_start: i32,
    pub emp_target_x: i32,
    pub emp_target_y: i32,
    pub deployment_x: i32,
    pub deployment_y: i32,
    pub deployment_since: i32,
    /// Wachgebiet der Basis (Editor-Kacheln x0, y0, x1, y1) und das zuletzt an die Wache gegebene
    pub guard_area: [i32; 4],
    pub guard_area_alt: [i32; 4],
    /// Geleitschutz (PAR geleit): Einsatzort der Wache und seit wann dort kein Feind mehr ist (geleitSeit 0 = daheim)
    pub escort_x: i32,
    pub escort_y: i32,
    pub escort_since: i32,
    pub escort_rest: i32,
    /// Rust (PAR parallel): Aufmarschpunkt der zweiten Angriffsgruppe (0,0 = keiner)
    pub deployment2_x: i32,
    pub deployment2_y: i32,
    pub parallel_width: i32,
    pub own_army: i32,
    pub target_count_army: i32,
    pub threat: i32,
    pub last_attack: i32,
    pub attacks: i32,
    pub enemy_notified: i32,
    pub strongest_attack: i32,   // groesste Feindarmee bisher (auf der Karte oder vor der Basis) -- Gedaechtnis zwischen den Wellen
    pub own_bld: i32,   // eigene Gebaeude beim letzten Scan (Verluste erkennen)
    pub guard: Group,
    pub guard_at: i32,
    pub guard_count: i32,
    pub enemy_pos_n: i32,
    pub enemy_pos_x: [i32; 16],
    pub enemy_pos_y: [i32; 16],
    pub enemy_min_d2: i32,
    pub enemy_nx: i32,
    pub enemy_ny: i32,
    pub own_mobile: i32,
    pub own_wt_value: i32,
    pub combat_mode: i32,   // 0 Wache, 1 Abfangen, 2 Angriff auf die Feindbasis
    pub combat_mode_since: i32,   // 0 Wache, 1 Abfangen, 2 Angriff auf die Feindbasis
    pub attack_start: i32,   // 0 Wache, 1 Abfangen, 2 Angriff auf die Feindbasis
    pub outer_id: [i32; 6],
    pub outer_x: [i32; 6],
    pub outer_y: [i32; 6],
    pub outer_attack: [i32; 6],
    pub outer_at: [i32; 6],
    pub attack_sectors: i32,
    pub next_forecast: i32,   // wann die Techbaum-Vorhersage wieder in die Spur geschrieben wird
    pub meas_ore: i32,
    pub meas_rare: i32,
    pub meas_tick: i32,
    pub inflow_ore: f64,
    pub inflow_rare: f64,
    pub waves: [i32; 8],
    pub cnt_waves: i32,
    pub wave_tip: i32,
    pub wave_start: i32,   // Beginn der letzten Welle, gemessener Abstand zwischen zwei Wellen (0 = unbekannt)
    pub waves_distance: i32,   // Beginn der letzten Welle, gemessener Abstand zwischen zwei Wellen (0 = unbekannt)
    pub enemy_en_route: i32,   // Kampfwert feindlicher Fahrzeuge ausserhalb ihrer Basis
    pub enemy_growth: f64,   // gemessener Zuwachs der Feindarmee je 1000 Ticks (gleitend)
    pub enemy_army_before: i32,
    pub target_value: i32,   // Ziel 2: Einwohnerzahl
    pub tower_share: f64,   // Anteil des Solls, den Wachtuerme decken duerfen (Rest: Fahrzeuge) -- Parameter
    pub reserve: f64,
    pub wave_own_start: i32,
    pub wave_own_min: i32,
    pub run_num: i32,
    pub next_save: i32,
    pub ore_per_route_learned: f64,
    pub loss_sum: i32,
    pub max_mov: i32,
    pub survived: i32,
    pub enemy_destroyed: i32,
    pub morale_sum: f64,
    pub morale_n: i32,
    pub enemy_pos: [i32; 192],   // Verluste nach Ort: nah an der eigenen Basis oder nicht
    pub own_pos: [i32; 192],   // Verluste nach Ort: nah an der eigenen Basis oder nicht
    pub destroyed_home: i32,   // Verluste nach Ort: nah an der eigenen Basis oder nicht
    pub lost_home: i32,   // Verluste nach Ort: nah an der eigenen Basis oder nicht
    pub bal_destroyed_home: i32,   // Verluste nach Ort: nah an der eigenen Basis oder nicht
    pub bal_lost_home: i32,   // Verluste nach Ort: nah an der eigenen Basis oder nicht
    pub gar_bay: [i32; 6],   // Garage: wer steht in welcher Bucht, wer faehrt hin
    pub gar_free: [i32; 6],   // Garage: wer steht in welcher Bucht, wer faehrt hin
    pub gar_on: i32,   // Garage: wer steht in welcher Bucht, wer faehrt hin
    pub gar_on_since: i32,   // Garage: wer steht in welcher Bucht, wer faehrt hin
    pub gar_out: i32,   // Garage: wer steht in welcher Bucht, wer faehrt hin
    pub gar_out_since: i32,   // Garage: wer steht in welcher Bucht, wer faehrt hin
    pub gar_count: i32,   // Garage: wer steht in welcher Bucht, wer faehrt hin
    pub target_emp: i32,   // EMP-Anteil der Sammelgruppe; Spinnen: wer uebernimmt wen
    pub target_emp_veh: i32,   // Rust (kampfModell): Fahrgestell der EMP-Beimischung
    pub enemy_army_home: i32,
    pub enemy_army_back: i32,   // PAR abwehrRueckkehr: Feindarmee, die vor unserer Truppe wieder daheim sein kann   // Rust (kampfModell): Kampfwert feindlicher Fahrzeuge innerhalb von 15 Kacheln um ihre Basis
    pub en_route_n: i32,   // Rust (kampfModell): Abstaende feindlicher Kampffahrzeuge zur eigenen Basis beim letzten Scan
    pub en_route_id: [i32; 128],
    pub en_route_d: [i32; 128],
    pub target_foam: i32,   // Rust: Stickyfoam-Lynx in der Sammelgruppe
    pub enemy_threat: i32,   // Rust (kampfModell): Kampfwert im Nahradius, der naeher kommt oder auf unserer Seite steht
    pub bal_over: i32,   // EMP-Anteil der Sammelgruppe; Spinnen: wer uebernimmt wen
    pub spider_target: [i32; 8],   // EMP-Anteil der Sammelgruppe; Spinnen: wer uebernimmt wen
    pub spider_id: [i32; 8],   // EMP-Anteil der Sammelgruppe; Spinnen: wer uebernimmt wen
    pub spider_cycle: i32,   // EMP-Anteil der Sammelgruppe; Spinnen: wer uebernimmt wen
    pub bal_back: i32,   // Rueckzug je Angriff; Verfolgung: gejagte Einheit
    pub bal_back_ore: i32,   // Rueckzug je Angriff; Verfolgung: gejagte Einheit
    pub hunt_target: i32,   // Rueckzug je Angriff; Verfolgung: gejagte Einheit
    pub hunt_since: i32,   // Rueckzug je Angriff; Verfolgung: gejagte Einheit
    pub hunt_cycle: i32,   // Rueckzug je Angriff; Verfolgung: gejagte Einheit
    pub bal_k: [i32; 6],   // erster Feindkontakt der Truppe: dt, Modus, nah, alle, E nah, D nah; 300 Ticks spaeter: nah, E, D
    pub bal_k2: [i32; 3],   // erster Feindkontakt der Truppe: dt, Modus, nah, alle, E nah, D nah; 300 Ticks spaeter: nah, E, D
    pub bal_k_tick: i32,   // erster Feindkontakt der Truppe: dt, Modus, nah, alle, E nah, D nah; 300 Ticks spaeter: nah, E, D
    pub bal_e: i32,   // Angriffsbilanz: erwartete Staerken, Ankunft der Truppe
    pub bal_d: i32,   // Angriffsbilanz: erwartete Staerken, Ankunft der Truppe
    pub bal_army: i32,   // Angriffsbilanz: erwartete Staerken, Ankunft der Truppe
    pub bal_contact: i32,   // Angriffsbilanz: erwartete Staerken, Ankunft der Truppe
    pub bal_first: i32,   // Angriffsbilanz: erwartete Staerken, Ankunft der Truppe
    pub bal_after: i32,   // Angriffsbilanz: erwartete Staerken, Ankunft der Truppe
    pub bal_group: i32,   // Angriffsbilanz: erwartete Staerken, Ankunft der Truppe
    pub enemy_id: [i32; 192],   // feindId: unitID | (Typ << 16) -- IDs werden schnell neu vergeben
    pub enemy_value: [i32; 192],   // feindId: unitID | (Typ << 16) -- IDs werden schnell neu vergeben
    pub cnt_enemy_id: i32,   // feindId: unitID | (Typ << 16) -- IDs werden schnell neu vergeben
    pub own_id: [i32; 192],
    pub own_value: [i32; 192],
    pub cnt_own_id: i32,
    pub second_smelter_tick: i32,
    pub lynx_free_since: i32,
    pub victory_tick: i32,   // neue Wertung
    pub defeat_tick: i32,   // neue Wertung
    pub loss_building: i32,   // neue Wertung
    pub loss_units: i32,   // neue Wertung
    pub enemy_had_base: i32,   // neue Wertung
    pub destroyed_value: i32,   // Erzwert zerstoerter Feind- bzw. verlorener eigener Einheiten
    pub lost_value: i32,   // Erzwert zerstoerter Feind- bzw. verlorener eigener Einheiten
    pub rated: i32,   // Wertung beim Lauf-Ende (WERTUNG_TICK) eingefroren
    pub lab_wish: i32,
    pub lab_value: i32,
    pub lab_for: i32,
    pub next_lab_check: i32,
    pub lab_benefit: [i32; 4],
    pub last_combat_veh: i32,
    pub last_build: i32,
    pub combat_demand_since: i32,
    pub build_urge_since: i32,
    pub group_wait: i32,   // seit wann die Startbasis hinter Auftraegen der Mitbauer in der geteilten Gruppe wartet (op2-ki#37)
    pub next_check: i32,
    pub combat_running: i32,   // 1 waehrend kampfFuehrung -- steht es beim naechsten Aufruf noch, ist sie abgestuerzt
    pub gather: Group,
    pub attack: Group,
    pub intervene: Group,   // Eingreifreserve fuer die Bereiche
    pub reserve_at: i32,   // Eingreifreserve fuer die Bereiche
    pub reserve_target: i32,   // Eingreifreserve fuer die Bereiche
    pub reserve_place: i32,   // Eingreifreserve fuer die Bereiche
    pub reserve_since: i32,   // Eingreifreserve fuer die Bereiche
    pub attack2: Group,   // zweite Angriffsgruppe: eine Gruppe fasst nur 32
    pub attack2_at: i32,   // zweite Angriffsgruppe: eine Gruppe fasst nur 32
    pub factory: Group,
    pub gather_at: i32,
    pub attack_at: i32,
    pub factory_at: i32,
    pub factory_vf: i32,
    pub factory_inside: [i32; 4],   // Fahrzeugfabriken in der Fabrikgruppe
    pub target_veh: i32,
    pub target_weapon: i32,
    pub guard_target: i32,
    pub gather_target: i32,
    pub groups_demand: i32,
    pub combat_veh_count: i32,
    pub attack_kind: i32,
    pub attack_wish: i32,
    pub attack_destroyed_start: i32,
    pub attack_lost_start: i32,
    pub last_attack_start: i32,
    pub bal_start: i32,
    pub bal_emp: i32,
    pub bal_deployment_ore: i32,
    pub bal_deployment_rare: i32,
    pub bal_enemy_wt: i32,
    pub bal_n: i32,
    pub bal_fn: i32,
    pub bal_typ: [i16; 12],
    pub bal_weapon: [i16; 12],
    pub bal_cnt: [i16; 12],
    pub bal_f_typ: [i16; 12],
    pub bal_f_weapon: [i16; 12],
    pub bal_f_cnt: [i16; 12],
    pub attack_quote: [f64; 3],   // gelernt: zerstoert / verloren je Angriffsart (gleitend)
    pub attrit_distance: i32,   // gelernt: Ticks zwischen zwei Zermuerbungsangriffen                 // je Labortyp (1 Basic, 2 Standard, 3 Advanced): wie dringend die Forschung ihn braucht
    pub attack_target: i32,   // unitID des Feindgebaeudes, das die Angriffstruppe gerade angreift
    pub open_wait_since: i32,   // seit wann ein Labor auf ein Thema der Eroeffnung wartet (0 = keines)
    pub fw_attack: i32,   // Fruehe Wehr: geschaetzter fruehester Angriff (Tick, 0 = noch nicht berechnet)
    pub enemy_potential: i32,   // was der Feind in der Reaktionszeit aufstellen koennte (Armee + Fabriken)
    pub ore_surplus: i32,   // Bilanz ohne Angriffstruppe: Erz reicht im Horizont (1) oder nicht (0)          // Bitmaske der 8 Himmelsrichtungen, aus denen Feinde an die Kolonie kamen
    pub outer_group: [Group; 6],
    /// Rust (PAR zugang): Wachgruppen an den weiteren Zugaengen (Index 0 = Hauptwache, hier 1..3), Passmitte, Rueckzug bis Tick
    pub turn_group: [Group; 4],
    pub turn_at: [i32; 4],
    pub turn_x: [i32; 4],
    pub turn_y: [i32; 4],
    pub turn_back: [i32; 4],
    /// Rust (Truppnetz): laufender Plan -- an, Ziel, Rueckzug unter planRueck x Startwert (Promille), weiter nach dem Ziel, Startwert
    pub plan_at: i32,
    pub plan_target: Id,
    pub plan_back: i32,
    pub plan_further: i32,
    pub plan_start: i32,
    /// Route: Aufmarschpunkt auf der Route (planAufX = 0: wie bisher) und die Wegpunkte danach bis vors Ziel
    pub plan_on_x: i32,
    pub plan_on_y: i32,
    pub plan_wp_n: i32,
    pub plan_wp_i: i32,
    pub plan_wp_x: [i32; 16],
    pub plan_wp_y: [i32; 16],
    /// Missionen (PAR missionen): je Platz Art (0 frei), Ort (Kacheln), Ziel, Gruppe, Phase, Beginn, Erzwert der Truppe beim
    /// Start, verlangte Kampfkraft, Wertung (x1000), letzter Befehl; gesperrte Orte (erfolglos) bis Tick; naechste Wahl
    pub miss_kind: [i32; 8],
    pub miss_x: [i32; 8],
    pub miss_y: [i32; 8],
    pub miss_target: [Id; 8],
    pub miss_group: [Group; 8],
    pub miss_group_at: [i32; 8],
    pub miss_phase: [i32; 8],
    pub miss_since: [i32; 8],
    pub miss_start: [i32; 8],
    pub miss_target_count: [i32; 8],
    pub miss_value: [i32; 8],
    pub miss_order: [i32; 8],
    pub miss_lock_x: [i32; 16],
    pub miss_lock_y: [i32; 16],
    pub miss_lock_until: [i32; 16],
    pub miss_next: i32,
    pub miss_pool: Group,
    pub miss_pool_at: i32,
    /// Lernen (PAR missionLernen): je Platz geschaetzte Abwehr beim Start und geschickte Kampfkraft (waechst mit Verstaerkung);
    /// je Missionsart Summe gemessener (aus dem Verlust zurueckgerechneter) und geschaetzter Abwehr
    pub miss_dd: [f64; 8],
    /// Forschung (PAR forschungVorrang): je Labor der Bereich des gestarteten Themas (0 Kolonie, 1 Ziel, 2 Kampf,
    /// 3 Wirtschaft, -1 Fueller/sonst)
    pub res_lab: [Id; 8],
    /// Fabrik (PAR fabrikWirtschaft): seit wann die Kampf-Sollzahlen fuer ein dringenderes Wirtschaftsfahrzeug ruhen (0 nein)
    pub econ_priority: i32,
    /// Fabrik des laufenden Wirtschaftsfahrzeug-Auftrags (PAR fabrikLaeuft)
    pub veh_vf: Id,
    pub res_lab_area: [i32; 8],
    pub miss_kw_start: [i32; 8],
    pub miss_learn_is: [f64; 8],
    pub miss_learn_exp: [f64; 8],
    /// Bausaetze zu Spielbeginn in den Buchten der Strukturfabriken: 0 noch nicht geprueft, 1 ja, 2 nein (Rust 2026-11-26).
    /// Kits in the Structure Factories' bays at the start: 0 not checked yet, 1 yes, 2 no.
    pub stock_start: i32,
    /// ConVec, der die Startbausaetze neben der BuildingGroup aufstellt (0 keiner, -1 fertig), sein Platz (Index + 1),
    /// Zeit des letzten Befehls. ConVec that sets up the starting kits beside the BuildingGroup, its site, last order.
    pub stock_cv: i32,
    pub stock_site: i32,
    pub stock_since: i32,
    /// Basen (Schritt 6.1, zustand/basis.rs): Basis 0 = die Startbasis, steht in den Feldern oben; weitere in basen[1..].
    /// anzahlBasen 0 = nur die Startbasis. aktiveBasis = die Basis, deren Felder gerade oben stehen.
    pub bases: [super::base::Base; super::base::MAX_BASES],
    pub count_bases: i32,
    pub active_base: i32,
    /// Rolle Pluenderer (kampf/pluendern.rs): Ziel des laufenden Raubzugs (0 keiner); 1 = heimkehren (kein lohnendes Folgeziel)
    pub raid_target: Id,
    pub raid_home: i32,
    /// Hauptfeind bei mehreren Gegnern (Spieler + 1, 0 = keiner): Feindbild (feindX/Y, Armee, Gebaeude, Tuerme) und
    /// Angriffsziel beziehen sich auf ihn, nicht auf den Schwerpunkt aller Gegner (Rust 2026-11-30, op2-ki#5).
    pub main_enemy: i32,
}
impl State {
    /// Alles 0 (wie die statische Speicherung in der Mission). Ohne unsafe: `Zeroable` prueft beim Bauen, dass jedes Feld
    /// mit Nullen gueltig ist (ein neues Feld mit Referenz, Enum o. ae. bricht den Bau statt still Unsinn zu liefern), und
    /// `zeroed_box` legt die Nullen direkt auf dem Heap an statt erst auf dem Stapel (op2-ki#34).
    /// All zeros (like the mission's static storage). No unsafe: `Zeroable` checks at compile time that zero is valid for
    /// every field, and `zeroed_box` allocates the zeros on the heap without a stack temporary.
    pub fn null() -> Box<State> {
        bytemuck::zeroed_box()
    }
}
