//! Persistent line-based daemon transport, isolated from the UI thread.
use std::{
    io::{self, BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    time::Duration,
};
use tablet_config::{Config, Request, Response};
#[derive(Default)]
pub struct Client {
    connection: Option<BufReader<UnixStream>>,
}
impl Client {
    pub fn ask(&mut self, request: &Request) -> io::Result<Response> {
        for _ in 0..2 {
            if self.connection.is_none() {
                let stream = UnixStream::connect(tablet_config::socket_path())?;
                stream.set_read_timeout(Some(Duration::from_millis(500)))?;
                stream.set_write_timeout(Some(Duration::from_millis(500)))?;
                self.connection = Some(BufReader::new(stream));
            }
            if let Some(conn) = self.connection.as_mut() {
                match exchange(conn, request) {
                    Ok(response) => return Ok(response),
                    Err(e) => {
                        self.connection = None;
                        if matches!(
                            e.kind(),
                            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                        ) {
                            return Err(e);
                        }
                    }
                }
            }
        }
        Err(io::ErrorKind::NotConnected.into())
    }
}
fn exchange(conn: &mut BufReader<UnixStream>, request: &Request) -> io::Result<Response> {
    let mut bytes = serde_json::to_vec(request)?;
    bytes.push(b'\n');
    conn.get_mut().write_all(&bytes)?;
    let mut line = String::new();
    if conn.read_line(&mut line)? == 0 {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(serde_json::from_str(&line)?)
}
/// Keep shortcut changes unless the user explicitly edited that mode.
pub(crate) fn merge_modes(config: &mut Config, previous: Option<&Config>, disk: &Config) {
    if previous.is_none_or(|old| old.pen.mode == config.pen.mode) {
        config.pen.mode = disk.pen.mode;
    }
    for app in &mut config.apps {
        if previous.is_some_and(|old| {
            !old.apps
                .iter()
                .any(|a| a.id == app.id && a.pen.mode == app.pen.mode)
        }) {
            continue;
        }
        if let Some(saved) = disk.apps.iter().find(|a| a.id == app.id) {
            app.pen.mode = saved.pen.mode;
        }
    }
}

type Save = (Config, serde_json::Value, u64, Config);
pub struct Worker {
    pub modes: mpsc::Receiver<Config>,
    pub visible: Arc<AtomicBool>,
    pub save: mpsc::Sender<Save>,
    pub updates: mpsc::Receiver<Result<Response, String>>,
    pub errors: mpsc::Receiver<String>,
}
impl Worker {
    pub fn start(ctx: egui::Context, path: PathBuf) -> Self {
        let (save, commands) = mpsc::channel::<Save>();
        let (mode_tx, modes) = mpsc::channel();
        let (tx, updates) = mpsc::channel();
        let (error_tx, errors) = mpsc::channel();
        let visible = Arc::new(AtomicBool::new(true));
        let active = visible.clone();
        std::thread::spawn(move || {
            let mut client = Client::default();
            let mut modified = path.metadata().and_then(|m| m.modified()).ok();
            loop {
                match commands.recv_timeout(Duration::from_millis(40)) {
                    Ok(mut command) => {
                        while let Ok(mut new) = commands.try_recv() {
                            if new.2 == command.2 {
                                new.3 = command.3;
                            }
                            command = new;
                        }
                        let (mut config, menus, epoch, previous) = command;
                        let result = (|| -> io::Result<()> {
                            let _guard = crate::system::CONFIG_IO
                                .lock()
                                .map_err(|e| io::Error::other(e.to_string()))?;
                            if epoch != crate::system::config_epoch() {
                                return Ok(());
                            }
                            tablet_config::update_at(&path, |disk| {
                                merge_modes(&mut config, Some(&previous), &disk);
                                config
                            })?;
                            crate::system::save_shell_menus(menus).map_err(io::Error::other)?;
                            client.ask(&Request::Reload).map_err(|_| {
                                io::Error::other("Settings saved. Start tabletd to apply them.")
                            })?;
                            Ok(())
                        })();
                        if let Err(e) = result {
                            let _ = error_tx.send(e.to_string());
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
                if !active.load(Ordering::Relaxed) {
                    continue;
                }
                let stamp = path.metadata().and_then(|m| m.modified()).ok();
                if stamp != modified {
                    if let Some(config) = std::fs::read(&path)
                        .ok()
                        .and_then(|data| serde_json::from_slice(&data).ok())
                    {
                        let _ = mode_tx.send(config);
                        modified = stamp;
                    }
                }
                let result = client.ask(&Request::Status).map_err(|e| e.to_string());
                if tx.send(result).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Self {
            visible,
            modes,
            save,
            updates,
            errors,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_window_preserves_shortcut_but_manual_mode_changes_win() {
        let previous = Config::default();
        let mut disk = previous.clone();
        disk.pen.mode = tablet_config::PenMode::Mouse;
        let mut edit = previous.clone();
        edit.pen.tip_sensitivity = 7;
        merge_modes(&mut edit, Some(&previous), &disk);
        assert_eq!(edit.pen.mode, tablet_config::PenMode::Mouse);
        edit.pen.mode = tablet_config::PenMode::Relative;
        merge_modes(&mut edit, Some(&previous), &disk);
        assert_eq!(edit.pen.mode, tablet_config::PenMode::Relative);
    }
    #[test]
    fn persistent_exchange_accepts_multiple_replies_on_one_connection() {
        let (ui, daemon) = UnixStream::pair().unwrap();
        let thread = std::thread::spawn(move || {
            let mut conn = BufReader::new(daemon);
            for expected in [Request::Status, Request::Reload] {
                let mut line = String::new();
                conn.read_line(&mut line).unwrap();
                assert_eq!(
                    serde_json::from_str::<serde_json::Value>(&line).unwrap(),
                    serde_json::to_value(expected).unwrap()
                );
                conn.get_mut()
                    .write_all(b"{\"ok\":true,\"error\":null,\"device\":null,\"pen\":null}\n")
                    .unwrap();
            }
        });
        let mut conn = BufReader::new(ui);
        assert!(exchange(&mut conn, &Request::Status).unwrap().ok);
        assert!(exchange(&mut conn, &Request::Reload).unwrap().ok);
        thread.join().unwrap();
    }
    #[test]
    fn timed_out_requests_are_not_replayed() {
        let (ui, daemon) = UnixStream::pair().unwrap();
        ui.set_read_timeout(Some(Duration::from_millis(20)))
            .unwrap();
        daemon
            .set_read_timeout(Some(Duration::from_millis(100)))
            .unwrap();
        let thread = std::thread::spawn(move || {
            let mut peer = BufReader::new(daemon);
            let mut line = String::new();
            peer.read_line(&mut line).unwrap();
            assert!(line.contains("status"));
            line.clear();
            assert!(!matches!(peer.read_line(&mut line),Ok(n) if n>0));
        });
        let mut client = Client {
            connection: Some(BufReader::new(ui)),
        };
        let error = client.ask(&Request::Status).unwrap_err();
        assert!(matches!(
            error.kind(),
            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
        ));
        assert!(client.connection.is_none());
        thread.join().unwrap();
    }
    #[test]
    fn disconnected_socket_is_an_error() {
        let (ui, daemon) = UnixStream::pair().unwrap();
        drop(daemon);
        assert!(exchange(&mut BufReader::new(ui), &Request::Status).is_err());
    }
}
