//! E1 / E2 / M8 — lecture et écriture fiables de `state.json`.

use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::thread::sleep;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Résultat d'une lecture d'état.
#[derive(Debug)]
pub enum ReadOutcome {
    /// Le fichier n'existe pas : premier lancement ou migration.
    Missing,
    /// Contenu brut lu (le parsing JSON reste à la charge de l'appelant).
    Data(Vec<u8>),
}

/// E1 — distingue « absent » (`NotFound`) de toute autre erreur d'E/S (antivirus, OneDrive,
/// accès refusé…). Les autres erreurs sont retentées `attempts` fois (pause `pause`) ;
/// si elles persistent, l'erreur est renvoyée : l'appelant ne doit **rien écrire** et doit
/// afficher une erreur claire (ou démarrer en lecture seule).
/// `read` est injecté pour pouvoir simuler des erreurs en test (`|p| fs::read(p)` en prod).
pub fn read_state<F>(
    path: &Path,
    attempts: u32,
    pause: Duration,
    read: F,
) -> io::Result<ReadOutcome>
where
    F: Fn(&Path) -> io::Result<Vec<u8>>,
{
    let attempts = attempts.max(1);
    let mut last: Option<io::Error> = None;
    for i in 0..attempts {
        match read(path) {
            Ok(bytes) => return Ok(ReadOutcome::Data(bytes)),
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(ReadOutcome::Missing),
            Err(e) => {
                last = Some(e);
                if i + 1 < attempts {
                    sleep(pause);
                }
            }
        }
    }
    Err(last.unwrap_or_else(|| io::Error::other("state read failed")))
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(".");
    s.push(suffix);
    PathBuf::from(s)
}

fn rename_with_retry(from: &Path, to: &Path, attempts: u32, pause: Duration) -> io::Result<()> {
    let attempts = attempts.max(1);
    let mut last: Option<io::Error> = None;
    for i in 0..attempts {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last = Some(e);
                if i + 1 < attempts {
                    sleep(pause);
                }
            }
        }
    }
    Err(last.unwrap_or_else(|| io::Error::other("rename failed")))
}

/// E2 — écrivain sérialisé : un seul `persist` à la fois (sérialisation + écriture + rename),
/// `sync_all()` avant le rename, 3 tentatives de rename (verrous antivirus Windows).
#[derive(Default)]
pub struct StateWriter {
    io: Mutex<()>,
    backed_up: AtomicBool,
}

impl StateWriter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Copie `path` vers `path.bak` une seule fois par session, si le fichier existe.
    /// À n'appeler que si l'état lu était **valide** (jamais en mode dégradé), sinon on
    /// écraserait une bonne sauvegarde par un fichier corrompu.
    pub fn backup_once(&self, path: &Path) -> io::Result<()> {
        if self.backed_up.load(Ordering::SeqCst) || !path.exists() {
            return Ok(());
        }
        fs::copy(path, with_suffix(path, "bak"))?;
        self.backed_up.store(true, Ordering::SeqCst);
        Ok(())
    }

    /// Prend le verrou d'E/S, appelle `make_bytes` (qui sérialise l'état **sous** ce verrou, pour
    /// que l'ordre des écritures suive l'ordre des versions), puis écrit de façon atomique.
    pub fn write_with<F>(&self, path: &Path, make_bytes: F) -> io::Result<()>
    where
        F: FnOnce() -> io::Result<Vec<u8>>,
    {
        let _guard = self.io.lock().unwrap_or_else(|e| e.into_inner());
        let bytes = make_bytes()?;
        let tmp = with_suffix(path, "tmp");
        let write_result = (|| {
            let mut f = File::create(&tmp)?;
            f.write_all(&bytes)?;
            f.sync_all()?;
            Ok(())
        })();
        if let Err(error) = write_result {
            let _ = fs::remove_file(&tmp);
            return Err(error);
        }
        let rename_result = rename_with_retry(&tmp, path, 3, Duration::from_millis(50));
        if rename_result.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        rename_result
    }
}

