//! Migration des données utilisateur quand l'identifiant Tauri (`identifier`) change.
//!
//! Sous Windows, Tauri range les données sous le dossier de l'identifiant :
//! - `%APPDATA%\<identifier>` : données de l'app, p. ex. `state.json`
//! - `%LOCALAPPDATA%\<identifier>` : profils WebView2 (`EBWebView`), dont les sessions.
//!
//! Les anciennes données restent en place ; cette fonction copie uniquement vers une
//! destination absente ou vide, avant la création de toute webview.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Compte rendu d'une migration.
#[derive(Debug, Default)]
pub struct MigrationReport {
    /// Anciens dossiers copiés avec succès (laissés en place).
    pub migrated: Vec<PathBuf>,
    /// Dossiers legacy qui n'ont pas été copiés parce que la destination contient déjà des données.
    pub skipped: usize,
    /// Problèmes rencontrés. Une copie échouée est annulée entièrement.
    pub errors: Vec<String>,
    /// Dossiers temporaires abandonnés par une migration interrompue, supprimés (voir
    /// `remove_stale_temp_dirs`).
    pub cleaned: Vec<PathBuf>,
}

/// Âge à partir duquel le dossier temporaire d'un autre processus est considéré comme abandonné.
/// Une copie en cours n'approche jamais cette durée.
const STALE_TEMP_AGE: Duration = Duration::from_secs(24 * 60 * 60);

fn has_user_data(dir: &Path) -> bool {
    dir.join("state.json").exists() || dir.join("EBWebView").exists()
}

fn is_empty_dir(dir: &Path) -> bool {
    fs::read_dir(dir)
        .map(|mut entries| entries.next().is_none())
        .unwrap_or(false)
}

/// Supprime les dossiers `<new_id>.migrating-<pid>` laissés par une migration interrompue (arrêt brutal,
/// coupure de courant). Le nom contient le pid du processus : un lancement suivant n'a pas le même pid, ne
/// reconnaît pas ces dossiers comme les siens, et chacun resterait à vie avec la copie d'un profil WebView2
/// entier. Ne sont supprimés que les dossiers d'un autre pid, vieux d'au moins `max_age` : la copie d'une
/// migration qui tourne dans un autre processus n'est jamais touchée. Renvoie ce qui a été supprimé.
fn remove_stale_temp_dirs(
    base: &Path,
    new_id: &str,
    now: SystemTime,
    max_age: Duration,
) -> Vec<PathBuf> {
    let prefix = format!("{new_id}.migrating-");
    let own_pid = std::process::id().to_string();
    let Ok(entries) = fs::read_dir(base) else {
        return Vec::new();
    };
    let mut removed = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid) = name.to_str().and_then(|n| n.strip_prefix(prefix.as_str())) else {
            continue;
        };
        if pid.is_empty() || !pid.bytes().all(|b| b.is_ascii_digit()) || pid == own_pid {
            continue;
        }
        // Un dossier seulement : ni un fichier ni un lien (qui ne sont pas de nous).
        if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        let age = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|modified| now.duration_since(modified).ok());
        if age.is_some_and(|age| age >= max_age) && fs::remove_dir_all(entry.path()).is_ok() {
            removed.push(entry.path());
        }
    }
    removed
}

/// Copie récursive de `from` vers `to` (liens symboliques ignorés).
pub fn copy_dir_recursive(from: &Path, to: &Path) -> io::Result<u64> {
    fs::create_dir_all(to)?;
    let mut count = 0;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let dest = to.join(entry.file_name());
        if file_type.is_dir() {
            count += copy_dir_recursive(&entry.path(), &dest)?;
        } else if file_type.is_file() {
            fs::copy(entry.path(), &dest)?;
            count += 1;
        }
    }
    Ok(count)
}

/// Copie le premier dossier legacy correspondant si la destination ne contient pas encore
/// d'état ou de profils utilisateur. Les sources ne sont jamais supprimées ni modifiées.
pub fn migrate_legacy_data(bases: &[&Path], new_id: &str, legacy_ids: &[&str]) -> MigrationReport {
    migrate_legacy_data_at(bases, new_id, legacy_ids, SystemTime::now())
}

