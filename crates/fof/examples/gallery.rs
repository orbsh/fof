//! Fixed-layout example gallery server for FoF.
//!
//! Reads YAML case definitions from `examples/gallery/cases/`, serves the fixed HTML pages,
//! exposes the raw YAML plus `spec.acc` / `data.acc` / `state.acc` downloads (encoded through
//! FoF's acc carrier), and serves the wasm bundle + viewer module from `crates/fof-wasm/pkg/`.
//!
//! Run from the repo root:
//!   cargo run --offline -p fof --features json,acc-carrier --example gallery -- 3010

use fof::{Data, ReaderState, Spec, encode_data, encode_spec, encode_state, validate};
use serde::Deserialize;
use serde_json::{Value, json};
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize)]
struct CaseDef {
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default = "default_mode")]
    mode: String,
    #[serde(default = "empty_object")]
    options: Value,
    #[serde(default)]
    spec: Option<Value>,
    #[serde(default)]
    data: Option<Value>,
    #[serde(default)]
    state: Option<Value>,
}

fn default_mode() -> String {
    "chart".to_string()
}

fn empty_object() -> Value {
    json!({})
}

struct EncodedCase {
    case: CaseDef,
    spec: Option<Vec<u8>>,
    data: Option<Vec<u8>>,
    state: Option<Vec<u8>>,
}

struct Gallery {
    root: PathBuf,
}

impl Gallery {
    fn gallery_dir(&self) -> PathBuf {
        self.root.join("examples").join("gallery")
    }

    fn cases_dir(&self) -> PathBuf {
        self.gallery_dir().join("cases")
    }

    fn pkg_dir(&self) -> PathBuf {
        self.root.join("crates").join("fof-wasm").join("pkg")
    }

