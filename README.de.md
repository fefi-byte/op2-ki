# OP2-KI

*English version: [README.md](README.md)*

Eine KI für **Outpost 2** in Rust. Sie baut eine Kolonie auf, forscht, baut Armeen und greift an – wie ein
Mitspieler. Sie läuft im Original-Spiel als `op2ki.dll` und wird aus einer Missions-DLL geladen.

Dieses Repository enthält, was zum Spielen und Zuschauen gebraucht wird: die KI, ihre Schnittstelle zum Spiel und die
Missionen, dazu [`sim/`](sim/), das die KI ohne Spiel auf op2-sim (dem nativen Engine-Nachbau aus op2-rs) gegen sich
selbst spielen lässt. Lern- und Messwerkzeuge gehören nicht dazu.

## Neu in v2.1.0

- **Sauberes Spielende:** neuer DLL-Export `ki2_ende` und Header-Aufruf `op2ki::ende()`. Wird die Missions-DLL
  entladen, gibt sie die KI frei und entlädt auch `op2ki.dll`; die Datei bleibt nicht mehr bis zum Spielende gesperrt.
  Eine ältere `op2ki.dll` ohne den Export bleibt einfach geladen.
- **Absturzfilter korrigiert** (`op2_crash.hpp`): die Mission behält den vorigen prozessweiten Absturzfilter
  (OPU/Parfait), reicht Abstürze nach dem Protokollieren weiter und stellt ihn beim Entladen wieder her; vorher konnte
  ein Absturz beim Beenden in die entladene Missions-DLL springen und Outpost2.exe hängen lassen.
