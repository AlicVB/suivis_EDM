use crate::model::{Enseignant, Prefs, Visite};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

pub fn data_dir(ws: &Path) -> PathBuf {
    ws.join(".data")
}

pub fn pe_dir(ws: &Path, id: &str) -> PathBuf {
    ws.join(id)
}

pub fn date_ymd(dte: &str) -> String {
    let parts: Vec<&str> = dte.split('/').collect();
    if parts.len() != 3 {
        return String::new();
    }
    let (j, m, a) = (parts[0], parts[1], parts[2]);
    if a.len() < 2 || j.len() != 2 || m.len() != 2 {
        return String::new();
    }
    format!("{}-{}-{}", &a[a.len() - 2..], m, j)
}

pub fn visite_stem(ws: &Path, id: &str, v: &Visite) -> Option<PathBuf> {
    let ymd = date_ymd(&v.date);
    if ymd.is_empty() || v.token().is_empty() {
        return None;
    }
    Some(pe_dir(ws, id).join(format!(
        "{}_{}_visite_{}",
        ymd,
        id,
        v.token()
    )))
}

pub fn cr_path(ws: &Path, id: &str, v: &Visite) -> Option<PathBuf> {
    visite_stem(ws, id, v).map(|p| p.with_file_name(format!("{}_CR.odt", p.file_name().unwrap().to_string_lossy())))
}

pub fn notes_path(ws: &Path, id: &str, v: &Visite) -> Option<PathBuf> {
    visite_stem(ws, id, v).map(|p| p.with_file_name(format!("{}_NOTES.odp", p.file_name().unwrap().to_string_lossy())))
}

pub fn pdf_path(ws: &Path, id: &str, v: &Visite) -> Option<PathBuf> {
    visite_stem(ws, id, v).map(|p| p.with_file_name(format!("{}_CR.pdf", p.file_name().unwrap().to_string_lossy())))
}

pub fn cr_template(statut: &str, kind: &str) -> &'static str {
    match kind {
        "rdv" => "RDV.odt",
        "pp" => "PP.odt",
        "pi" => "PI.odt",
        _ => match statut {
            "T0" => "CR_COMPAS.odt",
            "T1" | "CT1" => "suivi_T1.odt",
            _ => "suivi_T2.odt",
        },
    }
}

pub fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub fn values(pe: &Enseignant, v: Option<&Visite>, prefs: &Prefs) -> BTreeMap<String, String> {
    let mut m: BTreeMap<String, String> = BTreeMap::new();
    let mut put = |k: &str, val: &str| {
        m.insert(k.to_string(), val.to_string());
    };
    put("XX_genre", &pe.genre);
    put("XX_prenom", &pe.prenom);
    put("XX_nom", &pe.nom);
    put("XX_statut", &pe.statut);
    put("XX_mail", &pe.mail);
    put("XX_circo", &pe.circo);
    put("XX_formateur", &prefs.formateur);
    if let Some(v) = v {
        put("XX_visite_numero", &v.token());
        put("XX_visite_date", &v.date);
        put("XX_visite_ecole", &v.ecole);
        put("XX_visite_classe", &v.classe);
        put("XX_axe1", &v.axe1);
        put("XX_axe2", &v.axe2);
    }
    m
}

pub fn fill_odt(template: &Path, dest: &Path, values: &BTreeMap<String, String>) -> Result<(), String> {
    let f = std::fs::File::open(template).map_err(|e| format!("Impossible d'ouvrir le modèle {} : {}", template.display(), e))?;
    let mut zip = zip::ZipArchive::new(f).map_err(|e| format!("Modèle {} illisible : {}", template.display(), e))?;
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let out = std::fs::File::create(dest).map_err(|e| format!("Impossible de créer {} : {}", dest.display(), e))?;
    let mut w = zip::ZipWriter::new(out);
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().to_string();
        let opts = zip::write::SimpleFileOptions::default().compression_method(entry.compression());
        w.start_file(name.as_str(), opts.clone()).map_err(|e| format!("Erreur d'écriture ODT ({}): {}", name, e))?;
        if name == "content.xml" || name == "styles.xml" {
            let mut s = String::new();
            entry.read_to_string(&mut s).map_err(|e| e.to_string())?;
            for (k, v) in values {
                s = s.replace(k.as_str(), &xml_escape(v));
            }
            std::io::Write::write_all(&mut w, s.as_bytes()).map_err(|e| e.to_string())?;
        } else {
            std::io::copy(&mut entry, &mut w).map_err(|e| e.to_string())?;
        }
    }
    w.finish().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn create_visite_documents(
    ws: &Path,
    pe: &Enseignant,
    v: &Visite,
    prefs: &Prefs,
    with_notes: bool,
) -> Result<Vec<String>, String> {
    let id = pe.id();
    let dir = pe_dir(ws, &id);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Impossible de créer le dossier {} : {}", dir.display(), e))?;
    let stem = visite_stem(ws, &id, v).ok_or("Date de visite invalide")?;
    let stem = stem.file_name().unwrap().to_string_lossy().to_string();

    let mut created = Vec::new();

    let tpl = data_dir(ws).join(cr_template(&pe.statut, &v.kind));
    if !tpl.exists() {
        return Err(format!("Modèle de CR manquant : {}", tpl.display()));
    }
    let cr = dir.join(format!("{}_CR.odt", stem));
    fill_odt(&tpl, &cr, &values(pe, Some(v), prefs))?;
    created.push(cr.to_string_lossy().to_string());

    if with_notes && v.kind == "visite" {
        let notes_tpl = data_dir(ws).join("notes.odp");
        if notes_tpl.exists() {
            let notes = dir.join(format!("{}_NOTES.odp", stem));
            std::fs::copy(&notes_tpl, &notes).map_err(|e| format!("Copie du modèle de notes : {}", e))?;
            created.push(notes.to_string_lossy().to_string());
        }
    }

    let pdf_tpl = data_dir(ws).join("pdf_vide.pdf");
    if pdf_tpl.exists() {
        let pdf = dir.join(format!("{}_CR.pdf", stem));
        std::fs::copy(&pdf_tpl, &pdf).map_err(|e| format!("Copie du PDF vide : {}", e))?;
        created.push(pdf.to_string_lossy().to_string());
    }

    Ok(created)
}

