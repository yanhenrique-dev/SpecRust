//! CAP-17..25: fixture X11 controlada sob Xvfb para o probe E2E do backend XCB.
//! Cria fundo da raiz, janela ativa "Janela A" com frame EWMH, popup
//! "Popup B" (transient de A) e um segundo transient "Popup C" (filho de A
//! fora da cadeia do ponteiro), cursor X11 vermelho sobre B e _NET_ACTIVE_WINDOW=A.
use std::thread;
use std::time::Duration;

use x11rb::NONE;
use x11rb::connection::Connection;
use x11rb::protocol::xfixes::ConnectionExt as _;
use x11rb::protocol::xproto::{
    AtomEnum, ChangeWindowAttributesAux, ConnectionExt, CreateWindowAux, EventMask, PropMode,
    WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

fn intern(conn: &RustConnection, name: &str) -> u32 {
    conn.intern_atom(false, name.as_bytes())
        .unwrap()
        .reply()
        .unwrap()
        .atom
}

#[allow(clippy::too_many_arguments)]
fn create_window(
    conn: &RustConnection,
    root: u32,
    visual: u32,
    x: i16,
    y: i16,
    w: u16,
    h: u16,
    rgb: (u8, u8, u8),
    cursor: Option<u32>,
) -> u32 {
    let win = conn.generate_id().unwrap();
    let pixel = ((rgb.0 as u32) << 16) | ((rgb.1 as u32) << 8) | rgb.2 as u32;
    let mut aux = CreateWindowAux::new()
        .background_pixel(pixel)
        .event_mask(EventMask::EXPOSURE | EventMask::STRUCTURE_NOTIFY);
    if let Some(cursor) = cursor {
        aux = aux.cursor(cursor);
    }
    conn.create_window(
        0,
        win,
        root,
        x,
        y,
        w,
        h,
        0,
        WindowClass::INPUT_OUTPUT,
        visual,
        &aux,
    )
    .unwrap();
    win
}

fn set_title(conn: &RustConnection, win: u32, title: &str) {
    let net_wm_name = intern(conn, "_NET_WM_NAME");
    let utf8_string = intern(conn, "UTF8_STRING");
    conn.change_property8(
        PropMode::REPLACE,
        win,
        net_wm_name,
        utf8_string,
        title.as_bytes(),
    )
    .unwrap();
    conn.change_property8(
        PropMode::REPLACE,
        win,
        AtomEnum::WM_NAME,
        AtomEnum::STRING,
        title.as_bytes(),
    )
    .unwrap();
}

fn set_wm_state(conn: &RustConnection, win: u32) {
    let wm_state = intern(conn, "WM_STATE");
    conn.change_property32(PropMode::REPLACE, win, wm_state, wm_state, &[1, 0])
        .unwrap();
}

fn set_frame_extents(conn: &RustConnection, win: u32, extents: [u32; 4]) {
    let atom = intern(conn, "_NET_FRAME_EXTENTS");
    conn.change_property32(PropMode::REPLACE, win, atom, AtomEnum::CARDINAL, &extents)
        .unwrap();
}

fn set_transient_for(conn: &RustConnection, win: u32, parent: u32) {
    let atom = intern(conn, "WM_TRANSIENT_FOR");
    conn.change_property32(PropMode::REPLACE, win, atom, AtomEnum::WINDOW, &[parent])
        .unwrap();
}

fn main() {
    let (conn, screen_num) = x11rb::connect(None).expect("DISPLAY/Xvfb");
    let screen = &conn.setup().roots[screen_num];
    let root = screen.root;
    let visual = screen.root_visual;
    let width = screen.width_in_pixels;
    let height = screen.height_in_pixels;

    // Fundo da raiz [9,90,200].
    let root_pixel: u32 = (9 << 16) | (90 << 8) | 200;
    conn.change_window_attributes(
        root,
        &ChangeWindowAttributesAux::new().background_pixel(root_pixel),
    )
    .unwrap()
    .check()
    .unwrap();
    conn.clear_area(false, root, 0, 0, width, height)
        .unwrap()
        .check()
        .unwrap();

    // Cursor X11 vermelho (glifo 34 do fonte cursor) para CAP-22.
    let font = conn.generate_id().unwrap();
    conn.open_font(font, b"cursor").unwrap().check().unwrap();
    let cursor = conn.generate_id().unwrap();
    conn.create_glyph_cursor(
        cursor, font, font, 34, 34, 0xffff, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000,
    )
    .unwrap()
    .check()
    .unwrap();
    let _ = conn.close_font(font);

    // Frame de A em (40,40) 220x175, cor [33,44,55].
    let frame = create_window(&conn, root, visual, 40, 40, 220, 175, (33, 44, 55), None);
    conn.map_window(frame).unwrap();
    // A em (50,60) 200x150, cor [200,40,20].
    let window_a = create_window(&conn, root, visual, 50, 60, 200, 150, (200, 40, 20), None);
    set_title(&conn, window_a, "Janela A");
    set_wm_state(&conn, window_a);
    set_frame_extents(&conn, window_a, [10, 10, 20, 5]);
    conn.map_window(window_a).unwrap();
    // B (popup transient de A) em (180,120) 100x80, cor [20,200,40], cursor vermelho.
    let window_b = create_window(
        &conn,
        root,
        visual,
        180,
        120,
        100,
        80,
        (20, 200, 40),
        Some(cursor),
    );
    set_title(&conn, window_b, "Popup B");
    set_wm_state(&conn, window_b);
    set_frame_extents(&conn, window_b, [5, 5, 10, 5]);
    set_transient_for(&conn, window_b, window_a);
    conn.map_window(window_b).unwrap();
    // C (outro transient de A, fora da cadeia do ponteiro) em (220,40) 60x60, [88,99,111].
    let window_c = create_window(&conn, root, visual, 220, 40, 60, 60, (88, 99, 111), None);
    set_title(&conn, window_c, "Popup C");
    set_wm_state(&conn, window_c);
    set_frame_extents(&conn, window_c, [2, 2, 2, 2]);
    set_transient_for(&conn, window_c, window_a);
    conn.map_window(window_c).unwrap();

    // _NET_ACTIVE_WINDOW = A.
    let net_active = intern(&conn, "_NET_ACTIVE_WINDOW");
    conn.change_property32(
        PropMode::REPLACE,
        root,
        net_active,
        AtomEnum::WINDOW,
        &[window_a],
    )
    .unwrap();
    // Ponteiro sobre B (centro 230,160).
    conn.warp_pointer(NONE, root, 0, 0, 0, 0, 230, 160).unwrap();
    conn.flush().unwrap();

    let xfixes_ext = conn
        .query_extension(b"XFIXES")
        .ok()
        .and_then(|c| c.reply().ok());
    println!("FIXTURE_XFIXES present={:?}", xfixes_ext.map(|r| r.present));
    let xfixes_ver = conn
        .xfixes_query_version(5, 0)
        .ok()
        .and_then(|c| c.reply().ok());
    println!(
        "FIXTURE_XFIXES_VER major={:?}",
        xfixes_ver.map(|r| r.major_version)
    );
    if let Some(reply) = conn
        .xfixes_get_cursor_image()
        .ok()
        .and_then(|c| c.reply().ok())
    {
        let opaque = reply
            .cursor_image
            .iter()
            .filter(|p| (**p >> 24) != 0)
            .count();
        let red = reply
            .cursor_image
            .iter()
            .filter(|p| ((**p >> 16) & 0xff) > 150 && ((**p >> 24) & 0xff) > 0)
            .count();
        println!(
            "FIXTURE_CURSOR w={} h={} xhot={} yhot={} opaque={} red={} px0={:08x}",
            reply.width,
            reply.height,
            reply.xhot,
            reply.yhot,
            opaque,
            red,
            reply.cursor_image.first().copied().unwrap_or(0)
        );
    } else {
        println!("FIXTURE_CURSOR unavailable");
    }
    println!(
        "FIXTURE_READY root={root} frame={frame} a={window_a} b={window_b} c={window_c} screen={}x{} cursor={cursor}",
        width, height
    );
    loop {
        thread::sleep(Duration::from_secs(1));
    }
}
