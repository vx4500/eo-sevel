-- Endroits d'une caméra où un objet a été classé « À ignorer » sous la photo
-- d'un passage (un bac, une remorque toujours garée… que le détecteur prend
-- pour un véhicule) : la détection n'y prend plus de photo.
--
-- x, y, l, h : boîte de l'objet en fractions de l'image (0 à 1). passage_id
-- et indice disent de quelle photo elle vient (la photo peut avoir été
-- effacée depuis).
CREATE TABLE IF NOT EXISTS camera_zone_ignoree (
    id INTEGER PRIMARY KEY,
    camera_id INTEGER NOT NULL,
    genre TEXT NOT NULL,
    x REAL NOT NULL,
    y REAL NOT NULL,
    l REAL NOT NULL,
    h REAL NOT NULL,
    passage_id INTEGER,
    indice INTEGER,
    cree_le TEXT NOT NULL DEFAULT (datetime('now','localtime'))
);
CREATE INDEX IF NOT EXISTS ix_camera_zone_ignoree ON camera_zone_ignoree(camera_id);
