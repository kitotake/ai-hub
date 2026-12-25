//! Registre des requêtes en cours : une par compagnon, annulables à tout moment.
//!
//! * Annuler = marquer l'entrée puis **abandonner la tâche** qui tient la requête HTTP. L'abandon prend effet à
//!   l'`await` suivant (donc tout de suite si le fournisseur est muet) et ferme la connexion.
//! * [`Inflight::commit`] est le point d'engagement d'une issue (réponse ou échec) : il exécute l'écriture sous le
//!   verrou du registre. Une annulation arrivée avant gagne ; arrivée après, elle trouve l'entrée retirée et
//!   répond « déjà terminée ». Il n'y a donc jamais deux issues pour une même requête.
//! * Ordre des verrous : registre, puis dépôt de stockage ; jamais l'inverse.

use std::{collections::HashMap, sync::Mutex};
use tokio::task::AbortHandle;

struct Entry {
    companion_id: String,
    abort: Option<AbortHandle>,
    cancelled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelOutcome {
    /// La requête était en cours : elle est abandonnée.
    Cancelled,
    /// Aucune requête en cours sous cet identifiant : déjà terminée, ou inconnue.
    AlreadyFinished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeginError {
    /// Ce compagnon a déjà une requête en cours.
    Busy,
    /// Cet identifiant de requête est déjà utilisé.
    Duplicate,
}

#[derive(Default)]
pub struct Inflight {
    inner: Mutex<HashMap<String, Entry>>,
}

impl Inflight {
    pub fn new() -> Self {
        Self::default()
    }

    fn map(&self) -> std::sync::MutexGuard<'_, HashMap<String, Entry>> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Réserve la place du compagnon pour cette requête.
    pub fn begin(&self, request_id: &str, companion_id: &str) -> Result<(), BeginError> {
        let mut map = self.map();
        if map.contains_key(request_id) {
            return Err(BeginError::Duplicate);
        }
        if map.values().any(|e| e.companion_id == companion_id) {
            return Err(BeginError::Busy);
        }
        map.insert(
            request_id.to_owned(),
            Entry {
                companion_id: companion_id.to_owned(),
                abort: None,
                cancelled: false,
            },
        );
        Ok(())
    }

    /// Associe la tâche réseau à la requête. Si l'annulation est arrivée entre-temps, la tâche est abandonnée aussitôt.
    pub fn attach(&self, request_id: &str, abort: AbortHandle) {
        let mut map = self.map();
        match map.get_mut(request_id) {
            Some(entry) if entry.cancelled => abort.abort(),
            Some(entry) => entry.abort = Some(abort),
            None => abort.abort(),
        }
    }

    /// Marque la requête annulée et abandonne sa tâche. Ne bloque pas.
    pub fn cancel(&self, request_id: &str) -> CancelOutcome {
        let mut map = self.map();
        match map.get_mut(request_id) {
            Some(entry) => {
                entry.cancelled = true;
                if let Some(abort) = &entry.abort {
                    abort.abort();
                }
                CancelOutcome::Cancelled
            }
            None => CancelOutcome::AlreadyFinished,
        }
    }

    /// Annule la requête en cours d'un compagnon (suppression du compagnon). Renvoie le nombre de requêtes annulées.
    pub fn cancel_for_companion(&self, companion_id: &str) -> usize {
        let mut map = self.map();
        let mut count = 0;
        for entry in map.values_mut().filter(|e| e.companion_id == companion_id) {
            entry.cancelled = true;
            if let Some(abort) = &entry.abort {
                abort.abort();
            }
            count += 1;
        }
        count
    }

    /// Annule tout (fermeture de la fenêtre, rechargement, fermeture de l'application).
    pub fn cancel_all(&self) -> usize {
        let mut map = self.map();
        for entry in map.values_mut() {
            entry.cancelled = true;
            if let Some(abort) = &entry.abort {
                abort.abort();
            }
        }
        map.len()
    }

    pub fn contains(&self, request_id: &str) -> bool {
        self.map().contains_key(request_id)
    }

    pub fn is_busy(&self, companion_id: &str) -> bool {
        self.map().values().any(|e| e.companion_id == companion_id)
    }

    pub fn len(&self) -> usize {
        self.map().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Retire l'entrée sans rien écrire (échec avant tout engagement, annulation constatée).
    pub fn finish(&self, request_id: &str) {
        self.map().remove(request_id);
    }

    /// Point d'engagement : exécute `write` sous le verrou **si la requête n'est pas annulée**, puis retire l'entrée.
    /// Renvoie `Err(())` si elle l'était (rien n'est exécuté, l'entrée est retirée).
    #[allow(clippy::result_unit_err)]
    pub fn commit<T>(&self, request_id: &str, write: impl FnOnce() -> T) -> Result<T, ()> {
        let mut map = self.map();
        match map.get(request_id) {
            Some(entry) if !entry.cancelled => {
                let result = write();
                map.remove(request_id);
                Ok(result)
            }
            _ => {
                map.remove(request_id);
                Err(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn one_request_per_companion_and_unique_ids() {
        let inflight = Inflight::new();
        inflight.begin("r1", "c1").unwrap();
        assert_eq!(inflight.begin("r2", "c1"), Err(BeginError::Busy));
        assert_eq!(inflight.begin("r1", "c2"), Err(BeginError::Duplicate));
        inflight.begin("r3", "c2").unwrap();
        assert!(inflight.is_busy("c1") && inflight.is_busy("c2") && !inflight.is_busy("c3"));
        inflight.finish("r1");
        inflight.begin("r4", "c1").unwrap();
        assert_eq!(inflight.len(), 2);
    }

    #[tokio::test]
    async fn cancel_aborts_the_attached_task_even_if_it_never_yields_a_result() {
        let inflight = Inflight::new();
        inflight.begin("r", "c").unwrap();
        let handle = tokio::spawn(std::future::pending::<()>());
        inflight.attach("r", handle.abort_handle());
        assert_eq!(inflight.cancel("r"), CancelOutcome::Cancelled);
        assert!(handle.await.unwrap_err().is_cancelled());
        assert_eq!(inflight.cancel("nope"), CancelOutcome::AlreadyFinished);
    }

    #[tokio::test]
    async fn cancel_before_attach_aborts_on_attach() {
        let inflight = Inflight::new();
        inflight.begin("r", "c").unwrap();
        assert_eq!(inflight.cancel("r"), CancelOutcome::Cancelled);
        let handle = tokio::spawn(std::future::pending::<()>());
        inflight.attach("r", handle.abort_handle());
        assert!(handle.await.unwrap_err().is_cancelled());
    }

    #[tokio::test]
    async fn commit_runs_only_when_not_cancelled_and_always_removes_the_entry() {
        let inflight = Inflight::new();
        inflight.begin("ok", "c1").unwrap();
        assert_eq!(inflight.commit("ok", || 7), Ok(7));
        assert!(!inflight.contains("ok"));
        assert_eq!(
            inflight.cancel("ok"),
            CancelOutcome::AlreadyFinished,
            "après l'engagement, l'annulation arrive trop tard"
        );

        inflight.begin("late", "c1").unwrap();
        inflight.cancel("late");
        let mut ran = false;
        assert_eq!(
            inflight.commit("late", || {
                ran = true;
            }),
            Err(())
        );
        assert!(!ran && inflight.is_empty());
    }

    #[tokio::test]
    async fn cancel_for_companion_and_cancel_all_only_touch_what_they_should() {
        let inflight = Inflight::new();
        inflight.begin("a", "c1").unwrap();
        inflight.begin("b", "c2").unwrap();
        assert_eq!(inflight.cancel_for_companion("c1"), 1);
        assert_eq!(
            inflight.commit("b", || ()),
            Ok(()),
            "l'autre compagnon n'est pas touché"
        );
        assert_eq!(inflight.commit("a", || ()), Err(()));
        inflight.begin("c", "c1").unwrap();
        assert_eq!(inflight.cancel_all(), 1);
    }
}