- Die Missionen in [`fertig/`](fertig/) sind mit beidem neu gebaut. Missionen für 1.x/2.0 laufen mit der neuen `op2ki.dll`. Einzelheiten: [EINBINDEN.md](EINBINDEN.md#spielende-und-entladen-void-op2kiende).

- **Weniger Brückenrufe** (Ideen von bufke, PRs #6 und #7): `Tick()` und `IsEden(p)` werden einmal je KI-Aufruf
  gelesen, und der Bebauungsplan liest die Kacheln seines Fensters einmal je Plan (über eine Partie rund 70 % weniger
  Rufe). Gleiche Entscheidungen wie v2.0.0; der Gewinn liegt im x86-Interpreter von op2-rs, wo jeder Ruf teuer ist.
- **Baut wieder aus einem frischen Klon:** `kern/src/cpp/build/` fiel in v2.0.0 unter `.gitignore` und ist jetzt dabei.

## Neu in v2.0.0

- **Mehr Basen:** ein Gründungsplaner entscheidet nach Nutzen gegen Kosten und Risiko, wann und wo weitere Basen
  entstehen (Bakenfeld, Platz für die Kolonie, Zuflucht, Vorposten an der Front). Missionen befehlen Basen mit
  `basis=x,y[,zweck][,bake]` und verfolgen sie über neue Rückmeldungen (10, 11, 12, 200+N); das alte `aussenposten=`
  gilt weiter (Größe wird ignoriert). Ferne Basen entstehen per Konvoi, befohlene Basen bekommen Seltenerz, verlorene
  werden neu gebaut.
- **Große Karten und Weltkarten:** Karten bis 1024 × 512; auf Weltkarten (ab 512 Breite) rechnet die KI Abstände,
  Gelände und Angriffswege über die Naht.
- **Keine Ruckler mehr:** große Rechnungen sind über die Ticks verteilt; mit sechs KIs auf einer 512er-Karte dauert nach
  dem Start kein Aufruf länger als 16 ms.
- Gefechts- und Truppnetz sind fest eingebaut; Forschungskosten und Labortyp kommen aus dem Spiel statt aus einer Tabelle.
- Der Rust-Code hat jetzt englische Bezeichner (`cpp::world::World`, `cpp::step`, ...). Missions-Schnittstelle,
  DLL-Exporte und Rufnummern der Brücke sind unverändert: Missionen für 1.x laufen mit der neuen `op2ki.dll`.
- Neu: [INTEGRATION.md](INTEGRATION.md), die vollständige Schnittstellenbeschreibung auf Englisch (Deutsch:
  [EINBINDEN.md](EINBINDEN.md)).

## Spielen

Fertige Dateien liegen in [`fertig/`](fertig/). In den Ordner `OPU` der Outpost-2-Installation (mit OPU-Update)
kopieren:

- `op2ki.dll` – die KI selbst, immer nötig
- `cDuGegenKI211.dll` – **Du gegen die KI** auf mp2_11
- `cDuGegenKI.dll` – **Du gegen die KI** auf mp2_08
- `cKIKRR<karte>.dll` – **KI gegen KI** zum Zuschauen, eine je Karte: mp2_05, mp2_08, mp2_11, mp4_05, mp4_08,
  mp4_12, on4_03, on6_01, on6_03

Die Mission über den Launcher starten (`OPU\op2launcher.exe cDuGegenKI211.dll`). Die Karten gehören zum normalen
Spiel und sind hier nicht enthalten.

**Du gegen die KI:** Du spielst Eden, die KI Plymouth. Beide starten mit derselben Basis: Kommandozentrale,
Strukturfabrik, Tokamak, Erzschmelze, 2 Agridome, Wohnhaus, Standard-Labor, 2 ConVecs, Robo-Miner, Robo-Surveyor,
2 Lastwagen und ein Earthworker. Dazu 26 Arbeiter, 13 Wissenschaftler, 15 Kinder, 8000 Erz und 3000 Nahrung.
Welche Ecke du bekommst, entscheidet der Zufall. Wer keine Kerngebäude mehr hat (Zentrale, Fabriken, Schmelze,
Tokamak, Agridome, Wohnhaus, Labore), hat verloren.

Beim Start muss im Nachrichtenfenster **„KI: Rust-KI (op2ki.dll) geladen“** stehen. Fehlt `op2ki.dll` neben der
Mission, gibt es keinen Gegner (und bei „Du gegen die KI“ auch keine Startbasis); das Nachrichtenfenster sagt es.

**Zuschauen:** Die Missionen `cKIKRR*.dll` lassen zwei KIs gegeneinander spielen. Mit der Umgebungsvariable
`OP2KI_KAMERA=1` folgt die Ansicht den Kämpfen.

**Spielstand laden** wird nicht unterstützt: die KI behält ihren Zustand nur im laufenden Spiel.

## Aufzeichnung

Jede Partie schreibt nach `OPU\logs`:

- `<Mission>-KI.jsonl` – jede Entscheidung der KI mit Begründung (was, wo, warum)
- `Aufzeichnung-<Datum>-<Zeit>.jsonl` – bei „Du gegen die KI“ alles, was du tust (Einheiten, Kolonie, Spielende)

Liegen in `OPU\logs` Dateien `KI-Parameter-P1.txt` oder `KI-Parameter-P2.txt`, verändern sie die KI. Für ein
normales Spiel entfernen.

## Was die KI tut

Die KI ist aus einer früheren C++-KI Funktion für Funktion nach Rust übertragen und dann weiterentwickelt worden.
Rust ist jetzt ihre einzige Quelle; die Missionen enthalten keine eigene KI.

| Bereich | Wo | Kurz |
|---|---|---|
| Ablauf | `kern/src/cpp/flow` | Start, Schritt je Tick, Stellschrauben, Spur |
| Planung | `kern/src/cpp/planning` | Lagebild, Dringlichkeiten, was als Nächstes gebaut wird |
| Bau | `kern/src/cpp/build`, `preplan.rs` | Bauplätze, Bebauungsplan, Röhren, Arbeiter |
| Erz | `kern/src/cpp/ore` | Baken, Minen, Lastwagen-Routen, Seltenerz, Fahrzeugwahl |
| Forschung | `kern/src/cpp/research` | feste Eröffnung (Kindergarten, Universität, Weg zum Lynx), danach Techbaum-Vorhersage (Nutzen je Kosten, Kampf-Anteil zehnfach, Panzerung gegen die Feindwaffen, Tempo, Voraussetzungen für Baubares, eine Linie halten), Labore, Ausbildung |
| Kampf | `kern/src/cpp/combat`, `pairing.rs` | frühe Wehr (frühester Angriff aus Lynx-Forschung, Bauzeit und Weg zur nächsten Feindbasis), Armee-Soll, Wachgebiet um alle Gebäude der Basis, Waffenwahl nach Paarungen, Zermürben, Basisangriff |
| Gefecht | `battle.rs`, `battle_net.rs` | Nahkampf mit einem gelernten Netz (`gefecht_netz.txt`) |
| Zwei Wege | `parallel.rs`, `terrain.rs` | Angriff über zwei getrennte Wege, wenn das Gelände sie hat |
| Weitere Basen | `second_base.rs`, `founding.rs`, `purposes.rs` | bis zu sieben weitere Basen: der Gründungsplaner wiegt Nutzen gegen Kosten und Risiko (Bakenfeld, Platz für die Kolonie, Zuflucht, Vorposten an der Front); jede Basis wird von daheim beliefert oder läuft selbstständig mit eigenen Fabriken, Kolonie und Wache; im Missionsmodus auch auf Befehl (`basis=`) |
| Gelände | `expansion.rs`, `combat/march.rs` | Wache hinter dem Pass und Türme an Engstellen; die Angriffstruppe sammelt sich auf dem Marsch |
| Missionsmodus | `mode.rs`, `roles.rs`, `districts.rs` | Schwierigkeit, Rollen, Basen auf Befehl; Bezirke, Röhren zuerst, Raumhafen-Festung |
| Befehle der Mission | `order.rs` | Drehbuch-Phasen (Bau-, Forschungs-, Fahrzeuglisten), Angriffs- und Verteidigungsbefehle, Einstellungen im Spiel; Rückmeldungen an die Mission |
| Mauern | `wall.rs` | merkt sich aufgezeichnete Mauern, damit dort nichts anderes geplant wird; Bau-Reihenfolge: erst Gebäude mit Personal anschließen, dann Wachtürme (Röhre zur Kommandozentrale), zuletzt Mauern |

Die KI sieht das Spiel nur über den Trait `World` (`kern/src/cpp/world.rs`). In der DLL setzt `dll/src/extern_world.rs`
ihn auf eine Rufschnittstelle um, die die Mission übergibt; `missionen/gemeinsam/op2ki_bruecke.hpp` beantwortet die
Rufe mit der OP2-API. Beide Dateien erzeugt `werkzeug/bruecke.py` aus dem Trait; eine Mission ist nur noch Kartendaten
plus `op2ki::start` und `op2ki::schritt` (`missionen/gemeinsam/op2ki.hpp`).

## Missionsmodus und eigene Missionen

Mit `missionsModus=1` spielt die KI eine Mission statt eines Mehrspieler-Spiels: Schwierigkeit aus dem Spiel, Rollen
(aggressiv, defensiv, Kolonie, Plünderer), neue Basen auf Befehl (`basis=x,y[,zweck]`), Bezirke und Mauern aus dem
Gelände, Armee mit Patrouille vor der Basis, Spinnen, Aufstieg zu Panther und Tiger, MHD- und Solarkraftwerk. Im Spiel
kann die Mission Befehle geben (`op2ki::befehl`): Drehbuch-Phasen, in denen die KI nur baut und forscht, was man ihr
sagt (die Grundversorgung hält die Kolonie am Leben), Angriffe mit Ziel, Art und Einheiten, Verteidigungsbefehle;
`op2ki::status` meldet zurück, die Befehle überstehen Speichern/Laden. Für eine
eigene Mission (oder aus einem Missions-Editor) braucht man nur drei Header und `op2ki.dll`, siehe
[EINBINDEN.md](EINBINDEN.md) (englisch: [INTEGRATION.md](INTEGRATION.md)).

## Simulator

[`sim/`](sim/) spielt op2-ki gegen op2-ki auf op2-sim in Sekunden und schreibt dieselbe Spur wie das Spiel. Es ist auch
die Beispiel-Umsetzung des `World`-Traits für eine andere Engine. Einrichten und Schalter in [sim/README.md](sim/README.md).

## Bauen

Siehe [BAUEN.md](BAUEN.md). Lizenz: GPL-3.0-or-later ([LICENSE](LICENSE)) für den Code hier; die Missionen bauen gegen das OP2MissionSDK von Outpost Universe.
