//! BuildingGroup: Bauauftraege an die ConVecs (bauGruppe), Roehrenauftraege (roehren).
use super::*;
use super::super::*;
use super::{BUILDING, TECH_SPACEFLIGHT, B_TARGET};

/// Wartegrenze der Startbasis hinter Auftraegen der Mitbauer in der geteilten Gruppe (op2-ki#37, bauGruppe)
const START_WAIT: i32 = 16000;

/// C++: void bauGruppe(Zustand& z, const Lage& l)  (op2_ki.hpp:2892)
pub fn build_group(world: &mut dyn World, z: &mut State, l: &Situation) {
    let p = z.player;
    let t = world.Tick();
    // Warteplatz der Gruppe: unter der Basis, frei von Gebaeuden und Erzwegen; alle 2000 Ticks neu pruefen (die Basis waechst).
    // Der gemerkte Platz (g_platz) gilt der Startbasis; eine andere Basis legt ihre Gruppe nur an.
    let start = base_num(z) == 0;
    // Zweitbasis ohne eigene Strukturfabrik (geteilte Gruppe): die Gruppe der Startbasis; die legt sie an und loest sie auf
    let shared = shared(z);
    if shared && !shared_take_over(z) { return; }
    let mut new_created = false;
    if z.build_at == 0 || (start && t % 2000 < CYCLE) {
        let mut rx = z.bx;
        let mut ry = z.by + 9;
        freer_waiting_site(world, z, &mut rx, &mut ry, 2, false);
        let gp = g_site.with(|v| v.borrow()[(p & 7) as usize][3]);
        let rest = Rect::new(engine(world, z, rx - 3, ry - 1), engine(world, z, rx + 3, ry + 2));
        if z.build_at == 0 {
            z.build = world.CreateBuildingGroup(p);
            world.SetRect(z.build, rest);
            // Soll der Gruppe: ohne angemeldeten Earthworker baut sie keine Roehren (Lauf 7)
            world.SetTargCount(z.build, mapEarthworker, mapNone, 1);
            z.build_at = 1;
            notify(world, z, "info", mapStructureFactory, rx, ry, &format!("BuildingGroup angelegt (Warteplatz {},{}, frei von Gebaeuden und Erzwegen)", rx, ry));
            // Kommandozentralen von Gruendungen und Neubauten der Mitbauer gleich wieder aufzeichnen (op2-ki#25), nach den
            // Bausaetzen, die ConVecs schon tragen (unten)
            new_created = start;
        } else if gp[0] != rx || gp[1] != ry {
            world.SetRect(z.build, rest);
            notify(world, z, "info", mapStructureFactory, rx, ry, &format!("Warteplatz der BuildingGroup verlegt nach {},{} (alter Platz belegt)", rx, ry));
        }
        if start { g_site.with(|v| { v.borrow_mut()[(p & 7) as usize][3] = [rx, ry]; }); }
    }
    // Einheiten aufnehmen: fertige, ruhige Strukturfabriken und alle ConVecs -- die der Basis (mit mehreren Basen sieht jede nur
    // ihre Einheiten, basiswelt.rs; fuer eine zweite Basis bestellte nimmt keine andere auf)
    for u in world.PlayerBuildingEnum(p, mapStructureFactory) {
        // geteilte Gruppe: ihre eigene Strukturfabrik kommt nicht in die Gruppe der Startbasis, sondern in ihre eigene
        // (zweitbasis::zweitGruppe) -- Einheiten aus einer Gruppe holen liess das Original abstuerzen
        if shared { continue; }
        if ready(world, u) && !in_group(world, z.build, u) {
            world.TakeUnit(z.build, u);
            let lo = world.Location(u);
            let (x, y) = (ed_x(world, z, lo), ed_y(world, z, lo));
            notify(world, z, "info", mapStructureFactory, x, y, &format!("Strukturfabrik {} in die BuildingGroup", u));
        }
    }
    let mut carried = [0i32; 128];
    for u in world.PlayerVehicleEnum(p) {
        if z.stock_cv > 0 && u == z.stock_cv { continue; }   // baut die Startbausaetze daneben   // Missionsmodus: Einheit der zweiten Basis
        if world.GetType(u) == mapEarthworker && !in_group(world, z.build, u) { world.TakeUnit(z.build, u); continue; } // baut die Roehren
        if world.GetType(u) != mapConVec { continue; }
        // der Konvoi mit dem Bausatz einer Strukturfabrik (op2-ki#25): nicht in die Gruppe -- sonst baute sie ihn hier auf
        // ("Bausatz liegt schon auf einem ConVec"), und aus einer Gruppe holen liess das Original abstuerzen
        if super::super::second_base::delivers_convoy(p, u) { continue; }
        if !in_group(world, z.build, u) { world.TakeUnit(z.build, u); }
        let k = world.GetCargo(u);
        // Nur ruhige ConVecs zaehlen: waehrend des Baus traegt der ConVec den Bausatz noch.
        if k > 0 && k < 128 && k != mapNone && !world.IsBusy(u) && world.GetCurAction(u) == moDone { carried[k as usize] += 1; }
    }
    // Aufgezeichnete Plaetze nachfuehren
    let mut open = 0;
    for i in 0..z.count_sites as usize {
        let q = z.sites[i];
        if q.state != P_TRIP && q.state != P_BUILDS { continue; }
        if stands_present(world, z, &q) {
            z.sites[i].state = P_STANDS; z.sites[i].since = t;
            notify(world, z, "fertig", q.typ as i32, q.x0 as i32, q.y0 as i32, "Gebaeude steht (im Bau oder fertig)");
            continue;
        }
        if z.stock_site == i as i32 + 1 { continue; }   // baut der Vorrat-ConVec
        open += 1;
        if t - q.since > PATIENCE_GROUP && rare(world, z, 1, 3000) {
            notify(world, z, "warte", q.typ as i32, q.x0 as i32, q.y0 as i32,
                  &format!("BuildingGroup baut seit {} Ticks noch nicht (Erz {}, Seltenerz {}, Strukturfabrik {})",
                           t - q.since, l.ore, l.rare, if l.sf != 0 { "da" } else { "fehlt" }));
        }
    }
    // die Auftraege der Zweitbasen in derselben Gruppe zaehlen mit (die Gruppe baut nacheinander)
    let foreign_open = shared_open(z, -1);
    let own_open = open;
    open += foreign_open;
    // PAR bauAbbruch (2026-11-20): ein aufgezeichneter Bau, der nach so vielen Ticks noch nicht steht, sperrt die Gruppe fuer
    // alles andere (mp4_08: ein Wachturm 33000 Ticks, Medical Center und Schmelze kamen nie). Die Welt kennt kein Loeschen
    // einzelner Auftraege: Platz sperren, BuildingGroup aufloesen und neu anlegen, die anderen offenen Plaetze freigeben.
    let abort_t = 8000;   // bauAbbruch fest
    if abort_t > 0 && open > 0 && !shared {
        let mut stuck: Option<usize> = None;
        for i in 0..z.count_sites as usize {
            // hinter Auftraegen der Mitbauer aufgezeichnet (Wartegrenze, op2-ki#37, raster = 1): die Gruppe baut ihn erst nach
            // den aelteren -- die Geduld beginnt, wenn keiner von ihnen mehr offen ist (sonst brach der Wachhund ihn nach 8000
            // Ticks ab, sperrte den Platz und loeste die Gruppe samt den fernen Auftraegen auf)
            if z.sites[i].raster == 1 && (z.sites[i].state == P_TRIP || z.sites[i].state == P_BUILDS) {
                if shared_older_open(z, z.sites[i].since) { continue; }
                z.sites[i].since = t; z.sites[i].raster = -1;
                continue;
            }
            let q = z.sites[i];
            // Missionsmodus: ferne Plaetze (Aussenposten) bekommen Fahrzeit dazu -- die ConVecs holen jeden Bausatz daheim
            // (ml4_05: Seltenerz-Schmelze 40 Kacheln weg, Bausatz erst nach 7400 Ticks unterwegs)
            let patience = if super::super::mode::behavior_of(z).distant_build_patience {
                let d = (((wrap_dx(q.x0 as i32 - z.bx).pow(2) + (q.y0 as i32 - z.by).pow(2)) as f64).sqrt() - 15.0).max(0.0);
                abort_t + (d * 150.0) as i32
            } else { abort_t };
            if (q.state == P_TRIP || q.state == P_BUILDS) && t - q.since > patience { stuck = Some(i); break; }
        }
        // ein haengender Auftrag einer Zweitbasis in derselben Gruppe sperrt sie ebenso: Platz dort sperren, Gruppe neu
        if stuck.is_none() && foreign_open > 0 {
            // ihre Plaetze liegen fern: Fahrzeit dazu (die ConVecs holen jeden Bausatz daheim), wie ferneBauGeduld im Missionsmodus
            let (bx, by) = (z.bx, z.by);
            let patience = |x0: i32, y0: i32| abort_t + ((((wrap_dx(x0 - bx).pow(2) + (y0 - by).pow(2)) as f64).sqrt() - 15.0).max(0.0) * 150.0) as i32;
            if let Some((j, i, typ, x0, y0)) = shared_stuck(z, t, patience) {
                for k in 0..z.count_sites as usize { if z.sites[k].state == P_TRIP || z.sites[k].state == P_BUILDS { z.sites[k].state = P_FREE; } }
                shared_dissolve(z, Some((j, i)));
                // Risiko auf dem Weg (op2-ki#25): die Basis merkt sich den Abbruch fuer die Rechnung ihrer Bauweise
                super::super::second_base::abort_remember(p, j);
                let g = z.build; world.Destroy(g); z.build_at = 0;
                if super::super::mode::behavior_of(z).tubes_care {
                    for i in 0..z.count_tubes.max(0) as usize { if z.tubes[i].state == 1 { z.tubes[i].state = 2; } }
                }
                notify(world, z, "diagnose", typ, x0, y0, &format!("Bauauftrag der Zweitbasis {} abgebrochen nach mehr als {} Ticks ohne Fortschritt (Geduld nach Entfernung) -- Platz gesperrt, BuildingGroup neu", j, patience(x0, y0)));
                return;
            }
        }
        if let Some(i) = stuck {
            let q = z.sites[i];
            for j in 0..z.count_sites as usize {
                if z.sites[j].state == P_TRIP || z.sites[j].state == P_BUILDS { z.sites[j].state = if j == i { P_LOCKED } else { P_FREE }; }
            }
            shared_dissolve(z, None);
            let g = z.build; world.Destroy(g); z.build_at = 0;
            // Missionsmodus: mit der Gruppe sind auch ihre Roehrenauftraege weg -- offen gefuehrte Roehren freigeben, sonst
            // wartete anschluss fuer immer auf sie (cm03: 6 Kacheln 130 000 Ticks, die Fahrzeugfabrik blieb ohne Personal).
            // Im Mehrspieler-Modus (noch) nicht, damit er gleich bleibt.
            if super::super::mode::behavior_of(z).tubes_care {
                for i in 0..z.count_tubes.max(0) as usize { if z.tubes[i].state == 1 { z.tubes[i].state = 2; } }
            }
            notify(world, z, "diagnose", q.typ as i32, q.x0 as i32, q.y0 as i32,
                  &format!("Bauauftrag abgebrochen nach {} Ticks ohne Fortschritt -- Platz gesperrt, BuildingGroup neu", t - q.since));
            return;
        }
    }
    // Bausaetze, die ConVecs schon tragen (Startausruestung), sofort aufzeichnen
    // (Kommandozentrale zuerst: an ihr haengen die Anschlussplaetze aller anderen)
    // (die Kommandozentralen der Mitbauer, die gleich wieder aufgezeichnet werden, zaehlen mit: ihr Bausatz gehoert dorthin)
    let cc_wait = if new_created { cc_without_group(z).len() as i32 } else { 0 };
    for j in 0..128i32 {
        let k = if j == 0 { mapCommandCenter } else if j == mapCommandCenter { 0 } else { j };
        if k <= 0 { continue; }
        while carried[k as usize] > planned(world, z, k) + shared_open(z, k) + if k == mapCommandCenter { cc_wait } else { 0 } {
            // Stufe Halten (Aussenposten): ohne Bebauungsplan und Bezirke, wie seine Bauliste (zweitbasis::postenBei)
            let hold = stages_active(z).build == Stage::Hold;
            if hold { super::super::planning::without_plan(true); }
            let ok = build_record(world, z, k, "Bausatz liegt schon auf einem ConVec");
            if hold { super::super::planning::without_plan(false); }
            if !ok { carried[k as usize] = 0; break; }
            open += 1;
        }
    }
    // erst die getragenen Bausaetze (der ConVec ist geladen und baut daheim gleich), dann die Kommandozentralen der Mitbauer --
    // umgekehrt wartete der geladene ConVec hinter der fernen Kommandozentrale und der Wachhund brach ab (ml6_21 Seed 2)
    let mut cc_new = 0;
    if new_created && cc_wait > 0 { cc_new = cc_again_record(world, z); open += cc_new; }
    // Neues Gebaeude erst, wenn weniger als PAR bauGleichzeitig offen sind (Standard 1: erst wenn nichts mehr offen ist),
    // ein ConVec dafuer frei ist und eine Strukturfabrik in der Gruppe arbeitet. Gemessen 2026-11-19 mit 2: die
    // BuildingGroup baut die Liste trotzdem nacheinander ab, der zweite Bau wartete 6000-9000 Ticks und band sein Erz;
    // Sparring 2/9 statt 4/9 -- der Engpass sind die Arbeiter, nicht die Zahl der Auftraege
    // Stufe Halten (Aussenposten): Neues nur aus der Bauliste ihrer Art
    if stages_active(z).build == Stage::Hold {
        if is_second(z) { super::super::second_base::second_build(world, z, l); } else { super::super::second_base::post_build(world, z, l); }
        return;
    }
    // Auftraege der Mitbauer (belieferte Zweitbasen, op2-ki#35) brauchen Bausaetze aus der Strukturfabrik daheim. Lag sie im
    // Leerlauf still, hingen ihre Auftraege bis zum Abbruch (~37 000 Ticks), die Gruppe wurde neu angelegt, der naechste
    // Auftrag hing wieder -- und solange einer offen war, baute die Startbasis nichts (cAuto26Selten: ab 34k kein Haus, keine
    // Agrarkuppel mehr, Nahrung negativ). Wecken; fehlen Arbeiter, meldet leerlaufWecken den Wunsch an die Rangliste.
    if foreign_open > 0 && l.sf != 0 && is_parked(world, z, l.sf) {
        idle_wake(world, z, l.sf, "Auftraege einer belieferten Zweitbasis brauchen Bausaetze");
        return;
    }
    let simultaneous = 1;   // bauGleichzeitig fest
    // Wartegrenze der Startbasis (op2-ki#37), wie die der Zweitbasen (zweitbasis::gruppeAmZug, GRUPPE_WARTE): ferne Auftraege
    // der Mitbauer belegen die Gruppe je 15 000-23 000 Ticks (der ConVec holt den Bausatz daheim und faehrt hin); in der Zeit
    // laufen die Wartegrenzen der anderen Zweitbasen ab, Gruendungen zeichnen ohnehin sofort auf -- die Gruppe war nie leer,
    // und die Startbasis kam nie dran (gross_3 Seed 4 +haeufig: von 100 000 bis 176 863 kein eigener Bau, die
    // Seltenerz-Schmelze daheim 62 000 Ticks spaeter). Wartet sie mit leeren eigenen Plaetzen GRUPPE_WARTE Ticks hinter
    // Auftraegen der Mitbauer, zeichnet sie trotzdem einen auf; die Gruppe baut ihn nach dem laufenden.
    // (nur die Startbasis: das Feld liegt im Zustand des Spielers, nicht je Basis)
    let mut behind = false;
    if start {
        if own_open > 0 || foreign_open == 0 { z.group_wait = 0; }
        else if z.group_wait == 0 { z.group_wait = t; }
        if z.group_wait > 0 && open == foreign_open + cc_new && t - z.group_wait >= START_WAIT { open = 0; behind = true; }
    }
    if open >= simultaneous || l.sf == 0 || !in_group(world, z.build, l.sf) { return; }
    if open > 0 && open >= world.PlayerVehicleEnum(p).into_iter().filter(|&u| world.GetType(u) == mapConVec && world.IsLive(u)).count() as i32 { return; }
    // Erz der schon offenen Bauten (noch nicht bezahlt) zaehlt mit
    let mut open_ore = 0;
    for i in 0..z.count_sites as usize {
        let q = z.sites[i];
        if q.state == P_TRIP || q.state == P_BUILDS { open_ore += world.GetOreCost(q.typ as i32, p); }
    }
    let w = build_choice(world, z, l);
    if w.typ != mapNone && w.typ != mapCommandCenter && is_parked(world, z, l.sf) {
        // Nur wecken, wenn der Bau auch mit den Arbeitern geht, die die Fabrik selbst wieder braucht -- sonst pendelt sie.
        // Wake only if the build still works once the factory takes its own workers back.
        let sf_wrk = world.GetWorkersRequired(mapStructureFactory, p);
        let build_wrk = world.GetWorkersRequired(w.typ, p);
        if l.wrk_free - sf_wrk >= build_wrk || standard_people(world, l) {
            idle_wake(world, z, l.sf, &w.why); // Leerlauf vorbei: erst einschalten, naechster Schritt baut
            return;
        }
        // Arbeiter-Wunsch: Fabrik + Bau zusammen; die Rangliste legt dafuer Unwichtigeres still
        let r = rank(world, z, l, w.typ) + if w.area == B_TARGET { 10 } else { 0 };
        super::super::registration::workers_request(world, z, sf_wrk + build_wrk, r);
        if rare(world, z, 24, 3000) {
            let wn = name(world, w.typ);
            notify(world, z, "warte", w.typ, z.bx, z.by, &format!("Strukturfabrik bleibt still: {} braucht Arbeiter, die die Fabrik selbst bindet", wn));
        }
        return;
    }
    if w.typ == mapNone || w.typ == mapCommandCenter {
        if !w.why.is_empty() && rare(world, z, 0, 1500) { notify(world, z, "warte", mapNone, z.bx, z.by, &format!("{}", w.why)); }
        return;
    }
    // Bedarfe je Basis (op2-ki#21, Modus A): ein spielerweiter Bau kommt an die Basis mit dem hoechsten Zweck Platz -- ist das
    // eine andere, bekommt sie ihn als Auftrag (ihre Bauwahl, zweitbasis::basisWahl); die Startbasis wartet, solange er gilt
    if base_num(z) == 0 && !super::super::base_choice::mode_b(z) && super::super::base_choice::player_wide(w.typ) {
        // derselbe Bau ist an einer anderen Basis schon aufgezeichnet (ihr Auftrag): erst wenn er steht, wieder waehlen
        if super::super::helpers::open_other(z, w.typ) > 0 { return; }
        let t = world.Tick();
        if let Some(k) = super::super::base_choice::place_for_colony(z, t) {
            let b = &mut z.bases[k];
            if b.job_typ == 0 || t - b.job_since > super::super::base_choice::JOB_APPLIES {
                b.job_typ = w.typ; b.job_since = t;
                let (bx, by) = (b.bx, b.by);
                notify(world, z, "bau", w.typ, bx, by, &format!("Auftrag an Basis {} (hoechster Zweck Platz): {}", k, w.why));
            }
            if z.bases[k].job_typ == w.typ { return; }
        }
    }
    // Notfaelle kommen ohne Kostenpruefung aus bauWahl -- hier nachholen (nicht leistbar = warten)
    let cost = world.GetOreCost(w.typ, p);
    let cost_rare = world.GetRareOreCost(w.typ, p);
    if open > 0 && cost + open_ore > l.ore { return; }   // zweiter Bau nur, wenn das Erz fuer alle offenen reicht
    if cost > l.ore || cost_rare > l.rare {
        if rare(world, z, 0, 1500) {
            notify(world, z, "warte", w.typ, z.bx, z.by, &format!("Erz {}/{}, Seltenerz {}/{} ({})", l.ore, cost, l.rare, cost_rare, w.why));
        }
        return;
    }
    if build_record(world, z, w.typ, &w.why) {
        // hinter den Auftraegen der Mitbauer: Geduld des Wachhunds erst ab dann (oben)
        if behind {
            for i in 0..z.count_sites as usize {
                let q = &mut z.sites[i];
                if (q.state == P_TRIP || q.state == P_BUILDS) && q.since == t { q.raster = 1; }
            }
            notify(world, z, "warte", w.typ, z.bx, z.by, &format!("Startbasis wartete {} Ticks hinter {} Auftraegen der Zweitbasen -- zeichnet trotzdem auf (Wartegrenze)", t - z.group_wait, foreign_open));
        }
        z.last_build = world.Tick();
        data::build(world, z, l, w.typ, w.area);   // Datensammler, nur beobachten
    } else if base_num(z) == 0 && super::super::base_choice::player_wide(w.typ) && !(stock_active(z) && !build_kit_possible(world, z, w.typ)) {
        // kein Bauplatz daheim fuer einen Kolonie-Bau: Stau fuer den Gruendungsplaner (Anlass Platzmangel, op2-ki#23; nur gemerkt)
        super::super::founding::site_shortage(world, z, w.typ);
    }
}

