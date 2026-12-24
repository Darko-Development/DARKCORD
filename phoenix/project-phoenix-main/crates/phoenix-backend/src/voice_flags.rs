use std::cell::RefCell;
use std::collections::HashMap;

use phoenix_model::{Id, VoiceFlags};

thread_local! {
    static FLAGS: RefCell<HashMap<Id, VoiceFlags>> = RefCell::new(HashMap::new());
}

pub fn set_flags(user: Id, flags: VoiceFlags) {
    FLAGS.with(|f| f.borrow_mut().insert(user, flags));
}

pub fn flags(user: Id) -> VoiceFlags {
    FLAGS.with(|f| f.borrow().get(&user).copied().unwrap_or_default())
}

pub fn channel_has_video(users: &[Id]) -> bool {
    users.iter().any(|u| flags(*u).video)
}
