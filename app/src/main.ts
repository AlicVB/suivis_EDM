import { invoke } from "@tauri-apps/api/core";
import { Database, Enseignant, InitInfo, MailOutcome, Prefs, Visite, peIdOf, visiteLabel } from "./types";

let db: Database = { version: 0, prefs: { formateur: "", notes: false, marianne: false }, mails: {}, enseignants: [] };
let workspace: string | null = null;
let missingTemplates: string[] = [];

function $<T extends HTMLElement>(sel: string): T {
  return document.querySelector(sel) as T;
}

function toast(msg: string, isError = false): void {
  const t = $("#toast");
  t.textContent = msg;
  t.classList.toggle("error", isError);
  t.classList.remove("hidden");
  clearTimeout((t as Toast & { _timer?: number })._timer);
  (t as Toast & { _timer?: number })._timer = window.setTimeout(() => t.classList.add("hidden"), isError ? 6000 : 3000);
}

interface Toast extends HTMLElement {
  _timer?: number;
}

async function run<T>(promise: Promise<T>): Promise<T> {
  try {
    return await promise;
  } catch (e) {
    toast(String(e), true);
    throw e;
  }
}

function isoToFr(iso: string): string {
  if (!iso) return "";
  const [a, m, j] = iso.split("-");
  return `${j}/${m}/${a}`;
}

function frToIso(fr: string): string {
  if (!fr) return "";
  const p = fr.split("/");
  if (p.length !== 3) return "";
  return `${p[2].padStart(4, "0")}-${p[1]}-${p[0]}`;
}

function nextNumero(pe: Enseignant): string {
  let max = 0;
  for (const v of pe.visites) {
    const n = parseInt(v.numero, 10);
    if (v.kind === "visite" && Number.isInteger(n) && n > max) max = n;
  }
  return String(max + 1);
}

function visiteInfo(v: Visite): string {
  const bits = [v.ecole, v.classe].filter((b) => b && b !== "__RDV__");
  const axes = [v.axe1, v.axe2].filter((b) => b);
  return `    École : ${bits[0] || "-"}\n    Classe : ${bits[1] || "-"}\n` +
    (axes.length ? `    Axe 1 : ${axes[0]}\n` + (axes[1] ? `    Axe 2 : ${axes[1]}` : "") : "");
}

function escapeHtml(s: unknown): string {
  return String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c] as string));
}

function render(): void {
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

  db.enseignants.forEach((pe, idx) => {
    cards.appendChild(renderCard(pe, idx));
  });
}

function renderCard(pe: Enseignant, idx: number): HTMLElement {
  const el = document.createElement("section");
  el.className = "card";
  el.innerHTML = `
    <div class="card-head">
      <h2>${escapeHtml(pe.nom)} ${escapeHtml(pe.prenom)} <small>(${escapeHtml(pe.statut)})</small></h2>
      <span class="circo">${escapeHtml(pe.circo)}</span>
    </div>
    <div class="days">
      <span>${escapeHtml(pe.jours[0] ?? "")}</span><span>${escapeHtml(pe.jours[1] ?? "")}</span>
      <span>${escapeHtml(pe.jours[2] ?? "")}</span><span>${escapeHtml(pe.jours[3] ?? "")}</span>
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

  const visites = el.querySelector(".visites") as HTMLElement;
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
        ${canOpen && db.prefs.notes ? `<button class="small" data-act="v-notes" data-i="${idx}" data-v="${vi}" title="Ouvrir le document de prise de notes">Notes</button>` : ""}
        <button class="small" data-act="v-cr" data-i="${idx}" data-v="${vi}" title="Ouvrir le compte-rendu modifiable">CR</button>
        <button class="small" data-act="v-pdf" data-i="${idx}" data-v="${vi}" title="Ouvrir le compte-rendu PDF">PDF</button>
        ${canOpen ? `<button class="small" data-act="v-mail" data-i="${idx}" data-v="${vi}" title="Préparer le mail pour envoyer le CR de visite">✉${v.cr_envoye ? "↻" : ""}</button>` : ""}
        <button class="small" data-act="v-edit" data-i="${idx}" data-v="${vi}" title="Modifier la visite">✎</button>
        <button class="small" data-act="v-delete" data-i="${idx}" data-v="${vi}" title="Supprimer la visite">✕</button>
      </span>`;
    visites.appendChild(row);
  });

  const notes = el.querySelector("textarea[data-notes]") as HTMLTextAreaElement;
  notes.value = pe.notes.startsWith("infos : ") ? pe.notes.slice(8) : pe.notes;
  notes.addEventListener("change", async () => {
    await run(invoke("pe_set_notes", { id: peIdOf(pe), notes: "infos : " + notes.value }));
    db.enseignants[idx].notes = "infos : " + notes.value;
    toast("Commentaire enregistré");
  });

  return el;
}

