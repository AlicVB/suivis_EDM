# Suivis EDM — application Tauri

Refonte du tableau de bord `TABLEAU.odt` (LibreOffice + macros Basic) en application de bureau autonome, construite avec [Tauri 2](https://tauri.app) : interface web (HTML/JS vanilla) dans une fenêtre native, logique métier en Rust.

## Fonctionnalités (reprises des macros du document)

- Gestion des enseignants : ajout, modification, suppression (avec confirmation), import CSV type Grist (`Circo,Nom,Prénom,Genre,Mail,Statut,TUTEUR,Lundi,Mardi,Jeudi,Vendredi`).
- Gestion des visites par enseignant : ajout (numérotation automatique), modification, suppression ; types **Visite**, **RDV péda**, **PP**, **PI**.
- Création automatique des documents de suivi à partir des modèles du dossier `.data` :
  - CR (`.odt`) avec remplacement des variables `XX_nom`, `XX_prenom`, `XX_visite_date`, etc. — choisi selon le statut (`T0` → `CR_COMPAS.odt`, `T1`/`CT1` → `suivi_T1.odt`, sinon `suivi_T2.odt`) et le type (`RDV.odt`, `PP.odt`, `PI.odt`) ;
  - notes (`notes.odp`) si l'option est activée ;
  - PDF vide (`pdf_vide.pdf`).
  Les CR restent des fichiers ODT édités dans LibreOffice, comme auparavant.
- Ouverture des documents (CR, notes, PDF) avec l'application par défaut.
- Préparation des mails via Thunderbird (`-compose`) à partir des modèles `mail_cr`, `mail_annonce`, `mail_annonce_0`, avec pièces jointes (CR PDF, contrat d'accompagnement, synthèse des attendus) et vérification de la fraîcheur du PDF du CR.
- Préférences : nom du formateur, option « prise de notes », édition des modèles de mails.
- Commentaires par enseignant (l'ancienne ligne « infos : » du tableau).

## Données

L'application travaille dans un **dossier de travail** : celui qui contenait `TABLEAU.odt` et `.data`. Au premier lancement, sélectionnez ce dossier :

- si `.data/suivis.txt` existe, il est **importé automatiquement** vers `suivis.json` (nouveau format) — l'ancien fichier reste intact ;
- les dossiers par enseignant (`NOM_Prenom/`) et leurs documents existants sont conservés et réutilisés tels quels ;
- le bouton « Réglages » permet de ré-importer le fichier legacy si besoin.

Le fichier de données est `suivis.json` à la racine du dossier de travail ; le chemin du dossier est mémorisé dans la configuration de l'application.

## Compilation

Prérequis : [Rust](https://rustup.rs), [Node.js](https://nodejs.org) et les dépendances système Tauri (voir [la documentation Tauri](https://tauri.app/start/prerequisites/)).

```bash
cd app
npm install          # installe la CLI Tauri, Vite, TypeScript
npm run tauri dev    # développement (Vite sur http://localhost:1420)
npm run tauri build  # paquets d'installation
```

## Structure

```
app/
  index.html          page de l'interface (racine Vite)
  src/main.ts         logique de l'interface (TypeScript)
  src/types.ts        types du modèle de données partagés avec le backend
  src/style.css       styles
  src-tauri/
    src/main.rs       point d'entrée, enregistrement des commandes
    src/commands.rs   commandes Tauri (CRUD, import, réglages…)
    src/model.rs      modèle de données (suivis.json)
    src/docs.rs       chemins, génération ODT (substitution des variables)
    src/mail.rs       préparation des mails Thunderbird
    src/legacy.rs     import de .data/suivis.txt et des CSV Grist
```

Le frontend est écrit en TypeScript strict et compilé par Vite vers `dist/` (`npm run build` ; lancé automatiquement par la CLI Tauri). Les appels au backend sont typés via `@tauri-apps/api`.
