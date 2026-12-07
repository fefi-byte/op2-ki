#!/usr/bin/env python3
"""basiswelt_erzeugen.py: erzeugt kern/src/cpp/base_world.rs aus dem Trait `World` (kern/src/cpp/world.rs).

Die BasisWelt (Schritt 6.2, DOKU/basis-instanz.md) reicht jede Methode an die echte Welt weiter; nur die Aufzaehler der
eigenen Einheiten (PlayerBuildingEnum, PlayerVehicleEnum, PlayerUnitEnum) laufen durch die Sicht der Basis. Nach jeder
Aenderung am Trait neu erzeugen:  python3 werkzeug/basiswelt_erzeugen.py   (aus dem Repo-Wurzelordner)."""
import re
from pathlib import Path

WURZEL = Path(__file__).resolve().parent.parent
QUELLE = WURZEL / "kern/src/cpp/world.rs"
ZIEL = WURZEL / "kern/src/cpp/base_world.rs"
GEFILTERT = {"PlayerBuildingEnum", "PlayerVehicleEnum", "PlayerUnitEnum"}


def teile(params: str) -> list[str]:
    """Parameterliste an den Kommas der obersten Ebene trennen."""
    out, tiefe, cur = [], 0, ""
    for ch in params:
        if ch in "<([": tiefe += 1
        elif ch in ">)]": tiefe -= 1
        if ch == "," and tiefe == 0:
            out.append(cur.strip()); cur = ""
        else:
            cur += ch
    if cur.strip(): out.append(cur.strip())
    return out


s = QUELLE.read_text()
a = s.index("pub trait World {")
e = s.index("\n}\n", a)
koerper = s[a:e]
methoden = []
for zeile in koerper.split("\n"):
    m = re.match(r"\s*fn (\w+)\((.*?)\)(\s*->\s*[^{;]+)?\s*(;|\{.*\})\s*$", zeile)
    if not m: continue
    name, params, rueck = m.group(1), m.group(2), (m.group(3) or "").strip()
    ps = teile(params)
    selbst, rest = ps[0], ps[1:]
    namen = [p.split(":")[0].strip().lstrip("_") for p in rest]
    sig = ", ".join([selbst] + [p.split(":", 1)[0].strip().lstrip("_") + ": " + p.split(":", 1)[1].strip() for p in rest])
    aufruf = f"self.inside.{name}({', '.join(namen)})"
    if name in GEFILTERT:
        p = namen[0]
        rumpf = f"{{ let v = {aufruf}; self.sight({p}, v) }}"
    else:
        rumpf = f"{{ {aufruf} }}"
    methoden.append(f"    fn {name}({sig}){(' ' + rueck) if rueck else ''} {rumpf}")
anzahl = len(re.findall(r"^\s*fn \w+\(", koerper, re.M))
assert len(methoden) == anzahl, (len(methoden), anzahl)

ZIEL.write_text(f'''//! ERZEUGT von werkzeug/basiswelt_erzeugen.py aus dem Trait `Welt` -- nicht von Hand aendern.
//!
//! BasisWelt (Basen als Instanzen, Schritt 6.2, DOKU/basis-instanz.md): die Welt aus Sicht einer Basis. Jede Methode
//! geht an die echte Welt; nur die Aufzaehler der eigenen Einheiten ({", ".join(sorted(GEFILTERT))}) laufen
//! durch die Sicht. Lager, Arbeiter, Forschung, Karte und raeumliche Aufzaehler bleiben spielerweit.
use super::*;

/// Welche Einheiten eine Basis sieht
#[derive(Clone, Copy, Debug)]
pub enum Sight {{
    /// alle (nur eine Basis, oder `ohneSicht`)
    All,
    /// nur die Einheiten der Basis k nach der Zuordnung (zweitbasis::Zuordnung, `basisVon`); andere Spieler unveraendert.
    /// Schritt 6.3/6.4: eingeschaltet, sobald der Spieler mehr als eine Basis hat -- jede Basis fuehrt ihre Bereiche selbst.
    Base(usize, super::second_base::Mapping),
}}

pub struct BaseWorld<'a> {{
    pub inside: &'a mut dyn World,
    pub kind: Sight,
}}

impl<'a> BaseWorld<'a> {{
    pub fn new(inside: &'a mut dyn World, kind: Sight) -> Self {{ BaseWorld {{ inside, kind }} }}
    /// Einheiten des Spielers `p`, die die Basis sieht
    fn sight(&self, p: i32, v: Vec<Id>) -> Vec<Id> {{
        if WITHOUT_SIGHT.with(|o| o.get()) {{ return v; }}
        match self.kind {{
            Sight::All => v,
            Sight::Base(k, a) => if p != a.player {{ v }} else {{ v.into_iter().filter(|&u| a.base_from(&*self.inside, u) == k).collect() }},
        }}
    }}
}}

thread_local! {{ static WITHOUT_SIGHT: std::cell::Cell<bool> = const {{ std::cell::Cell::new(false) }}; }}
pub fn reset_sight() {{ WITHOUT_SIGHT.with(|o| o.set(false)); }}

/// `f` sieht alle Einheiten des Spielers, auch in einer BasisWelt: fuer das, was ueber die Basen hinweg gilt (Hindernisse
/// beim Bauplatz, Mauern an den Zugaengen aller Basen, Spinnen je Basis verteilen)
pub fn without_sight<R>(f: impl FnOnce() -> R) -> R {{
    let before = WITHOUT_SIGHT.with(|o| o.replace(true));
    let r = f();
    WITHOUT_SIGHT.with(|o| o.set(before));
    r
}}

/// Wie zustand::fuerJedeBasis; dazu sieht jede Basis die Welt durch ihre BasisWelt: mit nur einer Basis alles, sonst ihre
/// Einheiten nach der Zuordnung (Momentaufnahme vor der Schleife)
pub fn for_each_base_in(world: &mut dyn World, z: &mut State, mut f: impl FnMut(&mut dyn World, &mut State, usize)) {{
    let mapping = if count_bases(z) > 1 {{ Some(super::second_base::Mapping::from(z).with_truck(&*world, z)) }} else {{ None }};
    for_each_base(z, |z, k| {{
        let kind = match mapping {{ Some(a) => Sight::Base(k, a), None => Sight::All }};
        let mut bw = BaseWorld::new(&mut *world, kind);
        f(&mut bw, z, k);
    }});
}}

impl<'a> World for BaseWorld<'a> {{
{chr(10).join(methoden)}
}}
''')
print(f"{ZIEL.relative_to(WURZEL)}: {len(methoden)} Methoden, gefiltert: {', '.join(sorted(GEFILTERT))}")
