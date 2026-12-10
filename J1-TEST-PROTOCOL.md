# Protocole de test J1 sur téléphone

Objectif : établir par mesure (et non par hypothèse) que les profils sont isolés, que les sessions persistent, et comment la suppression se comporte.
Notez pour chaque étape *OK* ou *ÉCHEC*, et copiez le journal si quelque chose échoue.

## Partie A — Laboratoire (aucun compte nécessaire)

Ouvrez **☰ → Laboratoire d'isolation**.

1. **Environnement.** Attendu : `MULTI_PROFILE : oui`. Si `NON` : mettez à jour « Android System WebView » (Play Store) et recommencez.
   Notez la version du WebView et celle d'Android (utile pour la suite).
2. **Étape 1 · isolation.** Attendu : `RÉSULTAT : PASS (20/20)`. Chaque stockage (cookie, localStorage, IndexedDB, CacheStorage) doit être
   retrouvé par son propre profil et invisible des autres. Attendez le message **PRÊT À FERMER**.
3. **Quitter complètement** (le bouton, pas le geste « retour »), puis rouvrez l'app.
4. **Étape 2 · persistance.** Attendu : `Processus redémarré depuis l'étape 1 : oui` puis `PASS`.
   Si le journal dit que le processus n'a *pas* été redémarré, refaites l'étape 3 : le résultat ne prouverait rien.
5. **D1 · suppression à chaud.** Résultat attendu d'après le code de Chromium : `deleteProfile : REFUSÉ`, puis
   `RÉSULTAT D1 (effacement des données) : PASS`. Un `SUPPRIMÉ` serait plus permissif que prévu (à noter, pas un échec).
6. **D2 · suppression différée**, puis **Quitter complètement**, puis rouvrez l'app. Le journal doit contenir
   `Balayage de démarrage : lab_del2 -> supprimé`. Relancez **Environnement** : `lab_del2` ne doit plus figurer dans « Profils existants ».

## Partie B — Comptes réels

Utilisez une connexion par e-mail (la connexion Google est refusée par Google dans un WebView).

1. Ajoutez deux instances du **même** fournisseur (ex. « Claude 1 », « Claude 2 ») et connectez deux comptes différents.
2. Alternez entre les deux : chacune doit afficher son propre compte, sans jamais voir l'autre.
3. **Quitter complètement**, rouvrez : les deux comptes doivent être restés connectés.
4. Supprimez « Claude 2 » (☰ → … → Supprimer). Recréez une instance du même fournisseur : elle doit être **déconnectée** (nouvelle session).
5. ☰ affiche « Suppressions de profils en attente ». Après **Quitter complètement** puis réouverture, le compteur doit retomber à 0,
   et **Rechercher les profils orphelins** doit répondre « Aucun profil orphelin ».
6. Touchez un lien externe dans une conversation : il doit s'ouvrir dans le navigateur, sans quitter l'instance.

## Ce qu'il faut me renvoyer

☰ → **Copier le diagnostic** (aucun nom d'instance ni URL complète : seulement fournisseurs, hôtes et états), plus pour chaque ligne ci-dessus *OK / ÉCHEC*.
En cas d'échec de compilation du CI : les lignes `e: file://…` du log.
