-- (2.128) Jeunes femelles repérées à la saisie groupée comme futures cochettes
-- possibles : elles restent des porcs tant qu'on ne les a pas gardées.
CREATE TABLE IF NOT EXISTS cochette_possible (
    porc_id INTEGER PRIMARY KEY REFERENCES porccharcutier(id) ON DELETE CASCADE,
    date TEXT NOT NULL
);
