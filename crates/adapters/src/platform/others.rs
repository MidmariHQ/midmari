//! What the other apps play, on a system that tells it.

use super::system::others_sound;

#[derive(Default)]
pub struct Others;

impl Others {
    /// Whether another app sounds now. With `speakers`, those of this app are open.
    pub fn sound(&mut self, speakers: bool) -> Option<bool> {
        Some(others_sound(speakers))
    }
}
