const { invoke } = window.__TAURI__.core;

let db = null;
let workspace = null;
let missingTemplates = [];

const $ = (sel) => document.querySelector(sel);
const $$ = (sel) => document.querySelectorAll(sel);

function toast(msg, isError = false) {
  const t = $("#toast");
  t.textContent = msg;
  t.classList.toggle("error", isError);
  t.classList.remove("hidden");
  clearTimeout(t._timer);
  t._timer = setTimeout(() => t.classList.add("hidden"), isError ? 6000 : 3000);
}

async function run(promise) {
  try {
    return await promise;
  } catch (e) {
    toast(String(e), true);
    throw e;
  }
}

function isoToFr(iso) {
  if (!iso) return "";
  const [a, m, j] = iso.split("-");
  return `${j}/${m}/${a}`;
}

function frToIso(fr) {
  if (!fr) return "";
  const p = fr.split("/");
  if (p.length !== 3) return "";
  return `${p[2].padStart(4, "0")}-${p[1]}-${p[0]}`;
}

function nextNumero(pe) {
  let max = 0;
  for (const v of pe.visites) {
    const n = parseInt(v.numero, 10);
    if (v.kind === "visite" && Number.isInteger(n) && n > max) max = n;
  }
  return String(max + 1);
}

function peIdOf(pe) {
  return `${pe.nom}_${pe.prenom}`.replace(/ /g, "_");
}

function visiteLabel(v) {
  if (v.kind === "rdv") return "RDV péda";
  if (v.kind === "pp") return "PP";
  if (v.kind === "pi") return "PI";
  return "visite " + v.numero;
}

function visiteInfo(v) {
  const bits = [v.ecole, v.classe].filter((b) => b && b !== "__RDV__");
  const axes = [v.axe1, v.axe2].filter((b) => b);
  return `    École : ${bits[0] || "-"}\n    Classe : ${bits[1] || "-"}\n` +
    (axes.length ? `    Axe 1 : ${axes[0]}\n` + (axes[1] ? `    Axe 2 : ${axes[1]}` : "") : "");
}

function render() {
  if (!workspace) {
    $("#onboarding").classList.remove("hidden");
    $("#app").classList.add("hidden");
    return;
  }
  $("#onboarding").classList.add("hidden");
  $("#app").classList.remove("hidden");
  $("#header-info").textContent = workspace + (db.prefs.formateur ? `  —  Formateur : ${db.prefs.formateur}` : "");

  const warns = $("#warnings");
  warns.innerHTML = "";
  if (missingTemplates.length) {
    const d = document.createElement("div");
    d.className = "warn";
    d.innerHTML = `<strong>Modèles manquants</strong> dans <code>${escapeHtml(workspace)}/.data/</code> : ${missingTemplates.map(escapeHtml).join(", ")}. La création de certaines visites ou de mails échouera tant qu'ils ne seront pas présents.`;
    warns.appendChild(d);
  }

  const cards = $("#cards");
  cards.innerHTML = "";
  $("#empty").classList.toggle("hidden", db.enseignants.length > 0);

  const circos = [...new Set(db.enseignants.map((e) => e.circo).filter(Boolean))].sort();
  $("#circo-list").innerHTML = circos.map((c) => `<option value="${escapeHtml(c)}">`).join("");

  for (const pe of db.enseignants) {
    cards.appendChild(renderCard(pe));
  }
}

function escapeHtml(s) {
  return String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
}

