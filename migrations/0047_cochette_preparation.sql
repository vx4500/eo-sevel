-- (2.126) Cochettes mises en préparation (module Génétique avancée) : une
-- ligne par cochette, avec la date de début et la bande visée.
CREATE TABLE IF NOT EXISTS cochette_preparation (
    truie_id INTEGER PRIMARY KEY REFERENCES truie(id) ON DELETE CASCADE,
    date_debut TEXT NOT NULL,
    bande_id INTEGER,
    note TEXT
);
