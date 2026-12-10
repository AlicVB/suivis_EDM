use crate::docs;
use crate::legacy;
use crate::mail::{self, MailOutcome};
use crate::model::{Database, Enseignant, Prefs, Visite};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

pub struct AppState {
    pub workspace: Mutex<Option<PathBuf>>,
    pub db: Mutex<Database>,
}

impl AppState {
    pub fn new() -> Self {
        AppState {
            workspace: Mutex::new(None),
            db: Mutex::new(Database::default()),
        }
    }
}

#[derive(Serialize, Clone)]
pub struct InitInfo {
    pub workspace: Option<String>,
    pub db: Database,
    pub missing_templates: Vec<String>,
}

fn settings_path(app: &AppHandle) -> Option<PathBuf> {
    let dir = app.path().app_config_dir().ok()?;
    let _ = std::fs::create_dir_all(&dir);
    Some(dir.join("settings.json"))
}

fn read_workspace_setting(app: &AppHandle) -> Option<PathBuf> {
    let p = settings_path(app)?;
    let s = std::fs::read_to_string(p).ok()?;
    let v: serde_json::Value = serde_json::from_str(&s).ok()?;
    v.get("workspace")?.as_str().map(PathBuf::from)
}

fn write_workspace_setting(app: &AppHandle, ws: &PathBuf) -> Result<(), String> {
    let p = settings_path(app).ok_or("Pas de dossier de configuration")?;
    let v = serde_json::json!({ "workspace": ws.to_string_lossy() });
    std::fs::write(&p, v.to_string()).map_err(|e| e.to_string())
}

fn load_mails_from_files(ws: &PathBuf, db: &mut Database) {
    let data = ws.join(".data");
    if let Ok(entries) = std::fs::read_dir(&data) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if let Some(key) = name.strip_suffix(".txt").filter(|k| k.starts_with("mail_")) {
                if !db.mails.contains_key(key) {
                    if let Ok(s) = std::fs::read_to_string(e.path()) {
                        db.mails.insert(key.to_string(), s);
                    }
                }
            }
        }
    }
}

fn load_db(ws: &PathBuf) -> Result<Database, String> {
    let json = ws.join("suivis.json");
    if json.exists() {
        let s = std::fs::read_to_string(&json).map_err(|e| format!("Lecture de {} : {}", json.display(), e))?;
        let mut db: Database = serde_json::from_str(&s).map_err(|e| format!("Fichier {} illisible : {}", json.display(), e))?;
        load_mails_from_files(ws, &mut db);
        Ok(db)
    } else if ws.join(".data").join("suivis.txt").exists() {
        let mut db = legacy::import_legacy(ws)?;
        load_mails_from_files(ws, &mut db);
        save_db(ws, &db)?;
        Ok(db)
    } else {
        let mut db = Database::default();
        db.version = 1;
        load_mails_from_files(ws, &mut db);
        Ok(db)
    }
}

fn save_db(ws: &PathBuf, db: &Database) -> Result<(), String> {
    let json = ws.join("suivis.json");
    let tmp = ws.join("suivis.json.tmp");
    let s = serde_json::to_string_pretty(db).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, s).map_err(|e| format!("Écriture de {} : {}", tmp.display(), e))?;
    std::fs::rename(&tmp, &json).map_err(|e| e.to_string())
}

pub fn missing_templates(ws: &PathBuf) -> Vec<String> {
    let data = ws.join(".data");
    let mut out = Vec::new();
    for name in [
        "CR_COMPAS.odt",
        "suivi_T1.odt",
        "suivi_T2.odt",
        "RDV.odt",
        "PP.odt",
        "PI.odt",
        "notes.odp",
        "pdf_vide.pdf",
        "contrat_accompagnement.pdf",
        "contrat_accompagnement_T1.pdf",
        "synthese_attendus.pdf",
    ] {
        if !data.join(name).exists() {
            out.push(name.to_string());
        }
    }
    out
}