function renderCard(pe) {
  const idx = db.enseignants.indexOf(pe);
  const el = document.createElement("section");
  el.className = "card";
  el.innerHTML = `
    <div class="card-head">
      <h2>${escapeHtml(pe.nom)} ${escapeHtml(pe.prenom)} <small>(${escapeHtml(pe.statut)})</small></h2>
      <span class="circo">${escapeHtml(pe.circo)}</span>
    </div>
    <div class="days">
      <span>${escapeHtml(pe.jour(0))}</span><span>${escapeHtml(pe.jour(1))}</span>
      <span>${escapeHtml(pe.jour(2))}</span><span>${escapeHtml(pe.jour(3))}</span>
    </div>
    <div class="notes-wrap">
      <textarea data-notes="${idx}" rows="2" placeholder="Commentaires…"></textarea>
    </div>
    <div class="visites"></div>
    <div class="card-actions">
      <button class="primary small" data-act="visite-new" data-i="${idx}">+ Nouvelle visite</button>
      <button class="small" data-act="visite-annonce" data-i="${idx}" title="Préparer un mail pour annoncer une prochaine visite">✉ Annoncer</button>
      <button class="small" data-act="pe-edit" data-i="${idx}">✎ Modifier</button>
      <button class="small" data-act="pe-delete" data-i="${idx}">Supprimer</button>
    </div>`;

  const visites = el.querySelector(".visites");
  pe.visites.forEach((v, vi) => {
    const row = document.createElement("div");
    row.className = "visite-row";
    const canOpen = v.kind === "visite";
    row.innerHTML = `
      <span class="vlabel" title="${escapeHtml(visiteLabel(v) + " du " + v.date + "\n" + visiteInfo(v))}">
        <span class="vdate">${escapeHtml(v.date)}</span>${escapeHtml(visiteLabel(v))}
      </span>
      ${v.cr_envoye ? '<span class="sent">✓ CR envoyé</span>' : ""}
      <span class="vbtns">
        ${canOpen && db.prefs.notes ? '<button class="small" data-act="v-notes" data-i="' + idx + '" data-v="' + vi + '" title="Ouvrir le document de prise de notes">Notes</button>' : ""}
        <button class="small" data-act="v-cr" data-i="${idx}" data-v="${vi}" title="Ouvrir le compte-rendu modifiable">CR</button>
        <button class="small" data-act="v-pdf" data-i="${idx}" data-v="${vi}" title="Ouvrir le compte-rendu PDF">PDF</button>
        ${canOpen ? '<button class="small" data-act="v-mail" data-i="' + idx + '" data-v="' + vi + '" title="Préparer le mail pour envoyer le CR de visite">✉' + (v.cr_envoye ? "↻" : "") + "</button>" : ""}
        <button class="small" data-act="v-edit" data-i="${idx}" data-v="${vi}" title="Modifier la visite">✎</button>
        <button class="small" data-act="v-delete" data-i="${idx}" data-v="${vi}" title="Supprimer la visite">✕</button>
      </span>`;
    visites.appendChild(row);
  });

  const notes = el.querySelector("textarea[data-notes]");
  notes.value = pe.notes.startsWith("infos : ") ? pe.notes.slice(8) : pe.notes;
  notes.addEventListener("change", async () => {
    await run(invoke("pe_set_notes", { id: pe.id(), notes: "infos : " + notes.value }));
    db.enseignants[idx].notes = "infos : " + notes.value;
    toast("Commentaire enregistré");
  });

  return el;
}

async function refreshFromDb() {
  db = await invoke("get_db");
  render();
}

function confirmDlg(title, text) {
  return new Promise((resolve) => {
    $("#confirm-title").textContent = title;
    $("#confirm-text").textContent = text;
    const dlg = $("#dlg-confirm");
    const yes = $("#confirm-yes");
    const clone = yes.cloneNode(true);
    yes.replaceWith(clone);
    clone.addEventListener("click", () => resolve(true), { once: true });
    dlg.addEventListener("close", () => resolve(false), { once: true });
    dlg.showModal();
    dlg.querySelector(".cancel").onclick = () => dlg.close();
  });
}

