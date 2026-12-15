//! Sortie de bande des truies non pleines (Paramètres → modules) : une truie
//! qui n'a ni écho « pleine » ni mise-bas depuis sa dernière IA dans la bande
//! quitte la bande N jours après la première écho faite dans la bande après
//! cette IA (15 jours par défaut, 0 = jamais). Elle redevient « hors bande »
//! et attend sa remise en bande. Chaque sortie est notée au journal.

use super::*;

pub(super) const CLE_JOURS: &str = "sortie_bande_sans_echo_jours";

/// Délai après l'écho de la bande (15 par défaut, 0 = règle coupée).
pub(super) async fn jours(pool: &SqlitePool) -> i64 {
    sqlx::query_scalar::<_, Option<String>>("SELECT valeur FROM parametre WHERE cle=?")
        .bind(CLE_JOURS)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
        .flatten()
        .and_then(|v| v.trim().parse::<i64>().ok())
        .unwrap_or(15)
        .clamp(0, 60)
}

/// Truies à sortir le jour `aujourdhui` : (id, numéro, bande, date de l'écho).
async fn a_sortir(pool: &SqlitePool, aujourdhui: &str, jours: i64) -> AppResult<Vec<(i64, String, String, String)>> {
    Ok(sqlx::query_as(
        "WITH s AS (SELECT t.id,t.num_travail,b.id AS bid,b.code, \
            (SELECT MAX(date(x.date)) FROM evenement x WHERE x.truie_id=t.id AND x.type='ia' AND x.bande_id=b.id) AS ia \
            FROM truie t JOIN bande b ON b.code=t.bande_code WHERE t.reformee=0), \
         e AS (SELECT s.*,(SELECT MIN(date(x.date)) FROM evenement x WHERE x.bande_id=s.bid \
            AND x.type IN ('echo','echographie') AND date(x.date)>s.ia) AS echo FROM s WHERE s.ia IS NOT NULL) \
         SELECT id,num_travail,code,echo FROM e WHERE echo IS NOT NULL AND date(echo,'+'||?2||' day')<?1 \
           AND NOT EXISTS(SELECT 1 FROM evenement x WHERE x.truie_id=e.id AND date(x.date)>e.ia \
             AND ((x.type IN ('echo','echographie') AND x.resultat='pleine') OR x.type='mise_bas')) \
         ORDER BY code,num_travail",
    )
    .bind(aujourdhui)
    .bind(jours)
    .fetch_all(pool)
    .await?)
}

/// Sort de leur bande les truies non pleines. Renvoie « numéro (bande) ».
pub(crate) async fn appliquer(pool: &SqlitePool, aujourdhui: &str) -> AppResult<Vec<String>> {
    let jours = jours(pool).await;
    if jours == 0 {
        return Ok(Vec::new());
    }
    let mut sorties = Vec::new();
    for (id, num, bande, echo) in a_sortir(pool, aujourdhui, jours).await? {
        let fait = sqlx::query("UPDATE truie SET bande_code=NULL,updated_at=CURRENT_TIMESTAMP WHERE id=? AND bande_code=?")
            .bind(id)
            .bind(&bande)
            .execute(pool)
            .await?
            .rows_affected();
        if fait == 0 {
            continue;
        }
        let echo_lisible = chrono::NaiveDate::parse_from_str(&echo, "%Y-%m-%d")
            .map(|d| d.format("%d/%m/%Y").to_string())
            .unwrap_or(echo);
        db::journal(
            pool,
            "Automatique",
            "sortie_bande",
            "truie",
            &format!("Truie {num} sortie de la bande {bande} : pas déclarée pleine {jours} jours après l’écho du {echo_lisible}"),
            "/",
        )
        .await;
        sorties.push(format!("{num} ({bande})"));
    }
    Ok(sorties)
}