fn init_info(state: &AppState) -> InitInfo {
    let ws = state.workspace.lock().unwrap().clone();
    match ws {
        Some(ws) => InitInfo {
            workspace: Some(ws.to_string_lossy().to_string()),
            db: state.db.lock().unwrap().clone(),
            missing_templates: missing_templates(&ws),
        },
        None => InitInfo {
            workspace: None,
            db: Database::default(),
            missing_templates: Vec::new(),
        },
    }
}

pub fn load_workspace(app: &AppHandle, state: &AppState, ws: PathBuf) -> Result<InitInfo, String> {
    if !ws.exists() {
        return Err(format!("Le dossier {} n'existe pas", ws.display()));
    }
    let db = load_db(&ws)?;
    write_workspace_setting(app, &ws)?;
    *state.workspace.lock().unwrap() = Some(ws);
    *state.db.lock().unwrap() = db;
    Ok(init_info(state))
}

fn with_ws<T>(state: &AppState, f: impl FnOnce(&PathBuf) -> Result<T, String>) -> Result<T, String> {
    let ws = state.workspace.lock().unwrap().clone().ok_or("Aucun dossier de travail sélectionné")?;
    let res = f(&ws);
    if res.is_ok() {
        let db = state.db.lock().unwrap().clone();
        save_db(&ws, &db)?;
    }
    res
}

#[tauri::command]
pub fn init(state: tauri::State<AppState>, app: AppHandle) -> Result<InitInfo, String> {
    // on supprime tous les fichiers temporaires existants
    let tmp_dir = std::env::temp_dir().join("aa_suivis");
    let _ = std::fs::remove_dir_all(tmp_dir);

    // on charge l'espace de travail
    if let Some(ws) = read_workspace_setting(&app) {
        if ws.exists() {
            let db = load_db(&ws)?;
            *state.workspace.lock().unwrap() = Some(ws);
            *state.db.lock().unwrap() = db;
        }
    }
    Ok(init_info(&state))
}

#[tauri::command]
pub fn choose_workspace(app: AppHandle, state: tauri::State<AppState>) -> Result<InitInfo, String> {
    let dir = rfd::FileDialog::new()
        .set_title("Choisir le dossier contenant TABLEAU.odt et .data")
        .pick_folder()
        .ok_or("Aucun dossier sélectionné")?;
    load_workspace(&app, &state, dir)
}

#[tauri::command]
pub fn get_db(state: tauri::State<AppState>) -> Database {
    state.db.lock().unwrap().clone()
}

#[tauri::command]
pub fn save_prefs(state: tauri::State<AppState>, prefs: Prefs) -> Result<(), String> {
    if prefs.formateur.trim().is_empty() {
        return Err("Merci d'entrer un nom valide pour le formateur.".to_string());
    }
    with_ws(&state, |_| {
        state.db.lock().unwrap().prefs = prefs;
        Ok(())
    })
}

#[tauri::command]
pub fn save_mail(state: tauri::State<AppState>, name: String, content: String) -> Result<(), String> {
    if !name.starts_with("mail_") {
        return Err("Nom de modèle invalide".to_string());
    }
    with_ws(&state, |_| {
        state.db.lock().unwrap().mails.insert(name, content);
        Ok(())
    })
}

#[tauri::command]
pub fn pe_add(state: tauri::State<AppState>, pe: Enseignant) -> Result<(), String> {
    let mut pe = pe;
    pe.nom = pe.nom.trim().to_uppercase().replace('|', "_");
    pe.prenom = pe.prenom.trim().replace('|', "_");
    if pe.nom.is_empty() || pe.prenom.is_empty() || pe.mail.trim().is_empty() || pe.statut.trim().is_empty() || pe.circo.trim().is_empty() {
        return Err("Tous les champs doivent être remplis !".to_string());
    }
    if pe.jours.len() != 4 {
        pe.jours.resize(4, String::new());
    }
    if pe.notes.is_empty() {
        pe.notes = "infos : ".to_string();
    }
    with_ws(&state, |_| {
        let mut db = state.db.lock().unwrap();
        if db.enseignants.iter().any(|e| e.id() == pe.id()) {
            return Err(format!("{} existe déjà dans la liste", pe.id()));
        }
        db.enseignants.push(pe);
        db.enseignants.sort_by(|a, b| a.nom.cmp(&b.nom).then(a.prenom.cmp(&b.prenom)));
        Ok(())
    })
}