function openPeForm(pe, id) {
  $("#pe-title").textContent = pe ? "Modifier un enseignant" : "Ajouter un enseignant";
  $("#pe-submit").textContent = pe ? "Modifier" : "Ajouter";
  $("#pe-id").value = pe ? id : "";
  $("#pe-nom").value = pe ? pe.nom : "";
  $("#pe-prenom").value = pe ? pe.prenom : "";
  $("#pe-m").checked = pe ? pe.genre === "M." : false;
  $("#pe-mme").checked = pe ? pe.genre !== "M." : true;
  $("#pe-statut").value = pe ? pe.statut : "T1";
  $("#pe-mail").value = pe ? pe.mail : "";
  $("#pe-circo").value = pe ? pe.circo : "";
  $("#pe-lundi").value = pe ? pe.jour(0) : "";
  $("#pe-mardi").value = pe ? pe.jour(1) : "";
  $("#pe-jeudi").value = pe ? pe.jour(2) : "";
  $("#pe-vendredi").value = pe ? pe.jour(3) : "";
  $("#pe-notes").value = pe ? (pe.notes.startsWith("infos : ") ? pe.notes.slice(8) : pe.notes) : "";
  $("#pe-error").classList.add("hidden");
  $("#dlg-pe").showModal();
  $("#dlg-pe .cancel").onclick = () => $("#dlg-pe").close();
}

async function submitPe(e) {
  e.preventDefault();
  const pe = {
    nom: $("#pe-nom").value,
    prenom: $("#pe-prenom").value,
    genre: $("#pe-m").checked ? "M." : "Mme",
    statut: $("#pe-statut").value,
    mail: $("#pe-mail").value.trim(),
    circo: $("#pe-circo").value.trim(),
    jours: [$("#pe-lundi").value, $("#pe-mardi").value, $("#pe-jeudi").value, $("#pe-vendredi").value],
    notes: "infos : " + $("#pe-notes").value,
    visites: [],
  };
  if (!pe.nom.trim() || !pe.prenom.trim() || !pe.mail || !pe.circo) {
    $("#pe-error").textContent = "Tous les champs doivent être remplis !";
    $("#pe-error").classList.remove("hidden");
    return;
  }
  const id = $("#pe-id").value;
  if (id) {
    const idx = db.enseignants.findIndex((x) => peIdOf(x) === id);
    if (idx >= 0) pe.visites = db.enseignants[idx].visites;
    await run(invoke("pe_edit", { id, pe }));
  } else {
    await run(invoke("pe_add", { pe }));
  }
  $("#dlg-pe").close();
  await refreshFromDb();
}

function openVisiteForm(peIdx, vIdx) {
  const pe = db.enseignants[peIdx];
  const edit = vIdx !== undefined && vIdx >= 0;
  const v = edit ? pe.visites[vIdx] : null;
  $("#visite-title").textContent = edit ? "Modifier une visite" : "Nouvelle visite";
  $("#visite-pe").value = peIdx;
  $("#visite-index").value = edit ? vIdx : -1;
  $("#visite-kind").value = v ? v.kind : "visite";
  $("#visite-kind").disabled = edit;
  $("#visite-numero").value = v ? (v.kind === "visite" ? v.numero : "") : nextNumero(pe);
  $("#visite-date").value = v ? frToIso(v.date) : new Date().toISOString().slice(0, 10);
  $("#visite-ecole").value = v ? v.ecole : "";
  $("#visite-classe").value = v ? v.classe : "";
  $("#visite-axe1").value = v ? v.axe1 : "";
  $("#visite-axe2").value = v ? v.axe2 : "";
  $("#visite-open-notes").checked = db.prefs.notes;
  $("#visite-open-cr").checked = !db.prefs.notes;
  $("#visite-error").classList.add("hidden");
  visiteKindChanged();
  $("#dlg-visite").showModal();
  $("#dlg-visite .cancel").onclick = () => $("#dlg-visite").close();
}

function visiteKindChanged() {
  const kind = $("#visite-kind").value;
  const edit = $("#visite-index").value !== "-1";
  const isVisite = kind === "visite";
  const isRdv = kind === "rdv";
  $("#visite-numero-label").style.display = isVisite ? "" : "none";
  $("#visite-ecole-label").style.display = isRdv ? "none" : "";
  $("#visite-classe-label").style.display = isRdv ? "none" : "";
  $("#visite-axe1-label").textContent = isRdv ? "Axe 1" : "École";
  $("#visite-axe1-label").style.display = isRdv ? "" : "none";
  $("#visite-axe2-label").style.display = isRdv ? "" : "none";
  $("#visite-open").style.display = isVisite && !edit ? "" : "none";
}

