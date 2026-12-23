//! Saisie groupée de porcelets (boucles RFID lues à la suite) et futures
//! cochettes possibles : des femelles suivies comme porcs jusqu'à ce qu'on
//! les garde.
use super::*;

pub(super) async fn contexte(pool: &SqlitePool, ctx: &mut Map<String, Value>) -> AppResult<()> {
    db::cochette_possible_table(pool).await?;
    let bandes = generic_rows(pool, "SELECT code,date_mb FROM bande WHERE code IS NOT NULL ORDER BY date(date_mb) DESC,code LIMIT 16").await?;
    let possibles = generic_rows(pool, "SELECT p.id,p.rfid,p.bande_code,p.date_naissance,p.mere_courante AS mere FROM cochette_possible c JOIN porccharcutier p ON p.id=c.porc_id WHERE p.date_mort IS NULL ORDER BY date(p.date_naissance),p.bande_code,p.id").await?;
    ctx.insert("bandes_saisie".into(), Value::Array(bandes));
    ctx.insert("cochettes_possibles".into(), Value::Array(possibles));
    Ok(())
}

/// Une boucle par ligne (le lecteur envoie « Entrée » après chaque lecture) ;
/// virgules et points-virgules séparent aussi.
fn lire_boucles(texte: &str) -> AppResult<Vec<String>> {
    let mut boucles: Vec<String> = Vec::new();
    for ligne in texte.split(['\n', ',', ';']) {
        let boucle: String = ligne.chars().filter(|c| !c.is_whitespace()).collect();
        if boucle.is_empty() {
            continue;
        }
        if boucles.contains(&boucle) {
            return Err(AppError::Invalid(format!("La boucle {boucle} est saisie deux fois")));
        }
        boucles.push(boucle);
    }
    Ok(boucles)
}

