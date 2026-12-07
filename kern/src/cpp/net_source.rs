//! Feste Netze und Herkunft aller Dateien, die Entscheidungen aendern (op2-ki#32, GitHub fefi-byte/op2-ki#3).
//! Die gelernten Netze (Gefecht, Trupp) sind per include_str! eingebaut: jede KI-Kopie rechnet mit denselben Gewichten,
//! egal was im Wissensordner liegt -- gleiche Entscheidungen auf jedem Rechner und im Replay. Eine Umgebungsvariable
//! (OP2KI_GEFECHT_NETZ, OP2KI_TRUPP_NETZ) ersetzt das Netz nur fuer Experimente. In jeder Partie schreibt die KI
//! beim ersten Takt eine Zeile "art":"quellen" in die Spur: Herkunft und Hash jedes Netzes und der Parametertexte.
use super::flow::knowledge_path;
use super::world::World;
use super::state::{Buffer, State};

/// FNV-1a (32 Bit) ueber Bytes
pub fn fnv(b: &[u8]) -> u32 {
    let mut h: u32 = 0x811c9dc5;
    for &x in b { h ^= x as u32; h = h.wrapping_mul(0x01000193); }
    h
}
/// Hash eines Netzes: ueber die Bitmuster der Gewichte (Little Endian), also unabhaengig von der Textform der Datei
pub fn hash_weights(g: &[f32]) -> u32 {
    let mut b = Vec::with_capacity(g.len() * 4);
    for v in g { b.extend_from_slice(&v.to_bits().to_le_bytes()); }
    fnv(&b)
}

/// Netz waehlen: Umgebungsvariable `var` (Datei, nur fuer Experimente), sonst der eingebaute Text.
/// Liefert das Netz und die Herkunft fuer die Spur. Ist die Datei unlesbar oder passt nicht, gilt das eingebaute Netz.
pub fn choose<T>(var: &str, built_in: &str, read: impl Fn(&str) -> Option<T>) -> (Option<T>, String) {
    if let Ok(p) = std::env::var(var) {
        if let Some(n) = std::fs::read_to_string(&p).ok().and_then(|t| read(&t)) { return (Some(n), format!("{}={}", var, p)); }
        return (read(built_in), format!("eingebaut ({}={} unlesbar)", var, p));
    }
    (read(built_in), "eingebaut".to_string())
}

fn file_hash(world: &mut dyn World, file: &str) -> String {
    let mut path = String::new();
    knowledge_path(world, &mut path, 600, file);
    match world.file_read(&path) { Some(t) => format!("{:08x}", fnv(t.as_bytes())), None => "keine".to_string() }
}

thread_local! { static NOTIFIED: std::cell::RefCell<[bool; 8]> = const { std::cell::RefCell::new([false; 8]) }; }
pub fn reset() { NOTIFIED.with(|g| *g.borrow_mut() = [false; 8]); }
/// Beim ersten Takt jedes Spielers (start() laeuft im Simulator noch vor dem Oeffnen der Spur)
pub fn once_notify(world: &mut dyn World, z: &State) {
    let i = (z.player & 7) as usize;
    if NOTIFIED.with(|g| g.borrow()[i]) { return; }
    NOTIFIED.with(|g| g.borrow_mut()[i] = true);
    should_notify(world, z);
}

/// Zeile "art":"quellen" (einmal je Partie und Spieler, beim ersten Takt): woher die Netze und Parameter dieser Partie kommen.
/// Gefecht/Trupp: Herkunft + Hash des geladenen Netzes. mission: eingebauter Parametertext der Mission, parameter:
/// KI-Parameter-P<n>.txt im Wissensordner; netzWert/netzAngriff: KI-Netz-*.txt (nur Spur und Meldungen, keine Entscheidung).
pub fn should_notify(world: &mut dyn World, z: &State) {
    let sp = z.player;
    let (net_src, net_hash) = match super::battle_net::net(world, sp) {
        Some(n) => (super::battle_net::source(sp), format!("{:08x}", n.hash())),
        None => (super::battle_net::source(sp), "keins".to_string()),
    };
    super::troop_plan::loaded(world);
    let (troop_src, troop_hash) = (super::troop_plan::source(), super::troop_plan::hash().map_or("keins".to_string(), |h| format!("{:08x}", h)));
    let mission = super::globals::PARAMETER_TEXT.with(|t| t.borrow()[(sp & 7) as usize].clone())
        .map_or("keine".to_string(), |t| format!("{:08x}", fnv(t.as_bytes())));
    let parameter = file_hash(world, &format!("KI-Parameter-P{}.txt", sp));
    let value = file_hash(world, "KI-Netz-wert.txt");
    let attack = file_hash(world, "KI-Netz-angriff.txt");
    let mut p = Buffer::default();
    p.f(&format!("{{\"t\":{},\"art\":\"quellen\",\"p\":{},\"gefecht\":", world.Tick(), sp));
    p.str(&net_src); p.f(",\"gefechtHash\":"); p.str(&net_hash);
    p.f(",\"trupp\":"); p.str(&troop_src); p.f(",\"truppHash\":"); p.str(&troop_hash);
    p.f(",\"mission\":"); p.str(&mission); p.f(",\"parameter\":"); p.str(&parameter);
    p.f(",\"netzWert\":"); p.str(&value); p.f(",\"netzAngriff\":"); p.str(&attack);
    p.raw("}");
    p.write(world);
}
