-- (2.120) Inventaire tournant des animaux : une ou quelques cases à compter
-- chaque jour (truies, verrats, porcelets sous la mère, porcs).
CREATE TABLE IF NOT EXISTS inventairetournantcase (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    date TEXT NOT NULL,
    case_id INTEGER NOT NULL,
    truies_attendu INTEGER,
    truies INTEGER,
    verrats_attendu INTEGER,
    verrats INTEGER,
    porcelets_attendu INTEGER,
    porcelets INTEGER,
    porcs_attendu INTEGER,
    porcs INTEGER,
    porcs_corriges INTEGER NOT NULL DEFAULT 0,
    fait_le TEXT,
    par TEXT,
    UNIQUE(date, case_id)
);
