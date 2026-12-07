//! Angriffsbilanz: Einsatz, Ankunft, Kontakt, Ende (was kostete ein Angriff, was kam zurueck).
use super::*;
use super::super::*;
use super::{GROUP_MAX, SCAN_CYCLE, VALUE_WT, VALUE_LYNX, EMP_RADIUS, EMP_FLIGHT, EMP_DEPLOYMENT, BUILDING};

// --- Angriffsbilanz: was hat ein Angriff gekostet, was kam zurueck, was wurde zerstoert. Nur Messung.
/// C++: void mixDazu(short* typ, short* wf, short* anz, int& n, int t, int w)  (op2_ki.hpp:3982)
pub fn mix_in_addition(world: &mut dyn World, typ: &mut [i16], weapons: &mut [i16], cnt: &mut [i16], n: &mut i32, t: i32, w: i32) {
    for i in 0..*n as usize { if typ[i] as i32 == t && weapons[i] as i32 == w { cnt[i] += 1; return; } }
    if *n < 12 { let k = *n as usize; typ[k] = t as i16; weapons[k] = w as i16; cnt[k] = 1; *n += 1; }
}

/// C++: void fzKosten(int spieler, UnitEx& v, int& erz, int& sel)  (op2_ki.hpp:3986)
pub fn veh_cost(world: &mut dyn World, player: i32, v: &mut Id, ore: &mut i32, rare_cost: &mut i32) {
    let c = world.GetType(*v);
    *ore += world.GetOreCost(c, player); *rare_cost += world.GetRareOreCost(c, player);
    let w = world.GetWeapon(*v);
    if w > 0 && w != mapNone && w < 128 { *ore += world.GetOreCost(w, player); *rare_cost += world.GetRareOreCost(w, player); }
}

/// C++: void angriffsGruppe(Zustand& z, int& erz, int& sel, short* typ, short* wf, short* anz, int& n)  (op2_ki.hpp:3993)
/// typ == nullptr in C++ -> leeres Feld.
pub fn attack_group(world: &mut dyn World, z: &mut State, ore: &mut i32, rare_cost: &mut i32, typ: &mut [i16], weapons: &mut [i16], cnt: &mut [i16], n: &mut i32) {
    *ore = 0; *rare_cost = 0; *n = 0;
    let mut ids = [0i32; 64]; let mut ni = 0usize;
    for v0 in attack_enum(world, z) {
        let mut v = v0;
        if !world.IsLive(v) || !world.IsVehicle(v) { continue; }
        let mut already = false;
        for i in 0..ni { if ids[i] == v { already = true; break; } }
        if already { continue; }
        if ni < 64 { ids[ni] = v; ni += 1; }
        veh_cost(world, z.player, &mut v, ore, rare_cost);
        if !typ.is_empty() { let t = world.GetType(v); let w = world.GetWeapon(v); mix_in_addition(world, typ, weapons, cnt, n, t, w); }
    }
}

/// C++: void bilanzStart(Zustand& z)  (op2_ki.hpp:4008)
pub fn balance_start(world: &mut dyn World, z: &mut State) {
    z.bal_start = world.Tick(); z.bal_emp = if z.emp_rocket != 0 { 1 } else { 0 };
    {
        let (mut e, mut s, mut n) = (z.bal_deployment_ore, z.bal_deployment_rare, z.bal_n);
        let (mut ty, mut weapons, mut count) = (z.bal_typ, z.bal_weapon, z.bal_cnt);
        attack_group(world, z, &mut e, &mut s, &mut ty, &mut weapons, &mut count, &mut n);
        z.bal_deployment_ore = e; z.bal_deployment_rare = s; z.bal_n = n; z.bal_typ = ty; z.bal_weapon = weapons; z.bal_cnt = count;
    }
    { let mut nn = 0; z.bal_e = attack_value(world, z, &mut nn); z.bal_group = nn; }
    z.bal_army = z.enemy_army; z.bal_contact = 0; z.bal_first = 0; z.bal_after = -1;
    z.bal_destroyed_home = z.destroyed_home; z.bal_lost_home = z.lost_home;
    for i in 0..6 { z.bal_k[i] = -1; }
    for i in 0..3 { z.bal_k2[i] = -1; }
    z.bal_k_tick = 0;
    z.bal_back = 0; z.bal_back_ore = 0; z.bal_over = 0;
    z.bal_d = z.enemy_army;
    z.bal_fn = 0; z.bal_enemy_wt = 0;
    let mut p = 0;
    while p < world.NoPlayers() {
        if p == z.player || world.IsAlliedTo(z.player, p) { p += 1; continue; }
        for v in world.PlayerVehicleEnum(p) {
            if world.IsLive(v) && combat_value(world, v) > 0 {
                let t = world.GetType(v); let w = world.GetWeapon(v);
                mix_in_addition(world, &mut z.bal_f_typ, &mut z.bal_f_weapon, &mut z.bal_f_cnt, &mut z.bal_fn, t, w);
            }
        }
        for g in world.PlayerBuildingEnum(p, mapGuardPost) { if world.IsLive(g) { z.bal_enemy_wt += 1; z.bal_d += combat_value(world, g); } }
        p += 1;
    }
}

