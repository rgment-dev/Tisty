use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use tisty_core::config::{CloudAt, Sync};

use crate::reaching::{KEPT_AS, WEBDAV, secrets_for};
use crate::{OneAtATime, Session, held};

pub(crate) type Asked = std::sync::mpsc::Receiver<(bool, bool)>;

pub(crate) fn a_session(home: &std::path::Path) -> Arc<Mutex<Session>> {
    let paths = tisty_core::Paths::new(home.join("data"), home.join("config"));
    Arc::new(Mutex::new(Session::at(paths).unwrap()))
}

pub(crate) fn restored(session: &Mutex<Session>) {
    held(session)
        .keep(|config| config.restored_at = Some(jiff::Timestamp::now()))
        .unwrap();
}

pub(crate) fn holding_our_store(session: &Mutex<Session>, folder: &std::path::Path) {
    let store = folder.join(tisty_carrier::STORE);
    std::fs::create_dir_all(&store).unwrap();
    let ours = tisty_core::store::identity(held(session).paths.store()).unwrap();
    std::fs::write(store.join(tisty_core::store::MARKER), ours).unwrap();
}

// The server of a cloud already carried here; each request says whether the session and the round's turn are free.
pub(crate) fn carried_cloud(
    session: &Arc<Mutex<Session>>,
    alone: &Arc<OneAtATime>,
) -> (CloudAt, Asked) {
    let (heard, asked) = std::sync::mpsc::channel();
    let (theirs, alone) = (Arc::downgrade(session), alone.clone());
    let at = cloud_that(session, move || {
        // Held weakly: the server thread outlives the test, and a session it kept would keep the
        // store's files open past the folder that holds them.
        let free = theirs
            .upgrade()
            .is_some_and(|session| session.try_lock().is_ok());
        let turn = alone.claim().is_some();
        let _ = heard.send((free, turn));
    });
    (at, asked)
}

fn bound() -> (std::net::TcpListener, CloudAt) {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let base = format!(
        "http://127.0.0.1:{}{ROOT}",
        listener.local_addr().unwrap().port()
    );
    let dav = tisty_webdav::DavAt::under(&base, "mario").unwrap();
    let at = CloudAt {
        provider: WEBDAV.into(),
        account: dav.account(),
        email: dav.shown(),
    };
    secrets_for(&at)
        .unwrap()
        .write(KEPT_AS, "r0ck4me!")
        .unwrap();
    (listener, at)
}

pub(crate) fn cloud_that(
    session: &Arc<Mutex<Session>>,
    before_answering: impl Fn() + Send + 'static,
) -> CloudAt {
    let (listener, at) = bound();
    {
        let mut session = held(session);
        session
            .keep(|config| config.sync = Some(Sync::cloud(at.clone())))
            .unwrap();
        let home = session.reach.home_of(&at);
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join("carried-here"), "1").unwrap();
    }
    std::thread::spawn(move || {
        use std::io::Write;
        for stream in listener.incoming() {
            before_answering();
            let _ = stream.unwrap().write_all(
                b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
        }
    });
    at
}

// A WebDAV server that keeps what it is given, so a move can be judged by what stands on it.
pub(crate) struct Dav {
    pub(crate) at: CloudAt,
    files: Files,
    folders: Folders,
    down: Arc<std::sync::atomic::AtomicBool>,
}

type Files = Arc<Mutex<BTreeMap<String, (Vec<u8>, u64)>>>;
type Folders = Arc<Mutex<BTreeSet<String>>>;

const ROOT: &str = "/dav/mario";

impl Dav {
    pub(crate) fn serving() -> Self {
        let (listener, at) = bound();
        let files = Files::default();
        let down = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let folders: Folders = Arc::new(Mutex::new(BTreeSet::from([
            "/dav".to_string(),
            ROOT.to_string(),
        ])));
        let (theirs, under, shut) = (files.clone(), folders.clone(), down.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let (files, folders, shut) = (theirs.clone(), under.clone(), shut.clone());
                std::thread::spawn(move || {
                    answer(stream.unwrap(), &files, &folders, &shut);
                });
            }
        });
        Self {
            at,
            files,
            folders,
            down,
        }
    }

    pub(crate) fn down(&self, is: bool) {
        self.down.store(is, std::sync::atomic::Ordering::SeqCst);
    }

    pub(crate) fn put(&self, name: &str, body: &[u8]) {
        let path = format!("{}{name}", inside());
        let mut above = path.as_str();
        while let Some((folder, _)) = above.rsplit_once('/').filter(|one| one.0 != ROOT) {
            self.folders.lock().unwrap().insert(folder.to_string());
            above = folder;
        }
        let mut files = self.files.lock().unwrap();
        let version = files.get(&path).map_or(0, |one| one.1 + 1);
        files.insert(path, (body.to_vec(), version));
    }

    pub(crate) fn emptied_whole(&self) {
        self.files.lock().unwrap().clear();
    }

    pub(crate) fn gone(&self, name: &str) {
        let path = format!("{}{name}", inside());
        self.files.lock().unwrap().remove(&path);
    }

    pub(crate) fn stored(&self) -> BTreeMap<String, Vec<u8>> {
        self.files
            .lock()
            .unwrap()
            .iter()
            .filter_map(|(path, (body, _))| {
                Some((path.strip_prefix(&inside())?.to_string(), body.clone()))
            })
            .collect()
    }
}

fn inside() -> String {
    format!("{ROOT}/Tisty/")
}

fn decoded(path: &str) -> String {
    let path = percent_encoding::percent_decode_str(path)
        .decode_utf8_lossy()
        .into_owned();
    path.trim_end_matches('/').to_string()
}

