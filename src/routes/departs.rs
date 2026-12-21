//! Départs prévus (/departs) : le camion est annoncé (date, heure, nombre de
//! porcs). Une fois l'heure passée, le logiciel demande combien de porcs ont
//! été prélevés dans chaque salle et enregistre les sorties (transferts sans
//! destination), ce qui soulage l'effectif des salles.

use super::*;
use chrono::Datelike;

/// Départs pas encore confirmés, les plus proches d'abord. `a_confirmer` :
/// l'heure est passée.
pub(super) async fn a_venir(pool: &SqlitePool) -> AppResult<Vec<Value>> {
    let maintenant = Local::now().format("%Y-%m-%dT%H:%M").to_string();
    let lignes: Vec<(i64, String, i64, Option<String>)> = sqlx::query_as(
        "SELECT id,date_heure,nombre,note FROM depart_prevu WHERE fait=0 ORDER BY date_heure,id",
    )
    .fetch_all(pool)
    .await?;
    Ok(lignes
        .into_iter()
        .map(|(id, dh, nombre, note)| {
            json!({"id": id, "date_heure": dh, "quand": lisible(&dh), "nombre": nombre,
                   "note": note, "a_confirmer": dh <= maintenant})
        })
        .collect())
}

/// « lundi 05/10 à 01:00 ».
fn lisible(dh: &str) -> String {
    const JOURS: [&str; 7] = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];
    match chrono::NaiveDateTime::parse_from_str(dh, "%Y-%m-%dT%H:%M") {
        Ok(d) => format!("{} {}", JOURS[d.weekday().num_days_from_monday() as usize], d.format("%d/%m à %H:%M")),
        Err(_) => dh.to_string(),
    }
}

/// « jeudi 04/12 ».
fn jour_lisible(d: chrono::NaiveDate) -> String {
    const JOURS: [&str; 7] = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];
    format!("{} {}", JOURS[d.weekday().num_days_from_monday() as usize], d.format("%d/%m"))
}

/// « B1.05 » ou « B1.05 (27), B3.14 (35) » quand plusieurs bandes partent.
fn bandes_lisibles(bandes: &[(String, i64)]) -> String {
    if bandes.len() == 1 {
        return bandes[0].0.clone();
    }
    bandes.iter().map(|(code, n)| format!("{code} ({n})")).collect::<Vec<_>>().join(", ")
}

/// Derniers départs : ceux annoncés et confirmés, plus les porcs mis sur le
/// quai sans départ annoncé (Transferts → Quai), avec la bande et la semaine
/// pour savoir quel groupe est parti. Un quai mis dans les 2 jours avant un
/// départ annoncé appartient à ce départ et n'est pas compté deux fois.
pub(super) async fn departs_passes(pool: &SqlitePool) -> AppResult<Vec<Value>> {
    let annonces: Vec<(String, i64, Option<i64>, Option<String>)> = sqlx::query_as(
        "SELECT date_heure,nombre,nombre_reel,note FROM depart_prevu WHERE fait=1 ORDER BY date_heure DESC LIMIT 20",
    )
    .fetch_all(pool)
    .await?;
    let sorties: Vec<(String, String, i64, i64)> = sqlx::query_as(
        "SELECT date(t.date),COALESCE(b.code,'bande ?'),CAST(SUM(t.nombre) AS INTEGER),MAX(CASE WHEN t.note LIKE 'Quai%' THEN 1 ELSE 0 END) \
         FROM transfert t LEFT JOIN bande b ON b.id=t.bande_id \
         WHERE t.espece='porc' AND t.case_dest_id IS NULL AND (t.note LIKE 'Départ du%' OR t.note LIKE 'Quai%') \
         GROUP BY date(t.date),b.code ORDER BY date(t.date),b.code",
    )
    .fetch_all(pool)
    .await?;
    let sorties: Vec<(chrono::NaiveDate, String, i64, bool)> = sorties
        .into_iter()
        .filter_map(|(d, code, n, quai)| chrono::NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok().map(|d| (d, code, n, quai == 1)))
        .collect();
    let mut prises = vec![false; sorties.len()];
    let mut liste: Vec<(chrono::NaiveDate, String, Value)> = Vec::new();
    for (dh, nombre, reel, note) in annonces {
        let Some(jour) = dh.get(..10).and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()) else { continue };
        let mut bandes = Vec::new();
        for (i, (d, code, n, _)) in sorties.iter().enumerate() {
            if !prises[i] && *d <= jour && *d >= jour - chrono::Duration::days(2) {
                prises[i] = true;
                bandes.push((code.clone(), *n));
            }
        }
        liste.push((jour, dh.clone(), json!({
            "quand": lisible(&dh), "semaine": jour.iso_week().week(), "nombre": nombre, "reel": reel,
            "note": note, "quai": false, "bandes": bandes_lisibles(&bandes),
        })));
    }
    // Porcs mis sur le quai sans départ annoncé : une ligne par jour.
    let mut i = 0;
    while i < sorties.len() {
        let jour = sorties[i].0;
        let mut bandes = Vec::new();
        let mut quai = false;
        while i < sorties.len() && sorties[i].0 == jour {
            if !prises[i] {
                bandes.push((sorties[i].1.clone(), sorties[i].2));
                quai |= sorties[i].3;
            }
            i += 1;
        }
        if bandes.is_empty() {
            continue;
        }
        let total: i64 = bandes.iter().map(|b| b.1).sum();
        liste.push((jour, String::new(), json!({
            "quand": jour_lisible(jour), "semaine": jour.iso_week().week(), "nombre": total, "reel": total,
            "note": Value::Null, "quai": quai, "bandes": bandes_lisibles(&bandes),
        })));
    }
    liste.sort_by(|a, b| (b.0, &b.1).cmp(&(a.0, &a.1)));
    Ok(liste.into_iter().take(20).map(|(_, _, v)| v).collect())
}

