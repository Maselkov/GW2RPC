//! The memory in which the game reports its state, called Mumble Link.

use crate::game::{GameSnapshot, Position};
use serde::Deserialize;

/// The part of the identity that is needed. All ids are plain numbers, because new ones appear
/// with every expansion.
#[derive(Debug, Deserialize)]
pub struct Identity {
    pub name: String,
    pub profession: i32,
    #[serde(default)]
    pub spec: i32,
    pub race: i32,
    #[serde(default)]
    pub commander: bool,
}

impl Identity {
    pub fn parse(json: &str) -> serde_json::Result<Self> {
        serde_json::from_str(json)
    }
}

/// The content of the memory at one moment.
#[derive(Debug, Clone)]
pub struct Link {
    /// Changes with every frame while a character is in the game.
    pub tick: u32,
    pub has_focus: bool,
    /// Also filled with old data while the game loads.
    pub game: Option<GameSnapshot>,
}

impl Link {
    pub const SIZE: usize = 5460;

    pub fn parse(memory: &[u8; Self::SIZE]) -> Self {
        const IDENTITY: usize = 592;
        const CONTEXT: usize = 1108;
        const IS_FOCUSED: u32 = 1 << 3;
        const IS_IN_COMBAT: u32 = 1 << 6;

        let word =
            |offset: usize| u32::from_le_bytes(std::array::from_fn(|index| memory[offset + index]));
        let metres = |offset| f64::from(f32::from_bits(word(offset)));
        let ui_state = word(CONTEXT + 48);

        let identity: Vec<u16> = memory[IDENTITY..IDENTITY + 512]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .take_while(|&unit| unit != 0)
            .collect();

        let identity = Identity::parse(&String::from_utf16_lossy(&identity)).ok();

        Self {
            tick: word(4),
            has_focus: ui_state & IS_FOCUSED != 0,
            game: identity
                .filter(|identity| !identity.name.is_empty())
                .map(|identity| GameSnapshot {
                    character_name: identity.name,
                    map_id: word(CONTEXT + 28) as i32,
                    race_id: identity.race,
                    profession_id: identity.profession,
                    specialization_id: identity.spec,
                    mount_id: memory[CONTEXT + 84].into(),
                    is_commander: identity.commander,
                    is_in_combat: ui_state & IS_IN_COMBAT != 0,
                    // The vertical axis is Y.
                    position: Position {
                        east: metres(8),
                        height: metres(12),
                        north: metres(16),
                    },
                    group: None,
                }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory(identity: &str, ui_state: u32) -> [u8; Link::SIZE] {
        let mut memory = [0; Link::SIZE];
        let mut write = |offset: usize, bytes: &[u8]| {
            memory[offset..offset + bytes.len()].copy_from_slice(bytes)
        };

        write(4, &77u32.to_le_bytes());
        write(8, &1.5f32.to_le_bytes());
        write(12, &20f32.to_le_bytes());
        write(16, &(-3f32).to_le_bytes());

        for (index, unit) in identity.encode_utf16().enumerate() {
            write(592 + index * 2, &unit.to_le_bytes());
        }

        write(1108 + 28, &15u32.to_le_bytes());
        write(1108 + 48, &ui_state.to_le_bytes());
        write(1108 + 84, &[5]);
        memory
    }

    #[test]
    fn reads_the_state_of_the_game() {
        let identity = r#"{"name":"Nèevo","profession":1,"spec":62,"race":4,"map_id":15,"commander":true,"fov":0.8}"#;
        let link = Link::parse(&memory(identity, 0b100_1000));
        assert_eq!((link.tick, link.has_focus), (77, true));

        let game = link.game.unwrap();
        assert_eq!(game.character_name, "Nèevo");
        assert_eq!((game.map_id, game.mount_id), (15, 5));
        assert_eq!(
            (game.race_id, game.profession_id, game.specialization_id),
            (4, 1, 62)
        );
        assert!(game.is_commander && game.is_in_combat);
        assert_eq!(
            game.position,
            Position {
                east: 1.5,
                north: -3.0,
                height: 20.0
            }
        );
    }

    #[test]
    fn copes_with_missing_or_broken_data() {
        for identity in [
            "",
            "{",
            r#"{"name":""}"#,
            r#"{"name":"","profession":1,"race":1}"#,
        ] {
            assert!(Link::parse(&memory(identity, 0)).game.is_none());
        }
    }
}