/// `migrate_legacy_data` avec l'heure donnée (pour dater les dossiers temporaires abandonnés).
fn migrate_legacy_data_at(
    bases: &[&Path],
    new_id: &str,
    legacy_ids: &[&str],
    now: SystemTime,
) -> MigrationReport {
    let mut report = MigrationReport::default();
    for base in bases {
        report
            .cleaned
            .extend(remove_stale_temp_dirs(base, new_id, now, STALE_TEMP_AGE));
        let new_dir = base.join(new_id);
        let Some(old_dir) = legacy_ids
            .iter()
            .filter(|id| **id != new_id)
            .map(|id| base.join(id))
            .find(|path| path.is_dir())
        else {
            continue;
        };
        if has_user_data(&new_dir) {
            report.skipped += 1;
            continue;
        }
        if new_dir.exists() && !is_empty_dir(&new_dir) {
            report.errors.push(format!(
                "{} : destination non vide sans données d'app, migration depuis {} non faite",
                new_dir.display(),
                old_dir.display()
            ));
            continue;
        }

        let tmp = base.join(format!("{new_id}.migrating-{}", std::process::id()));
        if tmp.exists() {
            report.errors.push(format!(
                "{} : dossier temporaire de migration déjà présent, migration depuis {} non faite",
                tmp.display(),
                old_dir.display()
            ));
            continue;
        }
        let result = copy_dir_recursive(&old_dir, &tmp).and_then(|_| {
            if new_dir.exists() {
                fs::remove_dir(&new_dir)?;
            }
            fs::rename(&tmp, &new_dir)
        });
        match result {
            Ok(()) => report.migrated.push(old_dir),
            Err(error) => {
                if tmp.exists() {
                    if let Err(cleanup_error) = fs::remove_dir_all(&tmp) {
                        report.errors.push(format!(
                            "nettoyage de {} échoué après erreur de copie : {cleanup_error}",
                            tmp.display()
                        ));
                    }
                }
                report.errors.push(format!(
                    "copie de {} vers {} échouée : {error}",
                    old_dir.display(),
                    new_dir.display()
                ));
            }
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("ai-hub-migrate-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn write(path: &Path, content: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    #[test]
    fn copies_state_and_profiles_and_keeps_the_old_folder() {
        let b = base("copy");
        write(&b.join("old.id/state.json"), "{\"accounts\":[]}");
        write(
            &b.join("old.id/EBWebView/Profile a/Network/Cookies"),
            "cookie-data",
        );
        let report = migrate_legacy_data(&[b.as_path()], "new.id", &["old.id"]);
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        assert_eq!(report.migrated, vec![b.join("old.id")]);
        assert_eq!(
            fs::read_to_string(b.join("new.id/state.json")).unwrap(),
            "{\"accounts\":[]}"
        );
        assert_eq!(
            fs::read_to_string(b.join("new.id/EBWebView/Profile a/Network/Cookies")).unwrap(),
            "cookie-data"
        );
        assert!(b.join("old.id/state.json").exists());
        assert!(!b
            .join(format!("new.id.migrating-{}", std::process::id()))
            .exists());
        let _ = fs::remove_dir_all(&b);
    }

    /// Une migration interrompue laisse `<id>.migrating-<pid>` ; au lancement suivant le pid est autre.
    #[test]
    fn temp_copies_abandoned_by_an_interrupted_migration_are_removed() {
        let b = base("stale");
        write(&b.join("new.id.migrating-1/EBWebView/x"), "half a profile");
        let a_day_later = SystemTime::now() + Duration::from_secs(48 * 3600);
        let removed = remove_stale_temp_dirs(&b, "new.id", a_day_later, STALE_TEMP_AGE);
        assert_eq!(removed, vec![b.join("new.id.migrating-1")]);
        assert!(!b.join("new.id.migrating-1").exists());
        let _ = fs::remove_dir_all(&b);
    }

    /// Ce qui n'est pas exactement une copie temporaire abandonnée d'un autre processus reste en place.
    #[test]
    fn only_old_temp_copies_of_another_process_are_removed() {
        let b = base("stale-kept");
        let own = format!("new.id.migrating-{}", std::process::id());
        let kept = [
            own.as_str(),
            "new.id.migrating-abc",
            "new.id.migrating-",
            "new.id.migrating-12x",
            "other.id.migrating-5",
            "new.id",
        ];
        for name in kept {
            write(&b.join(name).join("data"), "x");
        }
        write(&b.join("new.id.migrating-7"), "a file, not a folder");
        let a_day_later = SystemTime::now() + Duration::from_secs(48 * 3600);
        assert!(remove_stale_temp_dirs(&b, "new.id", a_day_later, STALE_TEMP_AGE).is_empty());
        for name in kept {
            assert!(b.join(name).exists(), "{name}");
        }
        assert!(b.join("new.id.migrating-7").exists());

        // Et la copie d'une migration en cours dans un autre processus, trop récente pour être abandonnée.
        write(&b.join("new.id.migrating-1/data"), "being copied");
        let now = SystemTime::now();
        assert!(remove_stale_temp_dirs(&b, "new.id", now, STALE_TEMP_AGE).is_empty());
        assert!(b.join("new.id.migrating-1/data").exists());
        let _ = fs::remove_dir_all(&b);
    }

    /// Le nettoyage fait partie de la migration, et ne gêne pas la copie qui suit.
    #[test]
    fn a_migration_cleans_up_what_an_interrupted_one_left() {
        let b = base("stale-then-copy");
        write(&b.join("old.id/state.json"), "OLD");
        write(&b.join("new.id.migrating-1/EBWebView/x"), "half a profile");
        let a_day_later = SystemTime::now() + Duration::from_secs(48 * 3600);
        let report = migrate_legacy_data_at(&[b.as_path()], "new.id", &["old.id"], a_day_later);
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        assert_eq!(report.cleaned, vec![b.join("new.id.migrating-1")]);
        assert_eq!(report.migrated, vec![b.join("old.id")]);
        assert_eq!(
            fs::read_to_string(b.join("new.id/state.json")).unwrap(),
            "OLD"
        );
        assert!(!b.join("new.id.migrating-1").exists());
        let _ = fs::remove_dir_all(&b);
    }

    #[test]
    fn never_touches_existing_data() {
        let b = base("existing");
        write(&b.join("old.id/state.json"), "OLD");
        write(&b.join("new.id/state.json"), "NEW");
        let report = migrate_legacy_data(&[b.as_path()], "new.id", &["old.id"]);
        assert!(report.migrated.is_empty() && report.errors.is_empty());
        assert_eq!(report.skipped, 1);
        assert_eq!(
            fs::read_to_string(b.join("new.id/state.json")).unwrap(),
            "NEW"
        );
        let _ = fs::remove_dir_all(&b);
    }

    #[test]
    fn refuses_a_non_empty_destination_without_app_data() {
        let b = base("nonempty");
        write(&b.join("old.id/state.json"), "OLD");
        write(&b.join("new.id/random.txt"), "x");
        let report = migrate_legacy_data(&[b.as_path()], "new.id", &["old.id"]);
        assert!(report.migrated.is_empty());
        assert_eq!(report.errors.len(), 1);
        assert!(!b.join("new.id/state.json").exists());
        let _ = fs::remove_dir_all(&b);
    }

    #[test]
    fn replaces_an_empty_destination() {
        let b = base("emptydest");
        write(&b.join("old.id/state.json"), "OLD");
        fs::create_dir_all(b.join("new.id")).unwrap();
        let report = migrate_legacy_data(&[b.as_path()], "new.id", &["old.id"]);
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        assert_eq!(
            fs::read_to_string(b.join("new.id/state.json")).unwrap(),
            "OLD"
        );
        let _ = fs::remove_dir_all(&b);
    }

    #[test]
    fn nothing_to_do_without_legacy_folder_or_when_id_unchanged() {
        let b = base("nolegacy");
        let report = migrate_legacy_data(&[b.as_path()], "new.id", &["old.id"]);
        assert!(report.migrated.is_empty() && report.errors.is_empty());
        assert!(!b.join("new.id").exists());
        write(&b.join("same.id/state.json"), "S");
        let report = migrate_legacy_data(&[b.as_path()], "same.id", &["same.id"]);
        assert!(report.migrated.is_empty() && report.errors.is_empty());
        let _ = fs::remove_dir_all(&b);
    }

    #[test]
    fn first_matching_legacy_id_wins_and_both_bases_are_handled() {
        let roaming = base("roaming");
        let local = base("local");
        write(&roaming.join("second.id/state.json"), "R2");
        write(&local.join("first.id/EBWebView/x"), "L1");
        write(&local.join("second.id/EBWebView/x"), "L2");
        let report = migrate_legacy_data(
            &[roaming.as_path(), local.as_path()],
            "new.id",
            &["first.id", "second.id"],
        );
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        assert_eq!(report.migrated.len(), 2);
        assert_eq!(
            fs::read_to_string(roaming.join("new.id/state.json")).unwrap(),
            "R2"
        );
        assert_eq!(
            fs::read_to_string(local.join("new.id/EBWebView/x")).unwrap(),
            "L1"
        );
        let _ = fs::remove_dir_all(&roaming);
        let _ = fs::remove_dir_all(&local);
    }
}
