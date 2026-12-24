// SPDX-License-Identifier: MIT
// Spike F0 — prova o protocolo Wayland zkde_screencast_unstable_v1 (v5) no KWin local:
// cria um stream de região e imprime o node PipeWire recebido no evento `created`.
use std::time::{Duration, Instant};

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};

mod protocol {
    #![allow(non_upper_case_globals, non_camel_case_types, unused_imports, dead_code, clippy::all)]
    use wayland_client;
    use wayland_client::protocol::*;
    pub mod __interfaces {
        use wayland_client::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("protocol/zkde-screencast-unstable-v1.xml");
    }
    use self::__interfaces::*;
    wayland_scanner::generate_client_code!("protocol/zkde-screencast-unstable-v1.xml");
}

use protocol::zkde_screencast_stream_unstable_v1::ZkdeScreencastStreamUnstableV1;
use protocol::zkde_screencast_unstable_v1::ZkdeScreencastUnstableV1;

#[derive(Default)]
struct State {
    node: Option<u32>,
    serial: Option<u64>,
    failed: Option<String>,
    closed: bool,
    requests: Vec<String>,
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _state: &mut Self,
        _proxy: &wl_registry::WlRegistry,
        _event: wl_registry::Event,
        _data: &GlobalListContents,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZkdeScreencastUnstableV1, ()> for State {
    fn event(
        _state: &mut Self,
        _proxy: &ZkdeScreencastUnstableV1,
        _event: <ZkdeScreencastUnstableV1 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZkdeScreencastStreamUnstableV1, ()> for State {
    fn event(
        state: &mut Self,
        _proxy: &ZkdeScreencastStreamUnstableV1,
        event: <ZkdeScreencastStreamUnstableV1 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        use protocol::zkde_screencast_stream_unstable_v1::Event;
        match event {
            Event::Created { node } => {
                println!("EVENT created node={node}");
                state.node = Some(node);
            }
            Event::Failed { error } => {
                println!("EVENT failed error={error:?}");
                state.failed = Some(error);
            }
            Event::Serial {
                object_serial_hi,
                object_serial_low,
            } => {
                let serial = ((object_serial_hi as u64) << 32) | object_serial_low as u64;
                println!("EVENT serial={serial}");
                state.serial = Some(serial);
            }
            Event::Closed => {
                println!("EVENT closed");
                state.closed = true;
            }
            _ => {}
        }
    }
}

fn main() {
    let conn = Connection::connect_to_env().expect("conectar ao Wayland");
    let (globals, mut queue) = registry_queue_init::<State>(&conn).expect("registry_queue_init");
    let qh = queue.handle();
    let screencast: ZkdeScreencastUnstableV1 = globals
        .bind(&qh, 3..=5, ())
        .expect("zkde_screencast_unstable_v1 (v3..=v5) nao anunciado");
    println!("BOUND zkde_screencast_unstable_v1 version={}", screencast.version());

    // Região 64x64 no canto superior esquerdo, escala 1.0, cursor embedded=2.
    let scale = 1.0f64;
    let stream = screencast.stream_region(0, 0, 64, 64, scale, 2, &qh, ());
    println!("REQUEST stream_region 0,0 64x64 scale=1 pointer=2");

    let deadline = Instant::now() + Duration::from_secs(3);
    let mut state = State::default();
    while Instant::now() < deadline && state.node.is_none() && state.failed.is_none() {
        queue
            .roundtrip(&mut state)
            .expect("roundtrip do protocolo de screencast");
        std::thread::sleep(Duration::from_millis(50));
    }
    let hold_ms: u64 = std::env::var("HOLD_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1500);
    if state.node.is_some() {
        println!("HOLDING ms={hold_ms}");
        let hold_until = Instant::now() + Duration::from_millis(hold_ms);
        while Instant::now() < hold_until {
            let _ = queue.roundtrip(&mut state);
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    stream.close();
    let _ = queue.roundtrip(&mut state);

    if let Some(err) = &state.failed {
        eprintln!("SCREENCAST_FAILED: {err}");
        std::process::exit(2);
    }
    if let Some(node) = state.node {
        println!("SCREENCAST_OK node={node} serial={:?} closed={}", state.serial, state.closed);
    } else {
        eprintln!("SCREENCAST_TIMEOUT sem evento created/failed");
        std::process::exit(3);
    }
}
