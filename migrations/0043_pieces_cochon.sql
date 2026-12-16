-- (2.117) Pièces du cochon pour la vente directe : plusieurs produits tirés
-- du même morceau (côte et rôti d'échine, rouelle et rôti de jambon)
-- partagent ce qu'un cochon donne de ce morceau. Les produits y sont rangés
-- par produitventedirecte.piece_id ; un produit vendu à la pièce (pot de
-- pâté) compte pour son poids (produitventedirecte.poids_piece_kg).
CREATE TABLE IF NOT EXISTS piececochonventedirecte (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nom TEXT NOT NULL,
    kg_par_porc REAL,
    ordre INTEGER NOT NULL DEFAULT 0
);