    fn case_names(&self) -> Result<Vec<String>, String> {
        let dir = self.cases_dir();
        let entries =
            fs::read_dir(&dir).map_err(|error| format!("read {}: {error}", dir.display()))?;
        let mut names = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|error| format!("read case entry: {error}"))?;
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("yaml") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
                continue;
            };
            names.push(stem.to_string());
        }
        names.sort();
        Ok(names)
    }

    fn load_case(&self, name: &str) -> Result<CaseDef, String> {
        if !valid_name(name) {
            return Err(format!("invalid case name {name:?}"));
        }
        let path = self.cases_dir().join(format!("{name}.yaml"));
        let text = fs::read_to_string(&path)
            .map_err(|error| format!("read {}: {error}", path.display()))?;
        let yaml: serde_yaml::Value =
            serde_yaml::from_str(&text).map_err(|error| format!("parse {name}: {error}"))?;
        let value: Value =
            serde_json::to_value(yaml).map_err(|error| format!("case {name}: {error}"))?;
        serde_json::from_value(value).map_err(|error| format!("case {name}: {error}"))
    }

    fn encode_case(&self, name: &str) -> Result<EncodedCase, String> {
        let case = self.load_case(name)?;
        let mut spec_value = case.spec.clone();
        let data_value = match &case.data {
            Some(data) => Some(data.clone()),
            None => spec_value
                .as_ref()
                .and_then(|spec| spec.get("data"))
                .cloned(),
        };
        if let Some(spec) = spec_value.as_mut()
            && let Some(object) = spec.as_object_mut()
            && !object.contains_key("data")
        {
            object.insert(
                "data".to_string(),
                data_value.clone().unwrap_or_else(|| json!({"ids": [], "columns": {}})),
            );
        }
        let spec_bytes = match spec_value {
            Some(value) => {
                let spec: Spec = serde_json::from_value(value)
                    .map_err(|error| format!("case {name} spec: {error}"))?;
                if let Err(errors) = validate(&spec) {
                    return Err(format!("case {name} spec invalid: {errors:?}"));
                }
                Some(encode_spec(&spec).map_err(|error| format!("case {name} spec acc: {error}"))?)
            }
            None => None,
        };
        let data_bytes = match data_value {
            Some(value) => {
                let data: Data = serde_json::from_value(value)
                    .map_err(|error| format!("case {name} data: {error}"))?;
                Some(encode_data(&data).map_err(|error| format!("case {name} data acc: {error}"))?)
            }
            None => None,
        };
        let state_bytes = match case.state.clone() {
            Some(value) => {
                let state: ReaderState = serde_json::from_value(value)
                    .map_err(|error| format!("case {name} state: {error}"))?;
                Some(
                    encode_state(&state)
                        .map_err(|error| format!("case {name} state acc: {error}"))?,
                )
            }
            None => None,
        };
        Ok(EncodedCase {
            case,
            spec: spec_bytes,
            data: data_bytes,
            state: state_bytes,
        })
    }

    fn case_meta(&self, name: &str, encoded: &EncodedCase) -> Value {
        json!({
            "name": name,
            "title": encoded.case.title,
            "description": encoded.case.description,
            "mode": encoded.case.mode,
            "options": encoded.case.options,
            "yaml_url": format!("/cases/{name}.yaml"),
            "spec_acc": encoded.spec.as_ref().map(|_| format!("/cases/{name}/spec.acc")),
            "data_acc": encoded.data.as_ref().map(|_| format!("/cases/{name}/data.acc")),
            "state_acc": encoded.state.as_ref().map(|_| format!("/cases/{name}/state.acc")),
        })
    }

    fn render_index(&self) -> Result<String, String> {
        let template = fs::read_to_string(self.gallery_dir().join("index.html"))
            .map_err(|error| format!("read index template: {error}"))?;
        let mut cards = String::new();
        for name in self.case_names()? {
            match self.load_case(&name) {
                Ok(case) => {
                    cards.push_str(&format!(
                        "<a class=\"card\" href=\"/example/{name}.html\">\n<h2>{}</h2>\n<p>{}</p>\n<span class=\"mode\">{}</span>\n</a>\n",
                        html_escape(&case.title),
                        html_escape(&case.description),
                        html_escape(&case.mode),
                    ));
                }
                Err(error) => {
                    cards.push_str(&format!(
                        "<div class=\"card\"><h2>{}</h2><p>{}</p></div>\n",
                        html_escape(&name),
                        html_escape(&error),
                    ));
                }
            }
        }
        Ok(template.replace("<!--CASES-->", &cards))
    }

    fn render_example(&self, name: &str) -> Result<String, String> {
        let encoded = self.encode_case(name)?;
        let meta = self.case_meta(name, &encoded);
        let script_json = serde_json::to_string(&meta)
            .map_err(|error| format!("case {name} meta: {error}"))?
            .replace("</", "<\\/");
        let template = fs::read_to_string(self.gallery_dir().join("example.html"))
            .map_err(|error| format!("read example template: {error}"))?;
        Ok(template.replace("/*__CASE__*/null", &script_json))
    }

    fn raw_case_yaml(&self, name: &str) -> Result<Vec<u8>, String> {
        if !valid_name(name) {
            return Err(format!("invalid case name {name:?}"));
        }
        fs::read(self.cases_dir().join(format!("{name}.yaml")))
            .map_err(|error| format!("read case {name}: {error}"))
    }

    fn case_acc(&self, name: &str, which: &str) -> Result<Vec<u8>, String> {
        let encoded = self.encode_case(name)?;
        match which {
            "spec.acc" => encoded
                .spec
                .ok_or_else(|| format!("case {name} has no spec")),
            "data.acc" => encoded
                .data
                .ok_or_else(|| format!("case {name} has no data")),
            "state.acc" => encoded
                .state
                .ok_or_else(|| format!("case {name} has no state")),
            other => Err(format!("unknown acc file {other}")),
        }
    }

    fn asset(&self, file: &str) -> Option<(Vec<u8>, &'static str)> {
        if file.is_empty() || file.contains("..") || file.contains('/') || file.contains('\\') {
            return None;
        }
        let pkg = self.pkg_dir().join(file);
        let path = if pkg.is_file() {
            pkg
        } else {
            let gallery_file = self.gallery_dir().join(file);
            if gallery_file.is_file() {
                gallery_file
            } else {
                return None;
            }
        };
        let bytes = fs::read(&path).ok()?;
        Some((bytes, mime_for(file)))
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
}

