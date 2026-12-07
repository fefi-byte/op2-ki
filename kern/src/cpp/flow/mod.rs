//! Ablauf: Hauptschritt je TAKT, Spur/Diagnose, Wissen und Parameter, Startaufstellung, Wertnetz.
//! C++-KI op2_ki.hpp Zeilen 6330-7300, uebertragen nach Rust (siehe UEBERSETZUNG.md).
use super::*;

mod value_net;
mod diagnose;
mod buildup;
mod knowledge;
mod step;
pub use value_net::*;
pub use diagnose::*;
pub use buildup::*;
pub use knowledge::*;
pub use step::*;
use std::cell::RefCell;

// ---------------------------------------------------------------- fremde Konstanten (Dubletten beim Zusammenfuegen entfernen)
const SCORE_TICK: i32 = 200000; // FREMD aus Zeile 980
const SCAN_CYCLE: i32 = 200; // FREMD aus Zeile 979
const B_COUNT: i32 = 4; // FREMD aus Zeile 963
// FREMD aus Zeile 577
const BUILDING: &[i32] = &[
    mapCommandCenter, mapStructureFactory, mapVehicleFactory, mapTokamak, mapMHDGenerator, mapSolarPowerArray,
    mapCommonOreSmelter, mapRareOreSmelter, mapCommonOreMine, mapRareOreMine, mapCommonStorage, mapRareStorage,
    mapAgridome, mapResidence, mapReinforcedResidence, mapAdvancedResidence, mapBasicLab, mapStandardLab,
    mapAdvancedLab, mapMedicalCenter, mapNursery, mapUniversity, mapRecreationFacility, mapForum, mapDIRT,
    mapGarage, mapConsumerFactory, mapGuardPost, mapLightTower, mapGORF, mapRobotCommand, mapObservatory,
    mapMeteorDefense, mapTradeCenter, mapArachnidFactory, mapSpaceport, mapGeothermalPlant, mapMagmaWell,
];
// FEHLT: in api.rs (OP2 enums OreType / BarYield / BarVariant)
const OreTypeCommon: i32 = 0;
const Bar3: i32 = 0;
const Bar2: i32 = 1;
const VariantRandom: i32 = -1;

/// Nur im Messbuild (C++ -DKI_MESSUNG).
const AI_MEASUREMENT: bool = false;

// ---------------------------------------------------------------- globale Netze und statische Variablen
thread_local! {
    /// netz::wert
    pub static NET_VALUE: RefCell<Net> = RefCell::new(Net::default());
    /// netz::angriff
    pub static NET_ATTACK: RefCell<Net> = RefCell::new(Net::default());
    /// static int altId[8][16], altX[8][16], altY[8][16], zaehler[8][16], gemeldet[8] (lkwDiagnose)
    static TRUCK_STATICS: RefCell<TruckStatics> = RefCell::new(TruckStatics::default());
    /// static int id (messung)
    static MEASUREMENT_ID: RefCell<i32> = const { RefCell::new(0) };
}

#[derive(Clone, Default)]
struct TruckStatics {
    alt_id: [[i32; 16]; 8],
    alt_x: [[i32; 16]; 8],
    alt_y: [[i32; 16]; 8],
    counter: [[i32; 16]; 8],
    notified: [i32; 8],
}

/// Statische Variablen dieses Moduls (und die Netze) auf den Anfangswert.
pub fn reset_flow() {
    NET_VALUE.with(|n| *n.borrow_mut() = Net::default());
    NET_ATTACK.with(|n| *n.borrow_mut() = Net::default());
    TRUCK_STATICS.with(|s| *s.borrow_mut() = TruckStatics::default());
    MEASUREMENT_ID.with(|s| *s.borrow_mut() = 0);
}