async function submitVisite(e) {
  e.preventDefault();
  const peIdx = parseInt($("#visite-pe").value, 10);
  const vIdx = parseInt($("#visite-index").value, 10);
  const kind = $("#visite-kind").value;
  const v = {
    kind,
    numero: kind === "visite" ? $("#visite-numero").value : "",
    date: isoToFr($("#visite-date").value),
    ecole: kind === "rdv" ? "" : $("#visite-ecole").value,
    classe: kind === "rdv" ? "" : $("#visite-classe").value,
    axe1: $("#visite-axe1").value,
    axe2: kind === "rdv" ? $("#visite-axe2").value : "",
    axe3: "",
    axe4: "",
    cr_envoye: false,
  };
  if (!v.date) {
    $("#visite-error").textContent = "La date doit être au format JJ/MM/AAAA";
    $("#visite-error").classList.remove("hidden");
    return;
  }
  if (kind === "visite" && !v.numero) {
    $("#visite-error").textContent = "Le numéro de visite ne peut pas être vide";
    $("#visite-error").classList.remove("hidden");
    return;
  }
  const pe = db.enseignants[peIdx];
  if (vIdx >= 0) {
    v.cr_envoye = pe.visites[vIdx].cr_envoye;
    await run(invoke("visite_edit", { peId: pe.id(), index: vIdx, visite: v }));
  } else {
    const created = await run(invoke("visite_add", { peId: pe.id(), visite: v }));
    for (const p of created) {
      if (($("#visite-open-notes").checked && p.endsWith("_NOTES.odp")) ||
          ($("#visite-open-cr").checked && p.endsWith("_CR.odt"))) {
        await invoke("open_path", { path: p });
      }
    }
  }
  $("#dlg-visite").close();
  await refreshFromDb();
}

async function sendMail(peIdx, vIdx, kind, force = false) {
  const pe = db.enseignants[peIdx];
  const res = await run(invoke("prepare_mail", {
    peId: pe.id(),
    index: vIdx,
    kind,
    force,
  }));
  if (res.status === "pdf_outdated") {
    $("#pdf-path").textContent = res.pdf_path || "";
    const dlg = $("#dlg-pdf");
    $("#pdf-open").onclick = async () => {
      await invoke("open_path", { path: res.pdf_path });
    };
    $("#pdf-cancel").onclick = () => dlg.close();
    dlg.addEventListener("close", () => {}, { once: true });
    dlg.querySelector("#pdf-force").onclick = async (e) => {
      e.preventDefault();
      dlg.close();
      await sendMail(peIdx, vIdx, kind, true);
    };
    dlg.showModal();
    return;
  }
  for (const w of res.warnings) toast(w, true);
  if (kind === "cr" && vIdx >= 0) {
    await run(invoke("mark_cr_sent", { peId: pe.id(), index: vIdx }));
    await refreshFromDb();
  }
  toast("Mail préparé dans Thunderbird");
}

async function openVisiteFile(peIdx, vIdx, kind) {
  const pe = db.enseignants[peIdx];
  const path = await run(invoke("visite_file", { peId: pe.id(), index: vIdx, kind }));
  await invoke("open_path", { path });
}

function openSettings() {
  $("#set-formateur").value = db.prefs.formateur;
  $("#set-notes").checked = db.prefs.notes;
  loadMailTemplate();
  $("#dlg-settings").showModal();
  $("#dlg-settings .cancel").onclick = () => $("#dlg-settings").close();
}

function loadMailTemplate() {
  const key = $("#set-mail-select").value;
  $("#set-mail-body").value = db.mails[key] || "";
}

