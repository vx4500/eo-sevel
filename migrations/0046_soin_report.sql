-- Soins reportés au lendemain (« Plus tard » sur l'accueil) : une ligne par
-- soin et par bande. Le planning affiche la date reportée à la place de la
-- date prévue, tant que le report n'est pas dépassé.
CREATE TABLE IF NOT EXISTS soin_report (
    acte_id INTEGER NOT NULL,
    bande_id INTEGER NOT NULL,
    jour DATE NOT NULL,
    PRIMARY KEY (acte_id, bande_id)
);
