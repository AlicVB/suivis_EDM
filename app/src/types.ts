export interface Prefs {
  formateur: string;
  notes: boolean;
  marianne: boolean;
}

export interface Visite {
  kind: "visite" | "rdv" | "pp" | "pi";
  numero: string;
  date: string;
  ecole: string;
  classe: string;
  axe1: string;
  axe2: string;
  axe3: string;
  axe4: string;
  cr_envoye: boolean;
}

export interface Enseignant {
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

export interface Database {
  version: number;
  prefs: Prefs;
  mails: Record<string, string>;
  enseignants: Enseignant[];
}

export interface InitInfo {
  workspace: string | null;
  db: Database;
  missing_templates: string[];
}

export interface MailOutcome {
  status: string;
  pdf_path: string | null;
  warnings: string[];
}

export function peIdOf(pe: Enseignant): string {
  return `${pe.nom}_${pe.prenom}`.replace(/ /g, "_");
}

export function visiteLabel(v: Visite): string {
  if (v.kind === "rdv") return "RDV péda";
  if (v.kind === "pp") return "PP";
  if (v.kind === "pi") return "PI";
  return "visite " + v.numero;
}
