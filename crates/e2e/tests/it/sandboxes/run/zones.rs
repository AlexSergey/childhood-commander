//! The zones of a case: what the steps about phones wait for, and the names and the places zones have in the goldens.

use std::collections::BTreeMap;

use commander_core::{Event, ListingState, PanelId, PanelView, Snapshot, ZoneId, ZoneKind, ZoneView};
use commander_sandbox::{DiskAct, Step};

use super::{End, Player, UiEntry, UiListing};
use crate::lines::{ZoneNames, event_line_in};
use crate::sandboxes::disks::zone_act;
use crate::sandboxes::phones::in_order;

/// What the zones and the panels were by the events so far.
pub(super) struct Seen {
    startup: Option<ZoneId>,
    /// Every zone off the startup disk seen so far, by its name.
    names: ZoneNames,
    /// The zones as the last event had them.
    zones: Vec<ZoneView>,
    /// The zones at the start as the JSON has them; none for a case without phones or disks.
    pub(super) at_start: Vec<ZoneView>,
    /// The zones in the order they were told: the place of one, from 1, stands in the JSON for the session's number.
    places: Vec<ZoneId>,
    /// What each panel showed last.
    panels: BTreeMap<PanelId, PanelView>,
    step: StepStart,
}

/// What the step being played found as it began.
#[derive(Default)]
struct StepStart {
    /// The zone of each panel.
    zones: BTreeMap<PanelId, ZoneId>,
    /// How many lines there were.
    lines: usize,
    /// A phone or a disk went, came or failed since.
    places_changed: bool,
}

impl Seen {
    pub(super) fn of(start: &Snapshot, has_places: bool) -> Self {
        let mut seen = Self {
            startup: start.zones.iter().find(|zone| zone.kind == ZoneKind::StartupDisk).map(|zone| zone.id),
            names: ZoneNames::new(),
            zones: Vec::new(),
            at_start: Vec::new(),
            places: Vec::new(),
            panels: [(PanelId::Left, start.left.clone()), (PanelId::Right, start.right.clone())].into(),
            step: StepStart::default(),
        };
        seen.take_zones(&start.zones);
        if has_places {
            seen.at_start = seen.placed(&start.zones);
        }
        seen
    }

    /// The name of a zone that is not the startup disk.
    pub(super) fn name(&self, zone: ZoneId) -> Option<&String> {
        self.names.get(&zone)
    }

    /// `name` of the zone `panel` shows.
    pub(super) fn zone_of(&self, panel: PanelId) -> Option<String> {
        self.name(self.panels.get(&panel)?.zone).cloned()
    }

    fn take_zones(&mut self, zones: &[ZoneView]) {
        let others = zones.iter().filter(|zone| zone.kind != ZoneKind::StartupDisk);
        self.names.extend(others.map(|zone| (zone.id, zone.name.clone())));
        zones.clone_into(&mut self.zones);
    }

    /// `zones`, each `id` its place in the JSON.
    fn placed(&mut self, zones: &[ZoneView]) -> Vec<ZoneView> {
        let mut place = |id: ZoneId| {
            let known = self.places.iter().position(|seen| *seen == id);
            let at = known.unwrap_or_else(|| {
                self.places.push(id);
                self.places.len() - 1
            });
            ZoneId::new(u32::try_from(at + 1).unwrap_or(u32::MAX))
        };
        zones.iter().map(|zone| ZoneView { id: place(zone.id), ..zone.clone() }).collect()
    }

    /// Takes `event` in; whether it says nothing but how much is free in a zone. That is asked of a phone after a write
    /// whenever its thread gets its turn, so such an event comes at no certain time: it is no line and ends no wait.
    pub(super) fn is_only_space(&mut self, event: &Event) -> bool {
        match event {
            Event::PanelChanged { panel, view } => {
                let before = self.panels.insert(*panel, view.clone());
                before.is_some_and(|before| {
                    before.space != view.space && PanelView { space: view.space, ..before } == *view
                })
            }
            Event::ZonesChanged { zones } => {
                let same =
                    |(before, now): (&ZoneView, &ZoneView)| ZoneView { space: now.space, ..before.clone() } == *now;
                let is_same = self.zones.len() == zones.len() && self.zones.iter().zip(zones).all(same);
                self.take_zones(zones);
                is_same
            }
            _ => false,
        }
    }

    /// Whether the step moved `panel` off a zone that is gone.
    fn went_home(&self, panel: PanelId) -> bool {
        let is_at_home = self.panels.get(&panel).is_some_and(|view| Some(view.zone) == self.startup);
        is_at_home && self.step.zones.get(&panel).is_some_and(|zone| Some(*zone) != self.startup)
    }
}

/// Whether the end of a step waits for no operation and no question.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Idle {
    Needed,
    NotNeeded,
}

