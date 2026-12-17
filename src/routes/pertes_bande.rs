//! Pertes d'une bande, pour sa fiche : porcelets morts sous la mère, porcs
//! morts en post-sevrage et en engraissement, truies mortes.
//!
//! Une même mort peut être enregistrée à plusieurs endroits :
//! - saisie dans le logiciel (`perteporcelet` en maternité, pertes des
//!   porcelets placés en nourrice, `declarationmort` pour les porcs) ;
//! - fichier des porcs importé (`porccharcutier`, un porc par ligne) ;
//! - mouvements de stock importés (`mouvementstock`, codes IFIP 39 et 49).
//!
//! Les deux fichiers importés décrivent les mêmes morts. Pour ne jamais
//! compter deux fois un animal, on garde, pour chaque jour et chaque stade,
//! la source qui en compte le plus (à égalité : la saisie, puis le fichier des
//! porcs, qui donne le motif).
//!
//! En maternité, une fois toutes les portées sevrées, le bilan « nés vifs +
//! adoptés − retirés − sevrés » donne le vrai nombre de porcelets perdus ;
//! s'il dépasse les morts détaillées, l'écart est montré comme « sans
//! détail ».

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum StadePerte {
    Maternite,
    PostSevrage,
    Engraissement,
    NonPrecise,
}

