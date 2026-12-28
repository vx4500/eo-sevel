-- Factures d'eau saisies dans Économie, réparties entre les bandes présentes.
CREATE TABLE IF NOT EXISTS achateau (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    date TEXT NOT NULL,
    periode_debut TEXT NOT NULL,
    periode_fin TEXT NOT NULL,
    site_id INTEGER REFERENCES site(id),
    fournisseur TEXT,
    num_facture TEXT,
    volume_m3 REAL,
    montant_ht REAL NOT NULL
);
-- Table à part : affectationfacturebande n'accepte que ses quatre catégories.
CREATE TABLE IF NOT EXISTS affectationeau (
    facture_id INTEGER NOT NULL REFERENCES achateau(id) ON DELETE CASCADE,
    bande_id INTEGER NOT NULL REFERENCES bande(id) ON DELETE CASCADE,
    part REAL NOT NULL,
    PRIMARY KEY (facture_id, bande_id)
);