impl Player<'_> {
    pub(super) fn begin_step(&mut self) {
        self.step_events.clear();
        self.refusal = None;
        self.listed.clear();
        let zones = self.seen.panels.iter().map(|(panel, view)| (*panel, view.zone)).collect();
        self.seen.step = StepStart { zones, lines: self.lines.len(), places_changed: false };
    }

    /// The events of the step for the JSON, all but `panel-changed`. When a phone or a disk went, came or failed in it,
    /// its lines are written anew in the one order of `in_order`.
    pub(super) fn end_step(&mut self) -> Vec<Event> {
        let mut events = std::mem::take(&mut self.step_events);
        if self.seen.step.places_changed {
            let seen = &self.seen;
            let at_home =
                |event: &Event| matches!(event, Event::PanelChanged { view, .. } if Some(view.zone) == seen.startup);
            events = in_order(events, |panel| seen.went_home(panel), at_home);
            self.lines.truncate(seen.step.lines);
            let lines: Vec<String> = events.iter().map(|event| self.line_of(event)).collect();
            self.lines.extend(lines);
        }
        events.retain(|event| !matches!(event, Event::PanelChanged { .. }));
        for event in &mut events {
            if let Event::ZonesChanged { zones } = event {
                *zones = self.seen.placed(zones);
            }
        }
        events
    }

    pub(super) fn line_of(&self, event: &Event) -> String {
        format!("    {}", event_line_in(event, &self.names, &self.seen.names, self.root))
    }

    pub(super) fn open_zone(&mut self, panel: PanelId, name: &str) -> Result<(), String> {
        let zones = self.engine.snapshot().map_err(|error| error.to_string())?.zones;
        let zone = zones.iter().find(|zone| zone.name == name).map(|zone| zone.id);
        let zone = zone.ok_or_else(|| format!("there is no zone `{name}`"))?;
        let result = self.engine.open_zone(panel, zone);
        self.finish(result, &End::Entered { panel, zone })
    }

    /// A step about a cable: a phone's or a disk's. Then the places settle.
    pub(super) fn cable(&mut self, step: &Step) -> Result<(), String> {
        match step {
            Step::UnplugDisk { .. } | Step::PlugDisk { .. } => self.disks.play(step)?,
            _ => self.phones.play(step)?,
        }
        self.places_settle()
    }

    /// Eject, unmount or mount the zone `zone`. Refused at once, it is a line. Accepted, it ends in the first of its
    /// `zone-act-failed` and the disk's change in the list; then the places settle.
    /// An act the engine accepts and does nothing for (the same act already under way, an unmount while an eject runs)
    /// ends neither way: the step ends at the guard. No case does it.
    pub(super) fn zone_act(&mut self, zone: &str, act: DiskAct) -> Result<(), String> {
        let zones = self.engine.snapshot().map_err(|error| error.to_string())?.zones;
        let id = zones.iter().find(|shown| shown.name == zone).map(|shown| shown.id);
        let id = id.ok_or_else(|| format!("there is no zone `{zone}`"))?;
        let before = self.disks.listed();
        let result = self.engine.act_on_zone(id, zone_act(act));
        if result.is_err() {
            return self.finish(result, &End::Nothing);
        }
        let is_failed = |events: &[Event]| events.iter().any(|event| matches!(event, Event::ZoneActFailed { .. }));
        while !is_failed(&self.step_events) && self.disks.listed() == before {
            self.next()?;
        }
        if !is_failed(&self.step_events) {
            self.disks.acted(zone, act);
        }
        // An earlier step may have left an operation or a question open: an accepted act does not end it.
        self.settle_places(Idle::NotNeeded)
    }

    /// The end of a step in which a phone or a disk went, came or failed: the zones say so, no operation and no
    /// question is left, and each panel is `Ready`, where it was or at home. Then the barrier.
    pub(super) fn places_settle(&mut self) -> Result<(), String> {
        self.settle_places(Idle::Needed)
    }

    fn settle_places(&mut self, idle: Idle) -> Result<(), String> {
        self.seen.step.places_changed = true;
        loop {
            let now = self.engine.snapshot().map_err(|error| error.to_string())?;
            let is_listed = [&now.left, &now.right].iter().all(|view| view.listing == ListingState::Ready);
            let is_idle = idle == Idle::NotNeeded || (now.operation.is_none() && now.question.is_none());
            if is_listed && is_idle && self.phones.are_told_by(&now.zones) && self.disks.are_told_by(&now.zones) {
                break;
            }
            self.next()?;
        }
        self.barrier()?;
        let ended = self.ended.take().unwrap_or_default();
        for panel in [PanelId::Left, PanelId::Right] {
            if (ended.contains(&panel) || self.seen.went_home(panel))
                && let Some(view) = self.seen.panels.get(&panel)
            {
                let listing = self.listing_of(view);
                self.listed.insert(panel, listing);
            }
        }
        Ok(())
    }

    pub(super) fn listing_of(&self, view: &PanelView) -> UiListing {
        UiListing {
            zone: self.seen.name(view.zone).cloned(),
            folder: view.folder.segments.join("/"),
            rows: view.rows.entries.iter().map(UiEntry::from).collect(),
        }
    }
}
