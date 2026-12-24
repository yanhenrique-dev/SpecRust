// SPDX-License-Identifier: MIT
// Spike F0 — captura via org.kde.KWin.ScreenShot2 usando zbus + pipe.
// Prova o transporte D-Bus + fd + metadados no KWin 6.8.4 local (ScreenShot2).
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::os::fd::{FromRawFd, OwnedFd};
use std::time::Instant;

use zbus::blocking::Connection;
use zbus::zvariant::{OwnedFd as ZOwnedFd, Value};

const DEST: &str = "org.kde.KWin";
const PATH: &str = "/org/kde/KWin/ScreenShot2";
const IFACE: &str = "org.kde.KWin.ScreenShot2";

fn make_pipe() -> (File, OwnedFd) {
    let mut fds = [0i32; 2];
    let rc = unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) };
    assert_eq!(rc, 0, "pipe2 failed");
    let read = unsafe { File::from_raw_fd(fds[0]) };
    let write = unsafe { OwnedFd::from_raw_fd(fds[1]) };
    (read, write)
}

fn value_to_json(v: &Value) -> String {
    match v {
        Value::U32(n) => n.to_string(),
        Value::I32(n) => n.to_string(),
        Value::U64(n) => n.to_string(),
        Value::I64(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::F64(f) => f.to_string(),
        Value::Str(s) => format!("{:?}", s.as_str()),
        other => format!("{:?}", other),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(String::as_str).unwrap_or("area");
    let out = args.get(2).cloned().unwrap_or_else(|| "capture.meta.json".into());

    let conn = Connection::session().expect("session bus");
    let mut options: HashMap<&str, Value> = HashMap::new();
    options.insert("include-cursor", Value::from(false));
    options.insert("include-decoration", Value::from(false));
    options.insert("include-shadow", Value::from(false));

    let (mut read_end, write_end) = make_pipe();
    let fd = ZOwnedFd::from(write_end);
    let start = Instant::now();
    let reply = match mode {
        "area" => conn
            .call_method(
                Some(DEST),
                PATH,
                Some(IFACE),
                "CaptureArea",
                &(0i32, 0i32, 64u32, 64u32, &options, fd),
            )
            .expect("CaptureArea"),
        "workspace" => conn
            .call_method(Some(DEST), PATH, Some(IFACE), "CaptureWorkspace", &(&options, fd))
            .expect("CaptureWorkspace"),
        "screen" => conn
            .call_method(Some(DEST), PATH, Some(IFACE), "CaptureActiveScreen", &(&options, fd))
            .expect("CaptureActiveScreen"),
        other => panic!("modo desconhecido: {other}"),
    };
    let call_ms = start.elapsed().as_millis();
    let body = reply.body();
    let (meta,): (HashMap<String, Value>,) = body.deserialize().expect("deserialize a{sv}");

    // O write end local já foi consumido com a mensagem; lê até EOF.
    let mut data = Vec::new();
    read_end.read_to_end(&mut data).expect("read pipe");
    let total_ms = start.elapsed().as_millis();
    let mut entries: Vec<(String, String)> = meta
        .iter()
        .map(|(k, v)| (k.clone(), value_to_json(v)))
        .collect();
    entries.sort();
    let mut json = String::from("{\n");
    json.push_str(&format!("  \"mode\": \"{}\",\n", mode));
    json.push_str(&format!("  \"call_ms\": {},\n", call_ms));
    json.push_str(&format!("  \"total_ms\": {},\n", total_ms));
    json.push_str(&format!("  \"bytes\": {},\n", data.len()));
    json.push_str("  \"meta\": {\n");
    for (i, (k, v)) in entries.iter().enumerate() {
        let comma = if i + 1 == entries.len() { "" } else { "," };
        json.push_str(&format!("    \"{}\": {}{}\n", k, v, comma));
    }
    json.push_str("  }\n}\n");
    std::fs::write(&out, &json).expect("write meta json");
    println!("{}", json);
}