#[tauri::command]
pub fn pe_edit(state: tauri::State<AppState>, id: String, pe: Enseignant) -> Result<(), String> {
    let mut pe = pe;
    pe.nom = pe.nom.trim().to_uppercase().replace('|', "_");
    pe.prenom = pe.prenom.trim().replace('|', "_");
    if pe.nom.is_empty() || pe.prenom.is_empty() || pe.mail.trim().is_empty() || pe.statut.trim().is_empty() || pe.circo.trim().is_empty() {
        return Err("Tous les champs doivent être remplis !".to_string());
    }
    with_ws(&state, |ws| {
        let mut db = state.db.lock().unwrap();
        let pos = db
            .enseignants
            .iter()
            .position(|e| e.id() == id)
            .ok_or_else(|| format!("Impossible de trouver l'enseignant : {}", id))?;
        if db.enseignants.iter().enumerate().any(|(i, e)| i != pos && e.id() == pe.id()) {
            return Err(format!("{} existe déjà dans la liste", pe.id()));
        }
        let old_id = id;
        let new_id = pe.id();
        db.enseignants[pos] = pe;
        db.enseignants.sort_by(|a, b| a.nom.cmp(&b.nom).then(a.prenom.cmp(&b.prenom)));

        if old_id != new_id {
            let old_dir = ws.join(&old_id);
            if old_dir.exists() {
                for entry in std::fs::read_dir(&old_dir).map_err(|e| e.to_string())?.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    let new_name = name.replace(&old_id, &new_id);
                    if new_name != name {
                        std::fs::rename(entry.path(), old_dir.join(&new_name))
                            .map_err(|e| format!("Renommage de {} : {}", name, e))?;
                    }
                }
                std::fs::rename(&old_dir, ws.join(&new_id)).map_err(|e| format!("Renommage du dossier : {}", e))?;
            }
        }
        Ok(())
    })
}

#[tauri::command]
pub fn pe_delete(state: tauri::State<AppState>, id: String) -> Result<(), String> {
    with_ws(&state, |ws| {
        let mut db = state.db.lock().unwrap();
        let pos = db
            .enseignants
            .iter()
            .position(|e| e.id() == id)
            .ok_or_else(|| format!("Impossible de trouver l'enseignant : {}", id))?;
        db.enseignants.remove(pos);
        let dir = ws.join(&id);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(|e| format!("Suppression du dossier {} : {}", dir.display(), e))?;
        }
        Ok(())
    })
}

#[tauri::command]
pub fn pe_set_notes(state: tauri::State<AppState>, id: String, notes: String) -> Result<(), String> {
    with_ws(&state, |_| {
        let mut db = state.db.lock().unwrap();
        let pe = db
            .enseignants
            .iter_mut()
            .find(|e| e.id() == id)
            .ok_or_else(|| format!("Impossible de trouver l'enseignant : {}", id))?;
        pe.notes = notes;
        Ok(())
    })
}