fn mime_for(file: &str) -> &'static str {
    match Path::new(file).extension().and_then(|ext| ext.to_str()) {
        Some("js") => "text/javascript; charset=utf-8",
        Some("wasm") => "application/wasm",
        Some("css") => "text/css; charset=utf-8",
        Some("html") => "text/html; charset=utf-8",
        Some("yaml") | Some("yml") => "application/yaml; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn html_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

struct Response {
    status: u16,
    content_type: &'static str,
    body: Vec<u8>,
}

impl Response {
    fn html(body: String) -> Self {
        Self {
            status: 200,
            content_type: "text/html; charset=utf-8",
            body: body.into_bytes(),
        }
    }

    fn bytes(content_type: &'static str, body: Vec<u8>) -> Self {
        Self {
            status: 200,
            content_type,
            body,
        }
    }

    fn not_found(message: String) -> Self {
        Self {
            status: 404,
            content_type: "text/plain; charset=utf-8",
            body: message.into_bytes(),
        }
    }

    fn error(message: String) -> Self {
        Self {
            status: 500,
            content_type: "text/plain; charset=utf-8",
            body: message.into_bytes(),
        }
    }
}

fn route(gallery: &Gallery, path: &str) -> Response {
    if path == "/" || path == "/index.html" {
        return match gallery.render_index() {
            Ok(html) => Response::html(html),
            Err(error) => Response::error(error),
        };
    }
    if path == "/health" {
        return Response::bytes("text/plain; charset=utf-8", b"ok".to_vec());
    }
    if let Some(rest) = path.strip_prefix("/example/")
        && let Some(name) = rest.strip_suffix(".html")
    {
        return match gallery.render_example(name) {
            Ok(html) => Response::html(html),
            Err(error) => Response::not_found(error),
        };
    }
    if let Some(rest) = path.strip_prefix("/cases/") {
        if let Some(name) = rest.strip_suffix(".yaml") {
            return match gallery.raw_case_yaml(name) {
                Ok(bytes) => Response::bytes("application/yaml; charset=utf-8", bytes),
                Err(error) => Response::not_found(error),
            };
        }
        let mut parts = rest.splitn(2, '/');
        if let (Some(name), Some(file)) = (parts.next(), parts.next()) {
            return match gallery.case_acc(name, file) {
                Ok(bytes) => Response::bytes("application/octet-stream", bytes),
                Err(error) => Response::not_found(error),
            };
        }
    }
    if let Some(file) = path.strip_prefix("/assets/") {
        return match gallery.asset(file) {
            Some((bytes, content_type)) => Response::bytes(content_type, bytes),
            None => Response::not_found(format!("missing asset {file}")),
        };
    }
    Response::not_found(format!("not found: {path}"))
}

fn handle_connection(gallery: &Gallery, mut stream: TcpStream) -> Result<(), String> {
    let mut buffer = [0u8; 8192];
    let read = stream
        .read(&mut buffer)
        .map_err(|error| format!("read request: {error}"))?;
    let request = String::from_utf8_lossy(&buffer[..read]);
    let Some(line) = request.lines().next() else {
        return Ok(());
    };
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("/");
    let path = target.split('?').next().unwrap_or("/");
    let response = if method == "GET" || method == "HEAD" {
        route(gallery, path)
    } else {
        Response {
            status: 405,
            content_type: "text/plain; charset=utf-8",
            body: b"method not allowed".to_vec(),
        }
    };
    let reason = match response.status {
        200 => "OK",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Internal Server Error",
    };
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        response.status,
        reason,
        response.content_type,
        response.body.len()
    );
    stream
        .write_all(head.as_bytes())
        .map_err(|error| format!("write headers: {error}"))?;
    if method != "HEAD" {
        stream
            .write_all(&response.body)
            .map_err(|error| format!("write body: {error}"))?;
    }
    let _ = stream.flush();
    Ok(())
}

fn run() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| "cannot resolve repo root".to_string())?
        .to_path_buf();
    let port = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "3010".to_string());
    let addr = format!("127.0.0.1:{port}");
    let listener = TcpListener::bind(&addr).map_err(|error| format!("bind {addr}: {error}"))?;
    println!("FoF gallery: http://{addr}/");
    let gallery = Gallery { root };
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                if let Err(error) = handle_connection(&gallery, stream) {
                    eprintln!("request error: {error}");
                }
            }
            Err(error) => eprintln!("accept error: {error}"),
        }
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("gallery: {error}");
        std::process::exit(1);
    }
}
