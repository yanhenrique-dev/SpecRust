//! Prova ao vivo do grab de ponteiro do on-click no XWayland local:
//! grab real + ungrab imediato e wait_for_click com timeout (sem clique fisico).
//! Cliques sinteticos via XTest nao sao entregues ao grab no XWayland (testado);
//! a classificacao de botoes e coberta por teste unitario.
use spectacle_capture_xcb::XcbBackend;
use std::time::Duration;

fn main() {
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
    match backend.wait_for_click(Some(Duration::from_millis(80))) {
        Ok(outcome) => println!("wait_for_click(80ms)={outcome:?}"),
        Err(e) => println!("wait_for_click_error={e}"),
    }
}