async function refreshFromDb(): Promise<void> {
  db = await invoke<Database>("get_db");
  render();
}

function confirmDlg(title: string, text: string): Promise<boolean> {
  return new Promise((resolve) => {
    $("#confirm-title").textContent = title;
    $("#confirm-text").textContent = text;
    const dlg = $("#dlg-confirm") as HTMLDialogElement;
    const yes = $("#confirm-yes");
    const clone = yes.cloneNode(true) as HTMLElement;
    yes.replaceWith(clone);
    clone.addEventListener("click", () => resolve(true), { once: true });
    dlg.addEventListener("close", () => resolve(false), { once: true });
    dlg.showModal();
    dlg.querySelector(".cancel")!.addEventListener("click", () => dlg.close());
  });
}

function openPeForm(pe: Enseignant | null, id: string): void {
  $("#pe-title").textContent = pe ? "Modifier un enseignant" : "Ajouter un enseignant";
  $("#pe-submit").textContent = pe ? "Modifier" : "Ajouter";
  ($("#pe-id") as HTMLInputElement).value = pe ? id : "";
  ($("#pe-nom") as HTMLInputElement).value = pe ? pe.nom : "";
  ($("#pe-prenom") as HTMLInputElement).value = pe ? pe.prenom : "";
  ($("#pe-m") as HTMLInputElement).checked = pe ? pe.genre === "M." : false;
  ($("#pe-mme") as HTMLInputElement).checked = pe ? pe.genre !== "M." : true;
  ($("#pe-statut") as HTMLSelectElement).value = pe ? pe.statut : "T1";
  ($("#pe-mail") as HTMLInputElement).value = pe ? pe.mail : "";
  ($("#pe-circo") as HTMLInputElement).value = pe ? pe.circo : "";
  ($("#pe-lundi") as HTMLInputElement).value = pe ? (pe.jours[0] ?? "") : "";
  ($("#pe-mardi") as HTMLInputElement).value = pe ? (pe.jours[1] ?? "") : "";
  ($("#pe-jeudi") as HTMLInputElement).value = pe ? (pe.jours[2] ?? "") : "";
  ($("#pe-vendredi") as HTMLInputElement).value = pe ? (pe.jours[3] ?? "") : "";
  ($("#pe-notes") as HTMLTextAreaElement).value = pe ? (pe.notes.startsWith("infos : ") ? pe.notes.slice(8) : pe.notes) : "";
  $("#pe-error").classList.add("hidden");
  ($("#dlg-pe") as HTMLDialogElement).showModal();
  $("#dlg-pe .cancel").addEventListener("click", () => ($("#dlg-pe") as HTMLDialogElement).close());
}

interface PeForm {
  nom: string;
  prenom: string;
  genre: string;
  statut: string;
  mail: string;
  circo: string;
  jours: string[];
  notes: string;
  visites: Visite[];
}

async function submitPe(e: Event): Promise<void> {
  e.preventDefault();
  const pe: PeForm = {
    nom: ($("#pe-nom") as HTMLInputElement).value,
    prenom: ($("#pe-prenom") as HTMLInputElement).value,
    genre: ($("#pe-m") as HTMLInputElement).checked ? "M." : "Mme",
    statut: ($("#pe-statut") as HTMLSelectElement).value,
    mail: (($("#pe-mail") as HTMLInputElement).value || "").trim(),
    circo: (($("#pe-circo") as HTMLInputElement).value || "").trim(),
    jours: [
      ($("#pe-lundi") as HTMLInputElement).value,
      ($("#pe-mardi") as HTMLInputElement).value,
      ($("#pe-jeudi") as HTMLInputElement).value,
      ($("#pe-vendredi") as HTMLInputElement).value,
    ],
    notes: "infos : " + ($("#pe-notes") as HTMLTextAreaElement).value,
    visites: [],
  };
  if (!pe.nom.trim() || !pe.prenom.trim() || !pe.mail || !pe.circo) {
    $("#pe-error").textContent = "Tous les champs doivent être remplis !";
    $("#pe-error").classList.remove("hidden");
    return;
  }
  const id = ($("#pe-id") as HTMLInputElement).value;
  if (id) {
    const idx = db.enseignants.findIndex((x) => peIdOf(x) === id);
    if (idx >= 0) pe.visites = db.enseignants[idx].visites;
    await run(invoke("pe_edit", { id, pe }));
  } else {
    await run(invoke("pe_add", { pe }));
  }
  ($("#dlg-pe") as HTMLDialogElement).close();
  await refreshFromDb();
}

