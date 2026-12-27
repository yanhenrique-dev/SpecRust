//! CAP-24: prova ao vivo do grab de ponteiro/on-click no backend XCB.
//! Uso: `xcb_click_probe [timeout|click1|click2|click3|wheel]`
//! Nos modos click*, `xdotool` injeta os cliques sob Xvfb (XTEST).
use spectacle_capture_xcb::{ClickOutcome, XcbBackend};
use std::time::Duration;

fn xdotool(args: &[&str]) -> bool {
    std::process::Command::new("xdotool")
        .args(args)
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn spawn_clicks(mode: &'static str) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(250));
        match mode {
            "click1" => {
                xdotool(&["click", "1"]);
            }
            "click2" => {
                xdotool(&["click", "2"]);
            }
            "click3" => {
                xdotool(&["click", "3"]);
            }
            "wheel" => {
                xdotool(&["click", "4"]);
                std::thread::sleep(Duration::from_millis(80));
                xdotool(&["click", "5"]);
                std::thread::sleep(Duration::from_millis(80));
                xdotool(&["click", "1"]);
            }
            _ => {}
        }
    });
}

fn main() {
    let mode = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "timeout".to_string());
    let mode_static: &'static str = match mode.as_str() {
        "click1" => "click1",
        "click2" => "click2",
        "click3" => "click3",
        "wheel" => "wheel",
        _ => "timeout",
    };
    let expected = match mode_static {
        "click1" => ClickOutcome::Capture,
        "click2" | "click3" => ClickOutcome::Cancelled,
        "wheel" => ClickOutcome::Capture,
        _ => ClickOutcome::Timeout,
    };
    let backend = match XcbBackend::connect() {
        Ok(b) => b,
        Err(e) => {
            eprintln!("XCB_UNAVAILABLE: {e}");
            std::process::exit(1);
        }
    };
    match backend.grab_pointer_for_click() {
        Ok(true) => {
            println!("grab_pointer_for_click=SUCCESS");
            match backend.ungrab_pointer() {
                Ok(()) => println!("ungrab_pointer=OK"),
                Err(e) => println!("ungrab_pointer_error={e}"),
            }
        }
        Ok(false) => println!("grab_pointer_for_click=GRAB_FAILED"),
        Err(e) => println!("grab_pointer_for_click_error={e}"),
    }
    if mode_static == "timeout" {
        match backend.wait_for_click(Some(Duration::from_millis(80))) {
            Ok(outcome) => {
                println!("wait_for_click(80ms)={outcome:?}");
                println!(
                    "CLICK_TEST {} mode=timeout outcome={outcome:?} expected={expected:?}",
                    if outcome == expected { "PASS" } else { "FAIL" }
                );
                if outcome != expected {
                    std::process::exit(1);
                }
            }
            Err(e) => {
                println!("wait_for_click_error={e}");
                std::process::exit(1);
            }
        }
        return;
    }
    spawn_clicks(mode_static);
    match backend.wait_for_click(Some(Duration::from_secs(3))) {
        Ok(outcome) => {
            println!("wait_for_click(click mode={mode_static})={outcome:?}");
            let ok = outcome == expected;
            println!(
                "CLICK_TEST {} mode={mode_static} outcome={outcome:?} expected={expected:?}",
                if ok { "PASS" } else { "FAIL" }
            );
            if !ok {
                std::process::exit(1);
            }
        }
        Err(e) => {
            println!("wait_for_click_error={e}");
            std::process::exit(1);
        }
    }
}