impl StadePerte {
    fn cle(self) -> &'static str {
        match self {
            StadePerte::Maternite => "maternite",
            StadePerte::PostSevrage => "post_sevrage",
            StadePerte::Engraissement => "engraissement",
            StadePerte::NonPrecise => "non_precise",
        }
    }

    fn libelle(self) -> &'static str {
        match self {
            StadePerte::Maternite => "Maternité",
            StadePerte::PostSevrage => "Post-sevrage",
            StadePerte::Engraissement => "Engraissement",
            StadePerte::NonPrecise => "Stade non précisé",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum SourcePerte {
    Saisie,
    FichierPorcs,
    Stock,
}

impl SourcePerte {
    fn libelle(self) -> &'static str {
        match self {
            SourcePerte::Saisie => "Saisie",
            SourcePerte::FichierPorcs => "Fichier des porcs",
            SourcePerte::Stock => "Mouvement de stock",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct LignePerte {
    pub date: String,
    pub stade: StadePerte,
    pub nombre: i64,
    pub motif: String,
    pub source: SourcePerte,
}

/// Stade d'après un libellé libre : stade d'une déclaration (« post_sevrage »,
/// « Engraissement »…), structure d'un porc importé (« MATERNITE / M1 »,
/// « PE / PE Hangar ») ou type de salle.
pub(super) fn stade_depuis_libelle(libelle: &str) -> Option<StadePerte> {
    let n = normalize_death_stage(libelle);
    if n.is_empty() {
        return None;
    }
    let mots: Vec<&str> = n.split('_').collect();
    if n.starts_with("mater") || n.starts_with("lactation") {
        Some(StadePerte::Maternite)
    } else if n.contains("sevr") || mots.first() == Some(&"ps") {
        Some(StadePerte::PostSevrage)
    } else if n.starts_with("engr")
        || n.contains("finition")
        || mots.first() == Some(&"pe")
        || mots.contains(&"quai")
    {
        Some(StadePerte::Engraissement)
    } else {
        None
    }
}

/// Garde, pour chaque jour et chaque stade, les lignes de la source qui
/// compte le plus de morts, puis regroupe les lignes identiques (même jour,
/// stade, motif et source). Résultat trié par date.
pub(super) fn retenir_sans_doublon(lignes: Vec<LignePerte>) -> Vec<LignePerte> {
    use std::collections::BTreeMap;
    let mut totaux: BTreeMap<(String, StadePerte, SourcePerte), i64> = BTreeMap::new();
    for l in &lignes {
        *totaux
            .entry((l.date.clone(), l.stade, l.source))
            .or_default() += l.nombre;
    }
    let mut choisie: BTreeMap<(String, StadePerte), (SourcePerte, i64)> = BTreeMap::new();
    // BTreeMap trié par source : Saisie d'abord, donc gardée à égalité.
    for ((date, stade, source), n) in totaux {
        let entree = choisie.entry((date, stade)).or_insert((source, n));
        if n > entree.1 {
            *entree = (source, n);
        }
    }
    let mut groupes: BTreeMap<(String, StadePerte, String, SourcePerte), i64> = BTreeMap::new();
    for l in lignes {
        if choisie.get(&(l.date.clone(), l.stade)).map(|c| c.0) == Some(l.source) {
            *groupes
                .entry((l.date, l.stade, l.motif, l.source))
                .or_default() += l.nombre;
        }
    }
    groupes
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .map(|((date, stade, motif, source), nombre)| LignePerte {
            date,
            stade,
            nombre,
            motif,
            source,
        })
        .collect()
}

fn motif(cause: Option<String>) -> String {
    cause
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| "Non précisé".to_string())
}

fn jour(date: &str) -> String {
    date.get(..10).unwrap_or(date).to_string()
}

fn taux(nombre: i64, base: i64) -> Option<f64> {
    (base > 0).then(|| (nombre as f64 * 1000.0 / base as f64).round() / 10.0)
}

/// Bloc « Pertes » de la fiche bande.
pub(super) async fn pertes_de_la_bande(
    pool: &SqlitePool,
    band_id: i64,
    band_code: &str,
) -> AppResult<Value> {
    let mut lignes: Vec<LignePerte> = Vec::new();

    // Porcelets morts sous la mère saisis dans le logiciel.
    let porcelets: Vec<(String, i64, Option<String>)> = sqlx::query_as(
        "SELECT date,CAST(nb AS INTEGER),cause FROM perteporcelet WHERE bande_id=? AND date IS NOT NULL AND nb>0",
    )
    .bind(band_id)
    .fetch_all(pool)
    .await?;
    for (date, nombre, cause) in porcelets {
        lignes.push(LignePerte { date: jour(&date), stade: StadePerte::Maternite, nombre, motif: motif(cause), source: SourcePerte::Saisie });
    }
    // Porcelets morts en nourrice, retirés d'une portée de la bande.
    let nourrices: Vec<(String, i64, Option<String>)> = sqlx::query_as(
        "SELECT s.date,s.nombre,s.cause FROM sortienourrice s JOIN adoptionporcelet a ON a.id=s.adoption_id \
         JOIN evenement e ON e.id=a.source_id WHERE s.type='perte' AND e.bande_id=?",
    )
    .bind(band_id)
    .fetch_all(pool)
    .await?;
    for (date, nombre, cause) in nourrices {
        lignes.push(LignePerte { date: jour(&date), stade: StadePerte::Maternite, nombre, motif: motif(cause), source: SourcePerte::Saisie });
    }

    // Morts déclarés. Une déclaration de maternité ou sans stade qui reprend
    // une perte de porcelet déjà saisie (même jour, même motif) n'est pas
    // recomptée : la saisie d'une perte en maternité écrit les deux.
    let premier_sevrage: Option<String> = sqlx::query_scalar(
        "SELECT MIN(date) FROM evenement WHERE bande_id=? AND type='sevrage'",
    )
    .bind(band_id)
    .fetch_one(pool)
    .await?;
    let premiere_mise_bas: Option<String> = sqlx::query_scalar(
        "SELECT MIN(date) FROM evenement WHERE bande_id=? AND type='mise_bas'",
    )
    .bind(band_id)
    .fetch_one(pool)
    .await?;
    let declarations: Vec<(String, Option<String>, Option<i64>, Option<String>, i64)> = sqlx::query_as(
        "SELECT d.date,d.stade,d.case_id,d.cause,CAST(d.nombre AS INTEGER) FROM declarationmort d \
         WHERE d.bande_code=?1 AND d.date IS NOT NULL AND d.nombre>0 \
         AND NOT EXISTS(SELECT 1 FROM perteporcelet p WHERE p.bande_id=?2 AND p.date=d.date \
             AND lower(COALESCE(p.cause,''))=lower(COALESCE(d.cause,'')) \
             AND (trim(COALESCE(d.stade,''))='' OR lower(d.stade) LIKE 'mater%'))",
    )
    .bind(band_code)
    .bind(band_id)
    .fetch_all(pool)
    .await?;
    for (date, stade, case_id, cause, nombre) in declarations {
        let mut trouve = stade.as_deref().and_then(stade_depuis_libelle);
        if trouve.is_none() {
            if let Some(case_id) = case_id {
                trouve = stade_from_case(pool, case_id)
                    .await?
                    .as_deref()
                    .and_then(stade_depuis_libelle);
            }
        }
        // Sans stade ni case : avant le premier sevrage (ou après une mise-bas
        // quand rien n'est encore sevré), c'est un porcelet sous la mère.
        let d = jour(&date);
        let sous_la_mere = match (premier_sevrage.as_deref(), premiere_mise_bas.as_deref()) {
            (Some(sevrage), _) => d.as_str() < sevrage,
            (None, Some(mise_bas)) => d.as_str() >= mise_bas,
            (None, None) => false,
        };
        if trouve.is_none() && sous_la_mere {
            trouve = Some(StadePerte::Maternite);
        }
        lignes.push(LignePerte {
            date: jour(&date),
            stade: trouve.unwrap_or(StadePerte::NonPrecise),
            nombre,
            motif: motif(cause),
            source: SourcePerte::Saisie,
        });
    }

    // Fichier des porcs importé : un porc mort par ligne.
    let porcs: Vec<(String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT date_mort,structure,cause_mort FROM porccharcutier WHERE bande_code=? AND date_mort IS NOT NULL",
    )
    .bind(band_code)
    .fetch_all(pool)
    .await?;
    for (date, structure, cause) in porcs {
        lignes.push(LignePerte {
            date: jour(&date),
            stade: structure
                .as_deref()
                .and_then(stade_depuis_libelle)
                .unwrap_or(StadePerte::NonPrecise),
            nombre: 1,
            motif: motif(cause),
            source: SourcePerte::FichierPorcs,
        });
    }

    // Mouvements de stock importés : 39 = pertes post-sevrage, 49 = pertes
    // engraissement (codes IFIP).
    let stock: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT date,code_ifip,CAST(ROUND(nombre) AS INTEGER) FROM mouvementstock \
         WHERE bande_code=? AND code_ifip IN('39','49') AND date IS NOT NULL AND nombre>0",
    )
    .bind(band_code)
    .fetch_all(pool)
    .await?;
    for (date, code, nombre) in stock {
        lignes.push(LignePerte {
            date: jour(&date),
            stade: if code == "39" { StadePerte::PostSevrage } else { StadePerte::Engraissement },
            nombre,
            motif: "Non précisé".to_string(),
            source: SourcePerte::Stock,
        });
    }

    let lignes = retenir_sans_doublon(lignes);
    let detail = |stade: StadePerte| -> i64 {
        lignes.iter().filter(|l| l.stade == stade).map(|l| l.nombre).sum()
    };

    // Bases des taux.
    let (nes_vifs, portees, portees_sevrees, bilan): (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT CAST(COALESCE(SUM(nes_vifs),0) AS INTEGER),COUNT(*),\
         CAST(COALESCE(SUM(CASE WHEN sevrage_id IS NOT NULL THEN 1 ELSE 0 END),0) AS INTEGER),\
         CAST(COALESCE(SUM(CASE WHEN sevrage_id IS NOT NULL THEN avant_sevrage+pertes-COALESCE(nb_sevres,0) ELSE 0 END),0) AS INTEGER) \
         FROM (SELECT pe.*,COALESCE((SELECT e.nes_vifs FROM evenement e WHERE e.id=pe.id),0) AS nes_vifs \
               FROM portee_effectif pe WHERE pe.bande_id=?)",
    )
    .bind(band_id)
    .fetch_one(pool)
    .await?;
    let sevres: i64 = sqlx::query_scalar(
        "SELECT CAST(COALESCE(SUM(nb_sevres),0) AS INTEGER) FROM evenement WHERE bande_id=? AND type='sevrage'",
    )
    .bind(band_id)
    .fetch_one(pool)
    .await?;

    let maternite_detail = detail(StadePerte::Maternite);
    let toutes_sevrees = portees > 0 && portees_sevrees == portees;
    let sans_detail = if toutes_sevrees { (bilan - maternite_detail).max(0) } else { 0 };
    let maternite = maternite_detail + sans_detail;
    let post_sevrage = detail(StadePerte::PostSevrage);
    let engraissement = detail(StadePerte::Engraissement);
    let non_precise = detail(StadePerte::NonPrecise);
    let entres_engraissement = (sevres - post_sevrage).max(0);

    let mut stades = vec![
        json!({
            "cle": StadePerte::Maternite.cle(), "libelle": StadePerte::Maternite.libelle(),
            "nombre": maternite, "detail": maternite_detail, "sans_detail": sans_detail,
            "base": nes_vifs, "base_libelle": "nés vifs", "taux": taux(maternite, nes_vifs),
        }),
        json!({
            "cle": StadePerte::PostSevrage.cle(), "libelle": StadePerte::PostSevrage.libelle(),
            "nombre": post_sevrage, "detail": post_sevrage, "sans_detail": 0,
            "base": sevres, "base_libelle": "sevrés", "taux": taux(post_sevrage, sevres),
        }),
        json!({
            "cle": StadePerte::Engraissement.cle(), "libelle": StadePerte::Engraissement.libelle(),
            "nombre": engraissement, "detail": engraissement, "sans_detail": 0,
            "base": entres_engraissement, "base_libelle": "entrés (sevrés − morts en post-sevrage)",
            "taux": taux(engraissement, entres_engraissement),
        }),
    ];
    if non_precise > 0 {
        stades.push(json!({
            "cle": StadePerte::NonPrecise.cle(), "libelle": StadePerte::NonPrecise.libelle(),
            "nombre": non_precise, "detail": non_precise, "sans_detail": 0,
            "base": Value::Null, "base_libelle": "", "taux": Value::Null,
        }));
    }
    let total = maternite + post_sevrage + engraissement + non_precise;

    // Truies mortes pendant leur passage dans la bande : morte, euthanasiée
    // ou accidentée (même règle que le « % pertes truies »), dont le dernier
    // événement avant la sortie appartient à cette bande.
    let truies = generic_rows_bind_id(
        pool,
        "SELECT t.id,t.num_travail,t.date_reforme AS date,COALESCE(NULLIF(trim(t.motif_sortie),''),'Morte') AS motif FROM truie t \
         WHERE t.reformee=1 AND t.date_reforme IS NOT NULL \
         AND (t.statut='morte' OR lower(COALESCE(t.motif_sortie,'')) LIKE '%mort%' OR lower(COALESCE(t.motif_sortie,'')) LIKE '%euthan%' OR lower(COALESCE(t.motif_sortie,'')) LIKE '%accident%') \
         AND (SELECT e.bande_id FROM evenement e WHERE e.truie_id=t.id AND e.date<=t.date_reforme ORDER BY e.date DESC,e.id DESC LIMIT 1)=?1 \
         ORDER BY t.date_reforme,t.id",
        band_id,
    )
    .await?;
    let truies_bande: i64 = sqlx::query_scalar(
        "SELECT COUNT(DISTINCT truie_id) FROM evenement WHERE bande_id=? AND truie_id IS NOT NULL",
    )
    .bind(band_id)
    .fetch_one(pool)
    .await?;

    Ok(json!({
        "stades": stades,
        "total": total,
        "taux_total": taux(total, nes_vifs),
        "nes_vifs": nes_vifs,
        "maternite_bilan_possible": toutes_sevrees,
        "lignes": lignes.iter().map(|l| json!({
            "date": l.date, "stade": l.stade.libelle(), "nombre": l.nombre,
            "motif": l.motif, "source": l.source.libelle(),
        })).collect::<Vec<_>>(),
        "truies": truies,
        "truies_nombre": truies.len(),
        "truies_bande": truies_bande,
        "truies_taux": taux(truies.len() as i64, truies_bande),
    }))
}

async fn generic_rows_bind_id(pool: &SqlitePool, sql: &str, id: i64) -> AppResult<Vec<Value>> {
    rows_to_json(sqlx::query(sql).bind(id).fetch_all(pool).await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn l(date: &str, stade: StadePerte, nombre: i64, motif: &str, source: SourcePerte) -> LignePerte {
        LignePerte { date: date.into(), stade, nombre, motif: motif.into(), source }
    }

    #[test]
    fn stades_reconnus() {
        assert_eq!(stade_depuis_libelle("MATERNITE / M1"), Some(StadePerte::Maternite));
        assert_eq!(stade_depuis_libelle("POST-SEVRAGE / Ps M2"), Some(StadePerte::PostSevrage));
        assert_eq!(stade_depuis_libelle("post_sevrage"), Some(StadePerte::PostSevrage));
        assert_eq!(stade_depuis_libelle("Engraissement"), Some(StadePerte::Engraissement));
        assert_eq!(stade_depuis_libelle("PE / PE Hangar"), Some(StadePerte::Engraissement));
        assert_eq!(stade_depuis_libelle("ENGRAISSEMENT / Quai"), Some(StadePerte::Engraissement));
        assert_eq!(stade_depuis_libelle("Porc après maternité"), None);
        assert_eq!(stade_depuis_libelle(""), None);
    }

    #[test]
    fn un_meme_mort_importe_deux_fois_ne_compte_qu_une_fois() {
        let r = retenir_sans_doublon(vec![
            l("2026-06-24", StadePerte::PostSevrage, 1, "Anormal", SourcePerte::FichierPorcs),
            l("2026-06-24", StadePerte::PostSevrage, 1, "Autre", SourcePerte::FichierPorcs),
            l("2026-06-24", StadePerte::PostSevrage, 1, "Anormal", SourcePerte::FichierPorcs),
            l("2026-06-24", StadePerte::PostSevrage, 3, "Non précisé", SourcePerte::Stock),
            l("2026-06-25", StadePerte::PostSevrage, 2, "Non précisé", SourcePerte::Stock),
            l("2026-06-25", StadePerte::PostSevrage, 1, "Autre", SourcePerte::FichierPorcs),
        ]);
        assert_eq!(r, vec![
            l("2026-06-24", StadePerte::PostSevrage, 2, "Anormal", SourcePerte::FichierPorcs),
            l("2026-06-24", StadePerte::PostSevrage, 1, "Autre", SourcePerte::FichierPorcs),
            l("2026-06-25", StadePerte::PostSevrage, 2, "Non précisé", SourcePerte::Stock),
        ]);
    }

    /// Bande dont les morts viennent d'un fichier importé et de saisies
    /// rapides, sans aucune ligne `perteporcelet` : la fiche doit les montrer.
    #[tokio::test]
    async fn fiche_bande_montre_les_pertes_de_toutes_les_sources() -> anyhow::Result<()> {
        // Base complète (db::init, mode WAL) : la page entière est rendue.
        let chemin = std::env::temp_dir().join(format!("eo-pertes-bande-{}.db", std::process::id()));
        let options = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(&chemin)
            .create_if_missing(true)
            .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal);
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect_with(options).await?;
        crate::db::init(&pool).await?;
        let state = AppState::new(
            Config { bind: "127.0.0.1:8080".parse()?, db_path: chemin.clone(), secure_cookies: false },
            pool,
            crate::templates::build()?,
        );
        sqlx::raw_sql(
            "INSERT INTO bande(id,code,active,date_mb) VALUES(404,'B1.05',1,'2026-05-19'),(405,'B9.99',1,'2026-05-19'); \
             INSERT INTO truie(id,num_travail,statut,rang,reformee,mere_cochette,bande_code,date_reforme,motif_sortie) VALUES \
               (901,'T1','active',1,0,0,'B1.05',NULL,NULL),(902,'T2','morte',1,1,0,NULL,'2026-06-17','Morte'),\
               (903,'T3','reformee',1,1,0,NULL,'2026-06-20','Vente / réforme'); \
             INSERT INTO evenement(id,type,date,truie_id,bande_id,nes_vifs,suivi_actif) VALUES \
               (9001,'mise_bas','2026-05-19',901,404,14,0),(9002,'mise_bas','2026-05-19',902,404,12,0),(9003,'mise_bas','2026-05-19',903,404,10,0); \
             INSERT INTO evenement(id,type,date,truie_id,bande_id,nb_sevres,suivi_actif) VALUES \
               (9004,'sevrage','2026-06-16',901,404,11,0),(9005,'sevrage','2026-06-17',902,404,10,0),(9006,'sevrage','2026-06-16',903,404,9,0); \
             INSERT INTO porccharcutier(bande_code,structure,date_mort,cause_mort,type_perte) VALUES \
               ('B1.05','MATERNITE / M1','2026-05-22','Ecrasés / Truie bloquée','Mort'),\
               ('B1.05','MATERNITE / M2','2026-05-22','Ecrasés / Truie bloquée','Mort'),\
               ('B1.05','MATERNITE / M2','2026-05-25','Digestif','Mort'),\
               ('B1.05','POST-SEVRAGE / Salle 1','2026-06-25','Anormal','Mort'),\
               ('B1.05','POST-SEVRAGE / Salle 2','2026-06-25','Anormal','Mort'),\
               ('B9.99','POST-SEVRAGE / Salle 2','2026-06-25','Anormal','Mort'); \
             INSERT INTO porccharcutier(bande_code,structure) VALUES('B1.05','MATERNITE / M1'); \
             INSERT INTO mouvementstock(bande_code,date,code_ifip,libelle,nombre,est_stock) VALUES('B1.05','2026-06-25','39','pertes PS',2,0); \
             INSERT INTO declarationmort(horodatage,bande_code,date,stade,cause,nombre,declare_par) VALUES \
               ('2026-08-05 09:00','B1.05','2026-08-05','engraissement','Morte',3,'Saisie rapide'),\
               ('2026-05-22 09:00','B1.05','2026-05-22',NULL,'Ecrasés / Truie bloquée',2,'Administrateur'); \
             INSERT INTO perteporcelet(truie_id,bande_id,age_j,nb,cause,date) VALUES(901,404,3,2,'Ecrasés / Truie bloquée','2026-05-22');",
        )
        .execute(&state.pool)
        .await?;
        let p = pertes_de_la_bande(&state.pool, 404, "B1.05").await?;
        // Maternité : 36 nés vifs − 30 sevrés = 6 perdus, dont 3 détaillés.
        assert_eq!(p["stades"][0]["nombre"], 6);
        assert_eq!(p["stades"][0]["detail"], 3);
        assert_eq!(p["stades"][0]["sans_detail"], 3);
        assert_eq!(p["stades"][0]["taux"], 16.7);
        // Post-sevrage : 2 morts (fichier et stock = les mêmes), sur 30 sevrés.
        assert_eq!(p["stades"][1]["nombre"], 2);
        assert_eq!(p["stades"][1]["taux"], 6.7);
        // Engraissement : 3 sur 28 entrés.
        assert_eq!(p["stades"][2]["nombre"], 3);
        assert_eq!(p["stades"][2]["base"], 28);
        assert_eq!(p["total"], 11);
        assert_eq!(p["lignes"].as_array().unwrap().len(), 4);
        assert_eq!(p["lignes"][0]["motif"], "Ecrasés / Truie bloquée");
        assert_eq!(p["lignes"][0]["nombre"], 2);
        // Truie T2 morte le jour du sevrage ; T3 vendue ne compte pas.
        assert_eq!(p["truies_nombre"], 1);
        assert_eq!(p["truies"][0]["num_travail"], "T2");
        assert_eq!(p["truies_bande"], 3);

        // La page elle-même affiche le bloc.
        let html = bande_detail(
            State(state.clone()),
            Extension(super::super::documents::tests::session()),
            Path(404),
        )
        .await?
        .0;
        assert!(html.contains("id=\"pertes\""), "bloc Pertes absent");
        assert!(html.contains("Ecrasés"), "motif absent de la page");
        assert!(html.contains("T2"));
        drop(state);
        for suffixe in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffixe}", chemin.display()));
        }
        Ok(())
    }
}