function openVisiteForm(peIdx: number, vIdx: number): void {
  const pe = db.enseignants[peIdx];
  const edit = vIdx !== undefined && vIdx >= 0;
  const v: Visite | null = edit ? pe.visites[vIdx] : null;
  $("#visite-title").textContent = edit ? "Modifier une visite" : "Nouvelle visite";
  ($("#visite-pe") as HTMLInputElement).value = String(peIdx);
  ($("#visite-index") as HTMLInputElement).value = String(edit ? vIdx : -1);
  ($("#visite-kind") as HTMLSelectElement).value = v ? v.kind : "visite";
  ($("#visite-kind") as HTMLSelectElement).disabled = edit;
  ($("#visite-numero") as HTMLInputElement).value = v ? (v.kind === "visite" ? v.numero : "") : nextNumero(pe);
  ($("#visite-date") as HTMLInputElement).value = v ? frToIso(v.date) : new Date().toISOString().slice(0, 10);
  ($("#visite-ecole") as HTMLInputElement).value = v ? v.ecole : "";
  ($("#visite-classe") as HTMLInputElement).value = v ? v.classe : "";
  ($("#visite-axe1") as HTMLInputElement).value = v ? v.axe1 : "";
  ($("#visite-axe2") as HTMLInputElement).value = v ? v.axe2 : "";
  ($("#visite-open-notes") as HTMLInputElement).checked = db.prefs.notes;
  ($("#visite-open-cr") as HTMLInputElement).checked = !db.prefs.notes;
  $("#visite-error").classList.add("hidden");
  visiteKindChanged();
  ($("#dlg-visite") as HTMLDialogElement).showModal();
  $("#dlg-visite .cancel").addEventListener("click", () => ($("#dlg-visite") as HTMLDialogElement).close());
}

