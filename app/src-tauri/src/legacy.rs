use crate::model::{nettoie, Database, Enseignant, Visite};
use std::path::Path;

fn decode_notes(tx: &str) -> String {
    tx.replace('Ħ', "|").replace('Ł', "\n").replace('Ŋ', "")
}

fn read_lines(p: &Path) -> Vec<String> {
    match std::fs::read_to_string(p) {
        Ok(s) => s
            .lines()
            .map(|l| l.trim_end_matches(['\r', '\n']).trim().to_string())
            .filter(|l| !l.is_empty())
            .collect(),
        Err(_) => Vec::new(),
    }
}

pub fn import_legacy(ws: &Path) -> Result<Database, String> {
    let data = ws.join(".data");
    if !data.exists() {
        return Err(format!("Dossier {} introuvable", data.display()));
    }

    let mut db = Database::default();
    db.version = 1;

    let prefs_lines = read_lines(&data.join("prefs.txt"));
    if prefs_lines.len() > 0 {
        db.prefs.formateur = prefs_lines[0].clone();
    }
    if prefs_lines.len() > 1 {
        db.prefs.notes = prefs_lines[1].trim() == "1";
    }
    if prefs_lines.len() > 2 {
        db.prefs.marianne = prefs_lines[2].trim() == "1";
    }

    for name in ["mail_cr.txt", "mail_annonce.txt", "mail_annonce_0.txt"] {
        let p = data.join(name);
        if p.exists() {
            if let Ok(s) = std::fs::read_to_string(&p) {
                db.mails.insert(name.trim_end_matches(".txt").to_string(), s);
            }
        }
    }

    for line in read_lines(&data.join("suivis.txt")) {
        let vals: Vec<&str> = line.split('|').collect();
        if vals.len() < 8 {
            continue;
        }
        let nom = nettoie(vals[0]).to_uppercase();
        let prenom = nettoie(vals[1]);
        let mut jours: Vec<String> = vals
            .get(5)
            .unwrap_or(&"")
            .split(',')
            .map(|j| j.trim().to_string())
            .collect();
        jours.resize(4, String::new());

        let mut pe = Enseignant {
            nom,
            prenom,
            genre: vals[2].trim().to_string(),
            statut: vals[3].trim().to_string(),
            mail: vals[4].trim().to_string(),
            circo: vals.get(6).unwrap_or(&"").trim().to_string(),
            jours,
            notes: decode_notes(vals.get(7).unwrap_or(&"")),
            visites: Vec::new(),
        };
        if pe.nom.is_empty() || pe.prenom.is_empty() {
            continue;
        }

        let mut i = 10;
        while i + 9 < vals.len() {
            let token = vals[i].trim();
            let kind = match token {
                "__RDV__" => "rdv",
                "__PP__" => "pp",
                "__PI__" => "pi",
                _ => "visite",
            };
            pe.visites.push(Visite {
                kind: kind.to_string(),
                numero: if kind == "visite" { token.to_string() } else { String::new() },
                date: vals[i + 1].trim().to_string(),
                ecole: vals[i + 2].trim().to_string(),
                classe: vals[i + 3].trim().to_string(),
                axe1: vals[i + 4].trim().to_string(),
                axe2: vals[i + 5].trim().to_string(),
                axe3: vals.get(i + 6).unwrap_or(&"").trim().to_string(),
                axe4: vals.get(i + 7).unwrap_or(&"").trim().to_string(),
                cr_envoye: vals[i + 9].trim() == "ok",
            });
            i += 10;
        }

        if !db.enseignants.iter().any(|e| e.id() == pe.id()) {
            db.enseignants.push(pe);
        }
    }

    db.enseignants.sort_by(|a, b| a.nom.cmp(&b.nom).then(a.prenom.cmp(&b.prenom)));
    Ok(db)
}