pub fn rename_visite_files(ws: &Path, id: &str, old: &Visite, new: &Visite) -> Result<(), String> {
    let old_stem = visite_stem(ws, id, old).map(|p| p.file_name().unwrap().to_string_lossy().to_string());
    let new_stem = visite_stem(ws, id, new).map(|p| p.file_name().unwrap().to_string_lossy().to_string());
    let (Some(old_stem), Some(new_stem)) = (old_stem, new_stem) else {
        return Err("Date de visite invalide".to_string());
    };
    if old_stem == new_stem {
        return Ok(());
    }
    let dir = pe_dir(ws, id);
    for suffix in ["_CR.odt", "_NOTES.odp", "_CR.pdf"] {
        let from = dir.join(format!("{}{}", old_stem, suffix));
        if from.exists() {
            let to = dir.join(format!("{}{}", new_stem, suffix));
            std::fs::rename(&from, &to).map_err(|e| format!("Renommage de {} : {}", from.display(), e))?;
        }
    }
    Ok(())
}

pub fn delete_visite_files(ws: &Path, id: &str, v: &Visite) {
    if let Some(stem) = visite_stem(ws, id, v).map(|p| p.file_name().unwrap().to_string_lossy().to_string()) {
        let dir = pe_dir(ws, id);
        for suffix in ["_CR.odt", "_NOTES.odp", "_CR.pdf"] {
            let p = dir.join(format!("{}{}", stem, suffix));
            let _ = std::fs::remove_file(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn make_template(path: &Path) {
        let f = std::fs::File::create(path).unwrap();
        let mut w = zip::ZipWriter::new(f);
        w.start_file("content.xml", zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(b"<doc>Nom : XX_nom / Date : XX_visite_date / &amp; reste</doc>").unwrap();
        w.start_file("styles.xml", zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(b"<st>XX_prenom</st>").unwrap();
        w.finish().unwrap();
    }

    #[test]
    fn fill_odt_replaces_tokens() {
        let dir = std::env::temp_dir().join(format!("suivis_docs_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tpl = dir.join("tpl.odt");
        make_template(&tpl);
        let dest = dir.join("out.odt");
        let mut vals = BTreeMap::new();
        vals.insert("XX_nom".to_string(), "MARTIN & Fils".to_string());
        vals.insert("XX_visite_date".to_string(), "05/02/2026".to_string());
        vals.insert("XX_prenom".to_string(), "Léa <A>".to_string());
        fill_odt(&tpl, &dest, &vals).unwrap();

        let f = std::fs::File::open(&dest).unwrap();
        let mut z = zip::ZipArchive::new(f).unwrap();
        let mut content = String::new();
        use std::io::Read;
        z.by_name("content.xml").unwrap().read_to_string(&mut content).unwrap();
        assert_eq!(content, "<doc>Nom : MARTIN &amp; Fils / Date : 05/02/2026 / &amp; reste</doc>");
        let mut styles = String::new();
        z.by_name("styles.xml").unwrap().read_to_string(&mut styles).unwrap();
        assert_eq!(styles, "<st>Léa &lt;A&gt;</st>");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn date_ymd_formats() {
        assert_eq!(date_ymd("05/02/2026"), "26-02-05");
        assert_eq!(date_ymd("05/02/26"), "26-02-05");
        assert_eq!(date_ymd("5/2/2026"), "");
        assert_eq!(date_ymd("invalide"), "");
    }

    #[test]
    fn visite_paths_match_legacy_naming() {
        let ws = Path::new("/tmp/ws");
        let v = Visite {
            kind: "visite".to_string(),
            numero: "2".to_string(),
            date: "05/02/2026".to_string(),
            ecole: String::new(),
            classe: String::new(),
            axe1: String::new(),
            axe2: String::new(),
            axe3: String::new(),
            axe4: String::new(),
            cr_envoye: false,
        };
        assert_eq!(
            cr_path(ws, "MARTIN_Léa", &v).unwrap(),
            Path::new("/tmp/ws/MARTIN_Léa/26-02-05_MARTIN_Léa_visite_2_CR.odt")
        );
        assert_eq!(
            pdf_path(ws, "MARTIN_Léa", &v).unwrap(),
            Path::new("/tmp/ws/MARTIN_Léa/26-02-05_MARTIN_Léa_visite_2_CR.pdf")
        );
        let rdv = Visite { kind: "rdv".to_string(), numero: String::new(), ..v };
        assert_eq!(
            cr_path(ws, "MARTIN_Léa", &rdv).unwrap(),
            Path::new("/tmp/ws/MARTIN_Léa/26-02-05_MARTIN_Léa_visite___RDV___CR.odt")
        );
    }
}