#[tauri::command]
pub fn visite_add(state: tauri::State<AppState>, pe_id: String, visite: Visite) -> Result<Vec<String>, String> {
    let mut visite = visite;
    visite.date = visite.date.trim().to_string();
    visite.numero = visite.numero.trim().replace('|', "_");
    visite.ecole = visite.ecole.trim().replace('|', "_");
    visite.classe = visite.classe.trim().replace('|', "_");
    visite.axe1 = visite.axe1.trim().replace('|', "_");
    visite.axe2 = visite.axe2.trim().replace('|', "_");
    if visite.kind == "visite" && visite.numero.is_empty() {
        return Err("Le numéro de visite ne peut pas être vide".to_string());
    }
    if docs::date_ymd(&visite.date).is_empty() {
        return Err("La date doit être au format JJ/MM/AAAA".to_string());
    }

    let mut created: Vec<String> = Vec::new();
    let with_notes = state.db.lock().unwrap().prefs.notes;
    with_ws(&state, |ws| {
        let mut db = state.db.lock().unwrap();
        let pe = db
            .enseignants
            .iter()
            .find(|e| e.id() == pe_id)
            .ok_or_else(|| format!("Impossible de trouver l'enseignant : {}", pe_id))?
            .clone();
        if pe.visites.iter().any(|v| v.token() == visite.token() && v.date == visite.date) {
            return Err("Une visite avec ce numéro existe déjà à cette date".to_string());
        }
        created = docs::create_visite_documents(ws, &pe, &visite, &db.prefs, with_notes)?;
        db.enseignants
            .iter_mut()
            .find(|e| e.id() == pe_id)
            .unwrap()
            .visites
            .push(visite);
        Ok(())
    })?;
    Ok(created)
}

#[tauri::command]
pub fn visite_edit(state: tauri::State<AppState>, pe_id: String, index: usize, visite: Visite) -> Result<(), String> {
    let mut visite = visite;
    visite.date = visite.date.trim().to_string();
    visite.numero = visite.numero.trim().replace('|', "_");
    visite.ecole = visite.ecole.trim().replace('|', "_");
    visite.classe = visite.classe.trim().replace('|', "_");
    visite.axe1 = visite.axe1.trim().replace('|', "_");
    visite.axe2 = visite.axe2.trim().replace('|', "_");
    if docs::date_ymd(&visite.date).is_empty() {
        return Err("La date doit être au format JJ/MM/AAAA".to_string());
    }
    with_ws(&state, |ws| {
        let mut db = state.db.lock().unwrap();
        let pe = db
            .enseignants
            .iter()
            .find(|e| e.id() == pe_id)
            .ok_or_else(|| format!("Impossible de trouver l'enseignant : {}", pe_id))?;
        let old = pe
            .visites
            .get(index)
            .cloned()
            .ok_or_else(|| format!("Impossible de trouver la visite n°{}", index))?;
        if old.token() != visite.token() || old.date != visite.date {
            docs::rename_visite_files(ws, pe_id.as_str(), &old, &visite)?;
        }
        db.enseignants
            .iter_mut()
            .find(|e| e.id() == pe_id)
            .unwrap()
            .visites[index] = visite;
        Ok(())
    })
}

#[tauri::command]
pub fn visite_delete(state: tauri::State<AppState>, pe_id: String, index: usize) -> Result<(), String> {
    with_ws(&state, |ws| {
        let mut db = state.db.lock().unwrap();
        let pe = db
            .enseignants
            .iter()
            .find(|e| e.id() == pe_id)
            .ok_or_else(|| format!("Impossible de trouver l'enseignant : {}", pe_id))?;
        let v = pe
            .visites
            .get(index)
            .cloned()
            .ok_or_else(|| format!("Impossible de trouver la visite n°{}", index))?;
        docs::delete_visite_files(ws, pe_id.as_str(), &v);
        db.enseignants
            .iter_mut()
            .find(|e| e.id() == pe_id)
            .unwrap()
            .visites
            .remove(index);
        Ok(())
    })
}