// ---------------------------------------------------------------- Hilfen fuer fscanf/sscanf/fgets
/// Lesekopf ueber einen Text wie fscanf (Leerraum ueberspringen, %s / %d / %f).
struct Reader<'a> { b: &'a [u8], pos: usize }
impl<'a> Reader<'a> {
    fn new(s: &'a str) -> Self { Reader { b: s.as_bytes(), pos: 0 } }
    fn empty(&mut self) { while self.pos < self.b.len() && self.b[self.pos].is_ascii_whitespace() { self.pos += 1; } }
    /// %<max>s
    fn word(&mut self, max: usize) -> Option<String> {
        self.empty();
        let a = self.pos;
        while self.pos < self.b.len() && !self.b[self.pos].is_ascii_whitespace() && self.pos - a < max { self.pos += 1; }
        if self.pos == a { return None; }
        Some(String::from_utf8_lossy(&self.b[a..self.pos]).into_owned())
    }
    /// %d
    fn whole(&mut self) -> Option<i32> {
        self.empty();
        let (w, l) = strtol_start(&self.b[self.pos..])?;
        self.pos += l;
        Some(w)
    }
    /// %f
    fn number(&mut self) -> Option<f32> {
        self.empty();
        let l = strtod_length(&self.b[self.pos..])?;
        let s = std::str::from_utf8(&self.b[self.pos..self.pos + l]).ok()?;
        self.pos += l;
        Some(parse_f(s) as f32)
    }
}

/// Laenge der Gleitkommazahl am Anfang (wie strtod), ohne fuehrenden Leerraum.
fn strtod_length(b: &[u8]) -> Option<usize> {
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') { i += 1; }
    // inf / nan
    let rest = &b[i..];
    for w in [&b"infinity"[..], &b"inf"[..], &b"nan"[..]] {
        if rest.len() >= w.len() && rest[..w.len()].eq_ignore_ascii_case(w) { return Some(i + w.len()); }
    }
    let mut digits = 0;
    while i < b.len() && b[i].is_ascii_digit() { i += 1; digits += 1; }
    if i < b.len() && b[i] == b'.' {
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() { i += 1; digits += 1; }
    }
    if digits == 0 { return None; }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'+' || b[j] == b'-') { j += 1; }
        let a = j;
        while j < b.len() && b[j].is_ascii_digit() { j += 1; }
        if j > a { i = j; }
    }
    Some(i)
}
fn parse_f(s: &str) -> f64 {
    let t = s.to_ascii_lowercase();
    let (sign, r) = if let Some(r) = t.strip_prefix('-') { (-1.0, r) } else if let Some(r) = t.strip_prefix('+') { (1.0, r) } else { (1.0, &t[..]) };
    if r.starts_with("inf") { return sign * f64::INFINITY; }
    if r.starts_with("nan") { return f64::NAN; }
    let r = if r.starts_with('.') { format!("0{}", r) } else { r.to_string() };
    let r = if r.ends_with('.') { format!("{}0", r) } else { r };
    let r = r.replace(".e", ".0e");
    sign * r.parse::<f64>().unwrap_or(0.0)
}
/// %d / strtol am Anfang (ohne Leerraum): Wert und Laenge.
fn strtol_start(b: &[u8]) -> Option<(i32, usize)> {
    let mut i = 0;
    let mut neg = false;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') { neg = b[i] == b'-'; i += 1; }
    let a = i;
    let mut w: i64 = 0;
    while i < b.len() && b[i].is_ascii_digit() { w = (w * 10 + (b[i] - b'0') as i64).min(1 << 40); i += 1; }
    if i == a { return None; }
    Some(((if neg { -w } else { w }) as i32, i))
}
/// sscanf(s, "<vor>%lf", &d) == 1
fn scan_f64(s: &str, before: &str) -> Option<f64> {
    let r = s.strip_prefix(before)?;
    let mut reader = Reader::new(r);
    reader.empty();
    let l = strtod_length(&reader.b[reader.pos..])?;
    Some(parse_f(&r[reader.pos..reader.pos + l]))
}
/// sscanf(s, "<vor>%d", &i) == 1
fn scan_i32(s: &str, before: &str) -> Option<i32> {
    let r = s.strip_prefix(before)?;
    let mut reader = Reader::new(r);
    reader.whole()
}
/// fgets(zeile, groesse, f) in einer Schleife: Zeilen samt '\n', hoechstens groesse-1 Bytes je Stueck.
fn fgets_lines(text: &str, size: usize) -> Vec<String> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut pos = 0;
    while pos < b.len() {
        let a = pos;
        while pos < b.len() && pos - a < size - 1 {
            pos += 1;
            if b[pos - 1] == b'\n' { break; }
        }
        out.push(String::from_utf8_lossy(&b[a..pos]).into_owned());
    }
    out
}
