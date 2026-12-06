-- (2.107) Passages sur la page de commande publique (/commande).
-- Le visiteur n'est gardé que sous forme d'empreinte (adresse IP et
-- navigateur hachés) : on compte les personnes sans garder leur adresse.
-- Les robots et aperçus de liens ne sont pas comptés ; une page rechargée
-- dans la demi-heure non plus. Purge au-delà de 400 jours.
CREATE TABLE IF NOT EXISTS visitecommande (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    vu_le TEXT NOT NULL,
    visiteur TEXT NOT NULL,
    source TEXT NOT NULL DEFAULT 'direct',
    appareil TEXT NOT NULL DEFAULT 'ordinateur',
    session_vente_id INTEGER
);
CREATE INDEX IF NOT EXISTS ix_visitecommande_vu_le ON visitecommande(vu_le);
CREATE INDEX IF NOT EXISTS ix_visitecommande_visiteur ON visitecommande(visiteur, vu_le);
