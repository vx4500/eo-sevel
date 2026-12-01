-- Photos des passages de personnes vus par les caméras dont la détection
-- est activée (voir src/routes/cameras.rs et src/detection.rs). La photo
-- est dans le dossier « cameras » à côté de la base ; `fichier` est son
-- chemin dans ce dossier, `boites` la place des personnes (fractions de
-- l'image, JSON). Gardées 30 jours.
CREATE TABLE IF NOT EXISTS camera_passage (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    camera_id INTEGER NOT NULL REFERENCES camera(id),
    quand TEXT NOT NULL,
    fichier TEXT NOT NULL,
    personnes INTEGER NOT NULL DEFAULT 1,
    score REAL,
    boites TEXT
);
CREATE INDEX IF NOT EXISTS ix_camera_passage_quand ON camera_passage(quand);
CREATE INDEX IF NOT EXISTS ix_camera_passage_camera ON camera_passage(camera_id, quand);