function visiteKindChanged(): void {
  const kind = ($("#visite-kind") as HTMLSelectElement).value;
  const edit = ($("#visite-index") as HTMLInputElement).value !== "-1";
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

async function submitVisite(e: Event): Promise<void> {
  e.preventDefault();
  const peIdx = parseInt(($("#visite-pe") as HTMLInputElement).value, 10);
  const vIdx = parseInt(($("#visite-index") as HTMLInputElement).value, 10);
  const kind = ($("#visite-kind") as HTMLSelectElement).value as Visite["kind"];
  const v: Visite = {
    kind,
    numero: kind === "visite" ? ($("#visite-numero") as HTMLInputElement).value : "",
    date: isoToFr(($("#visite-date") as HTMLInputElement).value),
    ecole: kind === "rdv" ? "" : ($("#visite-ecole") as HTMLInputElement).value,
    classe: kind === "rdv" ? "" : ($("#visite-classe") as HTMLInputElement).value,
    axe1: ($("#visite-axe1") as HTMLInputElement).value,
    axe2: kind === "rdv" ? ($("#visite-axe2") as HTMLInputElement).value : "",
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
    await run(invoke("visite_edit", { peId: peIdOf(pe), index: vIdx, visite: v }));
  } else {
    const created = await run(invoke<string[]>("visite_add", { peId: peIdOf(pe), visite: v }));
    for (const p of created) {
      if ((($("#visite-open-notes") as HTMLInputElement).checked && p.endsWith("_NOTES.odp")) ||
          (($("#visite-open-cr") as HTMLInputElement).checked && p.endsWith("_CR.odt"))) {
        await invoke("open_path", { path: p });
      }
    }
  }
  ($("#dlg-visite") as HTMLDialogElement).close();
  await refreshFromDb();
}

async function sendMail(peIdx: number, vIdx: number, kind: "cr" | "annonce", force = false): Promise<void> {
  const pe = db.enseignants[peIdx];
  const res = await run<MailOutcome>(invoke("prepare_mail", {
    peId: peIdOf(pe),
    index: vIdx,
    kind,
    force,
  }));
  if (res.status === "pdf_outdated") {
    $("#pdf-path").textContent = res.pdf_path || "";
    const dlg = $("#dlg-pdf") as HTMLDialogElement;
    $("#pdf-open").addEventListener("click", async () => {
      if (res.pdf_path) await invoke("open_path", { path: res.pdf_path });
    });
    $("#pdf-cancel").addEventListener("click", () => dlg.close());
    dlg.querySelector("#pdf-force")!.addEventListener("click", async (e) => {
      e.preventDefault();
      dlg.close();
      await sendMail(peIdx, vIdx, kind, true);
    });
    dlg.showModal();
    return;
  }
  for (const w of res.warnings) toast(w, true);
  if (kind === "cr" && vIdx >= 0) {
    await run(invoke("mark_cr_sent", { peId: peIdOf(pe), index: vIdx }));
    await refreshFromDb();
  }
  toast("Mail préparé dans Thunderbird");
}

async function openVisiteFile(peIdx: number, vIdx: number, kind: "notes" | "cr" | "pdf"): Promise<void> {
  const pe = db.enseignants[peIdx];
  const path = await run<string>(invoke("visite_file", { peId: peIdOf(pe), index: vIdx, kind }));
  await invoke("open_path", { path });
}

function loadMailTemplate(): void {
  const key = ($("#set-mail-select") as HTMLSelectElement).value;
  ($("#set-mail-body") as HTMLTextAreaElement).value = db.mails[key] || "";
}

function openSettings(): void {
  ($("#set-formateur") as HTMLInputElement).value = db.prefs.formateur;
  ($("#set-notes") as HTMLInputElement).checked = db.prefs.notes;
  loadMailTemplate();
  ($("#dlg-settings") as HTMLDialogElement).showModal();
  $("#dlg-settings .cancel").addEventListener("click", () => ($("#dlg-settings") as HTMLDialogElement).close());
}

async function submitSettings(e: Event): Promise<void> {
  e.preventDefault();
  const prefs: Prefs = {
    formateur: (($("#set-formateur") as HTMLInputElement).value || "").trim(),
    notes: ($("#set-notes") as HTMLInputElement).checked,
    marianne: db.prefs.marianne,
  };
  if (!prefs.formateur) {
    $("#set-error").textContent = "Merci d'entrer un nom valide pour le formateur.";
    $("#set-error").classList.remove("hidden");
    return;
  }
  await run(invoke("save_prefs", { prefs }));
  await run(invoke("save_mail", { name: ($("#set-mail-select") as HTMLSelectElement).value, content: ($("#set-mail-body") as HTMLTextAreaElement).value }));
  ($("#dlg-settings") as HTMLDialogElement).close();
  await refreshFromDb();
  toast("Réglages enregistrés");
}

async function importCsv(): Promise<void> {
  const path = await invoke<string | null>("pick_file");
  if (!path) return;
  const n = await run<number>(invoke("import_csv", { path }));
  await refreshFromDb();
  toast(n === 0 ? "Aucun nouvel enseignant importé" : `${n} enseignant(s) importé(s)`);
}

function bindEvents(): void {
  $("#bt-choose").addEventListener("click", async () => {
    try {
      const info = await invoke<InitInfo>("choose_workspace");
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
    const bt = (e.target as HTMLElement).closest("button[data-act]") as HTMLButtonElement | null;
    if (!bt) return;
    const peIdx = parseInt(bt.dataset.i!, 10);
    const vIdx = bt.dataset.v !== undefined ? parseInt(bt.dataset.v, 10) : -1;
    const pe = db.enseignants[peIdx];
    switch (bt.dataset.act) {
      case "visite-new": openVisiteForm(peIdx, -1); break;
      case "visite-annonce": await sendMail(peIdx, -1, "annonce"); break;
      case "pe-edit": openPeForm(pe, peIdOf(pe)); break;
      case "pe-delete": {
        const ok = await confirmDlg(
          "Supprimer l'enseignant",
          `Vous êtes sur le point de supprimer l'enseignant ${pe.nom} ${pe.prenom}.\n\nCela va supprimer définitivement tous les documents associés (visites, CR, etc.). Voulez-vous continuer ?`
        );
        if (ok) {
          await run(invoke("pe_delete", { id: peIdOf(pe) }));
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
          await run(invoke("visite_delete", { peId: peIdOf(pe), index: vIdx }));
          await refreshFromDb();
        }
        break;
      }
    }
  });
}

async function main(): Promise<void> {
  bindEvents();
  const info = await invoke<InitInfo>("init");
  workspace = info.workspace;
  missingTemplates = info.missing_templates;
  db = info.db;
  render();
}

main();
