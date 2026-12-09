use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Prefs {
    #[serde(default)]
    pub formateur: String,
    #[serde(default)]
    pub notes: bool,
    #[serde(default)]
    pub marianne: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Visite {
    pub kind: String,
    pub numero: String,
    pub date: String,
    pub ecole: String,
    pub classe: String,
    pub axe1: String,
    pub axe2: String,
    #[serde(default)]
    pub axe3: String,
    #[serde(default)]
    pub axe4: String,
    #[serde(default)]
    pub cr_envoye: bool,
}

impl Visite {
    pub fn token(&self) -> String {
        match self.kind.as_str() {
            "rdv" => "__RDV__".to_string(),
            "pp" => "__PP__".to_string(),
            "pi" => "__PI__".to_string(),
            _ => self.numero.clone(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Enseignant {
    #[serde(default)]
    pub nom: String,
    #[serde(default)]
    pub prenom: String,
    #[serde(default)]
    pub genre: String,
    #[serde(default)]
    pub statut: String,
    #[serde(default)]
    pub mail: String,
    #[serde(default)]
    pub circo: String,
    #[serde(default)]
    pub jours: Vec<String>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub visites: Vec<Visite>,
}

impl Enseignant {
    pub fn id(&self) -> String {
        format!("{}_{}", self.nom, self.prenom).replace(' ', "_")
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Database {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub prefs: Prefs,
    #[serde(default)]
    pub mails: BTreeMap<String, String>,
    #[serde(default)]
    pub enseignants: Vec<Enseignant>,
}

pub fn nettoie(tx: &str) -> String {
    let mut out = tx.trim().to_string();
    for c in ['\\', '/', ':', '*', '?', '"', '<', '>', '|'] {
        out = out.replace(c, "_");
    }
    out
}