/// Une ligne par case et par bande présentes : ce que le départ peut prélever.
struct LigneDepart {
    salle_id: i64,
    salle: String,
    case_id: i64,
    case_nom: String,
    bande_id: i64,
    code: String,
    reste: i64,
}

/// Lignes case × bande où il y a des porcs aujourd'hui.
async fn lignes_par_bande(pool: &SqlitePool) -> AppResult<Vec<LigneDepart>> {
    let aujourdhui = Local::now().format("%Y-%m-%d").to_string();
    let salles: Vec<(i64, String)> =
        sqlx::query_as("SELECT id, nom FROM salle ORDER BY ordre, nom").fetch_all(pool).await?;
    let mut sortie = Vec::new();
    for (salle_id, salle) in salles {
        let cases: Vec<(i64, String)> =
            sqlx::query_as("SELECT id, nom FROM casesalle WHERE salle_id=? ORDER BY id")
                .bind(salle_id)
                .fetch_all(pool)
                .await?;
        for (case_id, case_nom) in cases {
            if case_pig_count(pool, case_id).await? <= 0 {
                continue;
            }
            for (bande_id, code, reste) in super::bandes_de_la_case(pool, case_id, &aujourdhui).await? {
                sortie.push(LigneDepart {
                    salle_id,
                    salle: salle.clone(),
                    case_id,
                    case_nom: case_nom.clone(),
                    bande_id,
                    code,
                    reste,
                });
            }
        }
    }
    Ok(sortie)
}

pub(super) async fn page(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
) -> AppResult<Html<String>> {
    let departs = a_venir(&state.pool).await?;
    let lignes: Vec<Value> = lignes_par_bande(&state.pool)
        .await?
        .into_iter()
        .map(|l| json!({"champ": format!("ligne_{}_{}", l.case_id, l.bande_id), "salle": l.salle, "case": l.case_nom, "bande": l.code, "reste": l.reste}))
        .collect();
    let faits = departs_passes(&state.pool).await?;
    let mut ctx = context(&session);
    ctx.insert("quai".into(), Value::Array(quai_en_attente(&state.pool).await?));
    ctx.insert("departs".into(), Value::Array(departs));
    ctx.insert("lignes".into(), Value::Array(lignes));
    ctx.insert("faits".into(), Value::Array(faits));
    render(&state, "departs.html", Value::Object(ctx))
}

