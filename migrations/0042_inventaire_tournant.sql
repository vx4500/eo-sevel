-- (2.113) Inventaire tournant : produits de pharmacie à compter chaque jour.
CREATE TABLE IF NOT EXISTS inventairetournant (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    date TEXT NOT NULL,
    produit_id INTEGER NOT NULL,
    attendu REAL,
    compte REAL,
    fait_le TEXT,
    par TEXT,
    UNIQUE(date, produit_id)
);
