-- Alarme coupée pour un temps (24 h à 1 semaine), depuis /ambiance.
--
-- Une coupure vise une alarme précise : une salle (0 = sans salle, comme la
-- machine à soupe) et un type (« zigbee_muet:<capteur> », « t_basse »…).
-- Tant que jusqu_a (UTC, « AAAA-MM-JJ HH:MM:SS ») n'est pas dépassé, chaque
-- nouvelle alarme de ce type naît déjà acquittée : pas de SMS, rien dans le
-- rapport du matin. Elle reste visible sur la page Ambiance, marquée coupée.
-- Le déclencheur couvre tous les programmes qui ouvrent des alarmes
-- (eo-sevel, eo-regul, pont Zigbee, machine à soupe).
CREATE TABLE IF NOT EXISTS alerte_sourdine (
    salle_id INTEGER NOT NULL DEFAULT 0,
    type TEXT NOT NULL,
    libelle TEXT NOT NULL,
    jusqu_a TEXT NOT NULL,
    par TEXT,
    PRIMARY KEY (salle_id, type)
);
CREATE TRIGGER IF NOT EXISTS alerte_sourdine_acquitte
AFTER INSERT ON ambiance_alerte
WHEN EXISTS (
    SELECT 1 FROM alerte_sourdine z
    WHERE z.salle_id = COALESCE(NEW.salle_id, 0)
      AND z.type = NEW.type
      AND z.jusqu_a > datetime('now')
)
BEGIN
    UPDATE ambiance_alerte SET acquittee = 1 WHERE id = NEW.id;
END;
