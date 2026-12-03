-- Véhicules vus par les caméras et leur type (équarrissage, aliment…),
-- appris avec les exemples de l'éleveur (voir src/vehicules.rs).
--
-- Une ligne par véhicule trouvé sur la photo d'un passage : indice = place
-- de la boîte dans camera_passage.boites ; empreinte = couleurs, forme et
-- place du véhicule (JSON de nombres). type est rempli quand l'éleveur a
-- nommé ce véhicule : la ligne devient un exemple. Les exemples survivent à
-- la purge des photos (30 jours) pour que l'apprentissage ne se perde pas.
CREATE TABLE IF NOT EXISTS vehicule_vu (
    passage_id INTEGER NOT NULL,
    indice INTEGER NOT NULL,
    camera_id INTEGER NOT NULL,
    empreinte TEXT NOT NULL,
    type TEXT,
    par TEXT,
    PRIMARY KEY (passage_id, indice)
);
CREATE INDEX IF NOT EXISTS ix_vehicule_vu_exemples ON vehicule_vu(type) WHERE type IS NOT NULL;
CREATE TRIGGER IF NOT EXISTS vehicule_vu_purge
AFTER DELETE ON camera_passage
BEGIN
    DELETE FROM vehicule_vu WHERE passage_id = OLD.id AND type IS NULL;
END;
