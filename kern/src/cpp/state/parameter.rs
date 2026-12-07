//! Parameter (PAR): alle Stellschrauben mit Doku und Standardwert.
use super::*;
use super::super::*;

/// Stellschrauben je Spieler (C++ struct Parameter, Standardwerte wie dort).
#[derive(Clone, Copy, Debug)]
pub struct Parameter {
    /// Ticks, die die KI zum Nachruesten braucht (Feindwachstum, Fabrikentscheidung)
    pub reaction: f64,
    /// Planungshorizont der Rohstoffbilanz
    pub horizon: f64,
    /// so viel staerker muss die Truppe fuer Basis- und Zielangriff sein
    pub superiority: f64,
    /// weitere Fahrzeugfabrik, wenn die Aufruestung danach hoechstens so lange dauert
    pub factory_gain: f64,
    /// Reserve auf die Feindarmee zu Beginn
    pub reserve_start: f64,
    /// Anstieg der Reserve je Anteil verlorenen Kampfwerts in einem Gefecht
    pub reserve_learning_rate: f64,
    /// Faktor nach einem Gefecht ohne Verluste
    pub reserve_decline: f64,
    /// Deckel der Reserve
    pub reserve_max: f64,
    /// Anteil des Solls, den Wachtuerme decken duerfen
    pub tower_share: f64,
    /// Ticks zwischen Zermuerbungsangriffen (Start)
    pub attrit_distance: f64,
    /// Mindestnutzen (beseitigter Engpass / Kosten) fuer Schmelze bzw. Seltenerz-Schmelze
    pub smelter_benefit: f64,
    /// Auslastung in %, ab der Wohnraum dringlich ist und kein Haus ueberzaehlig
    pub living_space_limit: f64,
    /// Anteil am Nutzen der Techniken, die eine Technik freischaltet
    pub unlock_value: f64,
    /// Feind-Kampfeinheiten so nah an der Basismitte = Angriff auf die Kolonie
    pub near_radius: f64,
    /// Faktor auf das, was beim Angriff daheim bleiben muss
    pub home_hold: f64,
    /// jeder Angriff soll so viel staerker sein als der letzte (Eskalation)
    pub increase: f64,
    /// EMP-Rakete, wenn die gelaehmte Abwehr >= Schwelle x Kosten der Rakete (in Kampfwert)
    pub emp_threshold: f64,
    /// neue Erzmine, sobald so viele Schmelzen je Mine stehen (und Erz fehlt); 2 = Mine voll
    pub smelters_per_mine: f64,
    /// Militaerforschung mindestens, solange ein Feind bekannt und kein Kampffahrzeug erforscht ist
    pub precaution: f64,
    /// Seltenerz-Schmelze bauen und betreiben, sobald Fahrzeuge mit Seltenerz so viel mehr Kampfkraft je Erz bringen (0.25 = +25 %)
    pub rare_gain: f64,
    /// Anteil der Wache, der beim Angriff mindestens mitfaehrt
    pub risk_share: f64,
    /// Zermuerben: erwarteter Gewinn mindestens dieser Anteil der eigenen Staerke
    pub attack_marge: f64,
    /// Rueckzug, wenn eigene Staerke vor Ort < Faktor x feindliche Staerke vor Ort
    pub retreat_ab: f64,
    /// Erweiterung Gelaende: Tuerme und Wache an der Engstelle (0 aus, 1 an)
    pub terrain: f64,
    /// Engstelle fruehestens so viele Wegkacheln von der Basis
    pub eng_min: f64,
    /// Engstelle hoechstens so weit
    pub eng_max: f64,
    /// Querschnitt hoechstens so breit (Kacheln), sonst offenes Feld
    pub eng_width: f64,
    /// Wachtuerme je Pass
    pub eng_towers: f64,
    /// Tuerme und Wache so viele Kacheln hinter dem Pass (eigene Seite)
    pub eng_behind: f64,
    /// Erweiterung Zweitbasis (0 aus, 1 an)
    pub second_base: f64,
    /// Bakenfeld mindestens so viele Wegkacheln von der Basis
    pub sb_min_path: f64,
    /// Mehrertrag im Horizont / Kosten, ab dem gebaut wird
    pub sb_benefit: f64,
    /// Wachtuerme der Zweitbasis
    pub sb_towers: f64,
    /// Fahrzeugfabrik an der Zweitbasis (0/1)
    pub sb_factory: f64,
    /// Strukturfabrik an der Zweitbasis und am Aussenposten der Mission Groesse 4 (selbststaendige Bauweise, op2-ki#9): 0 nie,
    /// 1 nach Nutzen (Lieferkosten gegen Kosten), 2 immer
    pub sb_structure: f64,
    /// Zweitbasis nur, wenn der Feind mindestens so viel weiter weg ist als wir (Faktor)
    pub sb_enemy_distance: f64,
    /// Verteidigung mindestens so dringlich, solange der Pass unbesetzt ist (Gelaende)
    pub eng_urgency: f64,
    /// Pass bis zu dieser Breite bis auf eine Luecke zumauern (0 = nie)
    pub eng_wall_width: f64,
    /// Zweitbasis erst, wenn die eigene Armee mindestens diesen Anteil des Solls hat
    pub sb_army: f64,
    /// Zweitbasis: hoechstens so viele (Nutzer 2026-11-19: feste Zahl, spaeter je Schwierigkeit), 0..4
    pub sb_count: f64,
    /// Zweitbasis bereit (lernbar, Nutzer 2026-11-19): hoechstens so viele offene Bauplaetze daheim, Bedrohung unter zbBedrohung,
    /// Feindarmee hoechstens zbFeind x eigene, Erz mindestens zbErz x (Kommandozentrale + Schmelze), freie Arbeiter
    /// mindestens zbArbeiter x Bedarf der Zweitbasis
    pub sb_open: f64,
    pub sb_threat: f64,
    pub sb_enemy: f64,
    pub sb_ore: f64,
    pub sb_workers: f64,
    /// Zweitbasis: Erzueberschuss (Bilanz) verlangen (1) oder nicht (0) -- lernbar
    pub sb_surplus: f64,
    /// Zweitbasis als Eintrag in `basen` (Basen als Instanzen, DOKU/basis-instanz.md): eigene Plaetze, Bauliste, Erzrouten,
    /// Roehren in der Basis-Schleife; mit zbStruktur eigene BuildingGroup, sonst die der Startbasis (0 = aus: sie gehoert der Startbasis)
    pub sb_instance: f64,
    /// Gruendungsplaner (op2-ki#7, Mehrbasen 1): neue Basen nach Nutzen gegen Kosten und Risiko statt der Sperren aus
    /// bereit() (zbArmee, zbBedrohung, zbFeind, zbOffen, zbErz, zbArbeiter, zbUeberschuss) und ohne feste Zahl zbAnzahl (0 = aus: bisheriger Weg)
    pub founding: f64,
    /// Personal ueber alle Basen (op2-ki#10): Rang eines Gebaeudes fuers Personal = Rang des Typs x Gewicht seiner Basis; das
    /// Gewicht (Basiswert gegen den der Startbasis) liegt in 1 +- personalSpanne (0 = alle Basen gleich)
    pub personal_span: f64,
    /// Bedarfe je Basis (op2-ki#21, Bauwahl je Basis aus ihrer Lage): 0 = Modus A "Kolonie spielerweit" (Wohnraum, Nahrung,
    /// Labore, Moral, Raumfahrt deckt der Spieler als Ganzes; je Basis Schmelzen/Minen, Tuerme, Garage, Strom nur selbststaendig),
    /// 1 = Modus B "alles je Basis" (jede Basis deckt auch Wohnraum, Nahrung und Moral fuer ihre Leute)
    pub demand_per_base: f64,
    /// Gruendungsplaner: Gewicht des Risikos (Verlustchance x Wert der Basis); Rollen setzen es (defensiv/Kolonie vorsichtig,
    /// aggressiv mutig)
    pub gp_risk: f64,
    /// Gruendungsplaner: hoechstens so viele Basen ausser der Startbasis (nur Obergrenze fuer Tests, hoechstens 7 = MAX_BASEN - 1)
    pub gp_count: f64,
    /// Gruendungsplaner, Anlaesse Platzmangel, Ausweichen und Front/Vorposten (op2-ki#23, Stufen 2+3; 0 = nur Anlass Erz; Standard 1 seit op2-ki#30)
    pub gp_occasions: f64,
    /// Kein Platz am Roehrenstutzen: freien Platz bis zu diesem Abstand nehmen und per Roehre anschliessen (0 = nie)
    pub site_far: f64,
    /// Platz ohne Anschluss (neues Modell): Wertung je noetiger Roehrenkachel, in Abstand^2-Kacheln zur Basismitte
    pub tube_tile: f64,
    /// Bebauungsplan (Rust, nur mit kampfModell): Plaetze fuer den Bedarf im Horizont vorab reservieren (0 = aus)
    pub preplan: f64,
    /// Rust: wehrloser Feind -> ganze Angriffstruppe (1 an, 0 alt)
    pub defenseless: f64,
    /// Rust: groesste Angriffswelle in Fahrzeugen, Rest folgt als Nachschub (0 = alles auf einmal)
    pub wave: f64,
    pub tower_without_net: f64,
    /// [Persoenlichkeit] Mauerlinie (Rust, Nutzer 2026-11-19): Tuerme einer Front in einer waagerechten/senkrechten Reihe, dazwischen eine
    /// durchgehende Mauer statt verstreuter Stuecke, mit Tor neben einem Turm (0 = aus); Laenge je Seite, Torbreite und
    /// Abstand zwischen zwei Toren in Kacheln
    pub wall_line: f64,
    pub wall_length: f64,
    pub gate_width: f64,
    pub gate_distance: f64,
    pub wall_push: f64,
    /// Zugangsmauern (Rust, Nutzer 2026-11-19): Ring im Wegabstand zmAbstand um die Kolonie, Zugaenge bis zmKlein Kacheln
    /// offen, bis zmMax Mauer mit Tor (torBreite) und zwei Tuermen zmHinter Kacheln dahinter (0 = aus)
    pub access_wall: f64,
    pub zm_distance: f64,
    pub zm_small: f64,
    pub zm_max: f64,
    pub zm_behind: f64,
    /// Laenge der Schildmauer vor breiten Zugaengen (mehr als zmMax Kacheln)
    pub zm_shield: f64,
    /// Fruehe Wehr (fest): Mindest-Aufruestzeit eines Gegners in Ticks, Fahrzeit je Wegkachel, Mindest-Armee-Soll und das
    /// Zeitfenster um den geschaetzten fruehesten Angriff (Vorlauf davor, Nachlauf danach) -- lernbar
    pub fw_upgrades: f64,
    pub fw_trip: f64,
    pub fw_value: f64,
    pub fw_lead_time: f64,
    pub fw_after: f64,
    /// Fruehe Wehr: erwartete Bedrohung zum geschaetzten fruehesten Angriff (0..100)
    pub fw_threat: f64,
    /// Fruehe Wehr: Daempfung der anderen Bereiche, solange die Mindestabwehr fehlt (0..1)
    pub fw_priority: f64,
    /// Eroeffnung der Forschung (fest, forschung/labore.rs EROEFFNUNG): Dringlichkeit des Labors, das ihr naechstes Thema
    /// braucht (lernbar)
    pub open_lab: f64,
    /// [Test, nicht fuers Spiel] Messschalter (nicht fuer das Spiel): Eroeffnung aus, um das alte Verhalten im Duell zu vergleichen (0 = Eroeffnung an)
    pub open_off: f64,
    /// [Test, nicht fuers Spiel] Messschalter: Roehrenanschluss wie vor 2026-11-30 (Turmroehren in einem Stueck, Gebaeude erst
    /// fertig angeschlossen), um das alte Verhalten im Duell zu vergleichen (0 = neu, op2-ki#1)
    pub tower_piece_off: f64,
    /// Eroeffnung nur, wenn der frueheste Angriff (fruehe Wehr) bis zu diesem Tick kommt -- auf grossen Karten mit spaetem
    /// Angriff forscht die KI wie sonst (lernbar)
    pub open_until: f64,
    /// Eroeffnung: so viele Ticks darf ein Labor auf ihr naechstes Thema warten, dann forscht es wie sonst (lernbar)
    pub open_wait: f64,
    /// Wachgebiet: Rand um die Gebaeude der Basis und hoechster Abstand von der Mitte, bis zu dem Gebaeude zaehlen (lernbar)
    pub guard_rand: f64,
    pub guard_max: f64,
    /// Forschungsziel, das nur mit Seltenerz baubar ist, solange keins da ist: Anteil seines Nutzens (lernbar)
    pub rare_without: f64,
    /// [Persoenlichkeit] Geleitschutz: Wache faehrt zu Feinden an Lastwagen, Bergbau und Minen ausserhalb des Wachgebiets
    pub escort: f64,
    /// Panzerung frueh mehr wert (Nutzer 2026-11-20): Zuschlag auf den Panzerungsnutzen, faellt bis Tick PAR panzerBis auf 0
    pub armor_early: f64,
    /// Missionsmodus (Nutzer 2026-11-22, modus.rs): 1 = Mission statt Mehrspieler
    pub missions_mode: f64,
    /// Schwierigkeit 0 leicht, 1 mittel, 2 schwer; -1 = aus dem Spiel (Missionsmodus) bzw. schwer (Mehrspieler)
    pub stage: f64,
    /// Rolle: 0 keine, 1 aggressiv, 2 defensiv, 3 Kolonie
    pub role: f64,
    /// Eigene Angriffe der KI (1 an, 0 aus; Angriffe per Trigger der Mission bleiben moeglich)
    pub own_attacks: f64,
    /// [Test, nicht fuers Spiel] Test (Simulator): ab diesem Tick einmal einen Aussenposten-Auftrag (0 = nie) an testPostenX/Y mit testPostenGroesse,
    /// Bake testBakeX/Y (0 = die im Umkreis)
    pub test_post: f64,
    pub test_post_x: f64,
    pub test_post_y: f64,
    pub test_post_size: f64,
    pub test_beacon_x: f64,
    pub test_beacon_y: f64,
    /// Minen nur im Umkreis von so vielen Kacheln um eine Basis (0 = aus; Missionsmodus 35, Nutzer 2026-11-22)
    pub mines_radius: f64,
    /// hoechstens so viele Minen je Erzsorte und Basis (0 = unbegrenzt; Missionsmodus 1)
    pub mines_per_sort: f64,
    /// Warte- und Sammelplatz der Armee vor dem bebauten Umkreis statt in der Basis (Missionsmodus 1)
    pub guard_before_base: f64,
    /// Wache patrouilliert ohne Angriff um die Basis (Missionsmodus 1), Ticks je Patrouillenpunkt
    pub guard_patrol: f64,
    pub guard_patrol_cycle: f64,
    /// Hauptbasis in Bezirken (Industrie, Wohnen, Forschung, Energie) statt dicht um die Mitte (Missionsmodus 1)
    pub districts: f64,
    /// Gebiet der Basis selbst finden (schmalster Ring) und alle Zugaenge befestigen, auch an der zweiten Basis (Missionsmodus 1)
    pub area_auto: f64,
    /// luftiger Kern mit kurzen Roehren (bezirke::kernPlatz; Missionsmodus 1) und Vorrang offener Roehren (Erz vorgemerkt,
    /// Armee wartet; Missionsmodus 1)
    pub core_air: f64,
    pub tubes_priority: f64,
    /// Roehren enden an der naechsten Netzroehre, kein zweiter Strang neben einem schon verlegten Weg (Missionsmodus 1)
    pub tube_at_net: f64,
    /// Kindergaerten bei Ueberbevoelkerung oder Nahrungsverlust stilllegen (Missionsmodus 1)
    pub kindergarten_brake: f64,
    /// Kindergarten aus ueber so vielen freien Arbeitern, wieder an darunter (kigaBremse)
    pub kindergarten_off: f64,
    pub kindergarten_at: f64,
    /// Missionsmodus: Ziel der KI (0 = wie die Mission startet; 1 Satellit/Raumhafen, 2 Bevoelkerung, 3 Feind vernichten)
    pub mission_target: f64,
    /// Missionsmodus: einen Raumhafen in die Mitte der Basis bauen, mit Festung (1)
    pub spaceport: f64,
    /// Missionsmodus, Plymouth: Spinnenfabrik und Spinnen fuer die Reparatur, je Basis (1)
    pub spiders: f64,
    /// Missionsmodus: Fahrzeuge steigen mit der Forschung auf -- bestes erforschtes Fahrgestell (Tiger > Panther > Lynx),
    /// Waffe nach der Paarungs-Arena, Forschung dorthin (1)
    pub rise: f64,
    /// Missionsmodus: MHD-Generator, sobald Seltenerz da ist (1)
    pub mhd: f64,
    /// Missionsmodus: Solarsatellit starten und ein Solarkraftwerk bauen (1)
    pub solar: f64,
    /// Missionsmodus, zweite Basis: Kampffahrzeuge ihrer eigenen Wache (4) und unter Bedrohung (6); 0 = keine Wache
    pub sb_guard: f64,
    pub sb_guard_pressure: f64,
    /// Missionsmodus, zweite Basis: so lange (Ticks) bleibt das Erz fuer ihren naechsten Bau vorgemerkt (Vorrang vor der
    /// Hauptbasis), erneuert solange sie wartet (3000); 0 = kein Vorrang
    pub sb_priority: f64,
    /// [Test, nicht fuers Spiel] Test (Simulator): ab diesem Tick einmal einen Angriffsauftrag wie per Trigger (0 = nie), mit testStaerke
    pub test_attack: f64,
    pub test_strength: f64,
    /// Untergrenze der verlangten Ueberlegenheit beim Basisangriff (Standard 1; Rolle aggressiv 0,85)
    pub superior_min: f64,
    /// Kein eigener Angriff vor diesem Tick (die Stufe setzt ihn)
    pub grace_period: f64,
    /// [Test, nicht fuers Spiel] Nur die feste Moral der Mission behalten (75), Kolonie wie sonst -- Vergleichsbasis fuer moralFest (0 = aus)
    pub morale_hold: f64,
    /// Bausaetze aus dem Vorrat der Strukturfabriken zuerst bauen, neue nur mit freier Bucht (Savant in op2-rs:
    /// Missionen fuellen die Buchten). 0 = aus (Standard, Mehrspieler unveraendert). Rust 2026-11-26.
    pub stock: f64,
    /// Stabile Moral (Mehrspieler 75): Moral nicht freigeben, keine Gebaeude und Dringlichkeiten fuer Wohnraum, Medizin, Freizeit (0 = aus)
    pub morale_fixed: f64,
    /// Etappenlaenge in Wegkacheln
    pub march_leg: f64,
    /// Radius (Kacheln) um den Etappenpunkt, in dem die Gruppe als beisammen zaehlt
    pub march_radius: f64,
    /// Anteil der Gruppe, der am Etappenpunkt stehen muss, bevor es weitergeht
    pub march_share: f64,
    /// [Persoenlichkeit] Feldherr: der Aufmarschpunkt liegt auch so viele Kacheln von feindlichen Kampffahrzeugen weg, nicht nur 9 von den
    /// Tuermen -- gemessen 2026-11-21: die Truppe sammelte sich mitten in der Feindarmee und starb vor dem Angriff (0 = aus)
    pub deployment_enemy: f64,
    /// [Persoenlichkeit] Feldherr (Nutzer 2026-11-19): beim Losschlagen bleiben Fahrzeuge mit mehr als diesem Schadensanteil daheim (Wache,
    /// Garage, Reparatur) -- beschaedigte fahren langsamer (op2-sim movement: Zeit + Schaden/HP) und reissen die Truppe auseinander (0 = aus)
    pub march_heal: f64,
    /// Bis zu welcher Bedrohung die Fabrik fuer eine lohnende Schmelze spart (frueher fest 50)
    pub save_threat: f64,
    /// [Persoenlichkeit] Eden vor der Railgun (5506): so viele Tuerme ueber MAX_WT hinaus, eigener Turmanteil am Armee-Soll (0 = wie sonst),
    /// keine eigenen Angriffe (0 = aus)
    pub laser_towers: f64,
    pub laser_tower_share: f64,
    pub laser_no_attack: f64,
    pub armor_until: f64,
    pub escort_radius: f64,
    pub escort_max: f64,
    pub escort_over: f64,
    /// Rust: weitere Fahrzeugfabrik, wenn der Erzzufluss mehr ist als die Fabriken verbauen (1 an), Auslastungsschwelle
    pub factory_ore: f64,
    pub factory_utilization: f64,
    /// [Persoenlichkeit] Rust: Zermuerben auf die lohnendste schwach verteidigte Stelle (Wert/oertliche Abwehr; 1 an)
    pub weak_spot: f64,
    /// [Persoenlichkeit] Rust: Zugaenge zum ganzen Kolonie-Raum sichern statt zur Basismitte (1 an; braucht gelaende)
    pub access: f64,
    /// [Persoenlichkeit] Rust: Zugangsgruppen an den weiteren Paessen (1 an)
    pub access_groups: f64,
    /// [Persoenlichkeit] Wachen an gefaehrdeten Aussenposten nach der Schwachstellen-Rechnung aus Feindsicht (planung/aussen.rs
    /// aussenSchwach; frueher der Handpfad von truppAbwehr; 0 = aus: 2 Wachen nach Angriff, 1 bei Bedrohung)
    pub outer_guard: f64,
    /// Ende der Wertung in Ticks (0 = 200000); Nutzer 2026-11-18: Missionen-Partien bis 1 000 000
    pub score_tick: f64,
    /// [Persoenlichkeit] Missionen statt festem Basisangriff (Nutzer 2026-11-18): Ueberfall, Erz/Pass/Vorposten halten, Entscheidungsschlag, Abwehr (1 an)
    pub missions: f64,
    /// Missionen: Planungshorizont (Ticks) fuer Erzwerte, hoechstens gleichzeitige Missionen, Rueckzug unter diesem Anteil
    /// des Startwerts, verlangte Ueberlegenheit vor Ort, Wert eines Sieges (Erz)
    pub mission_horizon: f64,
    pub mission_max: f64,
    pub mission_back: f64,
    pub mission_superior: f64,
    pub mission_victory: f64,
    /// Missionen lernen aus ihren Verlusten (1 an): Abwehrschaetzung je Art mal (Vorwissen + gemessen) / (Vorwissen +
    /// geschaetzt); Vorwissen-Faktoren aus der Lernrunde fuer Ueberfall, Halten (Erz/Pass/Vorposten), Entscheidung, Abwehr
    pub mission_learn: f64,
    pub mission_corr_raid: f64,
    pub mission_corr_hold: f64,
    pub mission_corr_decision: f64,
    pub mission_corr_defense: f64,
    /// Angriff ueber zwei getrennte Wege (Befehl parallel=1): Umweg-Faktor von daheim, Mindestabstand der Wege
    pub parallel_detour: f64,
    pub parallel_distance: f64,
    /// Rust: Reihen, die in einem Gang gleichzeitig in Reichweite kommen (Truppe > Breite x Tiefe -> teilen; 0 = immer)
    pub parallel_depth: f64,
    /// Moral (Rust): Wert einer Moralstufe in Bewohnern je Bewohner (Waehrung von kolonieNutzen)
    pub morale_value: f64,
    /// Erz (Rust, nur mit kampfModell): Bedarf aus dem Bebauungsplan, Schmelze vor Garage/RCC, Sparen fuer die Schmelze (0 = aus)
    pub ore_expansion: f64,
    /// Wachtuerme der Kolonie (Rust, Stellschrauben fuers Training; Standard = bisheriges Verhalten):
    /// Abstand der Turmlinie vor dem aeussersten Gebaeude (Kacheln), Abstand der Tuerme in der Linie und zwischen den Reihen,
    /// Gewicht der Feindrichtung gegen Seiten, von denen schon angegriffen wurde, und Faktor fuer Turmwaffen, die ueber Mauern
    /// schiessen (Saeure, ESG, RPG, Thor, EMP, Stickyfoam), in der Waffenwahl des Turms
    pub tower_forward: f64,
    pub tower_distance: f64,
    pub tower_front: f64,
    pub tower_over_wall: f64,
    /// Gefechtsfuehrung (Rust, nur mit kampfModell): Ziele im Nahkampf alle 4 Ticks verteilen (0 = aus); Radius des Gefechts
    /// und wie weit eine Einheit ueber ihre Reichweite hinaus fuer ein Ziel vorruecken darf (Kacheln)
    pub battle: f64,
    pub battle_radius: f64,
    pub battle_game: f64,
    /// Stickyfoam-Anteil der Angriffstruppe (Plymouth, Rust; 0 = keiner)
    pub foam_share: f64,
    /// Gefechtsfuehrung: ausserhalb feindlicher Feuerreichweite stellen, wo es deutlich besser ist (0 = aus)
    pub battle_position: f64,
    /// Gefechtsfuehrung: Sperrzeit zwischen zwei Ausweichzuegen einer Einheit (Ticks)
    pub battle_lock: f64,
    /// Rust: Abstand halten bei Reichweitenvorteil (1 an), Sperre zwischen zwei Rueckzuegen in Ticks
    pub battle_distance: f64,
    pub battle_distance_lock: f64,
    /// Gefechtsfuehrung: Sicherheitszuschlag auf die feindliche Reichweite (Kacheln)
    pub battle_range_plus: f64,
    /// Gefechtsfuehrung: Gewicht je Schuetze: 0 = jeder zaehlt 1, 1 = nach Kampfwert
    pub battle_threat_value: f64,
    /// Gefechtsfuehrung: Faktor fuer Tuerme in der Bedrohung
    pub battle_tower_weight: f64,
    /// Gefechtsfuehrung: wie weit eine Einheit ausweichen darf (Kacheln)
    pub battle_evade: f64,
    /// Gefechtsfuehrung: um welchen Anteil der jetzigen Bedrohung das neue Feld besser sein muss
    pub battle_better: f64,
    /// Gefechtsfuehrung: ab welchem Schaden (Anteil HP) eine Einheit ganz herausgeht
    pub battle_retreat_damage: f64,
    /// Gefechtsfuehrung: Strafe, wenn eine Schadenseinheit ihr Ziel aus der Reichweite verliert
    pub battle_target_penalty: f64,
    /// Gefechtsfuehrung: dasselbe fuer EMP-/Schaum-Einheiten
    pub battle_support_penalty: f64,
    /// Gefechtsfuehrung: Gewicht der Wegstrecke beim Ausweichen
    pub battle_path: f64,
    /// Bebauungsplan: erwartetes Bevoelkerungswachstum im Horizont (Anteil), Suchradius um die Basis, Gewicht dichter Packung
    pub preplan_growth: f64,
    pub preplan_radius: f64,
    pub preplan_dense: f64,
    /// [Test, nicht fuers Spiel] Messung (Rust): alle 100 Ticks LocationEnumerator am Bakenziel in die Spur (0 = aus)
    pub probe: f64,
}
impl Default for Parameter {
    fn default() -> Self {
        Parameter {
            reaction: 6000.0,
            horizon: 20000.0,
            superiority: 1.5,
            factory_gain: 0.8,
            reserve_start: 1.3,
            reserve_learning_rate: 0.3,
            reserve_decline: 0.97,
            reserve_max: 2.5,
            tower_share: 0.25,
            attrit_distance: 8000.0,
            smelter_benefit: 1.0,
            living_space_limit: 85.0,
            unlock_value: 0.3,
            near_radius: 22.0,
            home_hold: 1.0,
            increase: 1.15,
            emp_threshold: 1.0,
            smelters_per_mine: 2.0,
            precaution: 60.0,
            rare_gain: 0.25,
            risk_share: 0.75,
            attack_marge: 0.03,
            retreat_ab: 0.8,
            terrain: 0.0,
            eng_min: 6.0,
            eng_max: 32.0,
            eng_width: 14.0,
            eng_towers: 3.0,
            eng_behind: 2.0,
            second_base: 0.0,
            sb_min_path: 28.0,
            sb_benefit: 1.0,
            sb_towers: 3.0,
            sb_factory: 1.0,
            sb_structure: 1.0,
            sb_enemy_distance: 1.2,
            eng_urgency: 60.0,
            eng_wall_width: 3.0,
            sb_army: 1.0,
            sb_count: 1.0,
            sb_open: 0.0,
            sb_threat: 50.0,
            sb_enemy: 1.0,
            sb_ore: 1.0,
            sb_workers: 1.0,
            sb_surplus: 1.0,
            sb_instance: 1.0,
            founding: 1.0,
            personal_span: 0.3,
            demand_per_base: 0.0,
            gp_risk: 1.0,
            gp_count: 7.0,
            gp_occasions: 1.0,
            site_far: 12.0,
            tube_tile: 20.0,
            preplan: 1.0,
            defenseless: 1.0,
            wave: 0.0,
            tower_without_net: 0.55,
            wall_line: 0.0,
            wall_length: 4.0,
            gate_width: 2.0,
            gate_distance: 10.0,
            wall_push: 4.0,
            access_wall: 0.0,
            zm_distance: 8.0,
            zm_small: 3.0,
            zm_max: 14.0,
            zm_behind: 2.0,
            zm_shield: 5.0,
            fw_upgrades: 11600.0,
            fw_trip: 40.0,
            fw_value: 16.0,
            fw_lead_time: 6000.0,
            fw_after: 5000.0,
            fw_threat: 60.0,
            fw_priority: 0.9,
            open_lab: 80.0,
            open_off: 0.0,
            tower_piece_off: 0.0,
            open_until: 25000.0,
            open_wait: 3000.0,
            guard_rand: 5.0,
            guard_max: 30.0,
            rare_without: 0.3,
            escort: 0.0,
            armor_early: 0.0,
            march_heal: 0.0,
            deployment_enemy: 0.0,
            morale_fixed: 0.0,
            morale_hold: 0.0,
            stock: 0.0,
            missions_mode: 0.0,
            stage: -1.0,
            role: 0.0,
            own_attacks: 1.0,
            grace_period: 0.0,
            superior_min: 1.0,
            test_attack: 0.0,
            test_post: 0.0,
            test_post_x: 0.0,
            test_post_y: 0.0,
            test_post_size: 1.0,
            test_beacon_x: 0.0,
            test_beacon_y: 0.0,
            mines_radius: 0.0,
            mines_per_sort: 0.0,
            guard_before_base: 0.0,
            guard_patrol: 0.0,
            guard_patrol_cycle: 2000.0,
            districts: 0.0,
            area_auto: 0.0,
            core_air: 0.0,
            tubes_priority: 0.0,
            tube_at_net: 0.0,
            kindergarten_brake: 0.0,
            kindergarten_off: 20.0,
            kindergarten_at: 15.0,
            mission_target: 0.0,
            spaceport: 0.0,
            spiders: 0.0,
            rise: 0.0,
            mhd: 0.0,
            solar: 0.0,
            sb_guard: 4.0,
            sb_guard_pressure: 6.0,
            sb_priority: 3000.0,
            test_strength: 1.0,
            march_leg: 12.0,
            march_radius: 6.0,
            march_share: 0.75,
            save_threat: 50.0,
            laser_towers: 0.0,
            laser_tower_share: 0.0,
            laser_no_attack: 0.0,
            armor_until: 80000.0,
            escort_radius: 8.0,
            escort_max: 45.0,
            escort_over: 1.2,
            factory_ore: 0.0,
            factory_utilization: 1.0,
            weak_spot: 0.0,
            access: 0.0,
            access_groups: 1.0,
            outer_guard: 0.0,
            score_tick: 0.0,
            missions: 0.0,
            mission_horizon: 20000.0,
            mission_max: 4.0,
            mission_back: 0.6,
            mission_superior: 1.5,
            mission_victory: 60000.0,
            mission_learn: 0.0,
            mission_corr_raid: 1.0,
            mission_corr_hold: 1.0,
            mission_corr_decision: 1.0,
            mission_corr_defense: 1.0,
            parallel_detour: 1.4,
            parallel_distance: 8.0,
            parallel_depth: 3.0,
            morale_value: 1.0,
            ore_expansion: 1.0,
            tower_forward: 3.0,
            tower_distance: 2.0,
            tower_front: 2.0,
            tower_over_wall: 1.0,
            battle: 1.0,
            battle_radius: 10.0,
            battle_game: 2.0,
            foam_share: 0.0,
            battle_position: 1.0,
            battle_lock: 40.0,
            battle_distance: 1.0,
            battle_distance_lock: 12.0,
            battle_range_plus: 1.0,
            battle_threat_value: 1.0,
            battle_tower_weight: 1.0,
            battle_evade: 2.0,
            battle_better: 0.25,
            battle_retreat_damage: 0.5,
            battle_target_penalty: 200.0,
            battle_support_penalty: 30.0,
            battle_path: 1.0,
            preplan_growth: 0.5,
            preplan_radius: 14.0,
            preplan_dense: 8.0,
            probe: 0.0,

        }
    }
}