/// M8 — trace une erreur de démarrage dans `<dir>/startup-error.log` (en release il n'y a
/// pas de console). Renvoie le chemin du log si l'écriture a réussi, pour l'afficher dans une
/// boîte de dialogue native. À brancher aussi dans un `std::panic::set_hook`.
pub fn report_startup_error(dir: &Path, msg: &str) -> Option<PathBuf> {
    let _ = fs::create_dir_all(dir);
    let path = dir.join("startup-error.log");
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .ok()?;
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    writeln!(f, "[{ts}] {msg}").ok()?;
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::sync::Arc;
    use std::thread;

    fn tmp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("ai-hub-logic-{}-{}", std::process::id(), name))
    }

    #[test]
    fn missing_is_not_an_error() {
        let calls = Cell::new(0u32);
        let out = read_state(Path::new("x"), 3, Duration::ZERO, |_| {
            calls.set(calls.get() + 1);
            Err(io::Error::from(ErrorKind::NotFound))
        })
        .unwrap();
        assert!(matches!(out, ReadOutcome::Missing));
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn persistent_error_is_returned_after_retries() {
        let calls = Cell::new(0u32);
        let err = read_state(Path::new("x"), 3, Duration::ZERO, |_| {
            calls.set(calls.get() + 1);
            Err(io::Error::from(ErrorKind::PermissionDenied))
        })
        .unwrap_err();
        assert_eq!(err.kind(), ErrorKind::PermissionDenied);
        assert_eq!(calls.get(), 3);
    }

    #[test]
    fn transient_error_recovers() {
        let calls = Cell::new(0u32);
        let out = read_state(Path::new("x"), 3, Duration::ZERO, |_| {
            calls.set(calls.get() + 1);
            if calls.get() < 3 {
                Err(io::Error::from(ErrorKind::PermissionDenied))
            } else {
                Ok(b"{}".to_vec())
            }
        })
        .unwrap();
        assert!(matches!(out, ReadOutcome::Data(ref d) if d == b"{}"));
    }

    #[test]
    fn concurrent_writes_never_leave_partial_file() {
        let path = tmp_path("state.json");
        fs::write(&path, b"{\"n\":000000}").unwrap();
        let writer = Arc::new(StateWriter::new());

        let mut handles = Vec::new();
        for t in 0..8u32 {
            let w = Arc::clone(&writer);
            let p = path.clone();
            handles.push(thread::spawn(move || {
                for i in 0..25u32 {
                    let n = t * 1000 + i;
                    w.write_with(&p, || Ok(format!("{{\"n\":{n:06}}}").into_bytes()))
                        .unwrap();
                }
            }));
        }
        // lecteur concurrent : tout contenu lu doit être complet
        let reader_path = path.clone();
        let reader = thread::spawn(move || {
            for _ in 0..300 {
                if let Ok(b) = fs::read(&reader_path) {
                    assert_eq!(
                        b.len(),
                        12,
                        "fichier partiel : {:?}",
                        String::from_utf8_lossy(&b)
                    );
                    assert!(b.starts_with(b"{\"n\":") && b.ends_with(b"}"));
                }
            }
        });
        for h in handles {
            h.join().unwrap();
        }
        reader.join().unwrap();

        let last = fs::read(&path).unwrap();
        assert_eq!(last.len(), 12);
        assert!(!with_suffix(&path, "tmp").exists());
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn backup_is_made_once() {
        let path = tmp_path("backup.json");
        let bak = with_suffix(&path, "bak");
        let _ = fs::remove_file(&bak);
        fs::write(&path, b"v1").unwrap();
        let w = StateWriter::new();
        w.backup_once(&path).unwrap();
        fs::write(&path, b"v2").unwrap();
        w.backup_once(&path).unwrap();
        assert_eq!(fs::read(&bak).unwrap(), b"v1");
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(&bak);
    }

    #[test]
    fn failed_rename_cleans_up_temporary_file() {
        let dir = tmp_path("rename-failure");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("state.json");
        fs::create_dir(&path).unwrap();
        let writer = StateWriter::new();

        assert!(writer.write_with(&path, || Ok(b"state".to_vec())).is_err());
        assert!(!with_suffix(&path, "tmp").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn startup_error_is_logged() {
        let dir = tmp_path("startup-dir");
        let p = report_startup_error(&dir, "boom").unwrap();
        assert!(fs::read_to_string(&p).unwrap().contains("boom"));
        let _ = fs::remove_dir_all(&dir);
    }
}
