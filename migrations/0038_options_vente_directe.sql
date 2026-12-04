-- (2.102) Options par produit de vente directe (mise sous vide, tranchage…).
-- Chaque option a un prix au kg (ou à l'unité pour un produit à la pièce)
-- qui s'ajoute au prix du produit selon la quantité commandée :
-- 10 kg de saucisse avec la mise sous vide à 0,10 €/kg = 1,00 € de plus.
-- Les lignes de commande gardent le nom des options choisies et le
-- supplément (colonnes options_ids, options, supplement_options ajoutées
-- par db::init) : retirer une option ne change pas les commandes passées.
CREATE TABLE IF NOT EXISTS optionproduitventedirecte (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    produit_id INTEGER NOT NULL REFERENCES produitventedirecte(id) ON DELETE CASCADE,
    nom TEXT NOT NULL,
    prix_kg REAL NOT NULL DEFAULT 0,
    ordre INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS ix_optionproduitventedirecte_produit ON optionproduitventedirecte(produit_id);
