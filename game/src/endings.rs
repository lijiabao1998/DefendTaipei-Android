//! v24.47 endings reached, kept across games: the save is deleted at death and at a new game, this record is not.
//! Web reference: `readEndings`, `endingReached` and `endingsHtml` in `src/core/main.ts` (`defendtaipei-endings-v1`).
//! Stored as `endings.json` next to the device preferences.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use crate::game_flow::{Campaign, Ending, GameFlow};
use crate::story::{ALL_CLEAR_ID, ENDINGS, EVAC_BOAT_ID, EVAC_HELI_ID};

/// How often an ending has been reached, and the earliest day it was reached on.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reached {
    pub n: u32,
    pub day: u32,
}

#[derive(Resource, Default, Clone, Debug, PartialEq, Eq)]
pub struct EndingsRecord(pub BTreeMap<String, Reached>);

impl EndingsRecord {
    /// `endingReached`: one more time, and the earliest day (`floor(gameMin / 1440) + 1`).
    pub fn reach(&mut self, id: &str, game_min: f32) {
        let day = (game_min.max(0.0) / 1440.0).floor() as u32 + 1;
        let entry = self.0.entry(id.to_owned()).or_insert(Reached { n: 0, day });
        entry.n = entry.n.saturating_add(1);
        entry.day = entry.day.min(day);
    }

    pub fn get(&self, id: &str) -> Option<Reached> {
        self.0.get(id).copied()
    }

    /// Endings of this build reached at least once.
    pub fn count(&self) -> usize {
        ENDINGS
            .iter()
            .filter(|ending| self.0.contains_key(ending.id))
            .count()
    }

    /// Only this build's endings, each reached at least once on day 1 or later. A damaged entry is dropped, the
    /// way the web treats a record it cannot read.
    fn normalize(mut self) -> Self {
        self.0.retain(|id, reached| {
            ENDINGS.iter().any(|ending| ending.id == id) && reached.n > 0 && reached.day > 0
        });
        self
    }
}

/// The catalog id of a run's ending. Death is not an ending of the story.
pub fn ending_id(ending: Ending) -> Option<&'static str> {
    match ending {
        Ending::Death => None,
        Ending::Reclaimed => Some(ALL_CLEAR_ID),
        Ending::EvacHelicopter => Some(EVAC_HELI_ID),
        Ending::EvacBoat => Some(EVAC_BOAT_ID),
    }
}

#[derive(Resource)]
struct EndingsLocation(Option<PathBuf>);

pub struct EndingsPlugin;

impl Plugin for EndingsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EndingsRecord>()
            .insert_resource(EndingsLocation(
                crate::settings::settings_path().map(|path| path.with_file_name("endings.json")),
            ))
            .add_systems(Startup, load_endings);
        for ending in [Ending::Reclaimed, Ending::EvacHelicopter, Ending::EvacBoat] {
            app.add_systems(
                OnEnter(GameFlow::GameOver(ending)),
                move |campaign: Res<Campaign>,
                      location: Res<EndingsLocation>,
                      mut record: ResMut<EndingsRecord>| {
                    let Some(id) = ending_id(ending) else {
                        return;
                    };
                    record.reach(id, campaign.game_min);
                    println!("DTEND id={id} count={}", record.count());
                    if let Some(path) = &location.0
                        && let Err(error) = write_endings(path, &record)
                    {
                        // storage full or blocked: the ending still plays
                        warn!("endings could not be saved: {error}");
                    }
                },
            );
        }
    }
}

fn load_endings(location: Res<EndingsLocation>, mut record: ResMut<EndingsRecord>) {
    if let Some(path) = &location.0 {
        *record = read_endings(path).unwrap_or_default();
    }
}

fn read_endings(path: &Path) -> io::Result<EndingsRecord> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(EndingsRecord::default());
        }
        Err(error) => return Err(error),
    };
    if bytes.len() > 16_384 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "endings record exceeds size limit",
        ));
    }
    let map: BTreeMap<String, Reached> =
        serde_json::from_slice(&bytes).map_err(io::Error::other)?;
    Ok(EndingsRecord(map).normalize())
}

fn write_endings(path: &Path, record: &EndingsRecord) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("missing endings directory"))?;
    fs::create_dir_all(parent)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let temporary = parent.join(format!(".endings-{}-{stamp}.tmp", std::process::id()));
    let mut created = false;
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        created = true;
        file.write_all(&serde_json::to_vec_pretty(&record.0).map_err(io::Error::other)?)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)
    })();
    if result.is_err() && created {
        let _ = fs::remove_file(temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ending_counts_up_and_keeps_its_earliest_day() {
        let mut record = EndingsRecord::default();
        assert_eq!(record.count(), 0);
        record.reach(EVAC_HELI_ID, 9.0 * 1440.0 + 300.0);
        assert_eq!(record.get(EVAC_HELI_ID), Some(Reached { n: 1, day: 10 }));
        record.reach(EVAC_HELI_ID, 4.0 * 1440.0 + 1439.0);
        assert_eq!(record.get(EVAC_HELI_ID), Some(Reached { n: 2, day: 5 }));
        record.reach(EVAC_HELI_ID, 20.0 * 1440.0);
        assert_eq!(record.get(EVAC_HELI_ID), Some(Reached { n: 3, day: 5 }));
        record.reach(ALL_CLEAR_ID, 0.0);
        assert_eq!(record.get(ALL_CLEAR_ID), Some(Reached { n: 1, day: 1 }));
        assert_eq!(record.count(), 2);
        assert_eq!(ending_id(Ending::Death), None);
        assert_eq!(ending_id(Ending::EvacBoat), Some(EVAC_BOAT_ID));
    }

    #[test]
    fn the_record_survives_a_write_and_drops_what_it_does_not_know() {
        let dir = std::env::temp_dir().join(format!(
            "dt-endings-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = dir.join("endings.json");
        assert_eq!(read_endings(&path).unwrap(), EndingsRecord::default());
        let mut record = EndingsRecord::default();
        record.reach(EVAC_BOAT_ID, 3000.0);
        write_endings(&path, &record).unwrap();
        assert_eq!(read_endings(&path).unwrap(), record);
        fs::write(
            &path,
            br#"{"ending_evac_boat":{"n":2,"day":3},"ending_secret":{"n":1,"day":1},"ending_all_clear":{"n":0,"day":4}}"#,
        )
        .unwrap();
        let read = read_endings(&path).unwrap();
        assert_eq!(read.0.len(), 1);
        assert_eq!(read.get(EVAC_BOAT_ID), Some(Reached { n: 2, day: 3 }));
        fs::write(&path, b"not json").unwrap();
        assert!(read_endings(&path).is_err());
        let _ = fs::remove_dir_all(dir);
    }
}