async function submitSettings(e) {
  e.preventDefault();
  const prefs = { formateur: $("#set-formateur").value.trim(), notes: $("#set-notes").checked, marianne: db.prefs.marianne };
  if (!prefs.formateur) {
    $("#set-error").textContent = "Merci d'entrer un nom valide pour le formateur.";
    $("#set-error").classList.remove("hidden");
    return;
  }
  await run(invoke("save_prefs", { prefs }));
  await run(invoke("save_mail", { name: $("#set-mail-select").value, content: $("#set-mail-body").value }));
  $("#dlg-settings").close();
  await refreshFromDb();
  toast("Réglages enregistrés");
}

async function importCsv() {
  const path = await invoke("pick_file");
  if (!path) return;
  const n = await run(invoke("import_csv", { path }));
  await refreshFromDb();
  toast(n === 0 ? "Aucun nouvel enseignant importé" : `${n} enseignant(s) importé(s)`);
}

function bindEvents() {
  $("#bt-choose").addEventListener("click", async () => {
    try {
      const info = await invoke("choose_workspace");
      workspace = info.workspace;
      missingTemplates = info.missing_templates;
      await refreshFromDb();
      if (missingTemplates.length === 0 && db.prefs.formateur) toast("Données chargées");
    } catch (e) {
      $("#onboard-error").textContent = String(e);
      $("#onboard-error").classList.remove("hidden");
    }
  });
  $("#bt-add-pe").addEventListener("click", () => openPeForm(null, ""));
  $("#bt-settings").addEventListener("click", openSettings);
  $("#bt-import-csv").addEventListener("click", importCsv);
  $("#form-pe").addEventListener("submit", submitPe);
  $("#form-visite").addEventListener("submit", submitVisite);
  $("#form-settings").addEventListener("submit", submitSettings);
  $("#visite-kind").addEventListener("change", visiteKindChanged);
  $("#set-mail-select").addEventListener("change", loadMailTemplate);

  $("#cards").addEventListener("click", async (e) => {
    const bt = e.target.closest("button[data-act]");
    if (!bt) return;
    const peIdx = parseInt(bt.dataset.i, 10);
    const vIdx = bt.dataset.v !== undefined ? parseInt(bt.dataset.v, 10) : undefined;
    const pe = db.enseignants[peIdx];
    switch (bt.dataset.act) {
      case "visite-new": openVisiteForm(peIdx, -1); break;
      case "visite-annonce": await sendMail(peIdx, -1, "annonce"); break;
      case "pe-edit": openPeForm(pe, pe.id()); break;
      case "pe-delete": {
        const ok = await confirmDlg(
          "Supprimer l'enseignant",
          `Vous êtes sur le point de supprimer l'enseignant ${pe.nom} ${pe.prenom}.\n\nCela va supprimer définitivement tous les documents associés (visites, CR, etc.). Voulez-vous continuer ?`
        );
        if (ok) {
          await run(invoke("pe_delete", { id: pe.id() }));
          await refreshFromDb();
        }
        break;
      }
      case "v-notes": await openVisiteFile(peIdx, vIdx, "notes"); break;
      case "v-cr": await openVisiteFile(peIdx, vIdx, "cr"); break;
      case "v-pdf": await openVisiteFile(peIdx, vIdx, "pdf"); break;
      case "v-mail": await sendMail(peIdx, vIdx, "cr"); break;
      case "v-edit": openVisiteForm(peIdx, vIdx); break;
      case "v-delete": {
        const v = pe.visites[vIdx];
        const ok = await confirmDlg(
          "Supprimer la visite",
          `Vous êtes sur le point de supprimer la visite ${visiteLabel(v)} du ${v.date} de l'enseignant ${pe.nom} ${pe.prenom}.\n\nCela va supprimer définitivement les documents associés (CR, etc.). Voulez-vous continuer ?`
        );
        if (ok) {
          await run(invoke("visite_delete", { peId: pe.id(), index: vIdx }));
          await refreshFromDb();
        }
        break;
      }
    }
  });
}

async function main() {
  bindEvents();
  const info = await invoke("init");
  workspace = info.workspace;
  missingTemplates = info.missing_templates;
  db = info.db;
  render();
}

main();
