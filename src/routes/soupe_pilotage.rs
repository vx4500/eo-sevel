//! Pilotage à distance de la machine à soupe par le service SOAP de
//! Mega-feeder (« Communications externes », port 251 sur le PC de la VM 101).
//! Mêmes appels que la web-app Asserva (www/index.html du disque Exafeeder) :
//! lectures GetSynoptique, ListeCycleEffectueGetList, ConsigneRapideGetList,
//! FicheVanneGetConsigne/GetControle ; écritures FicheVannePutConsigne,
//! AcquitterAlarme, EntreeSortieValidation — chacune confirmée et journalisée.

use super::*;

const URL_DEFAUT: &str = "http://127.0.0.1:251/soap/IExafeeder";

/// Champs d'une fiche vanne, dans l'ordre de la web-app Asserva.
const CHAMPS_FICHE: [(&str, &str); 13] = [
    ("VanneValidation", "Validation fiche"),
    ("VanneNombrePresent", "Nombre présent"),
    ("VanneNumService", "N° service / formule"),
    ("VanneNumPlan", "Plan"),
    ("VannePourcentageRation", "% ration"),
    ("VanneJourRetourPlan", "Jour retour au plan"),
    ("VanneCodeEau", "Code eau"),
    ("VanneQuantiteeEaux", "Quantité eau"),
    ("VanneTempsArret", "Temps d'arrêt"),
    ("VanneNumGroupe", "N° groupe"),
    ("VanneNumLot", "N° lot"),
    ("VanneReductionSonde", "% réduction sonde"),
    ("VanneJourPlan", "Jour du plan"),
];

async fn url(pool: &SqlitePool) -> String {
    sqlx::query_scalar::<_, Option<String>>("SELECT valeur FROM parametre WHERE cle='soupe_soap_url'")
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
        .flatten()
        .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
        .unwrap_or_else(|| URL_DEFAUT.into())
}

