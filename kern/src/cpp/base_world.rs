//! ERZEUGT von werkzeug/basiswelt_erzeugen.py aus dem Trait `Welt` -- nicht von Hand aendern.
//!
//! BasisWelt (Basen als Instanzen, Schritt 6.2, DOKU/basis-instanz.md): die Welt aus Sicht einer Basis. Jede Methode
//! geht an die echte Welt; nur die Aufzaehler der eigenen Einheiten (PlayerBuildingEnum, PlayerUnitEnum, PlayerVehicleEnum) laufen
//! durch die Sicht. Lager, Arbeiter, Forschung, Karte und raeumliche Aufzaehler bleiben spielerweit.
use super::*;

/// Welche Einheiten eine Basis sieht
#[derive(Clone, Copy, Debug)]
pub enum Sight {
    /// alle (nur eine Basis, oder `ohneSicht`)
    All,
    /// nur die Einheiten der Basis k nach der Zuordnung (zweitbasis::Zuordnung, `basisVon`); andere Spieler unveraendert.
    /// Schritt 6.3/6.4: eingeschaltet, sobald der Spieler mehr als eine Basis hat -- jede Basis fuehrt ihre Bereiche selbst.
    Base(usize, super::second_base::Mapping),
}

pub struct BaseWorld<'a> {
    pub inside: &'a mut dyn World,
    pub kind: Sight,
}