pub(super) async fn creer(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let dh = form_text(&form, "date_heure")
        .filter(|v| chrono::NaiveDateTime::parse_from_str(v, "%Y-%m-%dT%H:%M").is_ok())
        .ok_or_else(|| AppError::Invalid("Date et heure du départ obligatoires".into()))?;
    let nombre = form_i64(&form, "nombre")
        .filter(|n| *n > 0)
        .ok_or_else(|| AppError::Invalid("Nombre de porcs invalide".into()))?;
    sqlx::query("INSERT INTO depart_prevu(date_heure,nombre,note) VALUES(?,?,?)")
        .bind(&dh)
        .bind(nombre)
        .bind(form_text(&form, "note"))
        .execute(&state.pool)
        .await?;
    db::journal(&state.pool, &session.nom, "prévoir", "départ", &format!("{dh} · {nombre} porcs"), "/departs").await;
    Ok(Redirect::to("/departs").into_response())
}

/// Change la date, l'heure, le nombre de porcs ou la note d'un départ pas
/// encore confirmé.
pub(super) async fn modifier_depart(pool: &SqlitePool, id: i64, dh: &str, nombre: i64, note: Option<String>) -> AppResult<()> {
    if chrono::NaiveDateTime::parse_from_str(dh, "%Y-%m-%dT%H:%M").is_err() {
        return Err(AppError::Invalid("Date et heure du départ obligatoires".into()));
    }
    if nombre <= 0 {
        return Err(AppError::Invalid("Nombre de porcs invalide".into()));
    }
    let fait = sqlx::query("UPDATE depart_prevu SET date_heure=?, nombre=?, note=? WHERE id=? AND fait=0")
        .bind(dh)
        .bind(nombre)
        .bind(note)
        .bind(id)
        .execute(pool)
        .await?;
    if fait.rows_affected() == 0 {
        return Err(AppError::Invalid("Ce départ n’existe plus ou est déjà confirmé".into()));
    }
    Ok(())
}

pub(super) async fn modifier(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let dh = form_text(&form, "date_heure").unwrap_or_default();
    let nombre = form_i64(&form, "nombre").unwrap_or(0);
    modifier_depart(&state.pool, id, &dh, nombre, form_text(&form, "note")).await?;
    db::journal(&state.pool, &session.nom, "modifier", "départ", &format!("{id} : {dh} · {nombre} porcs"), "/departs").await;
    Ok(Redirect::to("/departs").into_response())
}

pub(super) async fn supprimer(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    sqlx::query("DELETE FROM depart_prevu WHERE id=? AND fait=0").bind(id).execute(&state.pool).await?;
    db::journal(&state.pool, &session.nom, "annuler", "départ", &id.to_string(), "/departs").await;
    Ok(Redirect::to("/departs").into_response())
}

