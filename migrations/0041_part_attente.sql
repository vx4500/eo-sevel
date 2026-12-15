-- (2.112) Aliment gestante mangé par des truies hors bande : chaque truie a
-- sa part de la facture, en attente tant qu'elle n'a pas de bande ; dès
-- qu'elle est mise en bande, la part passe à cette bande (bande_id figé).
CREATE TABLE IF NOT EXISTS partattente (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    facture_id INTEGER NOT NULL,
    truie_id INTEGER NOT NULL,
    part REAL NOT NULL DEFAULT 0,
    bande_id INTEGER,
    UNIQUE(facture_id, truie_id)
);
