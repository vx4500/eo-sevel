//! Cochettes en préparation (module Génétique avancée) : déclaration avant
//! leur première insémination, avec la date de début et la bande visée.
use super::*;

/// Cochettes (rang 0, présentes) pas encore inséminées.
const COCHETTES: &str = "t.reformee=0 AND COALESCE(t.rang,0)=0 AND t.num_travail<>'NULL-SOW' \
    AND NOT EXISTS(SELECT 1 FROM evenement e WHERE e.truie_id=t.id AND e.type='ia')";

pub(super) async fn contexte(pool: &SqlitePool, ctx: &mut Map<String, Value>) -> AppResult<()> {
    db::cochette_preparation_table(pool).await?;
    let en_preparation = generic_rows(pool, &format!("SELECT t.id,t.num_travail,t.race,t.date_naissance,p.date_debut,p.note,b.code AS bande,CAST(julianday('now','localtime')-julianday(p.date_debut) AS INTEGER) AS jours FROM cochette_preparation p JOIN truie t ON t.id=p.truie_id LEFT JOIN bande b ON b.id=p.bande_id WHERE {COCHETTES} ORDER BY p.date_debut,t.num_travail")).await?;
    let disponibles = generic_rows(pool, &format!("SELECT t.id,t.num_travail,t.race,t.date_naissance FROM truie t WHERE {COCHETTES} AND NOT EXISTS(SELECT 1 FROM cochette_preparation p WHERE p.truie_id=t.id) ORDER BY t.num_travail")).await?;
    let bandes = generic_rows(pool, "SELECT id,code FROM bande WHERE active=1 ORDER BY date(date_mb) DESC,code").await?;
    ctx.insert("en_preparation".into(), Value::Array(en_preparation));
    ctx.insert("cochettes_disponibles".into(), Value::Array(disponibles));
    ctx.insert("bandes_visees".into(), Value::Array(bandes));
    ctx.insert("today".into(), json!(today_iso()));
    Ok(())
}

fn exiger_module(session: &SessionData) -> AppResult<()> {
    if !session.module_genetique {
        return Err(AppError::Invalid("Activez d’abord la Génétique avancée dans les paramètres".into()));
    }
    Ok(())
}

pub(super) async fn declarer(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    exiger_module(&session)?;
    db::cochette_preparation_table(&state.pool).await?;
    let date = form_date_or_today(&form, "date")?;
    let bande = form_i64(&form, "bande_id");
    let note = form_text(&form, "note");
    let mut ids = form_selected_ids(&form, "truie_");
    let numeros: Vec<String> = form_text(&form, "numeros")
        .unwrap_or_default()
        .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
        .filter(|n| !n.is_empty())
        .map(str::to_string)
        .collect();
    if ids.is_empty() && numeros.is_empty() {
        return Err(AppError::Invalid("Cochez une cochette ou saisissez un numéro".into()));
    }
    // Tout ou rien : un numéro refusé n'enregistre aucune cochette.
    let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    for numero in &numeros {
        let existante: Option<(i64, i64)> = sqlx::query_as("SELECT id,COALESCE(rang,0) FROM truie WHERE num_travail=? AND reformee=0")
            .bind(numero)
            .fetch_optional(&mut *tx)
            .await?;
        let id = match existante {
            Some((id, 0)) => id,
            Some(_) => return Err(AppError::Invalid(format!("{numero} est déjà une truie, pas une cochette"))),
            None => sqlx::query("INSERT INTO truie(num_travail,date_entree,statut,reformee,rang,mere_cochette) VALUES(?,?,'active',0,0,0)")
                .bind(numero)
                .bind(&date)
                .execute(&mut *tx)
                .await?
                .last_insert_rowid(),
        };
        ids.push(id);
    }
    ids.sort_unstable();
    ids.dedup();
    for id in &ids {
        sqlx::query("INSERT OR REPLACE INTO cochette_preparation(truie_id,date_debut,bande_id,note) VALUES(?,?,?,?)")
            .bind(id)
            .bind(&date)
            .bind(bande)
            .bind(&note)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    db::journal(&state.pool, &session.nom, "préparer", "cochettes", &format!("{} cochette(s) à partir du {date}", ids.len()), "/cochettes").await;
    Ok(Redirect::to("/cochettes#preparation").into_response())
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn les_cochettes_en_preparation_sortent_apres_leur_ia() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::raw_sql("CREATE TABLE truie(id INTEGER PRIMARY KEY,num_travail TEXT,race TEXT,date_naissance TEXT,rang INTEGER,reformee INTEGER); \
            CREATE TABLE evenement(truie_id INTEGER,type TEXT); CREATE TABLE bande(id INTEGER PRIMARY KEY,code TEXT,date_mb TEXT,active INTEGER); \
            INSERT INTO truie VALUES(1,'C1',NULL,NULL,0,0),(2,'C2',NULL,NULL,0,0),(3,'T3',NULL,NULL,2,0); INSERT INTO evenement VALUES(2,'ia');")
            .execute(&pool).await.unwrap();
        crate::db::cochette_preparation_table(&pool).await.unwrap();
        sqlx::raw_sql("INSERT INTO cochette_preparation(truie_id,date_debut) VALUES(1,'2026-12-01'),(2,'2026-12-01')").execute(&pool).await.unwrap();
        let mut ctx = serde_json::Map::new();
        super::contexte(&pool, &mut ctx).await.map_err(|e| format!("{e:?}")).unwrap();
        assert_eq!(ctx["en_preparation"].as_array().unwrap().len(), 1);
        assert!(ctx["cochettes_disponibles"].as_array().unwrap().is_empty());
    }
}

pub(super) async fn retirer(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    exiger_module(&session)?;
    db::cochette_preparation_table(&state.pool).await?;
    sqlx::query("DELETE FROM cochette_preparation WHERE truie_id=?").bind(id).execute(&state.pool).await?;
    db::journal(&state.pool, &session.nom, "retirer de la préparation", "cochettes", &id.to_string(), "/cochettes").await;
    Ok(Redirect::to("/cochettes#preparation").into_response())
}