/// C++: void bilanzAnkunft(Zustand& z)  (op2_ki.hpp:4026)
pub fn balance_arrival(world: &mut dyn World, z: &mut State) {
    if z.bal_start == 0 || z.attack_target == 0 { return; }
    let target: Id = z.attack_target;
    if !world.IsLive(target) { return; }
    let target_loc = world.Location(target);
    let mut near = 0;
    for v in attack_enum(world, z) {
        if world.IsLive(v) && world.IsVehicle(v) { let l = world.Location(v); if distance2(world, l.x, l.y, target_loc.x, target_loc.y) <= 9 * 9 { near += 1; } }
    }
    let t = world.Tick();
    if z.bal_contact == 0 { if near != 0 { z.bal_contact = t; z.bal_first = near; } }
    else if z.bal_after < 0 && t - z.bal_contact >= 200 { z.bal_after = near; }
}

/// C++: void kontaktStaerken(Zustand& z, int kx, int ky, int& nah, int& alle, int& e, int& d)  (op2_ki.hpp:4039)
pub fn contact_strengths(world: &mut dyn World, z: &mut State, kx: i32, ky: i32, near: &mut i32, all: &mut i32, e: &mut i32, d: &mut i32) {
    *near = 0; *all = 0; *e = 0; *d = 0;
    let mut ids = [0i32; 64]; let mut ni = 0usize;
    for v in attack_enum(world, z) {
        if !world.IsLive(v) || !world.IsVehicle(v) { continue; }
        let mut already = false; for i in 0..ni { if ids[i] == v { already = true; } }
        if already { continue; }
        if ni < 64 { ids[ni] = v; ni += 1; }
        *all += 1; let l = world.Location(v);
        if distance2(world, l.x, l.y, kx, ky) <= 12 * 12 { *near += 1; *e += combat_value(world, v); }
    }
    let mut p = 0;
    while p < world.NoPlayers() {
        if p == z.player || world.IsAlliedTo(z.player, p) { p += 1; continue; }
        for u in world.PlayerVehicleEnum(p) {
            if world.IsLive(u) && combat_value(world, u) > 0 { let l = world.Location(u); if distance2(world, l.x, l.y, kx, ky) <= 12 * 12 { *d += combat_value(world, u); } }
        }
        for u in world.PlayerBuildingEnum(p, mapGuardPost) {
            if world.IsLive(u) { let l = world.Location(u); if distance2(world, l.x, l.y, kx, ky) <= 12 * 12 { *d += combat_value(world, u); } }
        }
        p += 1;
    }
}

/// C++: void bilanzKontakt(Zustand& z)  (op2_ki.hpp:4056)
pub fn balance_contact(world: &mut dyn World, z: &mut State) {
    if z.bal_start == 0 || z.bal_k2[0] >= 0 { return; }
    let t = world.Tick();
    if z.bal_k[0] >= 0 {
        if t - z.bal_k_tick < 300 { return; }
        let (mut near, mut all, mut e, mut d) = (0, 0, 0, 0);
        let (kx, ky) = (z.bal_k[4] >> 16, z.bal_k[4] & 0xffff);
        contact_strengths(world, z, kx, ky, &mut near, &mut all, &mut e, &mut d);
        z.bal_k2[0] = near; z.bal_k2[1] = e; z.bal_k2[2] = d;
        return;
    }
    let mut find: Id = 0; let mut bat = false;
    for v in attack_enum(world, z) {
        if bat { break; }
        if !world.IsLive(v) || !world.IsVehicle(v) { continue; }
        let l = world.Location(v);
        let mut p = 0;
        while p < world.NoPlayers() && !bat {
            if p == z.player || world.IsAlliedTo(z.player, p) { p += 1; continue; }
            for u in world.PlayerVehicleEnum(p) {
                if bat { break; }
                if world.IsLive(u) && combat_value(world, u) > 0 { let m = world.Location(u); if distance2(world, l.x, l.y, m.x, m.y) <= 9 * 9 { bat = true; find = v; } }
            }
            for u in world.PlayerBuildingEnum(p, mapGuardPost) {
                if bat { break; }
                if world.IsLive(u) { let m = world.Location(u); if distance2(world, l.x, l.y, m.x, m.y) <= 9 * 9 { bat = true; find = v; } }
            }
            p += 1;
        }
    }
    if !bat { return; }
    let fl = world.Location(find);
    let (mut near, mut all, mut e, mut d) = (0, 0, 0, 0);
    contact_strengths(world, z, fl.x, fl.y, &mut near, &mut all, &mut e, &mut d);
    z.bal_k[0] = t - z.bal_start; z.bal_k[1] = z.combat_mode; z.bal_k[2] = near; z.bal_k[3] = all; z.bal_k[4] = (fl.x << 16) | (fl.y & 0xffff); z.bal_k[5] = e | (d << 16);
    z.bal_k_tick = t;
}