/// Vérifie au démarrage puis toutes les heures.
pub(crate) async fn boucle(pool: SqlitePool) {
    loop {
        let aujourdhui = Local::now().date_naive().to_string();
        match appliquer(&pool, &aujourdhui).await {
            Ok(sorties) if !sorties.is_empty() => {
                tracing::info!(truies = %sorties.join(", "), "Truies non pleines sorties de leur bande");
            }
            Ok(_) => {}
            Err(e) => tracing::warn!(error = %e, "Sortie de bande des non pleines impossible"),
        }
        tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn non_pleines_sortent_15_jours_apres_l_echo() -> anyhow::Result<()> {
        let state = super::super::documents::tests::state().await;
        let pool = &state.pool;
        sqlx::raw_sql("INSERT INTO bande(id,code,active) VALUES(1,'B1.47',1); \
            INSERT INTO truie(id,num_travail,statut,rang,reformee,mere_cochette,bande_code) VALUES \
              (1,'PLEINE','active',2,0,0,'B1.47'),(2,'SANSECHO','active',2,0,0,'B1.47'),(3,'VIDE','active',2,0,0,'B1.47'), \
              (4,'MISEBAS','active',2,0,0,'B1.47'),(5,'SANSIA','active',2,0,0,'B1.47'),(6,'IATARDIVE','active',2,0,0,'B1.47'), \
              (7,'REFORMEE','active',2,1,0,'B1.47'); \
            INSERT INTO evenement(type,date,truie_id,bande_id,resultat,suivi_actif) VALUES \
              ('ia','2026-11-16',1,1,NULL,0),('ia','2026-11-16',2,1,NULL,0),('ia','2026-11-17',3,1,NULL,0), \
              ('ia','2026-11-16',4,1,NULL,0),('ia','2026-12-20',6,1,NULL,0),('ia','2026-11-16',7,1,NULL,0), \
              ('echo','2026-10-01',2,1,'pleine',0), \
              ('echographie','2026-12-11',1,1,'pleine',0),('echographie','2026-12-11',3,1,'vide',0), \
              ('mise_bas','2026-12-12',4,1,NULL,0);")
            .execute(pool)
            .await?;
        // Le 15e jour après l'écho, personne ne sort encore.
        assert!(appliquer(pool, "2026-12-26").await?.is_empty());
        // Le lendemain : sans écho (l'écho « pleine » d'octobre est d'un
        // autre cycle) et vide sortent ; pleine, mise-bas, sans IA, IA
        // après l'écho et réformée restent.
        assert_eq!(appliquer(pool, "2026-12-27").await?, vec!["SANSECHO (B1.47)", "VIDE (B1.47)"]);
        let restent: Vec<String> = sqlx::query_scalar("SELECT num_travail FROM truie WHERE bande_code='B1.47' ORDER BY id").fetch_all(pool).await?;
        assert_eq!(restent, vec!["PLEINE", "MISEBAS", "SANSIA", "IATARDIVE", "REFORMEE"]);
        let journal: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM journal WHERE action='sortie_bande'").fetch_one(pool).await?;
        assert_eq!(journal, 2);
        // Une seconde passe ne refait rien.
        assert!(appliquer(pool, "2026-12-28").await?.is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn zero_jour_coupe_la_regle() -> anyhow::Result<()> {
        let state = super::super::documents::tests::state().await;
        let pool = &state.pool;
        sqlx::raw_sql("INSERT INTO parametre(cle,valeur) VALUES('sortie_bande_sans_echo_jours','0'); \
            INSERT INTO bande(id,code,active) VALUES(1,'B1',1); \
            INSERT INTO truie(id,num_travail,statut,rang,reformee,mere_cochette,bande_code) VALUES(1,'T1','active',2,0,0,'B1'); \
            INSERT INTO evenement(type,date,truie_id,bande_id,resultat,suivi_actif) VALUES \
              ('ia','2026-11-16',1,1,NULL,0),('echographie','2026-12-11',1,1,'vide',0);")
            .execute(pool)
            .await?;
        assert!(appliquer(pool, "2027-02-01").await?.is_empty());
        Ok(())
    }
}