#[tauri::command]
pub fn visite_file(state: tauri::State<AppState>, pe_id: String, index: usize, kind: String) -> Result<String, String> {
    let ws = state.workspace.lock().unwrap().clone().ok_or("Aucun dossier de travail")?;
    let db = state.db.lock().unwrap();
    let pe = db
        .enseignants
        .iter()
        .find(|e| e.id() == pe_id)
        .ok_or_else(|| format!("Impossible de trouver l'enseignant : {}", pe_id))?;
    let v = pe
        .visites
        .get(index)
        .ok_or_else(|| format!("Impossible de trouver la visite n°{}", index))?;
    let p = match kind.as_str() {
        "notes" => docs::notes_path(&ws, pe_id.as_str(), v),
        "pdf" => docs::pdf_path(&ws, pe_id.as_str(), v),
        _ => docs::cr_path(&ws, pe_id.as_str(), v),
    }
    .ok_or("Date de visite invalide")?;
    if !p.exists() {
        return Err(format!("Fichier introuvable : {}", p.display()));
    }
    Ok(p.to_string_lossy().to_string())
}

#[tauri::command]
pub fn mark_cr_sent(state: tauri::State<AppState>, pe_id: String, index: usize) -> Result<(), String> {
    with_ws(&state, |_| {
        let mut db = state.db.lock().unwrap();
        let pe = db
            .enseignants
            .iter_mut()
            .find(|e| e.id() == pe_id)
            .ok_or_else(|| format!("Impossible de trouver l'enseignant : {}", pe_id))?;
        let v = pe
            .visites
            .get_mut(index)
            .ok_or_else(|| format!("Impossible de trouver la visite n°{}", index))?;
        v.cr_envoye = true;
        Ok(())
    })
}

#[tauri::command]
pub fn prepare_mail(
    state: tauri::State<AppState>,
    pe_id: String,
    index: i64,
    kind: String,
    force: Option<bool>,
) -> Result<MailOutcome, String> {
    let ws = state.workspace.lock().unwrap().clone().ok_or("Aucun dossier de travail")?;
    let db = state.db.lock().unwrap();
    let pe = db
        .enseignants
        .iter()
        .find(|e| e.id() == pe_id)
        .ok_or_else(|| format!("Impossible de trouver l'enseignant : {}", pe_id))?
        .clone();
    let v = if index >= 0 { pe.visites.get(index as usize).cloned() } else { None };
    mail::prepare(&ws, &db, &pe, v.as_ref(), &kind, force.unwrap_or(false))
}

#[tauri::command]
pub fn open_path(app: AppHandle, path: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_path(&path, None::<&str>).map_err(|e| format!("Impossible d'ouvrir {} : {}", path, e))
}

#[tauri::command]
pub fn import_csv(state: tauri::State<AppState>, path: String) -> Result<usize, String> {
    let p = PathBuf::from(&path);
    if !p.exists() {
        return Err(format!("Fichier introuvable : {}", path));
    }
    let mut added = 0;
    with_ws(&state, |ws| {
        let mut db = state.db.lock().unwrap();
        added = legacy::import_csv(ws, &mut db, &p)?;
        Ok(())
    })?;
    Ok(added)
}

#[tauri::command]
pub fn reimport_legacy(_app: AppHandle, state: tauri::State<AppState>) -> Result<InitInfo, String> {
    let ws = state.workspace.lock().unwrap().clone().ok_or("Aucun dossier de travail")?;
    let db = legacy::import_legacy(&ws)?;
    *state.db.lock().unwrap() = db;
    save_db(&ws, &state.db.lock().unwrap())?;
    Ok(init_info(&state))
}

#[tauri::command]
pub fn pick_file() -> Option<String> {
    rfd::FileDialog::new()
        .set_title("Choisir le fichier CSV à importer")
        .add_filter("CSV", &["csv", "txt"])
        .pick_file()
        .map(|p| p.to_string_lossy().to_string())
}

pub fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let state = AppState::new();
    if let Some(ws) = read_workspace_setting(&app.handle()) {
        if ws.exists() {
            if let Ok(db) = load_db(&ws) {
                *state.workspace.lock().unwrap() = Some(ws);
                *state.db.lock().unwrap() = db;
            }
        }
    }
    app.manage(state);
    Ok(())
}
