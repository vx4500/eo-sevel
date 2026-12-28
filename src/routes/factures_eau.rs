use super::*;

pub(super) async fn ajouter(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let amount = economic_amount(&form, "montant_ht")
        .ok_or_else(|| AppError::Invalid("Montant HT obligatoire".into()))?;
    let date = form_date(&form, "date")?
        .ok_or_else(|| AppError::Invalid("Date de la facture obligatoire".into()))?;
    let jour = NaiveDate::parse_from_str(&date, "%Y-%m-%d")
        .map_err(|_| AppError::Invalid("Date invalide".into()))?;
    // Sans période saisie : l'année qui précède la facture.
    let fin = form_date(&form, "periode_fin")?.unwrap_or_else(|| date.clone());
    let debut = form_date(&form, "periode_debut")?
        .unwrap_or_else(|| (jour - chrono::Duration::days(364)).format("%Y-%m-%d").to_string());
    let lire = |d: &str| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok();
    let duree = lire(&debut).zip(lire(&fin)).map(|(d, f)| (f - d).num_days());
    if !duree.is_some_and(|n| (0..=1100).contains(&n)) {
        return Err(AppError::Invalid("Période invalide : le début doit précéder la fin (3 ans au plus).".into()));
    }
    let site = form_i64(&form, "site_id");
    if let Some(site) = site {
        let connu: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM site WHERE id=?").bind(site).fetch_one(&state.pool).await?;
        if connu != 1 {
            return Err(AppError::Invalid("Site inconnu.".into()));
        }
    }
    let numero = form_text(&form, "num_facture");
    if let Some(numero) = &numero {
        let deja: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM achateau WHERE num_facture=?").bind(numero).fetch_one(&state.pool).await?;
        if deja > 0 {
            return Err(AppError::Invalid(format!("La facture d'eau {numero} est déjà enregistrée.")));
        }
    }
    let id = sqlx::query("INSERT INTO achateau(date,periode_debut,periode_fin,site_id,fournisseur,num_facture,volume_m3,montant_ht) VALUES(?,?,?,?,?,?,?,?)")
        .bind(&date)
        .bind(&debut)
        .bind(&fin)
        .bind(site)
        .bind(form_text(&form, "fournisseur"))
        .bind(numero)
        .bind(form_f64(&form, "volume_m3"))
        .bind(amount)
        .execute(&state.pool)
        .await?
        .last_insert_rowid();
    crate::affectation::repartir_eau(&state.pool, id).await.map_err(AppError::Internal)?;
    Ok(Redirect::to("/economique?secteur=eau").into_response())
}

pub(super) async fn supprimer(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let mut tx = state.pool.begin().await?;
    sqlx::query("DELETE FROM affectationeau WHERE facture_id=?").bind(id).execute(&mut *tx).await?;
    let fait = sqlx::query("DELETE FROM achateau WHERE id=?").bind(id).execute(&mut *tx).await?;
    if fait.rows_affected() != 1 {
        return Err(AppError::NotFound);
    }
    tx.commit().await?;
    Ok(Redirect::to("/economique?secteur=eau").into_response())
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn la_facture_d_eau_se_partage_selon_les_animaux_presents() -> anyhow::Result<()> {
        let state = super::documents::tests::state().await;
        sqlx::raw_sql("INSERT INTO site(id,code,nom) VALUES(91,'T1','Essai'); \
            INSERT INTO salle(id,nom,site_id) VALUES(91,'Engraissement essai',91); \
            INSERT INTO bande(id,code) VALUES(91,'E1'),(92,'E2'); \
            INSERT INTO transfert(date,bande_id,espece,nombre,salle_dest_id) VALUES('2026-01-01',91,'porc',300,91),('2026-01-01',92,'porc',100,91); \
            INSERT INTO achateau(id,date,periode_debut,periode_fin,site_id,montant_ht) VALUES(91,'2026-03-01','2026-02-01','2026-03-01',91,400);")
            .execute(&state.pool).await?;
        crate::affectation::repartir_eau(&state.pool, 91).await?;
        let parts: Vec<(i64, f64)> = sqlx::query_as("SELECT bande_id,part FROM affectationeau WHERE facture_id=91 ORDER BY bande_id")
            .fetch_all(&state.pool).await?;
        assert_eq!(parts.len(), 2);
        assert!((parts[0].1 - 0.75).abs() < 1e-9, "{parts:?}");
        assert!((parts[1].1 - 0.25).abs() < 1e-9, "{parts:?}");

        // Une bande partie plus tard ailleurs buvait ici avant son départ.
        sqlx::raw_sql("INSERT INTO site(id,code,nom) VALUES(92,'T2','Ailleurs'); \
            INSERT INTO salle(id,nom,site_id) VALUES(92,'Mater essai',91),(93,'Engraissement ailleurs',92); \
            INSERT INTO bande(id,code,date_mb,site) VALUES(93,'E3','2026-01-10','T2'); \
            INSERT INTO transfert(date,bande_id,espece,nombre,salle_dest_id) VALUES('2026-06-01',93,'porc',200,93); \
            INSERT INTO truie(num_travail,statut,rang,reformee,mere_cochette,bande_code) VALUES('T93','active',1,0,0,'E3');")
            .execute(&state.pool).await?;
        crate::affectation::repartir_eau(&state.pool, 91).await?;
        let e3: f64 = sqlx::query_scalar("SELECT COALESCE(SUM(part),0.0) FROM affectationeau WHERE facture_id=91 AND bande_id=93")
            .fetch_one(&state.pool).await?;
        assert!(e3 > 0.0, "E3 absente");
        Ok(())
    }
}
