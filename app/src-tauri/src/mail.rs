use crate::docs;
use crate::model::{Database, Enseignant, Visite};
use serde::Serialize;
use std::path::Path;

#[derive(Serialize, Clone)]
pub struct MailOutcome {
    pub status: String,
    pub pdf_path: Option<String>,
    pub warnings: Vec<String>,
}

fn strip_token(tx: &str, token: &str) -> String {
    tx.replace(&format!("\n{}", token), "")
        .replace(&format!("{}\n", token), "")
        .replace(token, "")
}

fn pdf_outdated(odt: &Path, pdf: &Path) -> bool {
    if !pdf.exists() {
        return true;
    }
    let Ok(pdf_meta) = std::fs::metadata(pdf) else { return true };
    if pdf_meta.len() < 10000 {
        return true;
    }
    let (Some(o), Some(p)) = (odt.metadata().ok().and_then(|m| m.modified().ok()), pdf_meta.modified().ok()) else {
        return false;
    };
    let Ok(o) = o.duration_since(std::time::UNIX_EPOCH) else { return false };
    let Ok(p) = p.duration_since(std::time::UNIX_EPOCH) else { return true };
    o > p + std::time::Duration::from_secs(90)
}

fn file_url(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    if s.starts_with('/') {
        format!("file://{}", s)
    } else {
        format!("file:///{}", s)
    }
}

fn find_thunderbird() -> String {
    for p in [
        "C:\\Program Files\\Mozilla Thunderbird\\thunderbird.exe",
        "C:\\Program Files (x86)\\Mozilla Thunderbird\\thunderbird.exe",
    ] {
        if Path::new(p).exists() {
            return p.to_string();
        }
    }
    "thunderbird".to_string()
}

pub fn prepare(
    ws: &Path,
    db: &Database,
    pe: &Enseignant,
    v: Option<&Visite>,
    kind: &str,
    force: bool,
) -> Result<MailOutcome, String> {
    let mut model = match kind {
        "cr" => "mail_cr".to_string(),
        _ => "mail_annonce".to_string(),
    };
    if kind != "cr" && v.is_none() && pe.statut != "T0" {
        model = format!("{}_0", model);
    }

    let mut warnings: Vec<String> = Vec::new();
    let body = match db.mails.get(&model) {
        Some(s) if !s.trim().is_empty() => s.clone(),
        _ => {
            let p = docs::data_dir(ws).join(format!("{}.txt", model));
            std::fs::read_to_string(&p).map_err(|_| format!("Modèle de mail introuvable : {}. Ajoutez-le dans les réglages ou le dossier .data.", model))?
        }
    };

    let mut tx = body;
    let vals = docs::values(pe, v, &db.prefs);
    for (k, val) in &vals {
        tx = tx.replace(k.as_str(), val);
    }
    if let Some(v) = v {
        tx = tx.replace("XX_visite_axe3", &v.axe3);
        tx = tx.replace("XX_visite_axe4", &v.axe4);
    }

    let mut attach = String::new();

    if tx.contains("XX_joindre_cr") && v.is_some() {
        let v = v.unwrap();
        let odt = docs::cr_path(ws, &pe.id(), v).ok_or("Date de visite invalide")?;
        let pdf = odt.with_extension("pdf");
        if !force && pdf_outdated(&odt, &pdf) {
            return Ok(MailOutcome {
                status: "pdf_outdated".to_string(),
                pdf_path: Some(pdf.to_string_lossy().to_string()),
                warnings,
            });
        }
        attach.push_str(&pdf.to_string_lossy());
        attach.push(',');
        tx = strip_token(&tx, "XX_joindre_cr");
    }

    if tx.contains("XX_joindre_contrat") {
        let name = if pe.statut == "T1" || pe.statut == "CT1" {
            "contrat_accompagnement_T1.pdf"
        } else {
            "contrat_accompagnement.pdf"
        };
        let p = docs::data_dir(ws).join(name);
        if p.exists() {
            attach.push_str(&p.to_string_lossy());
            attach.push(',');
        } else {
            warnings.push(format!("Pièce jointe manquante : {}", p.display()));
        }
        tx = strip_token(&tx, "XX_joindre_contrat");
    }

    if tx.contains("XX_joindre_attendus") {
        let p = docs::data_dir(ws).join("synthese_attendus.pdf");
        if p.exists() {
            attach.push_str(&p.to_string_lossy());
            attach.push(',');
        } else {
            warnings.push(format!("Pièce jointe manquante : {}", p.display()));
        }
        tx = strip_token(&tx, "XX_joindre_attendus");
    }
    if attach.ends_with(',') {
        attach.pop();
    }

    let objet = tx
        .find("XX_objet=")
        .map(|i| {
            let rest = &tx[i + 9..];
            let end = rest.find('\n').unwrap_or(rest.len());
            rest[..end].trim().to_string()
        })
        .unwrap_or_default();
    if !objet.is_empty() {
        tx = tx.replace(&format!("XX_objet={}", objet), "");
    }
    tx = tx.trim().to_string();

    let tmp_dir = std::env::temp_dir().join("aa_suivis");
    std::fs::create_dir_all(&tmp_dir).map_err(|e| e.to_string())?;
    let mut n = 1;
    while tmp_dir.join(format!("{}.txt", n)).exists() {
        n += 1;
    }
    let tmp = tmp_dir.join(format!("{}.txt", n));
    std::fs::write(&tmp, &tx).map_err(|e| e.to_string())?;

    let compose = format!(
        "to={},subject='{}',message='{}',attachment='{}'",
        pe.mail,
        objet,
        file_url(&tmp),
        attach
    );

    let tb = find_thunderbird();
    std::process::Command::new(tb)
        .arg("--compose")
        .arg(&compose)
        .spawn()
        .map_err(|e| format!("Impossible de lancer Thunderbird : {}. Vérifiez qu'il est installé.", e))?;

    let _ = std::fs::remove_file(&tmp);

    Ok(MailOutcome {
        status: "sent".to_string(),
        pdf_path: None,
        warnings,
    })
}