/// Confirmation : `ligne_<case>_<bande>` = porcs prélevés dans cette case pour
/// cette bande. Chaque sortie garde la salle, la case et la bande choisies.
pub(super) async fn confirmer(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let (dh,): (String,) = sqlx::query_as("SELECT date_heure FROM depart_prevu WHERE id=? AND fait=0")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or(AppError::NotFound)?;
    let date = dh.get(..10).unwrap_or(&dh).to_string();
    let mut sorties: Vec<(i64, i64, i64, i64)> = Vec::new();
    let mut total = 0;
    let mut par_case: HashMap<i64, i64> = HashMap::new();
    for ligne in lignes_par_bande(&state.pool).await? {
        let demande = form_i64(&form, &format!("ligne_{}_{}", ligne.case_id, ligne.bande_id)).unwrap_or(0);
        if demande <= 0 {
            continue;
        }
        if demande > ligne.reste {
            return Err(AppError::Invalid(format!(
                "{} · {} · {} : {demande} porcs demandés, {} présents",
                ligne.salle, ligne.case_nom, ligne.code, ligne.reste
            )));
        }
        *par_case.entry(ligne.case_id).or_insert(0) += demande;
        total += demande;
        sorties.push((ligne.salle_id, ligne.case_id, ligne.bande_id, demande));
    }
    if total == 0 {
        return Err(AppError::Invalid("Indiquez combien de porcs sont partis de chaque case et de chaque bande".into()));
    }
    for (case_id, demande) in &par_case {
        let present = case_pig_count(&state.pool, *case_id).await?;
        if *demande > present {
            return Err(AppError::Invalid(format!("Case : {demande} porcs demandés au total, {present} présents")));
        }
    }
    let note = format!("Départ du {}", lisible(&dh));
    let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    for (salle_id, case_id, bande_id, nombre) in sorties {
        sqlx::query("INSERT INTO transfert(date,espece,bande_id,salle_source_id,case_source_id,nombre,note) VALUES(?,'porc',?,?,?,?,?)")
            .bind(&date).bind(bande_id).bind(salle_id).bind(case_id).bind(nombre).bind(&note)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("UPDATE depart_prevu SET fait=1,nombre_reel=? WHERE id=?").bind(total).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    db::journal(&state.pool, &session.nom, "confirmer", "départ", &format!("{dh} · {total} porcs"), "/departs").await;
    Ok(Redirect::to("/departs").into_response())
}

/// Saisie rapide « Quai » : cases où il reste des porcs, avec leur effectif
/// et leur bande, pour choisir d'où partent les porcs mis sur le quai.
pub(super) async fn api_cases_porcs(State(state): State<AppState>) -> AppResult<axum::Json<Value>> {
    let cases: Vec<(i64, String, String, String)> = sqlx::query_as(
        "SELECT c.id,COALESCE(si.nom,si.code,''),s.nom,c.nom FROM casesalle c JOIN salle s ON s.id=c.salle_id \
         LEFT JOIN site si ON si.id=s.site_id ORDER BY s.ordre,s.nom,c.id",
    )
    .fetch_all(&state.pool)
    .await?;
    let mut sortie = Vec::new();
    for (id, site, salle, nom) in cases {
        let n = case_pig_count(&state.pool, id).await?;
        if n <= 0 {
            continue;
        }
        let auj = chrono::Local::now().date_naive().format("%Y-%m-%d").to_string();
        let codes: Vec<String> = super::bandes_de_la_case(&state.pool, id, &auj).await?.into_iter().map(|b| b.1).collect();
        let bande: Option<String> = if codes.is_empty() { None } else { Some(codes.join(" + ")) };
        sortie.push(json!({"id": id, "site": site, "salle": salle, "nom": nom, "porcs": n, "bande": bande}));
    }
    Ok(axum::Json(Value::Array(sortie)))
}

/// Porcs mis sur le quai pour l'abattoir : ils sortent de leur case
/// (transfert sans destination, bande de la case conservée).
pub(super) async fn sortie_quai(
    pool: &SqlitePool,
    case_id: i64,
    nombre: i64,
    date: &str,
    note: Option<String>,
) -> AppResult<()> {
    sortie_quai_bande(pool, case_id, nombre, date, note, None).await
}

/// Comme `sortie_quai`, avec la bande choisie quand la case en loge
/// plusieurs ; sinon la plus nombreuse de la case (`bande_de_la_case`).
pub(super) async fn sortie_quai_bande(
    pool: &SqlitePool,
    case_id: i64,
    nombre: i64,
    date: &str,
    note: Option<String>,
    bande: Option<i64>,
) -> AppResult<()> {
    let (salle_id,): (i64,) = sqlx::query_as("SELECT salle_id FROM casesalle WHERE id=?")
        .bind(case_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::Invalid("Case introuvable".into()))?;
    let present = case_pig_count(pool, case_id).await?;
    if nombre > present {
        return Err(AppError::Invalid(format!("Effectif insuffisant dans la case : {present} porc(s) présent(s)")));
    }
    let bande = match bande {
        Some(b) => Some(b),
        None => super::bande_de_la_case(pool, case_id, date).await?,
    };
    let note = match note {
        Some(n) => format!("Quai — départ abattoir · {n}"),
        None => "Quai — départ abattoir".to_string(),
    };
    let mut tx = pool.begin().await?;
    let transfert = sqlx::query("INSERT INTO transfert(date,espece,bande_id,salle_source_id,case_source_id,nombre,note) VALUES(?,'porc',?,?,?,?,?)")
        .bind(date).bind(bande).bind(salle_id).bind(case_id).bind(nombre).bind(note)
        .execute(&mut *tx)
        .await?
        .last_insert_rowid();
    sqlx::query("INSERT INTO quai_porc(transfert_id,bande_id,case_id,date,nombre) VALUES(?,?,?,?,?)")
        .bind(transfert).bind(bande).bind(case_id).bind(date).bind(nombre)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// Au-delà, des porcs restés sur le quai sans bon d'apport sont signalés
/// dans les alertes : bon oublié, ou sortie à noter (vente directe…).
pub(super) const QUAI_JOURS_MAX: i64 = 7;

/// Nombre de lots du quai en attente depuis plus de `QUAI_JOURS_MAX` jours.
pub(super) async fn quai_en_retard(pool: &SqlitePool) -> AppResult<i64> {
    Ok(quai_en_attente(pool).await?.iter().filter(|q| q["en_retard"].as_bool() == Some(true)).count() as i64)
}

/// Porcs sortis du quai sans bon d'apport : partis à l'abattoir (bon pas
/// arrivé), en vente directe ou ailleurs. Ils quittent l'élevage.
pub(super) async fn quai_sortir(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let motif = form.get("motif").map(String::as_str).unwrap_or_default();
    if !["abattoir", "vente_directe", "autre"].contains(&motif) {
        return Err(AppError::Invalid("Choisissez où sont partis les porcs".into()));
    }
    let date = form
        .get("date")
        .filter(|d| !d.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| chrono::Local::now().date_naive().format("%Y-%m-%d").to_string());
    let note = form.get("note").map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
    let reste = quai_en_attente(&state.pool)
        .await?
        .iter()
        .find(|q| q["id"].as_i64() == Some(id))
        .and_then(|q| q["reste"].as_i64())
        .ok_or_else(|| AppError::Invalid("Plus aucun porc en attente sur ce lot du quai".into()))?;
    let nombre = match form.get("nombre").map(|n| n.trim()).filter(|n| !n.is_empty()) {
        Some(n) => n.parse::<i64>().map_err(|_| AppError::Invalid("Nombre de porcs invalide".into()))?,
        None => reste,
    };
    if nombre <= 0 || nombre > reste {
        return Err(AppError::Invalid(format!("Nombre de porcs entre 1 et {reste}")));
    }
    sqlx::query("INSERT INTO quai_sortie(quai_id,date,nombre,motif,note) VALUES(?,?,?,?,?)")
        .bind(id).bind(&date).bind(nombre).bind(motif).bind(note)
        .execute(&state.pool)
        .await?;
    db::journal(&state.pool, &session.nom, "sortir", "quai", &format!("{id} · {nombre} porcs · {motif}"), "/departs").await;
    Ok(Redirect::to("/departs").into_response())
}

/// Porcs sur le quai pas encore repris par un bon d'apport : sortis des
/// salles mais toujours à l'élevage.
pub(super) async fn quai_en_attente(pool: &SqlitePool) -> AppResult<Vec<Value>> {
    let lignes: Vec<(i64, String, i64, i64, Option<String>, String, String, i64)> = sqlx::query_as(
        "SELECT q.id,q.date,q.nombre,q.nombre-COALESCE((SELECT SUM(a.nombre) FROM quai_affectation a WHERE a.quai_id=q.id),0)-COALESCE((SELECT SUM(x.nombre) FROM quai_sortie x WHERE x.quai_id=q.id),0) AS reste, \
                b.code,COALESCE(s.nom,''),COALESCE(c.nom,''),CAST(julianday(date('now','localtime'))-julianday(date(q.date)) AS INTEGER) \
         FROM quai_porc q LEFT JOIN bande b ON b.id=q.bande_id LEFT JOIN casesalle c ON c.id=q.case_id LEFT JOIN salle s ON s.id=c.salle_id \
         WHERE reste>0 ORDER BY q.date,q.id",
    )
    .fetch_all(pool)
    .await?;
    Ok(lignes
        .into_iter()
        .map(|(id, date, nombre, reste, bande, salle, case, jours)| {
            let origine = [salle, case].into_iter().filter(|v| !v.is_empty()).collect::<Vec<_>>().join(" · ");
            json!({"id": id, "date": date, "nombre": nombre, "reste": reste, "bande": bande,
                   "origine": origine, "jours": jours, "en_retard": jours > QUAI_JOURS_MAX,
                   "annulable": reste == nombre})
        })
        .collect())
}

/// Erreur de saisie : les porcs du quai retournent dans leur case.
pub(super) async fn quai_annuler(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let affecte: i64 = sqlx::query_scalar("SELECT (SELECT COUNT(*) FROM quai_affectation WHERE quai_id=?)+(SELECT COUNT(*) FROM quai_sortie WHERE quai_id=?)")
        .bind(id)
        .bind(id)
        .fetch_one(&state.pool)
        .await?;
    if affecte > 0 {
        return Err(AppError::Invalid("Ces porcs sont déjà sortis du quai (bon d'apport ou sortie notée)".into()));
    }
    let mut tx = state.pool.begin().await?;
    let transfert: Option<i64> = sqlx::query_scalar("SELECT transfert_id FROM quai_porc WHERE id=?")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
    let transfert = transfert.ok_or(AppError::NotFound)?;
    sqlx::query("DELETE FROM transfert WHERE id=?").bind(transfert).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM quai_porc WHERE id=?").bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    db::journal(&state.pool, &session.nom, "annuler", "quai", &id.to_string(), "/departs").await;
    Ok(Redirect::to("/departs").into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::documents::tests::state;

    #[tokio::test]
    async fn modifier_un_depart_prevu() -> anyhow::Result<()> {
        let state = state().await;
        sqlx::raw_sql(include_str!("../../migrations/0025_depart_prevu.sql")).execute(&state.pool).await?;
        sqlx::raw_sql("INSERT INTO depart_prevu(id,date_heure,nombre,note,fait) VALUES(1,'2026-12-16T16:00',50,NULL,0),(2,'2026-12-08T02:00',67,NULL,1);")
            .execute(&state.pool)
            .await?;
        modifier_depart(&state.pool, 1, "2026-12-17T06:30", 62, Some("Cooperl".into())).await?;
        let (dh, n, note): (String, i64, Option<String>) = sqlx::query_as("SELECT date_heure,nombre,note FROM depart_prevu WHERE id=1").fetch_one(&state.pool).await?;
        assert_eq!((dh.as_str(), n, note.as_deref()), ("2026-12-17T06:30", 62, Some("Cooperl")));
        // Départ déjà confirmé, date ou nombre faux : refusé.
        assert!(modifier_depart(&state.pool, 2, "2026-12-17T06:30", 62, None).await.is_err());
        assert!(modifier_depart(&state.pool, 1, "17/12", 62, None).await.is_err());
        assert!(modifier_depart(&state.pool, 1, "2026-12-17T06:30", 0, None).await.is_err());
        Ok(())
    }

    /// Les porcs mis sur le quai sans départ annoncé apparaissent dans les
    /// derniers départs, avec la bande et la semaine ; le quai d'un départ
    /// annoncé n'est pas compté deux fois.
    #[tokio::test]
    async fn derniers_departs_avec_quai_bande_et_semaine() -> anyhow::Result<()> {
        let state = state().await;
        sqlx::raw_sql(include_str!("../../migrations/0025_depart_prevu.sql")).execute(&state.pool).await?;
        sqlx::raw_sql(
            "INSERT INTO bande(id,code) VALUES(4,'B1.05'),(7,'B3.14');\
             INSERT INTO transfert(date,espece,bande_id,nombre,note) VALUES\
              ('2026-11-08','porc',7,67,'Quai — départ abattoir'),\
              ('2026-11-25','porc',4,27,'Quai — départ abattoir'),('2026-11-25','porc',7,35,'Quai — départ abattoir'),\
              ('2026-12-04','porc',4,71,'Quai — départ abattoir');\
             INSERT INTO depart_prevu(date_heure,nombre,note,fait,nombre_reel) VALUES('2026-11-09T02:00',67,'Cooperl',1,67);",
        )
        .execute(&state.pool)
        .await?;
        let liste = departs_passes(&state.pool).await?;
        assert_eq!(liste.len(), 3, "{liste:?}");
        assert_eq!(liste[0]["quand"], "vendredi 04/12");
        assert_eq!(liste[0]["semaine"], 49);
        assert_eq!(liste[0]["reel"], 71);
        assert_eq!(liste[0]["quai"], true);
        assert_eq!(liste[0]["bandes"], "B1.05");
        assert_eq!(liste[1]["reel"], 62);
        assert_eq!(liste[1]["bandes"], "B1.05 (27), B3.14 (35)");
        assert_eq!(liste[2]["quai"], false);
        assert_eq!(liste[2]["semaine"], 46);
        assert_eq!(liste[2]["bandes"], "B3.14");
        Ok(())
    }
}
