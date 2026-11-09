//! Persistence of encounters as simple, human-editable TOML files.
//!
//! The on-disk format is deliberately decoupled from the in-memory
//! `Encounter` type, so internal refactors don't break saved files:
//!
//! ```toml
//! round = 2
//! current = 1
//!
//! [[combatants]]
//! name = "Goblin"
//! initiative = 17
//!
//! [[combatants.conditions]]
//! name = "stunned"
//! rounds = 2
//! ```

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::condition::Condition;
use crate::encounter::{Combatant, Encounter};

#[derive(Debug, Serialize, Deserialize)]
struct EncounterFile {
    #[serde(default = "default_round")]
    round: u32,
    #[serde(default)]
    current: usize,
    #[serde(default)]
    combatants: Vec<CombatantRecord>,
}

#[derive(Debug, Serialize, Deserialize)]
struct CombatantRecord {
    name: String,
    initiative: i32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    conditions: Vec<ConditionRecord>,
}

#[derive(Debug, Serialize, Deserialize)]
struct ConditionRecord {
    name: String,
    rounds: u32,
}

fn default_round() -> u32 {
    1
}

impl From<&Encounter> for EncounterFile {
    fn from(enc: &Encounter) -> Self {
        let combatants = enc
            .combatants()
            .iter()
            .map(|c| CombatantRecord {
                name: c.name.clone(),
                initiative: c.initiative,
                conditions: c
                    .conditions
                    .iter()
                    .map(|cond| ConditionRecord {
                        name: cond.name.clone(),
                        rounds: cond.rounds_left,
                    })
                    .collect(),
            })
            .collect();

        EncounterFile {
            round: enc.round(),
            current: enc.current_index(),
            combatants,
        }
    }
}

impl From<EncounterFile> for Encounter {
    fn from(file: EncounterFile) -> Self {
        let combatants = file
            .combatants
            .into_iter()
            .map(|rec| {
                let mut c = Combatant::new(&rec.name, rec.initiative);
                c.conditions = rec
                    .conditions
                    .into_iter()
                    .filter(|cond| cond.rounds > 0)
                    .map(|cond| Condition::new(&cond.name, cond.rounds))
                    .collect();
                c
            })
            .collect();

        Encounter::restore(combatants, file.round.max(1), file.current)
    }
}

/// Serialize an encounter to a TOML string.
pub fn to_toml_string(enc: &Encounter) -> Result<String, String> {
    toml::to_string_pretty(&EncounterFile::from(enc))
        .map_err(|e| format!("failed to serialize encounter: {e}"))
}

/// Parse an encounter from a TOML string.
pub fn from_toml_str(input: &str) -> Result<Encounter, String> {
    let file: EncounterFile =
        toml::from_str(input).map_err(|e| format!("invalid encounter file: {e}"))?;
    Ok(file.into())
}

/// Write an encounter to `path`, overwriting any existing file.
pub fn save(enc: &Encounter, path: &Path) -> Result<(), String> {
    let text = to_toml_string(enc)?;
    fs::write(path, text).map_err(|e| format!("could not write {}: {e}", path.display()))
}

/// Read an encounter from `path`.
pub fn load(path: &Path) -> Result<Encounter, String> {
    let text = fs::read_to_string(path)
        .map_err(|e| format!("could not read {}: {e}", path.display()))?;
    from_toml_str(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_toml() {
        let mut enc = Encounter::new();
        enc.add(Combatant::new("Goblin", 17));
        enc.add(Combatant::new("Fighter", 12));
        enc.add_condition("Fighter", Condition::new("stunned", 2))
            .unwrap();
        enc.next_turn();

        let text = to_toml_string(&enc).unwrap();
        let loaded = from_toml_str(&text).unwrap();

        assert_eq!(loaded.round(), enc.round());
        assert_eq!(loaded.current_index(), enc.current_index());
        assert_eq!(loaded.combatants().len(), 2);
        assert_eq!(loaded.combatants()[1].conditions.len(), 1);
        assert_eq!(loaded.combatants()[1].conditions[0].rounds_left, 2);
    }

    #[test]
    fn missing_fields_use_defaults() {
        let enc = from_toml_str("[[combatants]]\nname = \"Orc\"\ninitiative = 9\n").unwrap();
        assert_eq!(enc.round(), 1);
        assert_eq!(enc.current_index(), 0);
        assert_eq!(enc.combatants()[0].name, "Orc");
    }

    #[test]
    fn out_of_range_current_is_clamped() {
        let enc = from_toml_str(
            "current = 5\n[[combatants]]\nname = \"Orc\"\ninitiative = 9\n",
        )
        .unwrap();
        assert_eq!(enc.current_index(), 0);
    }
}