fn answer(
    mut stream: std::net::TcpStream,
    files: &Files,
    folders: &Mutex<BTreeSet<String>>,
    down: &std::sync::atomic::AtomicBool,
) {
    use std::io::{BufRead, Read, Write};
    static WRITES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

    let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
    let mut line = String::new();
    if reader.read_line(&mut line).unwrap_or(0) == 0 {
        return;
    }
    let mut first = line.split_whitespace().map(str::to_string);
    let (method, path) = (first.next().unwrap(), decoded(&first.next().unwrap()));
    let mut headers = BTreeMap::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let Some((name, value)) = line.split_once(':') else {
            break;
        };
        headers.insert(name.to_ascii_lowercase(), value.trim().to_string());
    }
    let long = headers
        .get("content-length")
        .map_or(0, |said| said.parse().unwrap());
    let mut body = vec![0u8; long];
    reader.read_exact(&mut body).unwrap();

    let mut reply = |status: &str, extra: &str, sent: &[u8]| {
        let head = format!(
            "HTTP/1.1 {status}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n",
            sent.len()
        );
        let _ = stream.write_all(head.as_bytes());
        let _ = stream.write_all(sent);
    };
    if down.load(std::sync::atomic::Ordering::SeqCst) {
        return reply("503 Service Unavailable", "", b"");
    }
    let mut files = files.lock().unwrap();
    let mut folders = folders.lock().unwrap();
    let tag = |version: u64| format!("\"v{version}\"");
    let held = files.get(&path).cloned();
    let guarded = || {
        let absent = headers.contains_key("if-none-match") && held.is_some();
        let other = headers
            .get("if-match")
            .is_some_and(|asked| held.as_ref().is_none_or(|one| tag(one.1) != *asked));
        absent || other
    };
    let parent = |path: &str| path.rsplit_once('/').map(|one| one.0.to_string());
    match method.as_str() {
        "PROPFIND" => {
            let folder = folders.contains(&path);
            if held.is_none() && !folder {
                return reply("404 Not Found", "", b"");
            }
            let one = |at: &str, file: Option<&(Vec<u8>, u64)>| {
                let at = at.replace('&', "&amp;").replace('<', "&lt;");
                let (href, props) = match file {
                    Some((body, version)) => (
                        at,
                        format!(
                            "<d:resourcetype/><d:getcontentlength>{}</d:getcontentlength><d:getetag>{}</d:getetag>",
                            body.len(),
                            tag(*version)
                        ),
                    ),
                    None => (
                        format!("{at}/"),
                        "<d:resourcetype><d:collection/></d:resourcetype>".to_string(),
                    ),
                };
                format!(
                    "<d:response><d:href>{href}</d:href><d:propstat><d:prop>{props}</d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>"
                )
            };
            let mut all = one(&path, held.as_ref());
            if held.is_none() && headers.get("depth").is_some_and(|depth| depth == "1") {
                let child = |at: &String| parent(at).as_deref() == Some(path.as_str());
                all.extend(
                    folders
                        .iter()
                        .filter(|at| child(at))
                        .map(|at| one(at, None)),
                );
                all.extend(
                    files
                        .iter()
                        .filter(|(at, _)| child(at))
                        .map(|(at, file)| one(at, Some(file))),
                );
            }
            let said = format!(
                "<?xml version=\"1.0\"?><d:multistatus xmlns:d=\"DAV:\">{all}</d:multistatus>"
            );
            reply("207 Multi-Status", "", said.as_bytes());
        }
        "MKCOL" => match folders.insert(path) {
            true => reply("201 Created", "", b""),
            false => reply("405 Method Not Allowed", "", b""),
        },
        "PUT" => {
            if guarded() {
                return reply("412 Precondition Failed", "", b"");
            }
            if !parent(&path).is_some_and(|at| folders.contains(&at)) {
                return reply("409 Conflict", "", b"");
            }
            let version = WRITES.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            files.insert(path, (body, version));
            reply("201 Created", &format!("ETag: {}\r\n", tag(version)), b"");
        }
        "GET" => {
            let Some((bytes, version)) = held else {
                return reply("404 Not Found", "", b"");
            };
            let etag = format!("ETag: {}\r\n", tag(version));
            let from = headers
                .get("range")
                .and_then(|said| said.strip_prefix("bytes=")?.split('-').next()?.parse().ok());
            match from {
                Some(from) if from >= bytes.len() => {
                    reply("416 Range Not Satisfiable", "", b"");
                }
                Some(from) => {
                    let range = format!(
                        "{etag}Content-Range: bytes {from}-{}/{}\r\n",
                        bytes.len() - 1,
                        bytes.len()
                    );
                    reply("206 Partial Content", &range, &bytes[from..]);
                }
                None => reply("200 OK", &etag, &bytes),
            }
        }
        "DELETE" => {
            if guarded() {
                return reply("412 Precondition Failed", "", b"");
            }
            match files.remove(&path).is_some() || folders.remove(&path) {
                true => reply("204 No Content", "", b""),
                false => reply("404 Not Found", "", b""),
            }
        }
        "MOVE" => {
            let to = url::Url::parse(&headers["destination"]).unwrap();
            match files.remove(&path) {
                Some(file) => {
                    files.insert(decoded(to.path()), file);
                    reply("201 Created", "", b"");
                }
                None => reply("404 Not Found", "", b""),
            }
        }
        _ => reply("405 Method Not Allowed", "", b""),
    }
}

pub(crate) fn forgotten(at: &CloudAt) {
    secrets_for(at).unwrap().forget(KEPT_AS).unwrap();
}