pub fn import_csv(ws: &Path, db: &mut Database, path: &Path) -> Result<usize, String> {
    let mut added = 0;
    for line in read_lines(path) {
        let vals: Vec<&str> = line.split(',').map(|v| v.trim()).collect();
        if vals.len() < 11 || vals[0] == "Circo" {
            continue;
        }
        let nom = nettoie(vals[1]).to_uppercase();
        let prenom = nettoie(vals[2]);
        if nom.is_empty() || prenom.is_empty() {
            continue;
        }
        let mut jours: Vec<String> = vals[7..11].iter().map(|j| j.replace(',', " ")).collect();
        jours.resize(4, String::new());
        let pe = Enseignant {
            nom,
            prenom,
            genre: if vals[3].eq_ignore_ascii_case("M.") { "M.".to_string() } else { "Mme".to_string() },
            statut: nettoie(vals[5]),
            mail: nettoie(vals[4]),
            circo: nettoie(vals[0]),
            jours,
            notes: "infos : ".to_string(),
            visites: Vec::new(),
        };
        if !db.enseignants.iter().any(|e| e.id() == pe.id()) {
            db.enseignants.push(pe);
            added += 1;
        }
    }
    db.enseignants.sort_by(|a, b| a.nom.cmp(&b.nom).then(a.prenom.cmp(&b.prenom)));
    let _ = ws;
    Ok(added)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn temp_ws(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("suivis_test_{}_{}", std::process::id(), name));
        let data = dir.join(".data");
        fs::create_dir_all(&data).unwrap();
        dir
    }

    #[test]
    fn import_legacy_parses_suivis() {
        let ws = temp_ws("import");
        let data = ws.join(".data");
        fs::write(
            data.join("prefs.txt"),
            "Mme DURAND\n1\n0\n",
        )
        .unwrap();
        fs::write(
            data.join("mail_cr.txt"),
            "XX_objet=CR de visite\nBonjour XX_genre XX_prenom XX_nom,",
        )
        .unwrap();
        let mut pe1 = "MARTIN|Léa|Mme|T1|lea.martin@ac-lyon.fr|lundi,mardi,,|Lyon Est|infos : Łpremière ligneĦok|||".to_string();
        pe1.push_str(&format!(
            "1|05/02/2026|École A|CM1|axe 1|axe 2||||ok"
        ));
        fs::write(data.join("suivis.txt"), pe1).unwrap();

        let db = import_legacy(&ws).unwrap();
        assert_eq!(db.prefs.formateur, "Mme DURAND");
        assert!(db.prefs.notes);
        assert_eq!(db.mails.get("mail_cr").unwrap(), "XX_objet=CR de visite\nBonjour XX_genre XX_prenom XX_nom,");
        assert_eq!(db.enseignants.len(), 1);
        let pe = &db.enseignants[0];
        assert_eq!(pe.nom, "MARTIN");
        assert_eq!(pe.id(), "MARTIN_Léa");
        assert_eq!(pe.jours[0], "lundi");
        assert_eq!(pe.jours[2], "");
        assert_eq!(pe.notes, "infos : \npremière ligne|ok");
        assert_eq!(pe.visites.len(), 1);
        let v = &pe.visites[0];
        assert_eq!(v.kind, "visite");
        assert_eq!(v.numero, "1");
        assert_eq!(v.date, "05/02/2026");
        assert!(v.cr_envoye);
        fs::remove_dir_all(&ws).ok();
    }

    #[test]
    fn import_csv_skips_header_and_dedups() {
        let ws = temp_ws("csv");
        let mut db = Database::default();
        let csv = ws.join("grist.csv");
        fs::write(
            &csv,
            "Circo,Nom,Prénom,Genre,Mail,Statut,TUTEUR,Lundi,Mardi,Jeudi,Vendredi\nLyon Est,MARTIN,Léa,Mme,lea@x.fr,T1,,lun,mar,,\nLyon Est,MARTIN,Léa,Mme,lea@x.fr,T1,,lun,mar,,\n",
        )
        .unwrap();
        let added = import_csv(&ws, &mut db, &csv).unwrap();
        assert_eq!(added, 1);
        assert_eq!(db.enseignants[0].circo, "Lyon Est");
        fs::remove_dir_all(&ws).ok();
    }
}
