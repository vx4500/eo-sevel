-- (2.111) Vaccins du plan sanitaire faits aux cochettes, une ligne par
-- cochette et par acte : les rappels partent de la date d'entrée de chaque
-- cochette, sans attendre qu'elle soit dans une bande.
CREATE TABLE IF NOT EXISTS acterealisetruie (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    acte_id INTEGER NOT NULL REFERENCES acteprotocole(id),
    truie_id INTEGER NOT NULL REFERENCES truie(id) ON DELETE CASCADE,
    date_realise TEXT NOT NULL,
    evenement_id INTEGER,
    UNIQUE(acte_id, truie_id)
);
