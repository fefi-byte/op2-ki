# op2-ki in eine eigene Mission einbinden

*English version: [INTEGRATION.md](INTEGRATION.md)*

Stand: op2-ki **v2.1.0**. Diese Seite beschreibt alles, was eine Mission (oder ein Missions-Editor) braucht, um die KI zu
benutzen: Laden und Starten, Stellschrauben, Missionsmodus, alle Befehle während des Spiels, alle Rückmeldungen,
Speichern/Laden und große Karten.

**Inhalt**

1. [Was man braucht](#1-was-man-braucht)
2. [Aufrufe: laden, parameterText, start, schritt](#2-aufrufe-laden-parametertext-start-schritt)
3. [Koordinaten, Kartengröße, Weltkarten](#3-koordinaten-kartengröße-weltkarten)
4. [Stellschrauben](#4-stellschrauben)
5. [Missionsmodus](#5-missionsmodus)
6. [Befehle während des Spiels](#6-befehle-während-des-spiels)
7. [Rückmeldungen (status)](#7-rückmeldungen-status)
8. [Speichern und Laden](#8-speichern-und-laden)
9. [Brücke, Versionen, Verträglichkeit](#9-brücke-versionen-verträglichkeit)
10. [Spur und Fehlersuche](#10-spur-und-fehlersuche)
11. [Anhang: alle Stellschrauben](#11-anhang-alle-stellschrauben)

## 1. Was man braucht

Die KI ist eine eigene DLL (`op2ki.dll`). Eine Mission lädt sie beim Spielstart und ruft sie jeden Tick auf. Zum
**Bauen** einer Mission braucht man deshalb keinen KI-Code, nur drei Header aus
[`missionen/gemeinsam/`](missionen/gemeinsam/):

| Datei | Zweck |
|---|---|
| `op2ki.hpp` | `op2ki.dll` laden, Stellschrauben übergeben, starten, je Tick einen Schritt, Befehle, Rückmeldungen, Spielstand |
| `op2ki_bruecke.hpp` | beantwortet die Rufe der KI mit der OP2-API (OP2MissionSDK/HFL); von `werkzeug/bruecke.py` erzeugt |
| `op2_log.hpp` | Log und KI-Spur (`op2::log::line`, `linef`, `kiRaw`, `kiPath`, `setTickSource`) |

Eine eigene `op2_log.hpp` (z. B. die eines Missions-Editors) geht auch, wenn sie dieselben Funktionen hat. Die Mission
braucht HFL (`isInited`, `mapObj`, `playerArray`, `ExtPlayer`, `UnitEx`), wie es das OP2MissionSDK mitbringt.
Weitere Header in `missionen/gemeinsam/` sind freiwillig: `op2_crash.hpp` (Absturzbericht mit Modul und Versatz),
`aufzeichnung.hpp` (zeichnet die Partie des Menschen auf), `duell.hpp` (Startaufstellung der Duell-Missionen).

Zum **Spielen** muss `op2ki.dll` neben der Missions-DLL im `OPU`-Ordner liegen. Fehlt sie, läuft die Mission
trotzdem, der KI-Spieler tut dann nichts; `op2ki::laden()` liefert `false` (am besten eine Meldung ins Spiel
schreiben). Die fertige DLL liegt in [`fertig/`](fertig/).

## 2. Aufrufe: laden, parameterText, start, schritt

```cpp
#include <HFL/Source/HFL.h>
#include "op2_log.hpp"
#include "op2ki.hpp"

// DllMain: Ticks fuer die Log-Zeilen
op2::log::setTickSource([] { return TethysGame::Tick(); });

// InitProc, nachdem die Spieler eingerichtet sind:
op2ki::parameterText[1] = "missionsModus=1\nrolle=2\n";            // Stellschrauben fuer Spieler 1 (name=wert je Zeile)
if (!op2ki::laden()) TethysGame::AddMessage(0, 0, "op2ki.dll fehlt", -1, 0);
op2ki::start(1, MkXY(1, 1), breite, hoehe, x, y, true, 3, 3, 500);

// AIProc, jeden Tick:
op2ki::schritt(1);

// DllMain, DLL_PROCESS_DETACH: beim Entladen der Mission die KI freigeben und op2ki.dll entladen
if (!reserved) op2ki::ende();
```

### `bool op2ki::laden()`

Lädt `op2ki.dll` einmal: zuerst aus dem Ordner der Missions-DLL (unabhängig vom Arbeitsverzeichnis des Launchers),
dann über den Suchpfad (`op2ki.dll`, `OPU\op2ki.dll`). Schreibt ins Missions-Log, woher die DLL kam und welche
ABI-Version sie meldet. Weitere Aufrufe liefern nur das Ergebnis des ersten. `start` ruft `laden` selbst auf; ein
eigener Aufruf vorher ist nur nötig, um das Fehlen zu melden.

### `const char* op2ki::parameterText[8]`

Stellschrauben je Spieler (Index = Spielernummer), Text `name=wert` je Zeile. Muss **vor** `start` gesetzt sein; `start`
übergibt die Texte aller Spieler an die DLL. Was darin stehen darf, steht in [Abschnitt 4](#4-stellschrauben).

### `bool op2ki::start(spieler, ursprung, breite, hoehe, x, y, ausruestung, ziel, stufe, wert)`

Einmal in InitProc je KI-Spieler. Liefert `false`, wenn `op2ki.dll` fehlt.

| Parameter | Typ | Bedeutung |
|---|---|---|
| `spieler` | int | Spielernummer 0..6 |
| `ursprung` | LOCATION | Engine-Koordinate der Editor-Kachel (0,0). Normale Karten: `MkXY(1, 1)` (= `LOCATION(32, 0)`); Weltkarten ab 512 Breite: `LOCATION(0, 0)` (siehe [Abschnitt 3](#3-koordinaten-kartengröße-weltkarten)) |
| `breite`, `hoehe` | int | Kartengröße in Kacheln (ohne den x-Rand von 32 Kacheln), z. B. 128, 64 |
| `x`, `y` | int | Startplatz in Editor-Kacheln (0-basiert, wie alle Orte in den Befehlen) |
| `ausruestung` | bool | `true`: die KI legt ihre Startbasis selbst an (Umfang nach `stufe`). `false`: sie übernimmt, was die Mission an Gebäuden und Fahrzeugen gesetzt hat |
| `ziel` | int | Ziel der KI: 0 nur Kolonie aufbauen, 1 EDWARD-Satellit starten, 2 Bevölkerung `wert` erreichen, 3 Feind vernichten. Die Stellschraube `missionZiel` (größer 0) geht vor |
| `stufe` | int | Umfang der Startausrüstung (nur mit `ausruestung`): 0 knapp (ConVecs mit Kommandozentrale, Strukturfabrik, Tokamak, Schmelze, Agridome, Robo-Miner, Robo-Surveyor ...), 1 dazu ein Wohnhaus, 2 dazu zwei Wohnhäuser und ein Agridome, 3 wie im Mehrspieler: die Basis wird gleich aufgebaut und die Baken im Umkreis erfasst |
| `wert` | int | Zielwert für `ziel` 2 (Einwohner); 0 = 500 |

Die Beispielmissionen nutzen `start(p, MkXY(1, 1), breite, hoehe, x, y, true, 3, 3, 500)`.

### `void op2ki::schritt(int spieler)`

Jeden Tick aus AIProc, für jeden KI-Spieler. Die KI taktet selbst (Hauptschritt alle 20 Ticks, je Spieler versetzt,
Gefechtsführung öfter, große Planungen seltener); den Takt muss die Mission nicht steuern. Seit v2.0.0 bleibt ein Aufruf auch auf großen
Karten und mit sechs KIs in der Regel unter einem Frame (16 ms), siehe [Abschnitt 3](#3-koordinaten-kartengröße-weltkarten).

### Spielende und Entladen: `void op2ki::ende()`

Seit v2.1.0. Wenn das Spiel die Missions-DLL am Missionsende entlädt (`FreeLibrary`), gibt `ende()` die KI frei
(DLL-Export `ki2_ende`) und entlädt `op2ki.dll`. Ohne diesen Aufruf bleibt `op2ki.dll` bis zum Spielende geladen und
unter Windows gesperrt (ein Editor kann sie dann nicht ersetzen). Aufruf in `DllMain` bei `DLL_PROCESS_DETACH`, aber
nur, wenn die DLL entladen wird (`lpReserved == nullptr`); beim Prozessende (`lpReserved != nullptr`) nichts tun:

```cpp
#include "op2_crash.hpp"

extern "C" int __stdcall DllMain(void* inst, unsigned long reason, void* reserved) {
    if (reason == 1 /* DLL_PROCESS_ATTACH */) {
        op2::crash::installHandler();
        op2::log::setTickSource([] { return TethysGame::Tick(); });
    } else if (reason == 0 /* DLL_PROCESS_DETACH */) {
        if (!reserved) op2ki::ende();        // Mission entladen, nicht Prozessende
        op2::crash::uninstallHandler();      // vorigen Absturzfilter (OPU/Parfait) zuruecksetzen
    }
    return 1;
}
```

- `ende()` holt `ki2_ende` per `GetProcAddress`. Eine ältere `op2ki.dll` ohne diesen Export bleibt geladen (ohne
  Freigabe der Instanz wäre `FreeLibrary` nicht sicher); das Missions-Log meldet dann `op2-ki: op2ki.dll ohne ki2_ende
  -- bleibt geladen`, sonst `op2-ki: beendet, op2ki.dll entladen`.
- Nach `ki2_ende` ruft `op2ki.dll` nichts mehr in der Mission auf. Sie startet keine Threads und hält keine Dateien
  offen; beim Entladen werden nur Speicher und der Partie-Zustand freigegeben. Ein späteres `start`/`laden` lädt die
  DLL neu.
- **Absturzfilter (`op2_crash.hpp`):** `installHandler()` merkt sich seit v2.1.0 den vorigen prozessweiten
  `UnhandledExceptionFilter` (OPU/Parfait). Der Filter der Mission schreibt einen Absturz ins Missions-Log und reicht
  ihn dann weiter (`EXCEPTION_CONTINUE_SEARCH`) statt ihn zu schlucken. `uninstallHandler()` stellt den vorigen Filter
  in `DLL_PROCESS_DETACH` wieder her. Vorher zeigte der prozessweite Filter nach dem Entladen der Mission in die
  entladene DLL, und ein Absturz beim Beenden sprang ins Leere (Outpost2.exe konnte hängen bleiben). Missionen mit
  eigenem `DllMain` sollten beides übernehmen; der Header bleibt KERNEL32-only.
- Die mitgelieferten Missionen (Duell, Zuschauen) tun genau das und sind mit den neuen Headern neu gebaut.

### Weitere Aufrufe

| Aufruf | Zweck | Abschnitt |
|---|---|---|
| `op2ki::befehl(spieler, text)` | Befehl während des Spiels | [6](#6-befehle-während-des-spiels) |
| `int op2ki::status(spieler, code)` | Rückmeldung der KI | [7](#7-rückmeldungen-status) |
| `op2ki::speicher(&save.op2ki)`, `op2ki::fortsetzen()` | Spielstand speichern und laden | [8](#8-speichern-und-laden) |
| `op2ki::ende()` | beim Entladen der Mission: KI freigeben, `op2ki.dll` entladen | [2](#spielende-und-entladen-void-op2kiende) |

## 3. Koordinaten, Kartengröße, Weltkarten

**Koordinaten.** Alle Orte, die die Mission der KI gibt (Startplatz, `bauen=…@x,y`, `ziel=punkt:x,y`, `bereich=`,
`basis=`), sind Editor-Kacheln ab 0. Die KI rechnet sie über `ursprung` in Engine-Koordinaten um. Auf normalen Karten
hat die Engine links einen Rand von 32 Kacheln, darum `MkXY(1, 1)` = `LOCATION(32, 0)`.

**Weltkarten (Breite ≥ 512).** Outpost 2 behandelt Karten ab 512 Kacheln Breite (z. B. `newworld.map`, die
AxensHome-Karten) als Weltkarten:

- Es gibt **keinen x-Rand**: Engine-Kachel = Editor-Kachel. Als `ursprung` darum `LOCATION(0, 0)` übergeben, nicht
  `MkXY(1, 1)`; der Versatz von `MkXY` passt dort nicht.
- Die Karte **läuft in x um** (rechts hinaus = links herein). Die KI rechnet das mit: Abstände, Gelände, Engstellen,
  Angriffsrouten und Aufmarschwege gehen über die Naht (seit v2.0.0). Angriffe laufen über die Naht, wenn der Weg
  kürzer ist. Röhren-Wegsuche und Bebauungsplan rechnen weiter mit Kartenrand: eine Basis direkt an der Naht plant, als
  wäre die Karte dort zu Ende (kein Fehler, nur weniger Platz auf der anderen Seite).
- Das **Clip-Rechteck** der Karte muss das einer Weltkarte sein: `(-1, y1, 0x7FFFFFFF, y2)` wie in `newworld.map`. Mit
  dem Rechteck einer normalen Karte (`32, 0, Breite+31, Höhe-2`) bleibt das Original beim ersten Fahrbefehl über die Naht
  in der Wegsuche hängen. Das ist ein Kartenfehler, kein KI-Fehler; Karteneditoren müssen ihn beim Schreiben vermeiden.

**Kartengrößen.** Die KI arbeitet auf Karten **bis 1024 × 512** Kacheln (ihre Raster nehmen seit v2.0.0 die echte
Kartengröße, bis 1024 je Seite). Gute Partien entstehen nach Messungen, wenn der Fahrweg zum nächsten Nachbarn etwa 35
bis 110 Kacheln lang ist; deutlich darunter ist es zu eng (die Partie ist nach 20 000–30 000 Ticks entschieden), im
Duell ab etwa 200 Kacheln zäh.

**Spielerzahl.** Im Original laufen **höchstens 7 KI-Spieler** (Spieler 0..6); der Spielstand (`op2ki::Speicher`)
hat genau sieben Plätze. Gemessen sind 2 und 6 KIs auf einer 512er-Weltkarte im Original ohne Hänger.

**Rechenzeit.** Die KI verteilt große Rechnungen über die Ticks (Versatz je Spieler, Bebauungsplan und Wegsuchen mit
Obergrenzen, A* für Angriffsrouten). Auf mp6_01 (512 × 256) mit 6 KIs lag nach dem Start kein Aufruf mehr über 16 ms.

## 4. Stellschrauben

Stellschrauben sind Zahlen mit Namen. Sie kommen aus drei Quellen, später überschreiben einzelne Werte:

1. der **eingebaute Spielstand** der öffentlichen `op2ki.dll` (die gelernten Grundwerte und Standard-Schalter),
2. `op2ki::parameterText[spieler]` der Mission,
3. eine Datei `OPU\logs\KI-Parameter-P<n>.txt` (nur zum Ausprobieren; für ein normales Spiel entfernen).

Während des Spiels kann die Mission jede Stellschraube mit `op2ki::befehl` ändern ([Abschnitt 6.5](#65-einstellungen)).

Format:

- `name=wert` je Zeile (in `befehl` geht auch `;` als Trenner), Zeilen mit `#` sind Kommentare, Werte sind Zahlen
  (Schalter 0/1).
- `eden:name=wert` gilt nur, wenn der Spieler Eden spielt, `ply:name=wert` nur für Plymouth. So kann man beiden Seiten
  denselben Text geben.
- `tf_<TechID>=f` gewichtet eine Forschung (Faktor auf ihren Nutzen, z. B. `tf_5401=0.3`).
- Unbekannte Namen werden ignoriert und in der Spur gemeldet (`Parameter unbekannt: …`). Alte Schalter, die inzwischen
  fest eingebaut sind (z. B. `paarung`, `turmNetz`, `parallel`), werden angenommen und wirken nicht.

Für Missionen wichtig sind vor allem die Stellschrauben des Missionsmodus ([Abschnitt 5](#5-missionsmodus)). Die
vollständige Liste mit den Standardwerten der öffentlichen DLL steht im [Anhang](#11-anhang-alle-stellschrauben).

## 5. Missionsmodus

`missionsModus=1` macht aus dem Mehrspieler-Gegner einen Missions-Spieler. Ohne die Stellschraube spielt die KI wie im
Mehrspieler: sie entscheidet alles selbst.

### 5.1 Schwierigkeit

Drei Stufen wie in OP2, **ohne Boni**: die Stufen unterscheiden sich nur im Verhalten. Im Missionsmodus kommt die Stufe
aus dem Spiel (`Player[n].Difficulty()`, Ruf 142 der Brücke); `stufe=0..2` setzt sie fest (`-1` = aus dem Spiel,
Standard). Im Mehrspieler-Modus ist sie ohne `stufe` immer „schwer“.

| Stufe | Umsetzung |
|---|---|
| 0 leicht | Überlegenheit × 1,6, Angriffswelle höchstens 8 Fahrzeuge, kein eigener Angriff vor Tick 40 000, keine Gefechtsführung, keine zusätzliche Fabrik nach Erz, Zermürbungsangriffe halb so oft |
| 1 mittel | Überlegenheit × 1,3, Welle höchstens 16, kein eigener Angriff vor Tick 20 000, Gefechtsführung von Hand statt Netz, Zermürben seltener (× 1,5) |
| 2 schwer | die volle KI |

### 5.2 Rollen

`rolle=` wählt ein Verhaltensprofil; die Mission kann es jederzeit wechseln.

| Wert | Rolle | Verhalten |
|---|---|---|
| 0 | keine | wie der Mehrspieler-Gegner |
| 1 | aggressiv | verlangt weniger Überlegenheit (× 0,85), zermürbt öfter und auch bei leicht negativer Bilanz, weniger Türme, gründet mutiger |
| 2 | defensiv | Türme und Wache an den Pässen (Geländeerweiterung an, mindestens 4 Türme je Pass), greift nicht selbst an, nur als Gegenstoß nach einer abgewehrten Welle; gründet vorsichtig |
| 3 | Kolonie | Ausbau statt Angriff: keine eigenen Angriffe, Zweitbasen früher und bis zu zwei, ein zweiter Vermesser erkundet die Baken |
| 4 | Plünderer | Überfälle auf die am schwächsten bewachten Minen und Schmelzen mit kleinen Gruppen statt Basisangriff; nach dem Ziel weiter zum nächsten lohnenden oder heim |

`eigeneAngriffe=0/1` schaltet die eigenen Angriffe aus oder an und geht der Rolle vor. Angriffe auf Befehl der Mission
([Abschnitt 6.2](#62-angriff)) gibt es immer.

### 5.3 Was der Missionsmodus einschaltet

Im Missionsmodus sind folgende Schalter an, solange die Mission sie nicht selbst setzt; `-1` schaltet einen aus:

| Stellschraube | Wirkung im Missionsmodus |
|---|---|
| `minenUmkreis` (35), `minenJeSorte` (1) | Minen nur im Umkreis von 35 Kacheln um eine Basis, höchstens eine je Erzsorte und Basis |
| `zugangMauer` | Mauern an den Zugängen aus dem Gelände (Fels zu Fels, mit Tor) statt Mauerstücken an jedem Turm |
| `wacheVorBasis` | Warte- und Sammelplatz der Armee vor dem bebauten Umkreis statt in der Basis |
| `wachePatrouille` (Takt `wachePatrouilleTakt` 2000) | ohne Angriff wandert die Wache auf einem Ring um die Basis, nie in Engstellen oder auf Erzwegen |
| `bezirke` | Basis in Bezirken (Industrie zur Mine, Wohnen vom Feind abgewandt, Energie, Forschung zum Kern), Röhrenachsen zuerst; schaltet den dichten Bebauungsplan (`vorplan`) ab |
| `gebietAuto` | Gebiet der Basis selbst finden (schmalster Ring im Gelände) und alle Zugänge befestigen, auch an weiteren Basen |
| `roehrenVorrang`, `roehreAnNetz` | offene Röhren gehen vor (Erz vorgemerkt), jede Röhre endet an der nächsten Netzröhre (keine doppelten Stränge) |
| `kigaBremse` (`kigaAus` 20, `kigaAn` 15) | Kindergarten aus bei mehr als 20 freien Arbeitern, Überbevölkerung oder sinkender Nahrung; wieder an unter 15 |
| `raumhafen` | Raumhafen in der Mitte der Basis mit Festung (Mauer an drei Seiten, Ecktürme) |
| `spinnen` | Plymouth: Spinnenfabrik und Spinnen für die Reparatur, je Basis |
| `aufstieg` | Fahrzeuge steigen mit der Forschung auf (Tiger > Panther > Lynx, Waffe nach der Paarungs-Arena gegen die gesehene Feindmischung) |
| `mhd`, `solar` | MHD-Generator, sobald Seltenerz da ist; Solarsatellit und Solarkraftwerk |

Dazu gilt im Missionsmodus fest: jede Basis führt ihre Bereiche selbst, Bauplätze werden wiederverwendet, ferne
Baustellen bekommen Fahrzeit und Röhren werden gepflegt. Eigene Gründungen weiterer Basen macht im Missionsmodus nur
der Gründungsplaner (`gruendung=1` und `zweitbasis=1`, beides Standard der öffentlichen DLL); ein Befehl `basis=` geht
immer vor. Nur noch auf Befehl gründen: `gruendung=0`; gar keine eigenen Gründungen: `zweitbasis=0`. `kernLuft=1` (luftiger Kern mit kurzen Röhren) ist im
Missionsmodus aus und kann eingeschaltet werden.

### 5.4 Weitere Stellschrauben für Missionen

| Stellschraube | Standard | Bedeutung |
|---|---|---|
| `missionZiel` | 0 | Ziel der KI, geht dem `ziel` von `start` vor: 1 Satellit/Raumhafen, 2 Bevölkerung, 3 Feind vernichten (0 = wie `start`) |
| `zweitbasis` | 1 | eigene Gründungen weiterer Basen; 0 = nur auf Befehl `basis=` |
| `gruendung` | 1 | Gründungsplaner: neue Basen nach Nutzen gegen Kosten und Risiko (0 = alter Weg mit festen Sperren; im Missionsmodus dann nur auf Befehl) |
| `gpAnlaesse` | 1 | Anlässe Platzmangel, Ausweichen und Front/Vorposten zusätzlich zum Erz |
| `gpRisiko` | 1 | Gewicht des Risikos beim Gründen (Rollen ändern es) |
| `gpAnzahl` | 7 | höchstens so viele Basen außer der Startbasis |
| `zbStruktur` | 1 | Strukturfabrik an weiteren Basen: 0 nie (immer von daheim beliefert), 1 nach Nutzen, 2 immer (selbstständig) |
| `zbTuerme` | 3 | Wachtürme einer weiteren Basis |
| `zbFabrik` | 1 | Fahrzeugfabrik an weiteren Basen (0/1) |
| `zbWache`, `zbWacheDruck` | 4, 6 | Kampffahrzeuge der eigenen Wache einer weiteren Basis, unter Bedrohung; 0 = keine Wache |
| `zbVorrang` | 3000 | so viele Ticks bleibt das Erz für den nächsten Bau einer weiteren Basis vorgemerkt; 0 = kein Vorrang |
| `bedarfJeBasis` | 0 | 0: Wohnraum, Nahrung, Labore, Moral deckt der Spieler als Ganzes; 1: jede Basis deckt alles für ihre Leute |
| `personalSpanne` | 0,3 | Personal über alle Basen: Gewicht einer Basis 1 ± diese Spanne |
| `schonfrist` | 0 | kein eigener Angriff vor diesem Tick (die Stufe setzt ihn höher) |
| `ueberlegMin` | 1 | Untergrenze der verlangten Überlegenheit beim Basisangriff |
| `moralFest` | 0 | stabile Moral (75) behalten: keine Gebäude und Dringlichkeiten für Wohnraum, Medizin, Freizeit |
| `vorrat` | 0 | Bausätze aus dem Vorrat der Strukturfabriken zuerst bauen (für Missionen, die die Buchten füllen) |

Stabile Moral aus dem Mehrspieler-Menü liest die KI selbst (Ruf 141 der Brücke).

## 6. Befehle während des Spiels

Die Mission kann der KI jederzeit sagen, was sie tun soll, z. B. aus einem Trigger:

```cpp
op2ki::befehl(1, "phase=1\nbauen=Tokamak:1,Agridome:2,GuardPost:2@150,140,6\nforschen=3401\n");
if (op2ki::status(1, 101) >= 1) { /* Phase 1 fertig */ }
op2ki::befehl(1, "basis=60,40,erz,62,44");
if (op2ki::status(1, 201) == 2) { /* befohlene Basis 1 steht */ }
```

**Format.** Text `name=wert` je Zeile, `;` trennt auch; Leerzeichen um Namen und Werte zählen nicht, `#` beginnt eine
Kommentarzeile. Ein Befehl kann mehrere Teile enthalten (z. B. Phase und Rolle). `einheiten=` gehört zum Angriff oder
zur Verteidigung im selben Text – Angriff und Verteidigung darum in getrennten Befehlen schicken.

**Namen.** Gebäude, Fahrgestelle und Waffen heißen wie die `map_id` ohne `map`, Groß-/Kleinschreibung egal:
`CommandCenter`, `StructureFactory`, `VehicleFactory`, `Tokamak`, `MHDGenerator`, `SolarPowerArray`,
`CommonOreSmelter`, `RareOreSmelter`, `CommonStorage`, `RareStorage`, `Agridome`, `Residence`, `ReinforcedResidence`,
`AdvancedResidence`, `BasicLab`, `StandardLab`, `AdvancedLab`, `MedicalCenter`, `Nursery`, `University`,
`RecreationFacility`, `Forum`, `DIRT`, `Garage`, `ConsumerFactory`, `GuardPost`, `LightTower`, `GORF`, `RobotCommand`,
`Observatory`, `MeteorDefense`, `TradeCenter`, `Spaceport`, `ArachnidFactory`; `ConVec`, `CargoTruck`, `RoboMiner`,
`RoboSurveyor`, `RoboDozer`, `Earthworker`, `Scout`, `RepairVehicle`, `EvacuationTransport`, `Lynx`, `Panther`, `Tiger`,
`Spider`, `Scorpion`; Waffen `Laser`, `Microwave`, `RailGun`, `EMP`, `RPG`, `AcidCloud`, `ESG`, `ThorsHammer`,
`Stickyfoam`, `Starflare`, `Supernova`, `EnergyCannon`. Fahrzeug mit Waffe: `Lynx/Microwave`. Forschungen mit ihrer
Tech-ID (z. B. `3401`).

Jeder Befehl erscheint in der KI-Spur (`art` `befehl`); falsche Teile werden nicht ausgeführt und als `art` `fehler`
gemeldet ([Abschnitt 10](#10-spur-und-fehlersuche)).

### 6.1 Drehbuch

Im Drehbuch baut, forscht und produziert die KI nur, was die laufende Phase verlangt.

| Teil | Bedeutung |
|---|---|
| `phase=N` | neue Phase mit Nummer N (1..99, die Rückmeldung `100+N` braucht N < 100). Ersetzt eine laufende Phase |
| `bauen=Typ:n[@x,y[,umkreis]],…` | Gebäude und Anzahl. Ohne Ort wählt die KI den Platz selbst; mit Ort nur dort, im Umkreis (Standard 6 Kacheln). Ist dort kein Platz frei, wartet sie (sie baut nie woanders). Minen (`CommonOreMine`, `RareOreMine`) baut der Robo-Miner nach der Erzlogik, sie zählen nicht |
| `forschen=id,…` | Forschungen (Tech-IDs). Was die Liste, der Angriff oder die Wache an Gebäuden, Fahrgestellen und Waffen braucht, forscht die KI von selbst vorher |
| `fahrzeuge=Fahrgestell[/Waffe]:n,…` | Fahrzeuge der Phase. Fehlt eine Fahrzeugfabrik, baut die KI zuerst eine |
| `grundversorgung=1` (Standard) | trotzdem Notfälle (Strom, Nahrung, Kommandozentrale, Fabrik, Schmelze), Wohnraum bei Enge, Kindergarten, Universität, Krankenhaus und ihre Forschung – sonst stirbt die Bevölkerung. `0`: wirklich nur die Liste |
| `reihenfolge=1` | Bauliste der Reihe nach statt alles Baubare gleichzeitig (Standard 0) |
| `drehbuch=0` | Drehbuch aus, die KI entscheidet wieder selbst |

Eine Phase ist fertig, wenn alle Gebäude (am befohlenen Ort) stehen, alle Forschungen erforscht und alle Fahrzeuge da
sind. Dann meldet `status(…, 1)` ihre Nummer und `status(…, 100+N)` 1. Solange sie wartet, schreibt die KI alle 4000
Ticks „Drehbuch Phase N wartet auf: …“ in die Spur. Im Drehbuch baut die KI ohne Befehl keine neuen Kampffahrzeuge, und
die Missions-Extras (Raumhafen, Spinnen, MHD, Solar, Festung, Mauern, EMP-Rakete) ruhen.

### 6.2 Angriff

| Teil | Bedeutung |
|---|---|
| `angriff=1` | Angriff jetzt vorbereiten und losschlagen. `angriff=0` nimmt einen Angriffsauftrag zurück |
| `ziel=basis` (Standard) | nächste Feindbasis |
| `ziel=basis:P` | Basis (Kommandozentrale) von Spieler P |
| `ziel=punkt:x,y` | ein Ort (auch `ort:x,y`) |
| `ziel=schwaechste` | das am schwächsten bewachte Feindgebäude |
| `art=basis` (Standard) | die Basis angreifen |
| `art=ziel` | das Ziel zerstören, dann heim |
| `art=ueberfall` | rein, zuschlagen, raus (heim, sobald das Ziel zerstört ist) |
| `art=halten` | den Ort besetzen und halten (die Truppe bewacht den Punkt) |
| `einheiten=Lynx/Microwave:6,…` | genau diese Einheiten; fehlende baut die KI (auch im Drehbuch) |
| `einheiten=beste:N` | N Fahrzeuge mit dem besten erforschten Fahrgestell und der eigenen Waffenwahl |
| `einheiten=vorhanden` | mit dem, was da ist, auch mit der Wache |
| ohne `einheiten` | die KI bestimmt die Truppe nach der verlangten Überlegenheit (mindestens drei Lynx) |
| `staerke=f` | Faktor auf die verlangte Stärke (Standard 1) |
| `parallel=1` | auf zwei getrennten Wegen gleichzeitig, wenn das Gelände sie hat |
| `emp=1` / `emp=0` | EMP-Rakete erzwingen / verbieten (ohne Angabe entscheidet die KI) |
| `rueckzug=P` | Rückzug, sobald P Prozent der höchsten Stärke verloren sind (0..95, 0 = aus) |
| `frist=T` | spätestens nach T Ticks mit dem losschlagen, was steht (Standard 20 000) |

Ohne bekanntes feindliches Gebäude wird der Angriff abgebrochen (Rückmeldung 3 = 4). Der Stand steht in `status(…, 3)`,
die Zahl beendeter befohlener Angriffe in `status(…, 4)`.

### 6.3 Verteidigung

| Teil | Bedeutung |
|---|---|
| `verteidigung=1` | Verteidigung nach Befehl. `verteidigung=0`: die KI verteidigt wieder selbst |
| `wache=N` | Größe der Wache: N Fahrzeuge (wie `einheiten=beste:N`) |
| `einheiten=…` | genaue Einheiten der Wache (Format wie beim Angriff, auch `beste:N`, `vorhanden`) |
| `bereich=x1,y1,x2,y2` | Wachgebiet; die Wache wartet in seiner Mitte |
| `turm=Waffe` | Waffe neuer Wachtürme, z. B. `turm=ESG` |
| `patrouille=1/0` | Patrouille um die Basis an/aus (setzt `wachePatrouille`; geht auch ohne `verteidigung`) |

### 6.4 Neue Basen

```
basis=x,y[,zweck][,bakeX,bakeY]
```

| Teil | Bedeutung |
|---|---|
| `x,y` | Ort der neuen Basis (Kachel) |
| `zweck` (optional) | `erz`, `platz`, `front` oder `zuflucht`: ihr erster Zweck (Erz abbauen, Platz für die Kolonie, Vorposten an einer Engstelle, Ausweichort bei Belagerung). Weggelassen, leer, `ki` oder `auto`: die KI entscheidet |
| `bakeX,bakeY` (optional) | die Bake, die sie abbaut (höchstens 3 Kacheln daneben); ohne: alle Baken im Umkreis von 8 Kacheln |

Beispiele: `basis=10,20` · `basis=10,20,front` · `basis=10,20,erz,26,6` · `basis=10,20,26,6` (Bake ohne Zweck) ·
`basis=10,20,,26,6`.

Jede Zeile `basis=` ist ein eigener Auftrag; die Aufträge werden der Reihe nach nummeriert (ab 1) und nacheinander
ausgeführt. Wie weit eine Basis ausgebaut wird (beliefert von daheim oder selbstständig mit eigener Strukturfabrik,
Fabriken, Kolonie, Türmen, Wache), entscheidet die KI aus ihrer Lage. Ein Befehl hat Vorrang vor eigenen Gründungen:
solange ein befohlener Posten auf sein Erz wartet, gründet die KI nicht selbst. Die KI gründet erst, wenn Erz (und
Seltenerz für ConVecs nach Tech 5317) reicht; fehlt Seltenerz, baut sie zuerst die Seltenerz-Versorgung. Die Mission
sollte darum genug Erz geben oder eine Bake in Reichweite haben. Ein Auftrag wird verworfen, wenn alle sieben Plätze
für Basen belegt sind.

**Alt, weiter gültig:** `aussenposten=x,y,groesse[,bakeX,bakeY]` wird als neue Basis am Ort gelesen, Zweck Erz, die Bake
bleibt; **die Größe wird ignoriert** (früher 1 Mine, 2 gesichert, 3 Basis, 4 unabhängig – heute ist jede befohlene Basis
eine volle Basis). Alte Missionen laufen damit unverändert.

Falscher Text (Ort fehlt, unbekannter Zweck, Bake mit nur einer Zahl) wird nicht ausgeführt, zählt nicht als Auftrag und
erscheint in der Spur als `Befehl: 'basis=…' -- <Grund>`.

### 6.5 Einstellungen

Alles andere in einem Befehl ist eine Einstellung mit Zahlenwert:

| Teil | Bedeutung |
|---|---|
| `rolle=N` | Rolle wechseln ([5.2](#52-rollen)) |
| `stufe=N` | Schwierigkeit setzen, 0..2 ([5.1](#51-schwierigkeit)) |
| `eigeneAngriffe=0/1` | eigene Angriffe aus/an |
| `missionsModus=0/1` | Missionsmodus aus/an |
| `gruendung=0/1` | Gründungsplaner aus/an |
| `patrouille=0/1` | Patrouille der Wache |
| jede Stellschraube | z. B. `zbWache=6`, `kigaAus=30`, `ueberlegenheit=1.5` ([Anhang](#11-anhang-alle-stellschrauben)) |

Stufe und Rolle werden nach jeder Änderung neu auf den Satz gerechnet. Ein Wert, der keine Zahl ist, oder ein
unbekannter Name wird gemeldet und nicht übernommen.

## 7. Rückmeldungen (status)

`int op2ki::status(int spieler, int code)` fragt die KI. Ohne geladene KI (oder mit einer `op2ki.dll` vor 1.1) ist die
Antwort 0.

| Code | Antwort |
|---|---|
| 1 | Nummer der zuletzt fertigen Phase (0 keine) |
| 2 | laufende Phase (0 keine) |
| 3 | Stand des befohlenen Angriffs: 0 keiner, 1 Truppe wird gebaut, 2 unterwegs, 3 zuletzt gewonnen, 4 zuletzt abgebrochen |
| 4 | Zahl beendeter befohlener Angriffe |
| 5 | Tick des letzten Angriffs auf die Basis (0 noch keiner) |
| 6 | Satelliten im All (EDWARD- und Solarsatelliten) |
| 7 | Zahl der Gebäude |
| 8 | Zahl der Kampffahrzeuge |
| 9 | Kampfwert der Armee |
| 10 | befohlene Basen, die stehen (selbstständig, Kommandozentrale steht) |
| 11 | Zahl der stehenden Basen **mit** der Startbasis (fertige Kommandozentralen; näher als 30 Kacheln beieinander zählen als eine) |
| 12 | Zahl der bisherigen Befehle `basis=`/`aussenposten=` (fehlerhafte zählen nicht) |
| 100 + N | Phase N fertig: 1 ja, 0 nein (N = 1..99) |
| 200 + N | befohlene Basis N (Reihenfolge der Befehle `basis=`/`aussenposten=`, ab 1): 0 kein solcher Befehl, 1 unterwegs (angenommen, Gründung läuft), 2 steht, 3 verloren (stand, Kommandozentrale zerstört), 4 verworfen (alle Plätze belegt) |

Andere Codes liefern 0.

## 8. Speichern und Laden

OP2 speichert die Daten der KI-DLL nicht. `op2ki.hpp` merkt sich darum Start, Stellschrauben und Befehle in
`op2ki::Speicher`, und die Mission legt das in ihren eigenen Spielstand:

```cpp
struct SaveData { /* ... */ op2ki::Speicher op2ki; };
SaveData save;                                       // ueber ExportSaveLoadData / SaveRegions an OP2 gegeben

// InitProc:
op2ki::speicher(&save.op2ki);
op2ki::start(1, MkXY(1, 1), breite, hoehe, x, y, true, 3, 3, 500);

// AIProc, jeden Tick:
op2ki::speicher(&save.op2ki);                        // auch nach dem Laden setzen (InitProc lief dann nicht)
op2ki::fortsetzen();                                  // vor schritt()
op2ki::schritt(1);
```

- `op2ki::speicher(&s)` sagt `op2ki.hpp`, wo es schreiben soll. `start` merkt sich Ursprung, Kartengröße, Startplatz
  und Stellschrauben-Text je Spieler; `befehl` merkt sich die letzte Phase, die letzte Verteidigung und alle weiteren
  Einstellungen und Basis-Befehle (Angriffsbefehle nicht).
- `op2ki::fortsetzen()` tut im laufenden Spiel nichts. Nach dem Laden lädt es `op2ki.dll`, startet die KI für jeden
  gemerkten Spieler ohne Startausrüstung neu (sie baut ihr Bild aus der Spiellage neu auf) und schickt die gemerkten
  Befehle wieder: zuerst Einstellungen und Basen, dann Verteidigung, zuletzt die Phase.
- Größen je Spieler: Stellschrauben 511 Zeichen, Phase 767, Verteidigung 191, übrige Befehle 255 (bei Überlauf bleibt
  der letzte Befehl). `Speicher` hat sieben Plätze (Spieler 0..6).
- Nach dem Laden zählt die KI Phasen, Angriffe und Basis-Aufträge neu: `status` 1/4/12 und 100+N beginnen wieder bei
  0, die wieder geschickten `basis=`-Befehle bekommen neue Nummern ab 1. Eine Mission, die auf diese Rückmeldungen
  wartet, sollte ihren eigenen Fortschritt im Spielstand halten.

Die mitgelieferten Duell- und Zuschau-Missionen nutzen `Speicher` nicht; dort wird Spielstand-Laden nicht unterstützt.

## 9. Brücke, Versionen, Verträglichkeit

- Die KI sieht das Spiel nur über den Trait `World` (`kern/src/cpp/world.rs`). In der DLL setzt
  `dll/src/extern_world.rs` ihn auf eine Rufschnittstelle um; `missionen/gemeinsam/op2ki_bruecke.hpp` beantwortet die
  Rufe in der Mission mit der OP2-API. Beide Dateien erzeugt `werkzeug/bruecke.py`.
- **Feste Rufnummern:** jede Methode hat eine feste Nummer. Eine ältere Missions-DLL läuft mit einer neueren
  `op2ki.dll`; Rufe, die sie nicht kennt, beantwortet sie mit 0, und die KI kommt damit zurecht (z. B. ohne Ruf 141
  gilt freie Moral, ohne Ruf 142 die Stufe aus `stufe` bzw. „schwer“). Für neue Rufe die Mission mit dem neuen
  `op2ki_bruecke.hpp` neu bauen. In v2.0.0 hat sich an den Rufen nichts geändert (nur die Namen in den Kommentaren des
  erzeugten Headers sind jetzt die englischen des Traits).
- **Exporte von `op2ki.dll`** (cdecl): `ki_abi`, `ki2_neu`, `ki2_parameter`, `ki2_start`, `ki2_schritt`, `ki2_befehl`,
  `ki2_status`, `ki2_ende`. Die Namen bleiben deutsch, damit ältere Missions-DLLs sie finden. `ki2_befehl`/`ki2_status` gibt es seit
  op2-ki 1.1; `op2ki.hpp` prüft sie beim Laden und kommt ohne sie aus (Befehle wirken dann nicht, `status` liefert 0).
  `ki2_ende(h)` (seit v2.1.0) gibt die Instanz aus `ki2_neu` frei und setzt den Partie-Zustand zurück; `op2ki::ende()`
  kommt ohne ihn aus. Missions-DLLs ohne `ende()` laufen mit der neuen `op2ki.dll` wie bisher.
- **Header-API** (`op2ki::laden`, `parameterText`, `start`, `schritt`, `befehl`, `status`, `Speicher`, `speicher`,
  `fortsetzen`) ist seit v1.1 unverändert; v2.1.0 ergänzt `ende` (und `op2::crash::uninstallHandler` in
  `op2_crash.hpp`).
- Ab v2.0.0 heißen die Rust-Bezeichner im Kern englisch (z. B. `cpp::world::World`, `cpp::step`, `cpp::globals`).
  Wer die KI direkt aus Rust an eine andere Engine hängt, siehe [sim/README.md](sim/README.md); für Missions-DLLs
  ändert sich nichts.

## 10. Spur und Fehlersuche

- `OPU\logs\<Mission>-KI.jsonl`: jede Entscheidung der KI mit Begründung, eine JSON-Zeile je Entscheidung (`t` Tick,
  `art`, Ort, Text). Befehle der Mission stehen dort mit `art` `befehl` (z. B. `Befehl: Phase 1 -- 3 Bauten, …`,
  `Befehl: neue Basis 1 bei 10,20 (Zweck erz, Bake 26,6)`), Fehler mit `art` `fehler` (z. B. `Befehl: 'rolle=x' ist
  keine Zahl`, `Befehl: unbekannte Stellschraube 'foo'`).
- Das Missions-Log (`op2::log`) zeigt das Laden der DLL (`Rust-KI 2: op2ki.dll aus …`, `geladen, ABI 1`) und Abstürze
  innerhalb der KI (`Rust-KI 2: Absturz in schritt …`); die KI fängt solche Fehler ab, das Spiel läuft weiter. Beim
  Entladen der Mission steht dort `op2-ki: beendet, op2ki.dll entladen`.
- Zum Ausprobieren: `OPU\logs\KI-Parameter-P<n>.txt` mit `name=wert`-Zeilen ändert Stellschrauben ohne Neubau.

## 11. Anhang: alle Stellschrauben

Name, Standard der öffentlichen `op2ki.dll` (eingebauter Spielstand, sonst Code-Standard) und Bedeutung. Werte, die
nur für Eden gelten, stehen in Klammern. Der Missionsmodus ändert einige
Werte ([5.3](#53-was-der-missionsmodus-einschaltet)), ebenso Stufe und Rolle. Reine Mess- und Testschalter
(`eroeffAus`, `turmStueckAus`, `moralHalten`, `testAngriff`, `testPosten`, `sonde`, `testPostenX/Y`, `testPostenGroesse`, `testBakeX/Y`, `testStaerke`) sind nicht aufgeführt.

| Name | Standard | Bedeutung |
|---|---|---|
| `reaktion` | 15000 | Ticks, die die KI zum Nachruesten braucht (Feindwachstum, Fabrikentscheidung) |
| `horizont` | 9233.94 | Planungshorizont der Rohstoffbilanz |
| `ueberlegenheit` | 1.2702 | so viel staerker muss die Truppe fuer Basis- und Zielangriff sein |
| `fabrikGewinn` | 0.8052 | weitere Fahrzeugfabrik, wenn die Aufruestung danach hoechstens so lange dauert |
| `reserveStart` | 0.8 | Reserve auf die Feindarmee zu Beginn |
| `reserveLernrate` | 0.476 | Anstieg der Reserve je Anteil verlorenen Kampfwerts in einem Gefecht |
| `reserveRueckgang` | 1 | Faktor nach einem Gefecht ohne Verluste |
| `reserveMax` | 4 | Deckel der Reserve |
| `turmAnteil` | 0.8 | Anteil des Solls, den Wachtuerme decken duerfen |
| `zermuerbAbstand` | 2000 | Ticks zwischen Zermuerbungsangriffen (Start) |
| `schmelzeNutzen` | 1.4966 | Mindestnutzen (beseitigter Engpass / Kosten) fuer Schmelze bzw. Seltenerz-Schmelze |
| `wohnraumGrenze` | 98 | Auslastung in %, ab der Wohnraum dringlich ist und kein Haus ueberzaehlig |
| `freischaltWert` | 0.516 | Anteil am Nutzen der Techniken, die eine Technik freischaltet |
| `nahRadius` | 40 | Feind-Kampfeinheiten so nah an der Basismitte = Angriff auf die Kolonie |
| `heimHalten` | 1.6362 | Faktor auf das, was beim Angriff daheim bleiben muss |
| `steigerung` | 1.5 | jeder Angriff soll so viel staerker sein als der letzte (Eskalation) |
| `vorsorge` | 57.4926 | Militaerforschung mindestens, solange ein Feind bekannt und kein Kampffahrzeug erforscht ist |
| `seltenGewinn` | 0.25 | Seltenerz-Schmelze bauen und betreiben, sobald Fahrzeuge mit Seltenerz so viel mehr Kampfkraft je Erz bringen (0.25 = +25 %) |
| `schmelzenJeMine` | 2 | neue Erzmine, sobald so viele Schmelzen je Mine stehen (und Erz fehlt); 2 = Mine voll |
| `empSchwelle` | 1 | EMP-Rakete, wenn die gelaehmte Abwehr >= Schwelle x Kosten der Rakete (in Kampfwert) |
| `risikoAnteil` | 0.75 | Anteil der Wache, der beim Angriff mindestens mitfaehrt |
| `angriffMarge` | 0.03 | Zermuerben: erwarteter Gewinn mindestens dieser Anteil der eigenen Staerke |
| `rueckzugAb` | 0.8 | Rueckzug, wenn eigene Staerke vor Ort < Faktor x feindliche Staerke vor Ort |
| `gelaende` | 1 | Erweiterung Gelaende: Tuerme und Wache an der Engstelle (0 aus, 1 an) |
| `engMin` | 6 | Engstelle fruehestens so viele Wegkacheln von der Basis |
| `engMax` | 32 | Engstelle hoechstens so weit |
| `engBreite` | 14 | Querschnitt hoechstens so breit (Kacheln), sonst offenes Feld |
| `engTuerme` | 3 | Wachtuerme je Pass |
| `engHinter` | 2 | Tuerme und Wache so viele Kacheln hinter dem Pass (eigene Seite) |
| `zweitbasis` | 1 | Erweiterung Zweitbasis (0 aus, 1 an) |
| `zbMinWeg` | 28 | Bakenfeld mindestens so viele Wegkacheln von der Basis |
| `zbNutzen` | 1 | Mehrertrag im Horizont / Kosten, ab dem gebaut wird |
| `zbTuerme` | 3 | Wachtuerme der Zweitbasis |
| `zbFabrik` | 1 | Fahrzeugfabrik an der Zweitbasis (0/1) |
| `zbStruktur` | 1 | Strukturfabrik an der Zweitbasis und am Aussenposten der Mission Groesse 4 (selbststaendige Bauweise, op2-ki#9): 0 nie, 1 nach Nutzen (Lieferkosten gegen Kosten), 2 immer |
| `personalSpanne` | 0.3 | Personal ueber alle Basen (op2-ki#10): Rang eines Gebaeudes fuers Personal = Rang des Typs x Gewicht seiner Basis; das Gewicht (Basiswert gegen den der Startbasis) liegt in 1 +- personalSpanne (0 = alle Basen gleich) |
| `bedarfJeBasis` | 0 | Bedarfe je Basis (op2-ki#21, Bauwahl je Basis aus ihrer Lage): 0 = Modus A "Kolonie spielerweit" (Wohnraum, Nahrung, Labore, Moral, Raumfahrt deckt der Spieler als Ganzes; je Basis Schmelzen/Minen, Tuerme, Garage, Strom nur selbststaendig), 1 = Modus B "alles je Basis" (jede Basis deckt auch Wohnraum, Nahrung und Moral fuer ihre Leute) |
| `zbFeindAbstand` | 1.2 | Zweitbasis nur, wenn der Feind mindestens so viel weiter weg ist als wir (Faktor) |
| `engDringlichkeit` | 60 | Verteidigung mindestens so dringlich, solange der Pass unbesetzt ist (Gelaende) |
| `engMauerBreite` | 3 | Pass bis zu dieser Breite bis auf eine Luecke zumauern (0 = nie) |
| `zbArmee` | 1 | Zweitbasis erst, wenn die eigene Armee mindestens diesen Anteil des Solls hat |
| `zbInstanz` | 1 | Zweitbasis als Eintrag in `basen` (Basen als Instanzen): eigene Plaetze, Bauliste, Erzrouten, Roehren in der Basis-Schleife; mit zbStruktur eigene BuildingGroup, sonst die der Startbasis (0 = aus: sie gehoert der Startbasis) |
| `zbAnzahl` | 1 | Zweitbasis: hoechstens so viele (Nutzer 2026-11-19: feste Zahl, spaeter je Schwierigkeit), 0..4 |
| `zbOffen` | 0 | Zweitbasis bereit (lernbar, Nutzer 2026-11-19): hoechstens so viele offene Bauplaetze daheim, Bedrohung unter zbBedrohung, Feindarmee hoechstens zbFeind x eigene, Erz mindestens zbErz x (Kommandozentrale + Schmelze), freie Arbeiter mindestens zbArbeiter x Bedarf der Zweitbasis |
| `zbBedrohung` | 50 | gehoert zu `zbOffen` (Zeile davor) |
| `zbFeind` | 1 | gehoert zu `zbOffen` (Zeile davor) |
| `zbErz` | 1 | gehoert zu `zbOffen` (Zeile davor) |
| `zbArbeiter` | 1 | gehoert zu `zbOffen` (Zeile davor) |
| `zbUeberschuss` | 1 | Zweitbasis: Erzueberschuss (Bilanz) verlangen (1) oder nicht (0) -- lernbar |
| `gruendung` | 1 | Gruendungsplaner (op2-ki#7, Mehrbasen 1): neue Basen nach Nutzen gegen Kosten und Risiko statt der Sperren aus bereit() (zbArmee, zbBedrohung, zbFeind, zbOffen, zbErz, zbArbeiter, zbUeberschuss) und ohne feste Zahl zbAnzahl (0 = aus: bisheriger Weg) |
| `gpRisiko` | 1 | Gruendungsplaner: Gewicht des Risikos (Verlustchance x Wert der Basis); Rollen setzen es (defensiv/Kolonie vorsichtig, aggressiv mutig) |
| `gpAnzahl` | 7 | Gruendungsplaner: hoechstens so viele Basen ausser der Startbasis (nur Obergrenze fuer Tests, hoechstens 7 = MAX_BASEN - 1) |
| `gpAnlaesse` | 1 | Gruendungsplaner, Anlaesse Platzmangel, Ausweichen und Front/Vorposten (op2-ki#23, Stufen 2+3; 0 = nur Anlass Erz; Standard 1 seit op2-ki#30) |
| `platzFern` | 12 | Kein Platz am Roehrenstutzen: freien Platz bis zu diesem Abstand nehmen und per Roehre anschliessen (0 = nie) |
| `roehreKachel` | 20 | Platz ohne Anschluss (neues Modell): Wertung je noetiger Roehrenkachel, in Abstand^2-Kacheln zur Basismitte |
| `vorplan` | 1 | Bebauungsplan (Rust, nur mit kampfModell): Plaetze fuer den Bedarf im Horizont vorab reservieren (0 = aus) |
| `wehrlos` | 1 | Rust: wehrloser Feind -> ganze Angriffstruppe (1 an, 0 alt) |
| `welle` | 0 | Rust: groesste Angriffswelle in Fahrzeugen, Rest folgt als Nachschub (0 = alles auf einmal) |
| `turmOhneNetz` | 0.55 | gehoert zu `welle` (Zeile davor) |
| `mauerLinie` | 0 | Mauerlinie (Rust, Nutzer 2026-11-19): Tuerme einer Front in einer waagerechten/senkrechten Reihe, dazwischen eine durchgehende Mauer statt verstreuter Stuecke, mit Tor neben einem Turm (0 = aus); Laenge je Seite, Torbreite und Abstand zwischen zwei Toren in Kacheln |
| `mauerLaenge` | 4 | gehoert zu `mauerLinie` (Zeile davor) |
| `torBreite` | 2 | gehoert zu `mauerLinie` (Zeile davor) |
| `torAbstand` | 10 | gehoert zu `mauerLinie` (Zeile davor) |
| `mauerSchub` | 4 | gehoert zu `mauerLinie` (Zeile davor) |
| `zugangMauer` | 0 | Zugangsmauern (Rust, Nutzer 2026-11-19): Ring im Wegabstand zmAbstand um die Kolonie, Zugaenge bis zmKlein Kacheln offen, bis zmMax Mauer mit Tor (torBreite) und zwei Tuermen zmHinter Kacheln dahinter (0 = aus) |
| `zmAbstand` | 8 | gehoert zu `zugangMauer` (Zeile davor) |
| `zmKlein` | 3 | gehoert zu `zugangMauer` (Zeile davor) |
| `zmMax` | 14 | gehoert zu `zugangMauer` (Zeile davor) |
| `zmHinter` | 2 | gehoert zu `zugangMauer` (Zeile davor) |
| `zmSchild` | 5 | Laenge der Schildmauer vor breiten Zugaengen (mehr als zmMax Kacheln) |
| `fwAufruest` | 11600 | Fruehe Wehr (fest): Mindest-Aufruestzeit eines Gegners in Ticks, Fahrzeit je Wegkachel, Mindest-Armee-Soll und das Zeitfenster um den geschaetzten fruehesten Angriff (Vorlauf davor, Nachlauf danach) -- lernbar |
| `fwFahrt` | 40 | gehoert zu `fwAufruest` (Zeile davor) |
| `fwWert` | 16 | gehoert zu `fwAufruest` (Zeile davor) |
| `fwVorlauf` | 6000 | gehoert zu `fwAufruest` (Zeile davor) |
| `fwNach` | 5000 | gehoert zu `fwAufruest` (Zeile davor) |
| `fwBedrohung` | 60 | Fruehe Wehr: erwartete Bedrohung zum geschaetzten fruehesten Angriff (0..100) |
| `fwVorrang` | 0.9 | Fruehe Wehr: Daempfung der anderen Bereiche, solange die Mindestabwehr fehlt (0..1) |
| `eroeffLabor` | 80 | Eroeffnung der Forschung (fest, forschung/labore.rs EROEFFNUNG): Dringlichkeit des Labors, das ihr naechstes Thema braucht (lernbar) |
| `eroeffBis` | 25000 | Eroeffnung nur, wenn der frueheste Angriff (fruehe Wehr) bis zu diesem Tick kommt -- auf grossen Karten mit spaetem Angriff forscht die KI wie sonst (lernbar) |
| `eroeffWarten` | 3000 | Eroeffnung: so viele Ticks darf ein Labor auf ihr naechstes Thema warten, dann forscht es wie sonst (lernbar) |
| `wacheRand` | 5 | Wachgebiet: Rand um die Gebaeude der Basis und hoechster Abstand von der Mitte, bis zu dem Gebaeude zaehlen (lernbar) |
| `wacheMax` | 30 | gehoert zu `wacheRand` (Zeile davor) |
| `seltenOhne` | 0.3 | Forschungsziel, das nur mit Seltenerz baubar ist, solange keins da ist: Anteil seines Nutzens (lernbar) |
| `geleit` | 0 | Geleitschutz: Wache faehrt zu Feinden an Lastwagen, Bergbau und Minen ausserhalb des Wachgebiets |
| `panzerFrueh` | 0 (Eden: 3) | Panzerung frueh mehr wert (Nutzer 2026-11-20): Zuschlag auf den Panzerungsnutzen, faellt bis Tick PAR panzerBis auf 0 |
| `marschHeil` | 0 | Feldherr (Nutzer 2026-11-19): beim Losschlagen bleiben Fahrzeuge mit mehr als diesem Schadensanteil daheim (Wache, Garage, Reparatur) -- beschaedigte fahren langsamer (op2-sim movement: Zeit + Schaden/HP) und reissen die Truppe auseinander (0 = aus) |
| `aufmarschFeind` | 0 | Feldherr: der Aufmarschpunkt liegt auch so viele Kacheln von feindlichen Kampffahrzeugen weg, nicht nur 9 von den Tuermen -- gemessen 2026-11-21: die Truppe sammelte sich mitten in der Feindarmee und starb vor dem Angriff (0 = aus) |
| `moralFest` | 0 | Stabile Moral (Mehrspieler 75): Moral nicht freigeben, keine Gebaeude und Dringlichkeiten fuer Wohnraum, Medizin, Freizeit (0 = aus) |
| `vorrat` | 0 | Bausaetze aus dem Vorrat der Strukturfabriken zuerst bauen, neue nur mit freier Bucht (Savant in op2-rs: Missionen fuellen die Buchten). 0 = aus (Standard, Mehrspieler unveraendert). Rust 2026-11-26. |
| `missionsModus` | 0 | Missionsmodus (Nutzer 2026-11-22, modus.rs): 1 = Mission statt Mehrspieler |
| `stufe` | -1 | Schwierigkeit 0 leicht, 1 mittel, 2 schwer; -1 = aus dem Spiel (Missionsmodus) bzw. schwer (Mehrspieler) |
| `rolle` | 0 | Rolle: 0 keine, 1 aggressiv, 2 defensiv, 3 Kolonie |
| `eigeneAngriffe` | 1 | Eigene Angriffe der KI (1 an, 0 aus; Angriffe per Trigger der Mission bleiben moeglich) |
| `schonfrist` | 0 | Kein eigener Angriff vor diesem Tick (die Stufe setzt ihn) |
| `ueberlegMin` | 1 | Untergrenze der verlangten Ueberlegenheit beim Basisangriff (Standard 1; Rolle aggressiv 0,85) |
| `minenUmkreis` | 0 | Minen nur im Umkreis von so vielen Kacheln um eine Basis (0 = aus; Missionsmodus 35, Nutzer 2026-11-22) |
| `minenJeSorte` | 0 | hoechstens so viele Minen je Erzsorte und Basis (0 = unbegrenzt; Missionsmodus 1) |
| `wacheVorBasis` | 0 | Warte- und Sammelplatz der Armee vor dem bebauten Umkreis statt in der Basis (Missionsmodus 1) |
| `wachePatrouille` | 0 | Wache patrouilliert ohne Angriff um die Basis (Missionsmodus 1), Ticks je Patrouillenpunkt |
| `wachePatrouilleTakt` | 2000 | gehoert zu `wachePatrouille` (Zeile davor) |
| `bezirke` | 0 | Hauptbasis in Bezirken (Industrie, Wohnen, Forschung, Energie) statt dicht um die Mitte (Missionsmodus 1) |
| `gebietAuto` | 0 | Gebiet der Basis selbst finden (schmalster Ring) und alle Zugaenge befestigen, auch an der zweiten Basis (Missionsmodus 1) |
| `kernLuft` | 0 | luftiger Kern mit kurzen Roehren (bezirke::kernPlatz; Missionsmodus 1) und Vorrang offener Roehren (Erz vorgemerkt, Armee wartet; Missionsmodus 1) |
| `roehrenVorrang` | 0 | gehoert zu `kernLuft` (Zeile davor) |
| `roehreAnNetz` | 0 | Roehren enden an der naechsten Netzroehre, kein zweiter Strang neben einem schon verlegten Weg (Missionsmodus 1) |
| `kigaBremse` | 0 | Kindergaerten bei Ueberbevoelkerung oder Nahrungsverlust stilllegen (Missionsmodus 1) |
| `kigaAus` | 20 | Kindergarten aus ueber so vielen freien Arbeitern, wieder an darunter (kigaBremse) |
| `kigaAn` | 15 | gehoert zu `kigaAus` (Zeile davor) |
| `missionZiel` | 0 | Missionsmodus: Ziel der KI (0 = wie die Mission startet; 1 Satellit/Raumhafen, 2 Bevoelkerung, 3 Feind vernichten) |
| `raumhafen` | 0 | Missionsmodus: einen Raumhafen in die Mitte der Basis bauen, mit Festung (1) |
| `spinnen` | 0 | Missionsmodus, Plymouth: Spinnenfabrik und Spinnen fuer die Reparatur, je Basis (1) |
| `aufstieg` | 0 | Missionsmodus: Fahrzeuge steigen mit der Forschung auf -- bestes erforschtes Fahrgestell (Tiger > Panther > Lynx), Waffe nach der Paarungs-Arena, Forschung dorthin (1) |
| `mhd` | 0 | Missionsmodus: MHD-Generator, sobald Seltenerz da ist (1) |
| `solar` | 0 | Missionsmodus: Solarsatellit starten und ein Solarkraftwerk bauen (1) |
| `zbWache` | 4 | Missionsmodus, zweite Basis: Kampffahrzeuge ihrer eigenen Wache (4) und unter Bedrohung (6); 0 = keine Wache |
| `zbWacheDruck` | 6 | gehoert zu `zbWache` (Zeile davor) |
| `zbVorrang` | 3000 | Missionsmodus, zweite Basis: so lange (Ticks) bleibt das Erz fuer ihren naechsten Bau vorgemerkt (Vorrang vor der Hauptbasis), erneuert solange sie wartet (3000); 0 = kein Vorrang |
| `marschEtappe` | 12 | Etappenlaenge in Wegkacheln |
| `marschRadius` | 6 | Radius (Kacheln) um den Etappenpunkt, in dem die Gruppe als beisammen zaehlt |
| `marschAnteil` | 0.75 | Anteil der Gruppe, der am Etappenpunkt stehen muss, bevor es weitergeht |
| `sparBedrohung` | 50 (Eden: 200) | Bis zu welcher Bedrohung die Fabrik fuer eine lohnende Schmelze spart (frueher fest 50) |
| `laserTuerme` | 0 | Eden vor der Railgun (5506): so viele Tuerme ueber MAX_WT hinaus, eigener Turmanteil am Armee-Soll (0 = wie sonst), keine eigenen Angriffe (0 = aus) |
| `laserTurmAnteil` | 0 | gehoert zu `laserTuerme` (Zeile davor) |
| `laserKeinAngriff` | 0 | gehoert zu `laserTuerme` (Zeile davor) |
| `panzerBis` | 80000 | gehoert zu `laserTuerme` (Zeile davor) |
| `geleitRadius` | 8 | gehoert zu `laserTuerme` (Zeile davor) |
| `geleitMax` | 45 | gehoert zu `laserTuerme` (Zeile davor) |
| `geleitUeber` | 1.2 | gehoert zu `laserTuerme` (Zeile davor) |
| `fabrikErz` | 1 | Rust: weitere Fahrzeugfabrik, wenn der Erzzufluss mehr ist als die Fabriken verbauen (1 an), Auslastungsschwelle |
| `fabrikAuslastung` | 1 | gehoert zu `fabrikErz` (Zeile davor) |
| `schwachstelle` | 0 | Rust: Zermuerben auf die lohnendste schwach verteidigte Stelle (Wert/oertliche Abwehr; 1 an) |
| `zugang` | 0 | Rust: Zugaenge zum ganzen Kolonie-Raum sichern statt zur Basismitte (1 an; braucht gelaende) |
| `zugangGruppen` | 1 | Rust: Zugangsgruppen an den weiteren Paessen (1 an) |
| `aussenWache` | 0 | Wachen an gefaehrdeten Aussenposten nach der Schwachstellen-Rechnung aus Feindsicht (planung/aussen.rs aussenSchwach; frueher der Handpfad von truppAbwehr; 0 = aus: 2 Wachen nach Angriff, 1 bei Bedrohung) |
| `wertungTick` | 0 | Ende der Wertung in Ticks (0 = 200000); Nutzer 2026-11-18: Missionen-Partien bis 1 000 000 |
| `missionen` | 0 | Missionen statt festem Basisangriff (Nutzer 2026-11-18): Ueberfall, Erz/Pass/Vorposten halten, Entscheidungsschlag, Abwehr (1 an) |
| `missionHorizont` | 20000 | Missionen: Planungshorizont (Ticks) fuer Erzwerte, hoechstens gleichzeitige Missionen, Rueckzug unter diesem Anteil des Startwerts, verlangte Ueberlegenheit vor Ort, Wert eines Sieges (Erz) |
| `missionMax` | 4 | gehoert zu `missionHorizont` (Zeile davor) |
| `missionRueck` | 0.6 | gehoert zu `missionHorizont` (Zeile davor) |
| `missionUeberleg` | 1.5 | gehoert zu `missionHorizont` (Zeile davor) |
| `missionSieg` | 60000 | gehoert zu `missionHorizont` (Zeile davor) |
| `missionLernen` | 0 | Missionen lernen aus ihren Verlusten (1 an): Abwehrschaetzung je Art mal (Vorwissen + gemessen) / (Vorwissen + geschaetzt); Vorwissen-Faktoren aus der Lernrunde fuer Ueberfall, Halten (Erz/Pass/Vorposten), Entscheidung, Abwehr |
| `missionKorrUeberfall` | 1 | gehoert zu `missionLernen` (Zeile davor) |
| `missionKorrHalten` | 1 | gehoert zu `missionLernen` (Zeile davor) |
| `missionKorrEntscheidung` | 1 | gehoert zu `missionLernen` (Zeile davor) |
| `missionKorrAbwehr` | 1 | gehoert zu `missionLernen` (Zeile davor) |
| `parallelUmweg` | 1.4 | Angriff ueber zwei getrennte Wege (Befehl parallel=1): Umweg-Faktor von daheim, Mindestabstand der Wege |
| `parallelAbstand` | 8 | gehoert zu `parallelUmweg` (Zeile davor) |
| `parallelTiefe` | 3 | Rust: Reihen, die in einem Gang gleichzeitig in Reichweite kommen (Truppe > Breite x Tiefe -> teilen; 0 = immer) |
| `moralWert` | 1 | Moral (Rust): Wert einer Moralstufe in Bewohnern je Bewohner (Waehrung von kolonieNutzen) |
| `erzAusbau` | 1 | Erz (Rust, nur mit kampfModell): Bedarf aus dem Bebauungsplan, Schmelze vor Garage/RCC, Sparen fuer die Schmelze (0 = aus) |
| `turmVorne` | 3 | Wachtuerme der Kolonie (Rust, Stellschrauben fuers Training; Standard = bisheriges Verhalten): Abstand der Turmlinie vor dem aeussersten Gebaeude (Kacheln), Abstand der Tuerme in der Linie und zwischen den Reihen, Gewicht der Feindrichtung gegen Seiten, von denen schon angegriffen wurde, und Faktor fuer Turmwaffen, die ueber Mauern schiessen (Saeure, ESG, RPG, Thor, EMP, Stickyfoam), in der Waffenwahl des Turms |
| `turmAbstand` | 2 | gehoert zu `turmVorne` (Zeile davor) |
| `turmFront` | 2 | gehoert zu `turmVorne` (Zeile davor) |
| `turmUeberMauer` | 1 | gehoert zu `turmVorne` (Zeile davor) |
| `gefecht` | 1.5 | Gefechtsfuehrung (Rust, nur mit kampfModell): Ziele im Nahkampf alle 4 Ticks verteilen (0 = aus); Radius des Gefechts und wie weit eine Einheit ueber ihre Reichweite hinaus fuer ein Ziel vorruecken darf (Kacheln) |
| `gefechtRadius` | 10 | gehoert zu `gefecht` (Zeile davor) |
| `gefechtSpiel` | 2 | gehoert zu `gefecht` (Zeile davor) |
| `schaumAnteil` | 0 | Stickyfoam-Anteil der Angriffstruppe (Plymouth, Rust; 0 = keiner) |
| `gefechtStellung` | 1 | Gefechtsfuehrung: ausserhalb feindlicher Feuerreichweite stellen, wo es deutlich besser ist (0 = aus) |
| `gefechtSperre` | 40 | Gefechtsfuehrung: Sperrzeit zwischen zwei Ausweichzuegen einer Einheit (Ticks) |
| `gefechtAbstand` | 1 | Rust: Abstand halten bei Reichweitenvorteil (1 an), Sperre zwischen zwei Rueckzuegen in Ticks |
| `gefechtAbstandSperre` | 12 | gehoert zu `gefechtAbstand` (Zeile davor) |
| `gefechtReichweitePlus` | 1 | Gefechtsfuehrung: Sicherheitszuschlag auf die feindliche Reichweite (Kacheln) |
| `gefechtBedrohungWert` | 1 | Gefechtsfuehrung: Gewicht je Schuetze: 0 = jeder zaehlt 1, 1 = nach Kampfwert |
| `gefechtTurmGewicht` | 1 | Gefechtsfuehrung: Faktor fuer Tuerme in der Bedrohung |
| `gefechtAusweich` | 2 | Gefechtsfuehrung: wie weit eine Einheit ausweichen darf (Kacheln) |
| `gefechtBesser` | 0.25 | Gefechtsfuehrung: um welchen Anteil der jetzigen Bedrohung das neue Feld besser sein muss |
| `gefechtRueckzugSchaden` | 0.5 | Gefechtsfuehrung: ab welchem Schaden (Anteil HP) eine Einheit ganz herausgeht |
| `gefechtZielStrafe` | 200 | Gefechtsfuehrung: Strafe, wenn eine Schadenseinheit ihr Ziel aus der Reichweite verliert |
| `gefechtStuetzeStrafe` | 30 | Gefechtsfuehrung: dasselbe fuer EMP-/Schaum-Einheiten |
| `gefechtWeg` | 1 | Gefechtsfuehrung: Gewicht der Wegstrecke beim Ausweichen |
| `vorplanWachstum` | 0.5 | Bebauungsplan: erwartetes Bevoelkerungswachstum im Horizont (Anteil), Suchradius um die Basis, Gewicht dichter Packung |
| `vorplanRadius` | 14 | gehoert zu `vorplanWachstum` (Zeile davor) |
| `vorplanDicht` | 8 | gehoert zu `vorplanWachstum` (Zeile davor) |
