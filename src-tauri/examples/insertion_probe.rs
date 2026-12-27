//! Manual desktop acceptance helper. Never opens a microphone or uses ASR.
//! stdin accepts fixed test cases; never accepts arbitrary text for insertion.
//! Inserting borrows the real clipboard, as the app does.
#[allow(dead_code)]
#[path = "../src/native.rs"]
mod native;

use std::io::{self, BufRead, Write};

fn main() {
    let mut target = None;
    for line in io::stdin().lock().lines() {
        let command = line.expect("stdin unavailable");
        // A UTF-8 console puts a byte order mark before the first command.
        let result = match command.trim_start_matches('\u{feff}').trim() {
            "capture" => {
                target = None;
                native::focused_target().map(|value| {
                    target = Some(value);
                    None
                })
            }
            "quit" => break,
            case => match fixed_text(case) {
                Some(text) => target
                    .as_ref()
                    .ok_or_else(|| "No verified target".to_string())
                    .and_then(|target| {
                        let checks = std::cell::Cell::new(0);
                        native::insert(
                            target,
                            &text,
                            || {
                                checks.set(checks.get() + 1);
                                checks.get() <= allowed_checks(case)
                            },
                            || {},
                        )
                    }),
                None => Err("Unknown probe command".into()),
            },
        };
        println!(
            "{}",
            match result {
                Ok(note) => serde_json::json!({"ok": true, "note": note}),
                Err(error) => serde_json::json!({"ok": false, "error": error}),
            }
        );
        io::stdout().flush().expect("stdout unavailable");
    }
}

fn fixed_text(case: &str) -> Option<String> {
    Some(match case {
        "insert" | "cancel_before_sending" | "cancel_after_first" => "SONIQ acceptance 123.".into(),
        "unicode" => "नमस्ते café 😀.".into(),
        "multiline" => "SONIQ line one.\nनमस्ते line two.".into(),
        "long" => "SONIQ acceptance 123. ".repeat(30),
        "boundary" => "SONIQ acceptance 123. ".repeat(5) + "End",
        _ => return None,
    })
}

/// insert() asks twice per field check whether the session is still current: one check up front,
/// then one before the paste or before each typed character.
fn allowed_checks(case: &str) -> u32 {
    match case {
        "cancel_before_sending" => 2,
        "cancel_after_first" => 4,
        _ => u32::MAX,
    }
}