async fn enregistrer_lot(pool: &SqlitePool, form: &HashMap<String, String>) -> AppResult<(usize, String)> {
    db::cochette_possible_table(pool).await?;
    let bande = form_text(form, "bande_code").ok_or_else(|| AppError::Invalid("Choisissez la bande".into()))?;
    let sexe = match form_text(form, "sexe").as_deref() {
        Some("F") => "F",
        Some("M") => "M",
        _ => return Err(AppError::Invalid("Choisissez femelles ou mâles".into())),
    };
    let cochettes = form.contains_key("cochettes");
    if cochettes && sexe != "F" {
        return Err(AppError::Invalid("Seules des femelles peuvent être de futures cochettes".into()));
    }
    let boucles = lire_boucles(form.get("boucles").map(String::as_str).unwrap_or(""))?;
    let sans_boucle = match form_text(form, "nombre") {
        Some(n) => n.parse::<usize>().ok().filter(|n| *n <= 500).ok_or_else(|| AppError::Invalid("Nombre sans boucle : de 0 à 500".into()))?,
        None => 0,
    };
    let total = boucles.len() + sans_boucle;
    if total == 0 {
        return Err(AppError::Invalid("Lisez des boucles ou indiquez un nombre".into()));
    }
    let mere = form_text(form, "mere");
    let saisie = form_date(form, "date_naissance")?;
    // Tout ou rien : une boucle refusée n'enregistre aucun animal.
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let date_mb: Option<Option<String>> = sqlx::query_scalar("SELECT date(date_mb) FROM bande WHERE code=?")
        .bind(&bande)
        .fetch_optional(&mut *tx)
        .await?;
    let Some(date_mb) = date_mb else {
        return Err(AppError::Invalid(format!("Bande {bande} inconnue")));
    };
    let naissance = saisie.or(date_mb);
    for boucle in &boucles {
        let prise: i64 = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM porccharcutier WHERE rfid=? AND date_mort IS NULL) OR EXISTS(SELECT 1 FROM truie WHERE rfid=? AND reformee=0)")
            .bind(boucle)
            .bind(boucle)
            .fetch_one(&mut *tx)
            .await?;
        if prise != 0 {
            return Err(AppError::Invalid(format!("La boucle {boucle} est déjà attribuée : rien n’a été enregistré")));
        }
    }
    let animaux = boucles.iter().map(|b| Some(b.as_str())).chain(std::iter::repeat_n(None, sans_boucle));
    for boucle in animaux {
        let id = sqlx::query("INSERT INTO porccharcutier(rfid,bande_code,date_naissance,sexe,mere_courante) VALUES(?,?,?,?,?)")
            .bind(boucle)
            .bind(&bande)
            .bind(&naissance)
            .bind(sexe)
            .bind(&mere)
            .execute(&mut *tx)
            .await?
            .last_insert_rowid();
        if cochettes {
            sqlx::query("INSERT OR REPLACE INTO cochette_possible(porc_id,date) VALUES(?,?)")
                .bind(id)
                .bind(today_iso())
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;
    let quoi = match (cochettes, sexe) {
        (true, _) => "future(s) cochette(s) possible(s)",
        (_, "F") => "porcelet(s) femelle(s)",
        _ => "porcelet(s) mâle(s)",
    };
    Ok((total, format!("{total} {quoi} · bande {bande} · {} avec boucle", boucles.len())))
}

pub(super) async fn enregistrer(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let (_, detail) = enregistrer_lot(&state.pool, &form).await?;
    db::journal(&state.pool, &session.nom, "enregistrer", "porcelets", &detail, "/charcutiers").await;
    let cible = if form.contains_key("cochettes") { "/cochettes#possibles" } else { "/charcutiers" };
    Ok(Redirect::to(cible).into_response())
}

/// Garde une future cochette : elle devient une cochette (rang 0) avec son
/// numéro de travail ; sa fiche porc disparaît, sauf si elle a des soins.
async fn garder_cochette(pool: &SqlitePool, id: i64, numero: &str) -> AppResult<()> {
    db::cochette_possible_table(pool).await?;
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let porc: Option<(Option<String>, Option<String>, Option<String>)> = sqlx::query_as("SELECT p.rfid,date(p.date_naissance),p.bande_code FROM cochette_possible c JOIN porccharcutier p ON p.id=c.porc_id WHERE p.id=?")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
    let Some((rfid, naissance, bande)) = porc else {
        return Err(AppError::Invalid("Cette future cochette n’est plus dans la liste".into()));
    };
    let existe: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM truie WHERE num_travail=? AND reformee=0")
        .bind(numero)
        .fetch_one(&mut *tx)
        .await?;
    if existe != 0 {
        return Err(AppError::Invalid(format!("Le numéro {numero} est déjà utilisé")));
    }
    let note = bande.map(|b| format!("Née dans la bande {b}"));
    sqlx::query("INSERT INTO truie(num_travail,rfid,date_naissance,date_entree,statut,reformee,rang,mere_cochette,note) VALUES(?,?,?,?,'active',0,0,0,?)")
        .bind(numero)
        .bind(&rfid)
        .bind(&naissance)
        .bind(today_iso())
        .bind(&note)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM cochette_possible WHERE porc_id=?").bind(id).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM porccharcutier WHERE id=? AND NOT EXISTS(SELECT 1 FROM traitementcharcutier WHERE charcutier_id=?)")
        .bind(id)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

pub(super) async fn garder(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let numero = form_text(&form, "numero").ok_or_else(|| AppError::Invalid("Donnez son numéro de travail".into()))?;
    garder_cochette(&state.pool, id, &numero).await?;
    db::journal(&state.pool, &session.nom, "garder en cochette", "truie", &numero, "/cochettes").await;
    Ok(Redirect::to("/cochettes#possibles").into_response())
}

/// Retire de la liste sans supprimer l'animal.
pub(super) async fn ecarter(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    db::cochette_possible_table(&state.pool).await?;
    sqlx::query("DELETE FROM cochette_possible WHERE porc_id=?").bind(id).execute(&state.pool).await?;
    db::journal(&state.pool, &session.nom, "écarter", "future cochette", &id.to_string(), "/cochettes").await;
    Ok(Redirect::to("/cochettes#possibles").into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn huit_cochettes_sans_boucle_puis_une_gardee() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::raw_sql("CREATE TABLE porccharcutier(id INTEGER PRIMARY KEY,rfid TEXT,bande_code TEXT,date_naissance TEXT,sexe TEXT,mere_courante TEXT,date_mort TEXT); \
            CREATE TABLE truie(id INTEGER PRIMARY KEY,num_travail TEXT,rfid TEXT,date_naissance TEXT,date_entree TEXT,statut TEXT,reformee INTEGER,rang INTEGER,mere_cochette INTEGER,note TEXT); \
            CREATE TABLE traitementcharcutier(charcutier_id INTEGER); CREATE TABLE bande(code TEXT,date_mb TEXT); INSERT INTO bande VALUES('B1','2026-07-08');")
            .execute(&pool).await.unwrap();
        let mut form: HashMap<String, String> = [("bande_code", "B1"), ("sexe", "F"), ("cochettes", "1"), ("nombre", "8")]
            .iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        assert_eq!(enregistrer_lot(&pool, &form).await.map_err(|e| format!("{e:?}")).unwrap().0, 8);
        // Une boucle déjà prise refuse tout le lot.
        form.insert("nombre".into(), "0".into());
        form.insert("boucles".into(), "111\r\n222\n".into());
        assert_eq!(enregistrer_lot(&pool, &form).await.map_err(|e| format!("{e:?}")).unwrap().0, 2);
        form.insert("boucles".into(), "333\n111".into());
        assert!(enregistrer_lot(&pool, &form).await.is_err());
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM porccharcutier").fetch_one(&pool).await.unwrap();
        assert_eq!(n, 10);
        let id: i64 = sqlx::query_scalar("SELECT id FROM porccharcutier WHERE rfid='111'").fetch_one(&pool).await.unwrap();
        garder_cochette(&pool, id, "C1").await.map_err(|e| format!("{e:?}")).unwrap();
        let (rfid, naissance): (String, String) = sqlx::query_as("SELECT rfid,date_naissance FROM truie WHERE num_travail='C1' AND rang=0").fetch_one(&pool).await.unwrap();
        assert_eq!((rfid.as_str(), naissance.as_str()), ("111", "2026-07-08"));
        let mut ctx = Map::new();
        contexte(&pool, &mut ctx).await.map_err(|e| format!("{e:?}")).unwrap();
        assert_eq!(ctx["cochettes_possibles"].as_array().unwrap().len(), 9);
    }
}