/// C++: void mixSchreiben(Puffer& p, const short* typ, const short* wf, const short* anz, int n)  (op2_ki.hpp:4190)
pub fn mix_write(world: &mut dyn World, p: &mut Buffer, typ: &[i16], weapons: &[i16], cnt: &[i16], n: i32) {
    p.raw("[");
    for i in 0..n as usize {
        if i != 0 { p.raw(","); }
        p.raw("["); let nt = name(world, typ[i] as i32); p.str(nt); p.raw(",");
        let weapon_name = if weapons[i] > 0 && weapons[i] as i32 != mapNone { name(world, weapons[i] as i32) } else { "-" };
        p.str(weapon_name); p.f(&format!(",{}]", cnt[i]));
    }
    p.raw("]");
}

/// C++: void bilanzEnde(Zustand& z, int zer, int ver, const char* abbruch)  (op2_ki.hpp:4198)
pub fn balance_end(world: &mut dyn World, z: &mut State, attr: i32, ver: i32, abort: &str) {
    if z.bal_start == 0 { return; }
    let (mut ore, mut rare_cost, mut n) = (0, 0, 0);
    attack_group(world, z, &mut ore, &mut rare_cost, &mut [], &mut [], &mut [], &mut n);
    ore += z.bal_back_ore;                                   // heimgekehrte zaehlen als zurueck
    let mut p = Buffer::default();
    let tk = world.Tick();
    p.f(&format!("{{\"t\":{},\"art\":\"angriff\",\"p\":{},\"start\":{},\"dauer\":{},\"angriffArt\":{},\"emp\":{},\
\"einsatz\":[{},{}],\"zurueck\":[{},{}],\"zerstoert\":{},\"verloren\":{},\"uebernommen\":{},\"feindWT\":{},\"E\":{},\"D\":{},\"armee\":[{},{}],\"ankunft\":[{},{},{},{}],\"heim\":[{},{}],\"kontakt\":[{},{},{},{},{},{},{},{},{}],\"eigene\":",
        tk, z.player, z.bal_start, world.Tick() - z.bal_start, z.attack_kind, z.bal_emp,
        z.bal_deployment_ore, z.bal_deployment_rare, ore, rare_cost, attr, ver, z.bal_over, z.bal_enemy_wt, z.bal_e, z.bal_d, z.bal_army, z.enemy_army,
        if z.bal_contact != 0 { z.bal_contact - z.bal_start } else { -1 }, z.bal_first, z.bal_after, z.bal_group, z.destroyed_home - z.bal_destroyed_home, z.lost_home - z.bal_lost_home,
        z.bal_k[0], z.bal_k[1], z.bal_k[2], z.bal_k[3], if z.bal_k[0] >= 0 { z.bal_k[5] & 0xffff } else { -1 }, if z.bal_k[0] >= 0 { z.bal_k[5] >> 16 } else { -1 }, z.bal_k2[0], z.bal_k2[1], z.bal_k2[2]));
    let (ty, weapons, count, bn) = (z.bal_typ, z.bal_weapon, z.bal_cnt, z.bal_n);
    mix_write(world, &mut p, &ty, &weapons, &count, bn);
    p.raw(",\"feind\":");
    let (ty, weapons, count, bn) = (z.bal_f_typ, z.bal_f_weapon, z.bal_f_cnt, z.bal_fn);
    mix_write(world, &mut p, &ty, &weapons, &count, bn);
    p.raw(",\"ende\":"); p.str(abort);
    p.raw("}");
    p.write(world);
    z.bal_start = 0;
}
