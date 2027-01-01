//! Width classification and the room feedback loop.
//!
//! The content room depends on how wide the side regions are, and their
//! behavior depends on the room. [`settle_room`] finds the stable room, or
//! picks the most compact room of a cycle.

use crate::room::Room;

/// Number of [`Room`] variants. A room must repeat within this many steps.
const ROOM_VARIANT_COUNT: usize = Room::COUNT;

/// Iterates `measure` from `start` until the room is stable.
///
/// `measure(room)` returns the room the content area would have when the
/// layout is resolved for `room`. A fixed point is stable, so the loop stops
/// there. Otherwise the finite room set must repeat, which means the layout
/// oscillates between inline and compact behaviors. The most compact room of
/// that cycle wins, so panels move toward compact behavior instead of keeping
/// content squeezed.
pub fn settle_room(start: Room, mut measure: impl FnMut(Room) -> Room) -> Room {
    let mut room = start;
    let mut visited = [Room::Tiny; ROOM_VARIANT_COUNT];
    let mut visited_len = 0;

    for step in 0..=ROOM_VARIANT_COUNT {
        if let Some(cycle_start) = visited[..visited_len].iter().position(|&seen| seen == room) {
            room = visited[cycle_start..visited_len]
                .iter()
                .copied()
                .min()
                .expect("a detected room cycle contains at least one room");
            break;
        }

        // All distinct rooms fill the array; one more step must repeat.
        // This guard keeps the fixed-size bookkeeping panic-free.
        if step == ROOM_VARIANT_COUNT {
            break;
        }
        visited[visited_len] = room;
        visited_len += 1;

        let next = measure(room);
        if next == room {
            break;
        }
        room = next;
    }
    room
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_room_is_kept() {
        assert_eq!(settle_room(Room::Wide, |room| room), Room::Wide);
    }

    #[test]
    fn follows_the_chain_to_a_fixed_point() {
        let settled = settle_room(Room::Spacious, |room| match room {
            Room::Spacious => Room::Wide,
            other => other,
        });
        assert_eq!(settled, Room::Wide);
    }

    #[test]
    fn a_cycle_picks_the_most_compact_room() {
        let settled = settle_room(Room::Wide, |room| match room {
            Room::Wide => Room::Narrow,
            _ => Room::Wide,
        });
        assert_eq!(settled, Room::Narrow);
    }
}