/// Un appel SOAP ; `corps` est l'élément du Body (valeurs déjà validées).
async fn appel(pool: &SqlitePool, corps: &str) -> Result<String, String> {
    let enveloppe = format!(r#"<Envelope xmlns="http://schemas.xmlsoap.org/soap/envelope/"><Body>{corps}</Body></Envelope>"#);
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;
    let reponse = client
        .post(url(pool).await)
        .header("Content-Type", "text/xml")
        .body(enveloppe)
        .send()
        .await
        .map_err(|_| "Mega-feeder ne répond pas (PC éteint, programme fermé ou port 251 bloqué)".to_string())?;
    let texte = reponse.text().await.map_err(|e| e.to_string())?;
    if texte.contains("Fault>") {
        return Err(format!("Mega-feeder a refusé la demande : {}", valeur(&texte, "faultstring").unwrap_or_default()));
    }
    Ok(texte)
}

fn valeur(xml: &str, balise: &str) -> Option<String> {
    let debut = xml.find(&format!("<{balise}>"))? + balise.len() + 2;
    let fin = xml[debut..].find(&format!("</{balise}>"))? + debut;
    Some(xml[debut..fin].trim().to_string())
}

fn items(xml: &str, balises: &[&str]) -> Vec<Value> {
    xml.split("<item>")
        .skip(1)
        .map(|bloc| {
            let mut o = Map::new();
            for b in balises {
                o.insert((*b).into(), json!(valeur(bloc, b).unwrap_or_default()));
            }
            Value::Object(o)
        })
        .collect()
}

fn fiche(xml: &str) -> Value {
    let mut o = Map::new();
    for (b, _) in CHAMPS_FICHE {
        o.insert(b.into(), json!(valeur(xml, b).unwrap_or_default()));
    }
    Value::Object(o)
}

fn entier(form: &HashMap<String, String>, cle: &str, min: i64, max: i64) -> AppResult<i64> {
    form.get(cle)
        .and_then(|v| v.trim().parse::<i64>().ok())
        .filter(|v| (min..=max).contains(v))
        .ok_or_else(|| AppError::Invalid(format!("Valeur invalide pour « {cle} » ({min} à {max})")))
}

fn confirme(form: &HashMap<String, String>) -> AppResult<()> {
    if form.get("confirme").map(String::as_str) == Some("1") {
        Ok(())
    } else {
        Err(AppError::Invalid("Cochez la case de confirmation avant d'envoyer à la machine.".into()))
    }
}

pub(super) async fn page(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Query(query): Query<HashMap<String, String>>,
) -> AppResult<Html<String>> {
    let pool = &state.pool;
    let mut ctx = context(&session);
    let mut erreur = None;
    match appel(pool, r#"<GetSynoptique xmlns="http://tempuri.org/"><autre>0</autre></GetSynoptique>"#).await {
        Ok(x) => {
            ctx.insert("synoptique".into(), json!({
                "etat": valeur(&x, "EtatAutomate"), "cuve1": valeur(&x, "PoidCuve1"), "cuve2": valeur(&x, "PoidCuve2"),
                "sequence": valeur(&x, "NumSequence"), "formule": valeur(&x, "Numservice"), "alarme": valeur(&x, "Alarme").filter(|a| !a.is_empty()),
            }));
        }
        Err(e) => erreur = Some(e),
    }
    if erreur.is_none() {
        if let Ok(x) = appel(pool, r#"<ListeCycleEffectueGetList xmlns="http://tempuri.org/"><Reponse></Reponse></ListeCycleEffectueGetList>"#).await {
            ctx.insert("cycles".into(), Value::Array(items(&x, &["Sequence", "Formule", "Heure", "Effectue", "NomFormule"])));
        }
        if let Ok(x) = appel(pool, r#"<ConsigneRapideGetList xmlns="http://tempuri.org/"><Reponse></Reponse></ConsigneRapideGetList>"#).await {
            ctx.insert("vannes".into(), Value::Array(items(&x, &["ConsigneRapideNumeroVanne", "ConsigneRapideNombreAnimaux", "ConsigneRapideModulationRation", "ConsigneRapideRation", "ConsigneRapideNumeroSalle"])));
        }
    }
    ctx.insert("erreur".into(), json!(erreur));
    ctx.insert("url".into(), json!(url(pool).await));
    ctx.insert("ok".into(), json!(query.get("ok")));
    render(&state, "soupe_pilotage.html", Value::Object(ctx))
}

pub(super) async fn vanne(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(n): Path<i64>,
    Query(query): Query<HashMap<String, String>>,
) -> AppResult<Html<String>> {
    if !(1..=999).contains(&n) {
        return Err(AppError::NotFound);
    }
    let pool = &state.pool;
    let mut ctx = context(&session);
    match appel(pool, &format!(r#"<FicheVanneGetConsigne xmlns="http://tempuri.org/"><Vanne>{n}</Vanne><Reponse></Reponse></FicheVanneGetConsigne>"#)).await {
        Ok(x) => {
            ctx.insert("fiche".into(), fiche(&x));
        }
        Err(e) => {
            ctx.insert("erreur".into(), json!(e));
        }
    }
    if let Ok(x) = appel(pool, &format!(r#"<FicheVanneGetControle xmlns="http://tempuri.org/"><Vanne>{n}</Vanne><Reponse></Reponse></FicheVanneGetControle>"#)).await {
        ctx.insert("controle".into(), json!({
            "age": valeur(&x, "VanneAgeVie"),
            "cumul": valeur(&x, "VanneCumulKgSoupe").and_then(|v| v.replace(',', ".").parse::<f64>().ok()).map(|v| (v * 10.0).round() / 10.0),
            "ration": valeur(&x, "VanneRationActuelJour"),
        }));
    }
    ctx.insert("n".into(), json!(n));
    ctx.insert("champs".into(), json!(CHAMPS_FICHE.iter().map(|(c, l)| json!({"cle": c, "libelle": l})).collect::<Vec<_>>()));
    ctx.insert("ok".into(), json!(query.get("ok")));
    render(&state, "soupe_vanne.html", Value::Object(ctx))
}

/// Animaux présents et % ration (la « Config rapide » d'Asserva).
pub(super) async fn rapide(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(n): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    confirme(&form)?;
    let animaux = entier(&form, "animaux", 0, 999)?;
    let ration = entier(&form, "ration", 0, 300)?;
    let avant = appel(&state.pool, &format!(r#"<FicheVanneGetConsigne xmlns="http://tempuri.org/"><Vanne>{n}</Vanne><Reponse></Reponse></FicheVanneGetConsigne>"#)).await.map_err(AppError::Invalid)?;
    appel(&state.pool, &format!(r#"<FicheVannePutConsigne xmlns="http://tempuri.org/"><Consigne><VanneNombrePresent>{animaux}</VanneNombrePresent><VannePourcentageRation>{ration}</VannePourcentageRation></Consigne><NumVanne>{n}</NumVanne></FicheVannePutConsigne>"#)).await.map_err(AppError::Invalid)?;
    db::journal(&state.pool, &session.nom, "soupe modifier", "vanne",
        &format!("vanne {n} : animaux {}→{animaux}, % ration {}→{ration}", valeur(&avant, "VanneNombrePresent").unwrap_or_default(), valeur(&avant, "VannePourcentageRation").unwrap_or_default()),
        "/equipements/soupe/pilotage").await;
    Ok(Redirect::to(&format!("/equipements/soupe/pilotage?ok=Vanne+{n}+modifi%C3%A9e#vanne-{n}")).into_response())
}

/// Fiche vanne complète.
pub(super) async fn fiche_maj(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(n): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    confirme(&form)?;
    let avant = appel(&state.pool, &format!(r#"<FicheVanneGetConsigne xmlns="http://tempuri.org/"><Vanne>{n}</Vanne><Reponse></Reponse></FicheVanneGetConsigne>"#)).await.map_err(AppError::Invalid)?;
    let mut xml = String::new();
    let mut changements = Vec::new();
    for (cle, libelle) in CHAMPS_FICHE {
        let v = entier(&form, cle, 0, 99999)?;
        let ancien = valeur(&avant, cle).unwrap_or_default();
        if ancien != v.to_string() {
            changements.push(format!("{libelle} {ancien}→{v}"));
        }
        xml.push_str(&format!("<{cle}>{v}</{cle}>"));
    }
    if changements.is_empty() {
        return Ok(Redirect::to(&format!("/equipements/soupe/vanne/{n}?ok=Aucun+changement")).into_response());
    }
    appel(&state.pool, &format!(r#"<FicheVannePutConsigne xmlns="http://tempuri.org/"><Consigne>{xml}</Consigne><NumVanne>{n}</NumVanne></FicheVannePutConsigne>"#)).await.map_err(AppError::Invalid)?;
    db::journal(&state.pool, &session.nom, "soupe modifier", "vanne", &format!("vanne {n} : {}", changements.join(", ")), "/equipements/soupe/vanne").await;
    Ok(Redirect::to(&format!("/equipements/soupe/vanne/{n}?ok=Fiche+envoy%C3%A9e+%C3%A0+la+machine")).into_response())
}

pub(super) async fn alarme(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    confirme(&form)?;
    let x = appel(&state.pool, r#"<GetSynoptique xmlns="http://tempuri.org/"><autre>0</autre></GetSynoptique>"#).await.map_err(AppError::Invalid)?;
    let alarme = valeur(&x, "Alarme").unwrap_or_default();
    appel(&state.pool, r#"<AcquitterAlarme xmlns="http://tempuri.org/"><autre>0</autre></AcquitterAlarme>"#).await.map_err(AppError::Invalid)?;
    db::journal(&state.pool, &session.nom, "soupe acquitter", "alarme", &format!("alarme acquittée : {alarme}"), "/equipements/soupe/pilotage").await;
    Ok(Redirect::to("/equipements/soupe/pilotage?ok=Alarme+acquitt%C3%A9e").into_response())
}

pub(super) async fn mouvement(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    confirme(&form)?;
    let action = match form.get("action").map(String::as_str) {
        Some(a @ ("ActionEntree" | "ActionSortie" | "ActionVente" | "ActionPerte")) => a.to_string(),
        _ => return Err(AppError::Invalid("Action invalide".into())),
    };
    let vanne = entier(&form, "vanne", 1, 999)?;
    let nombre = entier(&form, "nombre", 1, 999)?;
    let poids = entier(&form, "poids_total", 0, 99999)?;
    let x = appel(&state.pool, &format!(r#"<EntreeSortieValidation xmlns="http://tempuri.org/"><Action>{action}</Action><NumVanne>{vanne}</NumVanne><Nombre>{nombre}</Nombre><PoidTotal>{poids}</PoidTotal></EntreeSortieValidation>"#)).await.map_err(AppError::Invalid)?;
    let retour = valeur(&x, "return").unwrap_or_default();
    if retour != "OK" {
        return Err(AppError::Invalid(format!("Mega-feeder a répondu : {retour}")));
    }
    db::journal(&state.pool, &session.nom, "soupe mouvement", "vanne", &format!("{action} vanne {vanne} : {nombre} animaux, {poids} kg"), "/equipements/soupe/pilotage").await;
    Ok(Redirect::to("/equipements/soupe/pilotage?ok=Mouvement+enregistr%C3%A9+dans+Mega-feeder").into_response())
}

pub(super) async fn regler(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    if !session.est_admin() {
        return Err(AppError::Forbidden);
    }
    verify_csrf(&session, &form)?;
    let u = form.get("url").map(|u| u.trim().to_string()).filter(|u| u.starts_with("http://") || u.starts_with("https://"))
        .ok_or_else(|| AppError::Invalid("Adresse invalide (http://…)".into()))?;
    sqlx::query("INSERT INTO parametre(cle,valeur) VALUES('soupe_soap_url',?) ON CONFLICT(cle) DO UPDATE SET valeur=excluded.valeur")
        .bind(u).execute(&state.pool).await?;
    Ok(Redirect::to("/equipements/soupe/pilotage").into_response())
}

// ---------------------------------------------------------------------------
// Interrogation de Mega-feeder chaque minute (lecture seule) : état de
// l'automate et programme du jour, même quand la fenêtre de supervision
// d'Exa-Feeder est fermée sur le PC. Alerte SMS quand un repas attendu n'est
// pas fait, ou quand Mega-feeder ne répond plus.

/// Un repas est en retard une heure après son heure prévue.
const RETARD_REPAS_MIN: i64 = 60;
/// Silence de Mega-feeder signalé au-delà de 30 min.
const SILENCE_MEGAFEEDER_S: i64 = 1800;

/// Heure légale française (CET/CEST, changement le dernier dimanche de mars
/// et d'octobre à 01:00 UTC), sans base de fuseaux horaires sur le serveur.
pub(crate) fn heure_paris(utc: chrono::DateTime<chrono::Utc>) -> chrono::NaiveDateTime {
    use chrono::Datelike;
    let annee = utc.year();
    let dernier_dimanche = |mois: u32| {
        let fin = chrono::NaiveDate::from_ymd_opt(annee, mois, 31).unwrap_or_default();
        let dimanche = fin - chrono::Duration::days(i64::from(fin.weekday().num_days_from_sunday()));
        dimanche.and_hms_opt(1, 0, 0).unwrap_or_default().and_utc()
    };
    let ete = utc >= dernier_dimanche(3) && utc < dernier_dimanche(10);
    (utc + chrono::Duration::hours(if ete { 2 } else { 1 })).naive_utc()
}

/// Programme du jour gardé, avec pour chaque repas s'il est attendu (fait au
/// moins une fois ces 7 derniers jours, d'après Mega-feeder ou les
/// distributions enregistrées) et son statut : fait, en retard, à venir.
pub(crate) async fn cycles_du_jour(pool: &SqlitePool, paris: chrono::NaiveDateTime) -> AppResult<Vec<Value>> {
    let jour = paris.date().to_string();
    let depuis = (paris.date() - chrono::Duration::days(7)).to_string();
    let mut cycles = generic_rows_bind(
        pool,
        "SELECT c.heure, c.sequence, c.formule, c.nom, c.effectue, \
         (EXISTS(SELECT 1 FROM soupe_cycle p WHERE p.sequence=c.sequence AND p.formule=c.formule AND p.effectue=1 AND p.jour>=? AND p.jour<c.jour) \
          OR EXISTS(SELECT 1 FROM soupe_distribution d WHERE d.sequence=c.sequence AND d.formule=c.formule AND d.jour>=?)) AS attendu, \
         EXISTS(SELECT 1 FROM soupe_distribution d WHERE d.sequence=c.sequence AND d.formule=c.formule AND d.jour=c.jour) AS servi \
         FROM soupe_cycle c WHERE c.jour=? ORDER BY c.heure, c.sequence, c.formule",
        &[&depuis, &depuis, &jour],
    )
    .await?;
    let limite = (paris - chrono::Duration::minutes(RETARD_REPAS_MIN)).format("%H:%M").to_string();
    let apres_minuit = paris.time() < chrono::NaiveTime::from_hms_opt(1, 0, 0).unwrap_or_default();
    for c in &mut cycles {
        let heure = c["heure"].as_str().unwrap_or("").to_string();
        // Le Mega-feeder ne coche jamais « effectué » chez nous : un repas
        // dont des vannes ont été servies aujourd'hui (même séquence, même
        // formule) est fait (2.108.5, fausse alerte chaque matin à 06:30).
        let statut = if c["effectue"].as_i64() == Some(1) || c["servi"].as_i64() == Some(1) {
            "fait"
        } else if c["attendu"].as_i64() != Some(1) {
            "pas_utilise"
        } else if !apres_minuit && heure.as_str() <= limite.as_str() {
            "en_retard"
        } else {
            "a_venir"
        };
        c["statut"] = json!(statut);
    }
    Ok(cycles)
}

async fn generic_rows_bind(pool: &SqlitePool, sql: &str, valeurs: &[&str]) -> AppResult<Vec<Value>> {
    let mut requete = sqlx::query(sql);
    for v in valeurs {
        requete = requete.bind(*v);
    }
    let lignes = requete.fetch_all(pool).await?;
    Ok(lignes
        .iter()
        .map(|l| {
            use sqlx::{Column, Row, ValueRef};
            let mut o = Map::new();
            for (i, col) in l.columns().iter().enumerate() {
                let brut = l.try_get_raw(i).ok();
                let v = match brut {
                    Some(b) if b.is_null() => Value::Null,
                    _ => l
                        .try_get::<i64, _>(i)
                        .map(|x| json!(x))
                        .or_else(|_| l.try_get::<f64, _>(i).map(|x| json!(x)))
                        .or_else(|_| l.try_get::<String, _>(i).map(|x| json!(x)))
                        .unwrap_or(Value::Null),
                };
                o.insert(col.name().to_string(), v);
            }
            Value::Object(o)
        })
        .collect())
}

/// Une interrogation : état et programme du jour, puis alertes.
pub(crate) async fn interroger(pool: &SqlitePool, maintenant: chrono::DateTime<chrono::Utc>) -> anyhow::Result<()> {
    if !module_actif(pool, "module_machine_soupe", false).await.unwrap_or(false) {
        return Ok(());
    }
    let demo: Option<String> = sqlx::query_scalar("SELECT valeur FROM parametre WHERE cle='demo_portal'").fetch_optional(pool).await?;
    if demo.as_deref() == Some("1") {
        return Ok(());
    }
    let ts = maintenant.timestamp();
    let paris = heure_paris(maintenant);
    match appel(pool, r#"<GetSynoptique xmlns="http://tempuri.org/"><autre>0</autre></GetSynoptique>"#).await {
        Ok(x) => {
            let entier = |b: &str| valeur(&x, b).and_then(|v| v.parse::<i64>().ok());
            sqlx::query(
                "INSERT INTO soupe_megafeeder(id,ts,reponse,etat,cuve1,cuve2,sequence,formule,alarme,erreur) VALUES(1,?,?,?,?,?,?,?,?,NULL) \
                 ON CONFLICT(id) DO UPDATE SET ts=excluded.ts,reponse=excluded.reponse,etat=excluded.etat,cuve1=excluded.cuve1,cuve2=excluded.cuve2,\
                 sequence=excluded.sequence,formule=excluded.formule,alarme=excluded.alarme,erreur=NULL",
            )
            .bind(ts).bind(ts).bind(valeur(&x, "EtatAutomate")).bind(entier("PoidCuve1")).bind(entier("PoidCuve2"))
            .bind(entier("NumSequence")).bind(entier("Numservice")).bind(valeur(&x, "Alarme").filter(|a| !a.is_empty()))
            .execute(pool).await?;
            if let Ok(x) = appel(pool, r#"<ListeCycleEffectueGetList xmlns="http://tempuri.org/"><Reponse></Reponse></ListeCycleEffectueGetList>"#).await {
                let jour = paris.date().to_string();
                for c in items(&x, &["Sequence", "Formule", "Heure", "Effectue", "NomFormule"]) {
                    let n = |k: &str| c[k].as_str().and_then(|v| v.parse::<i64>().ok());
                    let (Some(sequence), Some(formule)) = (n("Sequence"), n("Formule")) else { continue };
                    let effectue = i64::from(n("Effectue").unwrap_or(0) != 0);
                    sqlx::query(
                        "INSERT INTO soupe_cycle(jour,sequence,formule,heure,nom,effectue,fait_vu) VALUES(?,?,?,?,?,?,CASE WHEN ?=1 THEN ? END) \
                         ON CONFLICT(jour,sequence,formule,heure) DO UPDATE SET nom=excluded.nom,effectue=excluded.effectue,\
                         fait_vu=COALESCE(soupe_cycle.fait_vu,excluded.fait_vu)",
                    )
                    .bind(&jour).bind(sequence).bind(formule).bind(c["Heure"].as_str().unwrap_or("")).bind(c["NomFormule"].as_str())
                    .bind(effectue).bind(effectue).bind(ts)
                    .execute(pool).await?;
                }
            }
        }
        Err(e) => {
            sqlx::query("INSERT INTO soupe_megafeeder(id,ts,erreur) VALUES(1,?,?) ON CONFLICT(id) DO UPDATE SET ts=excluded.ts,erreur=excluded.erreur")
                .bind(ts).bind(e).execute(pool).await?;
        }
    }
    alertes(pool, ts, paris).await
}

/// Alertes : Mega-feeder muet depuis 30 min ; repas attendus pas faits une
/// heure après leur heure (une alerte à la fois, refermée quand tout est fait
/// ou au changement de jour).
pub(crate) async fn alertes(pool: &SqlitePool, ts: i64, paris: chrono::NaiveDateTime) -> anyhow::Result<()> {
    let derniere: Option<Option<i64>> = sqlx::query_scalar("SELECT reponse FROM soupe_megafeeder WHERE id=1").fetch_optional(pool).await?;
    let derniere = derniere.flatten();
    match derniere {
        Some(r) if ts - r > SILENCE_MEGAFEEDER_S => {
            crate::soupe::ouvrir_alerte(pool, "soupe_megafeeder", "Machine à soupe : Mega-feeder ne répond plus depuis 30 min (PC éteint ou programme fermé)").await?
        }
        _ => crate::soupe::fermer_alerte(pool, "soupe_megafeeder").await?,
    }
    // Sans réponse récente, le programme du jour n'est pas sûr : on attend.
    if !derniere.is_some_and(|r| ts - r <= 600) {
        return Ok(());
    }
    let retards: Vec<String> = cycles_du_jour(pool, paris)
        .await
        .map_err(|e| anyhow::anyhow!("{e:?}"))?
        .iter()
        .filter(|c| c["statut"] == "en_retard")
        .map(|c| format!("{} {}", c["heure"].as_str().unwrap_or(""), c["nom"].as_str().unwrap_or("")))
        .collect();
    if retards.is_empty() {
        crate::soupe::fermer_alerte(pool, "soupe_repas").await?;
    } else {
        let etat: Option<Option<String>> = sqlx::query_scalar("SELECT etat FROM soupe_megafeeder WHERE id=1").fetch_optional(pool).await?;
        let message = format!(
            "Machine à soupe : repas pas fait ({}). Mega-feeder : {}",
            retards.join(", "),
            etat.flatten().unwrap_or_else(|| "état inconnu".into())
        );
        crate::soupe::ouvrir_alerte(pool, "soupe_repas", &message).await?;
    }
    Ok(())
}

/// Boucle lancée au démarrage du serveur.
pub(crate) async fn boucle_interrogation(pool: SqlitePool) {
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        if let Err(e) = interroger(&pool, chrono::Utc::now()).await {
            tracing::warn!(error = %e, "interrogation de Mega-feeder impossible");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lecture_des_reponses_reelles() {
        let x = "<return><item><ConsigneRapideNumeroVanne>6</ConsigneRapideNumeroVanne><ConsigneRapideModulationRation>105</ConsigneRapideModulationRation><ConsigneRapideNombreAnimaux>16</ConsigneRapideNombreAnimaux></item><item><ConsigneRapideNumeroVanne>7</ConsigneRapideNumeroVanne></item></return>";
        let v = items(x, &["ConsigneRapideNumeroVanne", "ConsigneRapideNombreAnimaux"]);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0]["ConsigneRapideNombreAnimaux"], "16");
        assert_eq!(valeur("<a><Alarme></Alarme></a>", "Alarme").as_deref(), Some(""));
    }

    /// À lancer à la main sur le serveur de l'élevage (lecture seule) :
    /// cargo test interroge_le_vrai_megafeeder -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn interroge_le_vrai_megafeeder() {
        let state = crate::routes::documents::tests::state().await;
        let pool = &state.pool;
        sqlx::raw_sql(include_str!("../../migrations/0024_soupe.sql")).execute(pool).await.unwrap();
        sqlx::raw_sql(crate::db::SOUPE_MEGAFEEDER_SQL).execute(pool).await.unwrap();
        sqlx::query("INSERT OR REPLACE INTO parametre(cle,valeur) VALUES('module_machine_soupe','1')").execute(pool).await.unwrap();
        interroger(pool, chrono::Utc::now()).await.unwrap();
        let etat: (Option<String>, Option<i64>, Option<String>) = sqlx::query_as("SELECT etat, cuve2, erreur FROM soupe_megafeeder").fetch_one(pool).await.unwrap();
        println!("état : {etat:?}");
        let cycles = cycles_du_jour(pool, heure_paris(chrono::Utc::now())).await.unwrap();
        for c in &cycles {
            println!("{} séq {} {} → {}", c["heure"], c["sequence"], c["nom"], c["statut"]);
        }
        assert!(etat.0.is_some() && !cycles.is_empty());
    }

    #[test]
    fn heure_legale_francaise() {
        let h = |s: &str| chrono::DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&chrono::Utc);
        assert_eq!(heure_paris(h("2026-12-02T15:00:00Z")).format("%H:%M").to_string(), "16:00");
        assert_eq!(heure_paris(h("2026-07-01T10:00:00Z")).format("%H:%M").to_string(), "12:00");
        // 2026 : heure d'été le 29/03, retour le 25/10, à 01:00 UTC.
        assert_eq!(heure_paris(h("2026-03-29T00:59:00Z")).format("%H:%M").to_string(), "01:59");
        assert_eq!(heure_paris(h("2026-03-29T01:00:00Z")).format("%H:%M").to_string(), "03:00");
        assert_eq!(heure_paris(h("2026-10-25T00:59:00Z")).format("%H:%M").to_string(), "02:59");
        assert_eq!(heure_paris(h("2026-10-25T01:00:00Z")).format("%H:%M").to_string(), "02:00");
    }

    #[tokio::test]
    async fn repas_attendu_pas_fait_donne_une_alerte() {
        let state = crate::routes::documents::tests::state().await;
        let pool = &state.pool;
        sqlx::raw_sql(include_str!("../../migrations/0024_soupe.sql")).execute(pool).await.unwrap();
        sqlx::raw_sql(crate::db::SOUPE_MEGAFEEDER_SQL).execute(pool).await.unwrap();
        // 02/12 à 13:30 (Paris) : 05:30 pas fait ; la formule 2 n'a jamais été servie.
        let paris = chrono::NaiveDate::from_ymd_opt(2026, 12, 2).unwrap().and_hms_opt(13, 30, 0).unwrap();
        let ts = 1_796_222_000;
        sqlx::raw_sql(
            "INSERT INTO soupe_megafeeder(id,ts,reponse,etat) VALUES(1,1796222000,1796221990,'Veille automate'); \
             INSERT INTO soupe_distribution(ts,jour,sequence,formule,passage,vanne,consigne,distribue) VALUES(1,'2026-11-30',1,3,1,1,40,40),(1,'2026-11-30',2,3,1,2,40,40),(1,'2026-11-30',3,3,1,2,40,40); \
             INSERT INTO soupe_cycle(jour,sequence,formule,heure,nom,effectue) VALUES('2026-12-02',1,3,'05:30','Engraisement',0),('2026-12-02',1,2,'05:30','Formule Mater',0),\
             ('2026-12-02',2,3,'12:00','Engraisement',0),('2026-12-02',3,3,'17:00','Engraisement',0);",
        )
        .execute(pool)
        .await
        .unwrap();
        let cycles = cycles_du_jour(pool, paris).await.unwrap();
        let statut = |h: &str, f: i64| cycles.iter().find(|c| c["heure"] == h && c["formule"] == f).unwrap()["statut"].as_str().unwrap().to_string();
        assert_eq!(statut("05:30", 3), "en_retard");
        assert_eq!(statut("05:30", 2), "pas_utilise", "formule jamais servie : pas d'alerte");
        assert_eq!(statut("12:00", 3), "en_retard", "1 h 30 après son heure");
        let tot = chrono::NaiveDate::from_ymd_opt(2026, 12, 2).unwrap().and_hms_opt(12, 45, 0).unwrap();
        let avant = cycles_du_jour(pool, tot).await.unwrap();
        assert_eq!(avant.iter().find(|c| c["heure"] == "12:00").unwrap()["statut"], "a_venir", "moins d'une heure de retard");
        assert_eq!(statut("17:00", 3), "a_venir");
        alertes(pool, ts, paris).await.unwrap();
        let message: String = sqlx::query_scalar("SELECT message FROM ambiance_alerte WHERE type='soupe_repas' AND fin IS NULL").fetch_one(pool).await.unwrap();
        assert!(message.contains("05:30 Engraisement") && message.contains("Veille automate"), "{message}");
        sqlx::query("UPDATE soupe_cycle SET effectue=1 WHERE heure IN ('05:30','12:00') AND formule=3").execute(pool).await.unwrap();
        alertes(pool, ts, paris).await.unwrap();
        let ouvertes: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM ambiance_alerte WHERE type='soupe_repas' AND fin IS NULL").fetch_one(pool).await.unwrap();
        assert_eq!(ouvertes, 0, "repas fait : alerte refermée");
        alertes(pool, ts + 3600, paris).await.unwrap();
        let muet: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM ambiance_alerte WHERE type='soupe_megafeeder' AND fin IS NULL").fetch_one(pool).await.unwrap();
        assert_eq!(muet, 1, "Mega-feeder muet depuis plus de 30 min");
    }

    /// Le Mega-feeder laisse « effectué » à 0 : les vannes servies le jour
    /// même suffisent pour dire que le repas est fait (pas de fausse alerte).
    #[tokio::test]
    async fn repas_servi_sans_case_effectue_n_alerte_pas() {
        let state = crate::routes::documents::tests::state().await;
        let pool = &state.pool;
        sqlx::raw_sql(include_str!("../../migrations/0024_soupe.sql")).execute(pool).await.unwrap();
        sqlx::raw_sql(crate::db::SOUPE_MEGAFEEDER_SQL).execute(pool).await.unwrap();
        let paris = chrono::NaiveDate::from_ymd_opt(2026, 12, 10).unwrap().and_hms_opt(6, 30, 0).unwrap();
        let ts = 1_796_881_800;
        sqlx::raw_sql(
            "INSERT INTO soupe_megafeeder(id,ts,reponse,etat) VALUES(1,1796881800,1796881790,'Veille automate'); \
             INSERT INTO soupe_distribution(ts,jour,sequence,formule,passage,vanne,consigne,distribue) VALUES\
              (1,'2026-12-09',1,1,1,42,10,10),(1,'2026-12-09',1,3,1,1,40,40),\
              (2,'2026-12-10',1,1,1,42,10,10),(2,'2026-12-10',1,3,1,1,40,40); \
             INSERT INTO soupe_cycle(jour,sequence,formule,heure,nom,effectue) VALUES\
              ('2026-12-10',1,1,'05:30','Formule Gestante',0),('2026-12-10',1,3,'05:30','Engraisement',0);",
        )
        .execute(pool)
        .await
        .unwrap();
        let cycles = cycles_du_jour(pool, paris).await.unwrap();
        assert!(cycles.iter().all(|c| c["statut"] == "fait"), "{cycles:?}");
        alertes(pool, ts, paris).await.unwrap();
        let ouvertes: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM ambiance_alerte WHERE type='soupe_repas' AND fin IS NULL").fetch_one(pool).await.unwrap();
        assert_eq!(ouvertes, 0, "repas servi : pas d'alerte");
    }
}
