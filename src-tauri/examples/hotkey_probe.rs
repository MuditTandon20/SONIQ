//! Manual desktop acceptance helper for the Caps Lock talk key. Never opens a microphone.
//! Prints each event with the seconds since start, then exits after 20 seconds.
#[path = "../src/hotkey.rs"]
mod hotkey;

use std::{
    thread,
    time::{Duration, Instant},
};

fn main() -> Result<(), String> {
    let start = Instant::now();
    let listener = hotkey::listen(move |event| {
        println!("{:6.3}  {event:?}", start.elapsed().as_secs_f32());
    })?;
    println!("Listening for Caps Lock for 20 seconds.");
    thread::sleep(Duration::from_secs(20));
    drop(listener);
    println!("Stopped.");
    Ok(())
}