// ---------------------------------------------------------------------------------------------------
// Roehren / tubes: der Earthworker arbeitet die Auftragsliste ab

/// C++: bool roehreFertig(const Zustand& z, const Roehre& r)  (op2_ki.hpp:2999)
pub fn tube_done(world: &mut dyn World, z: &State, r: &Tube) -> bool {
    for y in r.y1 as i32..=r.y2 as i32 {
        for x in r.x1 as i32..=r.x2 as i32 {
            let c = cell(world, z, x, y);
            if !cell_tube(world, c) { return false; }
        }
    }
    true
}


/// Die neue BuildingGroup der Startbasis (op2-ki#25 Stufe 3): Kommandozentralen der Zweitbasen, die mit ihr bauen (Gruendung,
/// Neubau nach Verlust), deren Gruppe aufgeloest wurde (Wachhund, geteiltVerwerfen), aber deren Platz
/// noch offen ist, gleich wieder aufzeichnen -- direkt nach den Bausaetzen, die ConVecs schon tragen, und vor allem Neuen der
/// Startbasis (sie zaehlen als offen, die Startbasis waehlt erst danach wieder). Frueher waren sie mit der Gruppe weg:
/// die Gruendung brach ab ("Bauauftrag der Kommandozentrale abgebrochen -- neu pruefen"), der Neubau ebenso, und ein Bausatz
/// auf einem ConVec wurde als "Bausatz liegt schon auf einem ConVec" daheim aufgezeichnet. Der gesperrte (haengende) Platz
/// bleibt gesperrt; die Geduld (seit) beginnt neu, die Frist der Gruendung (Zb.seit, 30 000 Ticks) laeuft weiter.
/// Zahl der aufgezeichneten Kommandozentralen.
fn cc_again_record(world: &mut dyn World, z: &mut State) -> i32 {
    let t = world.Tick();
    let g = footprint(world, mapCommandCenter);
    let list = cc_without_group(z);
    for &(j, i) in &list {
        let q = z.bases[j].sites[i];
        let (x, y) = (q.x0 as i32 + g.w / 2, q.y0 as i32 + g.h / 2);
        let place = engine(world, z, x, y);
        world.RecordBuilding(z.build, place, mapCommandCenter, mapNone);
        { let p = &mut z.bases[j].sites[i]; p.state = P_TRIP; p.since = t; p.convec = 0; }
        z.bases[j].build = z.build; z.bases[j].build_at = z.build_at;
        notify(world, z, "zweitbasis", mapCommandCenter, x, y, &format!("Kommandozentrale der Basis {} in der neuen BuildingGroup wieder aufgezeichnet (Vorrang)", j));
    }
    list.len() as i32
}

/// Offene Kommandozentralen (Basis, Platz) der Zweitbasen, die mit der Gruppe der Startbasis bauen, gerade keine Gruppe haben
/// (aufgeloest, geteiltAufloesen) und auf ihre Kommandozentrale warten (Gruendung oder Neubau, Phase 1) -- ccWiederAufzeichnen.
/// Aussenposten der Mission nicht: ihre Kommandozentrale kommt per Konvoi.
fn cc_without_group(z: &State) -> Vec<(usize, usize)> {
    let mut v = Vec::new();
    for j in 1..count_bases(z) {
        if z.bases[j].build_at != 0 || !shared_kind(z, j) || !cc_remains(z, j) { continue; }
        for i in 0..z.bases[j].count_sites.max(0) as usize {
            let q = z.bases[j].sites[i];
            // per Konvoi (op2-ki#40): nicht in der Gruppe, nicht wieder aufzeichnen
            if q.typ as i32 == mapCommandCenter && (q.state == P_TRIP || q.state == P_BUILDS) && q.raster != SITE_CONVOY { v.push((j, i)); }
        }
    }
    v
}