impl<'a> BaseWorld<'a> {
    pub fn new(inside: &'a mut dyn World, kind: Sight) -> Self { BaseWorld { inside, kind } }
    /// Einheiten des Spielers `p`, die die Basis sieht
    fn sight(&self, p: i32, v: Vec<Id>) -> Vec<Id> {
        if WITHOUT_SIGHT.with(|o| o.get()) { return v; }
        match self.kind {
            Sight::All => v,
            Sight::Base(k, a) => if p != a.player { v } else { v.into_iter().filter(|&u| a.base_from(&*self.inside, u) == k).collect() },
        }
    }
}

thread_local! { static WITHOUT_SIGHT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
pub fn reset_sight() { WITHOUT_SIGHT.with(|o| o.set(false)); }

/// `f` sieht alle Einheiten des Spielers, auch in einer BasisWelt: fuer das, was ueber die Basen hinweg gilt (Hindernisse
/// beim Bauplatz, Mauern an den Zugaengen aller Basen, Spinnen je Basis verteilen)
pub fn without_sight<R>(f: impl FnOnce() -> R) -> R {
    let before = WITHOUT_SIGHT.with(|o| o.replace(true));
    let r = f();
    WITHOUT_SIGHT.with(|o| o.set(before));
    r
}

/// Wie zustand::fuerJedeBasis; dazu sieht jede Basis die Welt durch ihre BasisWelt: mit nur einer Basis alles, sonst ihre
/// Einheiten nach der Zuordnung (Momentaufnahme vor der Schleife)
pub fn for_each_base_in(world: &mut dyn World, z: &mut State, mut f: impl FnMut(&mut dyn World, &mut State, usize)) {
    let mapping = if count_bases(z) > 1 { Some(super::second_base::Mapping::from(z).with_truck(&*world, z)) } else { None };
    for_each_base(z, |z, k| {
        let kind = match mapping { Some(a) => Sight::Base(k, a), None => Sight::All };
        let mut bw = BaseWorld::new(&mut *world, kind);
        f(&mut bw, z, k);
    });
}

impl<'a> World for BaseWorld<'a> {
    fn Tick(&self) -> i32 { self.inside.Tick() }
    fn NoPlayers(&self) -> i32 { self.inside.NoPlayers() }
    fn LocalPlayer(&self) -> i32 { self.inside.LocalPlayer() }
    fn GetRand(&mut self, range: i32) -> i32 { self.inside.GetRand(range) }
    fn FreeMoraleLevel(&mut self, p: i32) { self.inside.FreeMoraleLevel(p) }
    fn MoraleStable(&self) -> bool { self.inside.MoraleStable() }
    fn Difficulty(&self, p: i32) -> i32 { self.inside.Difficulty(p) }
    fn GetCellType(&self, l: Loc) -> i32 { self.inside.GetCellType(l) }
    fn CreateUnit(&mut self, typ: i32, l: Loc, player: i32, cargo: i32, rotation: i32) -> Id { self.inside.CreateUnit(typ, l, player, cargo, rotation) }
    fn CreateBeacon(&mut self, typ: i32, x: i32, y: i32, ore_type: i32, bar: i32, variant: i32) -> Id { self.inside.CreateBeacon(typ, x, y, ore_type, bar, variant) }
    fn highest_unit(&self) -> i32 { self.inside.highest_unit() }
    fn IsLive(&self, u: Id) -> bool { self.inside.IsLive(u) }
    fn GetType(&self, u: Id) -> i32 { self.inside.GetType(u) }
    fn OwnerID(&self, u: Id) -> i32 { self.inside.OwnerID(u) }
    fn IsVehicle(&self, u: Id) -> bool { self.inside.IsVehicle(u) }
    fn IsBuilding(&self, u: Id) -> bool { self.inside.IsBuilding(u) }
    fn IsBusy(&self, u: Id) -> bool { self.inside.IsBusy(u) }
    fn IsEMPed(&self, u: Id) -> bool { self.inside.IsEMPed(u) }
    fn time_emp(&self, u: Id) -> i32 { self.inside.time_emp(u) }
    fn time_foam(&self, u: Id) -> i32 { self.inside.time_foam(u) }
    fn Location(&self, u: Id) -> Loc { self.inside.Location(u) }
    fn GetDamage(&self, u: Id) -> i32 { self.inside.GetDamage(u) }
    fn GetWeapon(&self, u: Id) -> i32 { self.inside.GetWeapon(u) }
    fn GetCargo(&self, u: Id) -> i32 { self.inside.GetCargo(u) }
    fn GetConVecCargoTurret(&self, u: Id) -> i32 { self.inside.GetConVecCargoTurret(u) }
    fn GetCurAction(&self, u: Id) -> i32 { self.inside.GetCurAction(u) }
    fn GetLastCommand(&self, u: Id) -> i32 { self.inside.GetLastCommand(u) }
    fn HasPower(&self, u: Id) -> bool { self.inside.HasPower(u) }
    fn HasWorkers(&self, u: Id) -> bool { self.inside.HasWorkers(u) }
    fn HasScientists(&self, u: Id) -> bool { self.inside.HasScientists(u) }
    fn GetLabCurrentTopic(&self, u: Id) -> i32 { self.inside.GetLabCurrentTopic(u) }
    fn GetLabScientistCount(&self, u: Id) -> i32 { self.inside.GetLabScientistCount(u) }
    fn GetFactoryCargo(&self, u: Id, bay: i32) -> i32 { self.inside.GetFactoryCargo(u, bay) }
    fn GetFactoryCargoWeapon(&self, u: Id, bay: i32) -> i32 { self.inside.GetFactoryCargoWeapon(u, bay) }
    fn GetDockLocation(&self, u: Id) -> Loc { self.inside.GetDockLocation(u) }
    fn GetCargoAmount(&self, u: Id) -> i32 { self.inside.GetCargoAmount(u) }
    fn GetCargoType(&self, u: Id) -> i32 { self.inside.GetCargoType(u) }
    fn GetNumTruckLoadsSoFar(&self, u: Id) -> i32 { self.inside.GetNumTruckLoadsSoFar(u) }
    fn GetBarYield(&self, u: Id) -> i32 { self.inside.GetBarYield(u) }
    fn GetOreType(&self, u: Id) -> i32 { self.inside.GetOreType(u) }
    fn GetSurveyedBy(&self, u: Id) -> i32 { self.inside.GetSurveyedBy(u) }
    fn GetWorkersInTraining(&self, u: Id) -> i32 { self.inside.GetWorkersInTraining(u) }
    fn GetLaunchPadCargo(&self, u: Id) -> i32 { self.inside.GetLaunchPadCargo(u) }
    fn SetLabScientistCount(&mut self, u: Id, n: i32) { self.inside.SetLabScientistCount(u, n) }
    fn SetLaunchPadCargo(&mut self, u: Id, typ: i32) { self.inside.SetLaunchPadCargo(u, typ) }
    fn SetFactoryCargo(&mut self, u: Id, bay: i32, typ: i32, cargo: i32) { self.inside.SetFactoryCargo(u, bay, typ, cargo) }
    fn DoMove(&mut self, u: Id, l: Loc) { self.inside.DoMove(u, l) }
    fn DoAttack(&mut self, u: Id, target: Id) { self.inside.DoAttack(u, target) }
    fn DoBuild(&mut self, u: Id, typ: i32, l: Loc) { self.inside.DoBuild(u, typ, l) }
    fn DoDeployMiner(&mut self, u: Id, l: Loc) { self.inside.DoDeployMiner(u, l) }
    fn DoDock(&mut self, u: Id, l: Loc) { self.inside.DoDock(u, l) }
    fn DoBuildWall(&mut self, u: Id, typ: i32, r: Rect) { self.inside.DoBuildWall(u, typ, r) }
    fn DoProduce(&mut self, u: Id, typ: i32, cargo: i32) { self.inside.DoProduce(u, typ, cargo) }
    fn DoTransferCargo(&mut self, u: Id, bay: i32) { self.inside.DoTransferCargo(u, bay) }
    fn DoResearch(&mut self, u: Id, tech_index: i32, n: i32) { self.inside.DoResearch(u, tech_index, n) }
    fn DoTrainScientists(&mut self, u: Id, n: i32) { self.inside.DoTrainScientists(u, n) }
    fn DoRepair(&mut self, u: Id, target: Id) { self.inside.DoRepair(u, target) }
    fn DoReprogram(&mut self, u: Id, target: Id) { self.inside.DoReprogram(u, target) }
    fn DoIdle(&mut self, u: Id) { self.inside.DoIdle(u) }
    fn DoUnIdle(&mut self, u: Id) { self.inside.DoUnIdle(u) }
    fn DoStop(&mut self, u: Id) { self.inside.DoStop(u) }
    fn DoLaunch(&mut self, u: Id, px: i32, py: i32, force: bool) { self.inside.DoLaunch(u, px, py, force) }
    fn DoSelfDestruct(&mut self, u: Id) { self.inside.DoSelfDestruct(u) }
    fn DoPoof(&mut self, u: Id) { self.inside.DoPoof(u) }
    fn PlayerBuildingEnum(&self, p: i32, typ: i32) -> Vec<Id> { let v = self.inside.PlayerBuildingEnum(p, typ); self.sight(p, v) }
    fn PlayerVehicleEnum(&self, p: i32) -> Vec<Id> { let v = self.inside.PlayerVehicleEnum(p); self.sight(p, v) }
    fn PlayerUnitEnum(&self, p: i32) -> Vec<Id> { let v = self.inside.PlayerUnitEnum(p); self.sight(p, v) }
    fn InRectEnumerator(&self, r: Rect) -> Vec<Id> { self.inside.InRectEnumerator(r) }
    fn InRangeEnumerator(&self, l: Loc, r: i32) -> Vec<Id> { self.inside.InRangeEnumerator(l, r) }
    fn LocationEnumerator(&self, l: Loc) -> Vec<Id> { self.inside.LocationEnumerator(l) }
    fn GroupEnumerator(&self, g: Group) -> Vec<Id> { self.inside.GroupEnumerator(g) }
    fn GetHitPoints(&self, typ: i32, p: i32) -> i32 { self.inside.GetHitPoints(typ, p) }
    fn GetArmor(&self, typ: i32, p: i32) -> i32 { self.inside.GetArmor(typ, p) }
    fn GetOreCost(&self, typ: i32, p: i32) -> i32 { self.inside.GetOreCost(typ, p) }
    fn GetRareOreCost(&self, typ: i32, p: i32) -> i32 { self.inside.GetRareOreCost(typ, p) }
    fn GetWorkersRequired(&self, typ: i32, p: i32) -> i32 { self.inside.GetWorkersRequired(typ, p) }
    fn GetScientistsRequired(&self, typ: i32, p: i32) -> i32 { self.inside.GetScientistsRequired(typ, p) }
    fn GetPowerRequired(&self, typ: i32, p: i32) -> i32 { self.inside.GetPowerRequired(typ, p) }
    fn GetWeaponRange(&self, typ: i32, p: i32) -> i32 { self.inside.GetWeaponRange(typ, p) }
    fn GetProductionCapacity(&self, typ: i32, p: i32) -> i32 { self.inside.GetProductionCapacity(typ, p) }
    fn GetReloadTime(&self, typ: i32, p: i32) -> i32 { self.inside.GetReloadTime(typ, p) }
    fn GetPenetrationDamage(&self, typ: i32, p: i32) -> i32 { self.inside.GetPenetrationDamage(typ, p) }
    fn GetConcussionDamage(&self, typ: i32, p: i32) -> i32 { self.inside.GetConcussionDamage(typ, p) }
    fn GetBuildTime(&self, typ: i32, p: i32) -> i32 { self.inside.GetBuildTime(typ, p) }
    fn GetTechCount(&self) -> i32 { self.inside.GetTechCount() }
    fn GetTechInfo(&self, i: i32) -> TechInfo { self.inside.GetTechInfo(i) }
    fn GetPlayerHasTech(&self, i: i32, p: i32) -> bool { self.inside.GetPlayerHasTech(i, p) }
    fn IsEden(&self, p: i32) -> bool { self.inside.IsEden(p) }
    fn Ore(&self, p: i32) -> i32 { self.inside.Ore(p) }
    fn RareOre(&self, p: i32) -> i32 { self.inside.RareOre(p) }
    fn FoodStored(&self, p: i32) -> i32 { self.inside.FoodStored(p) }
    fn Workers(&self, p: i32) -> i32 { self.inside.Workers(p) }
    fn Scientists(&self, p: i32) -> i32 { self.inside.Scientists(p) }
    fn Kids(&self, p: i32) -> i32 { self.inside.Kids(p) }
    fn MoraleLevel(&self, p: i32) -> i32 { self.inside.MoraleLevel(p) }
    fn MoraleRaw(&self, p: i32) -> i32 { self.inside.MoraleRaw(p) }
    fn HasTechnology(&self, p: i32, tech_id: i32) -> bool { self.inside.HasTechnology(p, tech_id) }
    fn SetOre(&mut self, p: i32, n: i32) { self.inside.SetOre(p, n) }
    fn SetRareOre(&mut self, p: i32, n: i32) { self.inside.SetRareOre(p, n) }
    fn CenterViewOn(&mut self, p: i32, x: i32, y: i32) { self.inside.CenterViewOn(p, x, y) }
    fn IsAlliedTo(&self, p: i32, q: i32) -> bool { self.inside.IsAlliedTo(p, q) }
    fn GetMaxOre(&self, p: i32) -> i32 { self.inside.GetMaxOre(p) }
    fn GetMaxRareOre(&self, p: i32) -> i32 { self.inside.GetMaxRareOre(p) }
    fn GetNumAvailableWorkers(&self, p: i32) -> i32 { self.inside.GetNumAvailableWorkers(p) }
    fn GetNumAvailableScientists(&self, p: i32) -> i32 { self.inside.GetNumAvailableScientists(p) }
    fn GetAmountPowerGenerated(&self, p: i32) -> i32 { self.inside.GetAmountPowerGenerated(p) }
    fn GetAmountPowerConsumed(&self, p: i32) -> i32 { self.inside.GetAmountPowerConsumed(p) }
    fn GetAmountPowerAvailable(&self, p: i32) -> i32 { self.inside.GetAmountPowerAvailable(p) }
    fn GetNumIdleBuildings(&self, p: i32) -> i32 { self.inside.GetNumIdleBuildings(p) }
    fn GetNumActiveBuildings(&self, p: i32) -> i32 { self.inside.GetNumActiveBuildings(p) }
    fn GetNumUnpoweredStructures(&self, p: i32) -> i32 { self.inside.GetNumUnpoweredStructures(p) }
    fn GetNumWorkersRequired(&self, p: i32) -> i32 { self.inside.GetNumWorkersRequired(p) }
    fn GetNumScientistsRequired(&self, p: i32) -> i32 { self.inside.GetNumScientistsRequired(p) }
    fn GetNumScientistsAssignedToResearch(&self, p: i32) -> i32 { self.inside.GetNumScientistsAssignedToResearch(p) }
    fn GetNetFoodProduction(&self, p: i32) -> i32 { self.inside.GetNetFoodProduction(p) }
    fn GetTotalResidenceCapacity(&self, p: i32) -> i32 { self.inside.GetTotalResidenceCapacity(p) }
    fn GetTotalMedCenterCapacity(&self, p: i32) -> i32 { self.inside.GetTotalMedCenterCapacity(p) }
    fn GetTotalRecreationFacilityCapacity(&self, p: i32) -> i32 { self.inside.GetTotalRecreationFacilityCapacity(p) }
    fn GetTotalForumCapacity(&self, p: i32) -> i32 { self.inside.GetTotalForumCapacity(p) }
    fn GetSatelliteCount(&self, p: i32, typ: i32) -> i32 { self.inside.GetSatelliteCount(p, typ) }
    fn RecalculateValues(&mut self, p: i32) { self.inside.RecalculateValues(p) }
    fn CreateFightGroup(&mut self, p: i32) -> Group { self.inside.CreateFightGroup(p) }
    fn CreateBuildingGroup(&mut self, p: i32) -> Group { self.inside.CreateBuildingGroup(p) }
    fn CreateMiningGroup(&mut self, p: i32) -> Group { self.inside.CreateMiningGroup(p) }
    fn Destroy(&mut self, g: Group) { self.inside.Destroy(g) }
    fn TakeUnit(&mut self, g: Group, u: Id) { self.inside.TakeUnit(g, u) }
    fn RemoveUnit(&mut self, g: Group, u: Id) { self.inside.RemoveUnit(g, u) }
    fn TakeAllUnits(&mut self, g: Group, source: Group) { self.inside.TakeAllUnits(g, source) }
    fn TotalUnitCount(&self, g: Group) -> i32 { self.inside.TotalUnitCount(g) }
    fn SetRect(&mut self, g: Group, r: Rect) { self.inside.SetRect(g, r) }
    fn DoGuardRect(&mut self, g: Group) { self.inside.DoGuardRect(g) }
    fn AddGuardedRect(&mut self, g: Group, r: Rect) { self.inside.AddGuardedRect(g, r) }
    fn SetTargCount(&mut self, g: Group, typ: i32, weapon: i32, n: i32) { self.inside.SetTargCount(g, typ, weapon, n) }
    fn ClearTargCount(&mut self, g: Group) { self.inside.ClearTargCount(g) }
    fn RecordBuilding(&mut self, g: Group, l: Loc, typ: i32, weapon: i32) { self.inside.RecordBuilding(g, l, typ, weapon) }
    fn RecordTube(&mut self, g: Group, l: Loc) { self.inside.RecordTube(g, l) }
    fn RecordWall(&mut self, g: Group, l: Loc, typ: i32) { self.inside.RecordWall(g, l, typ) }
    fn RecordVehReinforceGroup(&mut self, g: Group, target: Group, prio: i32) { self.inside.RecordVehReinforceGroup(g, target, prio) }
    fn Setup(&mut self, g: Group, mine: Loc, smelter: Loc, r: Rect) { self.inside.Setup(g, mine, smelter, r) }
    fn ai_raw(&mut self, line: &str) { self.inside.ai_raw(line) }
    fn log_line(&mut self, line: &str) { self.inside.log_line(line) }
    fn file_read(&self, name: &str) -> Option<String> { self.inside.file_read(name) }
    fn file_write(&mut self, name: &str, text: &str) { self.inside.file_write(name, text) }
}
