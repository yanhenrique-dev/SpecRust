//! Real Wayland client for `zkde_screencast_unstable_v1` (binds v3–v5 to
//! receive the deprecated `created(node)` event, matching Spectacle 6.8.80).
//! The protocol XML bundled in `protocol/` is v6, generated into safe
//! wayland-client wrappers (same generation approach as `spikes/screencast-probe`).

use std::collections::HashMap;

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_output, wl_registry};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};

use crate::controller::{ScreencastBackend, StreamEvent, StreamId, StreamRequest};
use crate::error::RecordError;

mod protocol {
    #![allow(
        non_upper_case_globals,
        non_camel_case_types,
        unused_imports,
        dead_code,
        clippy::all
    )]
    use wayland_client;
    use wayland_client::protocol::*;
    pub mod __interfaces {
        use wayland_client::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("protocol/zkde-screencast-unstable-v1.xml");
    }
    use self::__interfaces::*;
    wayland_scanner::generate_client_code!("protocol/zkde-screencast-unstable-v1.xml");
}

use protocol::zkde_screencast_stream_unstable_v1::{
    Event as StreamEventWl, ZkdeScreencastStreamUnstableV1,
};
use protocol::zkde_screencast_unstable_v1::ZkdeScreencastUnstableV1;

#[derive(Default)]
struct WaylandState {
    screencast: Option<ZkdeScreencastUnstableV1>,
    version: u32,
    outputs: Vec<wl_output::WlOutput>,
    streams: HashMap<StreamId, ZkdeScreencastStreamUnstableV1>,
    serials: HashMap<StreamId, u64>,
    events: Vec<StreamEvent>,
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for WaylandState {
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

impl Dispatch<ZkdeScreencastUnstableV1, ()> for WaylandState {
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

impl Dispatch<wl_output::WlOutput, ()> for WaylandState {
    fn event(
        _state: &mut Self,
        _proxy: &wl_output::WlOutput,
        _event: wl_output::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZkdeScreencastStreamUnstableV1, StreamId> for WaylandState {
    fn event(
        state: &mut Self,
        _proxy: &ZkdeScreencastStreamUnstableV1,
        event: StreamEventWl,
        data: &StreamId,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        let stream = *data;
        match event {
            StreamEventWl::Created { node } => {
                let object_serial = state.serials.get(&stream).copied();
                state.events.push(StreamEvent::Created {
                    stream,
                    node_id: node,
                    object_serial,
                });
            }
            StreamEventWl::Failed { error } => {
                state.events.push(StreamEvent::Failed { stream, error });
            }
            StreamEventWl::Serial {
                object_serial_hi,
                object_serial_low,
            } => {
                let serial = ((object_serial_hi as u64) << 32) | object_serial_low as u64;
                state.serials.insert(stream, serial);
            }
            StreamEventWl::Closed => {
                state.events.push(StreamEvent::Closed { stream });
            }
        }
    }
}

/// Live `zkde_screencast_unstable_v1` client.
pub struct WaylandScreencast {
    conn: Connection,
    queue: EventQueue<WaylandState>,
    state: WaylandState,
    next_stream: StreamId,
}

impl WaylandScreencast {
    /// Connect to the current Wayland display and bind the screencast global
    /// (v3..=v5). Returns `KWin Screencasting is not available.` if there is
    /// no Wayland connection or no KWin screencast global.
    pub fn connect() -> Result<Self, RecordError> {
        let conn = Connection::connect_to_env().map_err(|error| {
            RecordError::BackendUnavailable(format!(
                "KWin Screencasting is not available. ({error})"
            ))
        })?;
        let (globals, queue) = registry_queue_init::<WaylandState>(&conn).map_err(|error| {
            RecordError::BackendUnavailable(format!(
                "KWin Screencasting is not available. ({error})"
            ))
        })?;
        let qh = queue.handle();
        let screencast: ZkdeScreencastUnstableV1 = globals
            .bind(&qh, 3..=5, ())
            .map_err(|_| RecordError::backend_unavailable())?;
        let version = screencast.version();
        let registry = globals.registry();
        let outputs = globals.contents().with_list(|globals| {
            globals
                .iter()
                .filter(|global| global.interface == "wl_output")
                .map(|global| {
                    registry.bind::<wl_output::WlOutput, _, _>(
                        global.name,
                        global.version.min(4),
                        &qh,
                        (),
                    )
                })
                .collect()
        });
        Ok(Self {
            conn,
            queue,
            state: WaylandState {
                screencast: Some(screencast),
                version,
                outputs,
                ..WaylandState::default()
            },
            next_stream: 1,
        })
    }

    pub fn protocol_version(&self) -> u32 {
        self.state.version
    }

    pub fn output_count(&self) -> usize {
        self.state.outputs.len()
    }
}

impl ScreencastBackend for WaylandScreencast {
    fn is_available(&self) -> bool {
        self.state.screencast.is_some()
    }

    fn supports_region_autoscale(&self) -> bool {
        self.state.version >= 5
    }

    fn request_stream(&mut self, request: StreamRequest) -> Result<StreamId, RecordError> {
        let screencast = self
            .state
            .screencast
            .clone()
            .ok_or_else(RecordError::backend_unavailable)?;
        let qh = self.queue.handle();
        let stream_id = self.next_stream;
        let stream = match request {
            StreamRequest::Output {
                output_index,
                cursor,
            } => {
                let output = self.state.outputs.get(output_index).ok_or_else(|| {
                    RecordError::StreamFailed(format!(
                        "Output index {output_index} is not available"
                    ))
                })?;
                screencast.stream_output(output, cursor.wire_value(), &qh, stream_id)
            }
            StreamRequest::Window { uuid, cursor } => {
                screencast.stream_window(uuid, cursor.wire_value(), &qh, stream_id)
            }
            StreamRequest::Region {
                x,
                y,
                width,
                height,
                scale,
                cursor,
            } => screencast.stream_region(
                x,
                y,
                width,
                height,
                scale,
                cursor.wire_value(),
                &qh,
                stream_id,
            ),
        };
        self.next_stream = self.next_stream.saturating_add(1);
        self.state.streams.insert(stream_id, stream);
        self.conn
            .flush()
            .map_err(|error| RecordError::StreamFailed(error.to_string()))?;
        Ok(stream_id)
    }

    fn close_stream(&mut self, stream: StreamId) {
        if let Some(proxy) = self.state.streams.remove(&stream) {
            proxy.close();
            let _ = self.conn.flush();
        }
    }

    fn poll_events(&mut self) -> Result<Vec<StreamEvent>, RecordError> {
        self.queue
            .roundtrip(&mut self.state)
            .map_err(|error| RecordError::StreamFailed(error.to_string()))?;
        Ok(std::mem::take(&mut self.state.events))
    }
}
