//! What a bot went by, in its own words, for finding where two matches that
//! should be the same first aren't.
//!
//! `mirror::beside_its_image` compares everything the game keeps, and names
//! the tick a bot first ordered something its twin didn't. But what a bot
//! orders it decides from what it's worked out over the ticks before (the
//! army it's chosen, how a tried fight came out, whether it thinks itself
//! safe), and none of that is the game's. So the bot says it here, a line a
//! thing, when someone's listening, and the check compares the lines too:
//! the first that differs is as far back as the difference goes.
//!
//! Nothing's said, or worked out to say, unless `listen` has been called on
//! the thread. What's said mustn't be places as the map's drawn, which are
//! each other's images in the two matches: say them as the side reads them
//! (`Frame::as_read`), or leave them out.

use std::cell::RefCell;

thread_local! {
    static HEARD: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
}

/// Starts keeping what's said on this thread, from nothing.
pub fn listen() {
    HEARD.with(|h| *h.borrow_mut() = Some(Vec::new()));
}

/// What's been said on this thread since `listen`, and stops keeping it.
pub fn heard() -> Vec<String> {
    HEARD.with(|h| h.borrow_mut().take().unwrap_or_default())
}

/// Says something, if anyone's listening.
pub fn say(what: impl FnOnce() -> String) {
    HEARD.with(|h| {
        if let Some(lines) = h.borrow_mut().as_mut() {
            lines.push(what());
        }
    });
}
