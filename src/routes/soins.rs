//! Page « Soins » : tout ce qui touche aux soins sur une seule page.
//! chiffres du moment, à faire (plan sanitaire), enregistrer un soin,
//! derniers soins (regroupés : un même produit donné le même jour à
//! plusieurs truies fait une seule ligne), pharmacie. Chaque soin sort ses
//! doses du stock pharmacie.

use super::*;

/// Motifs proposés (texte libre accepté).
pub(super) const MOTIFS: &[&str] = &[
    "Boiterie",
    "Mammite",
    "Digestif",
    "Respiratoire",
    "Fièvre",
    "Mise-bas difficile",
    "Synchronisation des chaleurs",
    "Vaccin",
    "Déparasitage",
    "Autre",
];

/// Préfixe des notes de sortie de stock d'un soin de bande (sert à les
/// retrouver dans l'historique et à les annuler).
const NOTE_BANDE: &str = "Soin de bande";

/// Début de la note d'un soin donné aux porcelets d'une portée (fer…) : le
/// soin est rangé sur la truie, la note dit combien de porcelets.
const NOTE_PORCELETS: &str = "Porcelets : ";

/// Portées sous la mère (porcelets présents) avec la vanne de leur case,
/// puis bandes qui en ont, pour choisir « Porcelets » dans un soin.
const PORTEES: &str = "SELECT code,porcelets,quoi,bande,vanne FROM (\
  SELECT t.num_travail AS code,pe.presents AS porcelets,'truie' AS quoi,b.code AS bande,CAST(c.num_vanne AS TEXT) AS vanne FROM portee_effectif pe JOIN evenement e ON e.id=pe.id JOIN truie t ON t.id=e.truie_id LEFT JOIN bande b ON b.id=e.bande_id LEFT JOIN casesalle c ON c.id=COALESCE(e.case_id,t.case_id) WHERE pe.presents>0 \
  UNION ALL SELECT b.code,SUM(pe.presents),'bande',b.code,NULL FROM portee_effectif pe JOIN evenement e ON e.id=pe.id JOIN bande b ON b.id=e.bande_id WHERE pe.presents>0 GROUP BY b.code\
  ) ORDER BY quoi='truie',vanne IS NULL,CAST(vanne AS INTEGER),vanne,code";

/// Produits proposés : pharmacie, soins déjà faits, plan sanitaire et
/// produits achetés chez le vétérinaire (factures), sauf les lignes qui ne
/// sont pas des produits (éco-contribution, transport, avoir). Les espaces
/// en trop des factures sont retirés (« PREVIRON 200MG/ML    FL 100ML »).
pub(super) const PRODUITS: &str = "WITH noms AS (\
    SELECT produit FROM produitpharmacie \
    UNION ALL SELECT produit FROM evenement WHERE type='traitement' AND produit IS NOT NULL \
    UNION ALL SELECT produit FROM traitementcharcutier WHERE produit IS NOT NULL \
    UNION ALL SELECT produit FROM acteprotocole WHERE actif=1 AND produit IS NOT NULL \
    UNION ALL SELECT produit FROM achatveto WHERE produit IS NOT NULL AND COALESCE(rubrique,'veto')='veto' AND upper(produit) NOT LIKE 'ECO-CONTRIBUTION%' AND upper(produit) NOT LIKE 'TRANSPORT%' AND upper(produit) NOT LIKE 'AVOIR%'), \
  propres AS (SELECT replace(replace(replace(trim(produit),'    ',' '),'   ',' '),'  ',' ') AS produit FROM noms), \
  n AS (SELECT MIN(produit) AS produit FROM propres WHERE produit<>'' GROUP BY lower(produit)) \
  SELECT n.produit,p.id,CASE WHEN COALESCE(p.stock_actuel,0)=CAST(COALESCE(p.stock_actuel,0) AS INTEGER) THEN CAST(COALESCE(p.stock_actuel,0) AS INTEGER) ELSE ROUND(p.stock_actuel,2) END AS stock,COALESCE(p.unite,'doses') AS unite,p.seuil_alerte,p.note, \
  CASE WHEN p.id IS NOT NULL AND (COALESCE(p.stock_actuel,0)<0 OR (p.seuil_alerte IS NOT NULL AND p.stock_actuel<=p.seuil_alerte)) THEN 1 ELSE 0 END AS alerte, \
  (SELECT MAX(d) FROM (SELECT date AS d FROM evenement e WHERE e.type='traitement' AND lower(e.produit)=lower(n.produit) \
     UNION ALL SELECT date FROM mouvementpharmacie m WHERE m.type='sortie' AND lower(m.produit)=lower(n.produit) \
     UNION ALL SELECT date FROM traitementcharcutier tc WHERE lower(tc.produit)=lower(n.produit))) AS dernier, \
  (SELECT e.nb_doses FROM evenement e WHERE e.type='traitement' AND lower(e.produit)=lower(n.produit) AND e.nb_doses>0 ORDER BY e.date DESC,e.id DESC LIMIT 1) AS doses, \
  COALESCE((SELECT e.delai_attente FROM evenement e WHERE e.type='traitement' AND lower(e.produit)=lower(n.produit) AND e.delai_attente IS NOT NULL ORDER BY e.date DESC,e.id DESC LIMIT 1), \
     (SELECT a.delai_attente FROM acteprotocole a WHERE lower(a.produit)=lower(n.produit) AND a.delai_attente IS NOT NULL LIMIT 1)) AS delai, \
  (SELECT e.motif FROM evenement e WHERE e.type='traitement' AND lower(e.produit)=lower(n.produit) AND e.motif IS NOT NULL ORDER BY e.date DESC,e.id DESC LIMIT 1) AS motif \
  FROM n LEFT JOIN produitpharmacie p ON lower(p.produit)=lower(n.produit) \
  ORDER BY dernier IS NULL,dernier DESC,n.produit";

/// Derniers soins, tous animaux confondus.
const HISTORIQUE: &str = "SELECT * FROM (\
  SELECT e.date,CASE WHEN e.note LIKE 'Porcelets : %' THEN 'porcelets' ELSE 'truie' END AS qui,CASE WHEN e.note LIKE 'Porcelets : %' THEN 'Portée de '||t.num_travail ELSE 'Truie '||t.num_travail END AS animal,'/truie/'||t.id||'#soins' AS lien,e.produit,e.nb_doses AS doses,e.date_fin,e.motif,e.delai_attente,e.note,NULL AS annuler,e.id AS tri,COALESCE(b.code,t.bande_code) AS bande \
    FROM evenement e JOIN truie t ON t.id=e.truie_id LEFT JOIN bande b ON b.id=e.bande_id WHERE e.type='traitement' \
  UNION ALL SELECT e.date,'verrat','Verrat '||v.code,'/verrat/'||v.id,e.produit,e.nb_doses,e.date_fin,e.motif,e.delai_attente,e.note,NULL,e.id,NULL \
    FROM evenement e JOIN verrat v ON v.id=e.verrat_id WHERE e.type='traitement' AND e.truie_id IS NULL \
  UNION ALL SELECT tc.date,'porc','Porc '||COALESCE(NULLIF(p.rfid,''),'#'||p.id),'/charcutier/'||p.id,tc.produit,tc.dose,NULL,tc.motif,tc.delai_attente,tc.note,NULL,tc.id,tc.bande_code \
    FROM traitementcharcutier tc JOIN porccharcutier p ON p.id=tc.charcutier_id \
  UNION ALL SELECT m.date,'bande','Bande '||COALESCE(m.bande_code,'—'),NULL,m.produit,m.quantite,NULL,NULL,NULL,substr(m.note,length('Soin de bande')+4),m.id,m.id,m.bande_code \
    FROM mouvementpharmacie m WHERE m.type='sortie' AND m.note LIKE 'Soin de bande%' \
  UNION ALL SELECT ar.date_realise,'bande','Bande '||b.code,'/bande/'||b.id,a.produit,NULL,NULL,'Plan sanitaire : '||a.libelle,a.delai_attente,ar.note,NULL,ar.id,b.code \
    FROM acterealise ar JOIN acteprotocole a ON a.id=ar.acte_id JOIN bande b ON b.id=ar.bande_id \
  ) ORDER BY date DESC,tri DESC LIMIT 3000";

/// Nombre de lignes (regroupées) montrées dans « Derniers soins ».
const LIGNES_HISTORIQUE: usize = 80;

/// Regroupe les soins identiques (même jour, même produit, même motif, même
/// sorte d'animal) en une ligne « 28 truies » ; les doses s'additionnent. Les soins de bande,
/// qu'on peut annuler un par un, restent seuls.
/// Porcelets soignés d'un groupe de portées : somme des « Porcelets : N × … ».
fn porcelets_de(groupe: &Value) -> i64 {
    groupe["notes_porcelets"].as_array().map_or(0, |notes| {
        notes
            .iter()
            .filter_map(|n| n.as_str()?.strip_prefix(NOTE_PORCELETS)?.split(' ').next()?.parse::<i64>().ok())
            .sum()
    })
}

fn regrouper(lignes: Vec<Value>) -> Vec<Value> {
    let cle = |l: &Value| -> Option<String> {
        if !l["annuler"].is_null() || l["qui"] == "bande" {
            return None;
        }
        // Soin des porcelets : la note dit le nombre de porcelets de chaque
        // portée, elle ne doit pas séparer les portées d'un même passage.
        let cles: &[&str] = if l["qui"] == "porcelets" {
            &["date", "date_fin", "qui", "produit", "motif", "delai_attente"]
        } else {
            &["date", "date_fin", "qui", "produit", "motif", "delai_attente", "note"]
        };
        Some(cles.iter().map(|k| l[*k].to_string()).collect::<Vec<_>>().join("\u{1f}"))
    };
    let mut groupes: Vec<(Option<String>, Value)> = Vec::new();
    for ligne in lignes {
        let k = cle(&ligne);
        let animal = json!({"nom": ligne["animal"], "lien": ligne["lien"]});
        if let Some(k) = &k {
            if let Some((_, g)) = groupes.iter_mut().find(|(gk, _)| gk.as_ref() == Some(k)) {
                g["animaux"].as_array_mut().map(|a| a.push(animal));
                if let Some(notes) = g["notes_porcelets"].as_array_mut() {
                    notes.push(ligne["note"].clone());
                }
                let total = g["total"].as_f64().unwrap_or(0.0) + ligne["doses"].as_f64().unwrap_or(0.0);
                g["total"] = json!(total);
                if g["doses"] != ligne["doses"] {
                    g["doses_variables"] = json!(true);
                }
                if let Some(b) = ligne["bande"].as_str() {
                    let bandes = g["bandes"].as_array_mut().expect("bandes");
                    if !bandes.iter().any(|x| x == b) {
                        bandes.push(json!(b));
                    }
                }
                continue;
            }
        }
        if groupes.len() >= LIGNES_HISTORIQUE {
            continue;
        }
        let mut g = ligne.clone();
        g["animaux"] = json!([animal]);
        g["total"] = json!(ligne["doses"].as_f64().unwrap_or(0.0));
        if ligne["qui"] == "porcelets" {
            g["notes_porcelets"] = json!([ligne["note"].clone()]);
        }
        g["bandes"] = json!(ligne["bande"].as_str().map(|b| vec![b]).unwrap_or_default());
        groupes.push((k, g));
    }
    groupes
        .into_iter()
        .map(|(_, mut g)| {
            let n = g["animaux"].as_array().map_or(0, Vec::len);
            g["nombre"] = json!(n);
            if g["qui"] == "porcelets" && n > 1 {
                let porcelets = porcelets_de(&g);
                g["note"] = json!(format!("{porcelets} porcelets"));
            }
            if g["doses"].as_f64().is_some() {
                let total = (g["total"].as_f64().unwrap_or(0.0) * 100.0).round() / 100.0;
                g["total_doses_texte"] = json!(if total.fract() == 0.0 { format!("{}", total as i64) } else { format!("{total}").replace('.', ",") });
            }
            g
        })
        .collect()
}

pub(super) async fn page(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Query(query): Query<HashMap<String, String>>,
) -> AppResult<Html<String>> {
    let pool = &state.pool;
    let mut ctx = context(&session);
    ctx.insert("a_faire".into(), Value::Array(conduite::soins_a_faire(pool, 7, 30).await?));
    ctx.insert("produits".into(), Value::Array(generic_rows(pool, PRODUITS).await?));
    ctx.insert("truies".into(), Value::Array(generic_rows(pool, "SELECT t.id,t.num_travail AS code,CAST(c.num_vanne AS TEXT) AS vanne,t.rfid FROM truie t LEFT JOIN casesalle c ON c.id=t.case_id WHERE t.reformee=0 ORDER BY CAST(t.num_travail AS INTEGER),t.num_travail").await?));
    ctx.insert("bandes".into(), Value::Array(generic_rows(pool, "SELECT id,code FROM bande WHERE active=1 ORDER BY date_mb DESC,code").await?));
    ctx.insert("verrats".into(), Value::Array(generic_rows(pool, "SELECT id,code FROM verrat WHERE actif=1 ORDER BY code").await?));
    let historique = regrouper(generic_rows(pool, HISTORIQUE).await?);
    let depuis = (Local::now().date_naive() - Duration::days(30)).to_string();
    let soins_30j: i64 = historique
        .iter()
        .filter(|h| h["date"].as_str().is_some_and(|d| d >= depuis.as_str()))
        .map(|h| h["nombre"].as_i64().unwrap_or(0))
        .sum();
    ctx.insert("soins_30j".into(), json!(soins_30j));
    ctx.insert("historique".into(), Value::Array(historique));
    ctx.insert("motifs".into(), json!(MOTIFS));
    ctx.insert("portees".into(), Value::Array(generic_rows(pool, PORTEES).await?));
    ctx.insert("gere_stock".into(), json!(matches!(session.role.as_str(), "admin" | "eleveur")));
    ctx.insert("ok".into(), json!(query.get("ok")));
    ctx.insert("today".into(), json!(today_iso()));
    render(&state, "soins.html", Value::Object(ctx))
}

/// Listes de la saisie rapide « Soin » : produits (avec stock et dernières
/// doses), bandes actives, verrats, motifs.
pub(super) async fn api_choix(State(state): State<AppState>) -> AppResult<axum::Json<Value>> {
    let pool = &state.pool;
    Ok(axum::Json(json!({
        "produits": generic_rows(pool, PRODUITS).await?,
        "bandes": generic_rows(pool, "SELECT code FROM bande WHERE active=1 ORDER BY date_mb DESC,code").await?,
        "verrats": generic_rows(pool, "SELECT code FROM verrat WHERE actif=1 ORDER BY code").await?,
        "motifs": MOTIFS,
        "portees": generic_rows(pool, PORTEES).await?,
    })))
}

fn texte_soin(motif: Option<&str>, doses: i64, jours: i64, delai: Option<i64>, note: Option<&str>) -> String {
    let mut parts = Vec::new();
    if let Some(motif) = motif {
        parts.push(motif.to_string());
    }
    parts.push(if jours > 1 {
        format!("{doses} dose(s) par jour pendant {jours} jours")
    } else {
        format!("{doses} dose(s)")
    });
    if let Some(delai) = delai {
        parts.push(format!("attente {delai} j"));
    }
    if let Some(note) = note {
        parts.push(note.to_string());
    }
    parts.join(" · ")
}

fn retour(form: &HashMap<String, String>, defaut: &str) -> String {
    form_text(form, "retour")
        .filter(|r| r.starts_with('/') && !r.starts_with("//"))
        .unwrap_or_else(|| defaut.to_string())
}

/// Un seul enregistrement pour tous les animaux : qui, quel produit,
/// combien, pourquoi.
pub(super) async fn enregistrer(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let pool = &state.pool;
    let qui = if form_text(&form, "truie_id").is_some() {
        "truie".to_string()
    } else {
        form_text(&form, "qui").unwrap_or_default()
    };
    let numero = form_text(&form, "numero");
    let produit = form_text(&form, "produit")
        .ok_or_else(|| AppError::Invalid("Choisissez le produit donné".into()))?;
    let date = form_date_or_today(&form, "date")?;
    let start = parse_stored_date(&date).ok_or_else(|| AppError::Invalid("Date invalide".into()))?;
    let entier = |cle: &str, nom: &str| -> AppResult<i64> {
        match form_text(&form, cle) {
            None => Ok(1),
            Some(v) => v
                .parse::<i64>()
                .ok()
                .filter(|n| (1..=1000).contains(n))
                .ok_or_else(|| AppError::Invalid(format!("{nom} : un nombre entier, 1 ou plus"))),
        }
    };
    let doses = entier("nb_doses", "Doses")?;
    let jours = entier("jours", "Nombre de jours")?;
    if jours > 365 {
        return Err(AppError::Invalid("Nombre de jours : 365 au plus".into()));
    }
    let date_fin = (jours > 1).then(|| (start + Duration::days(jours - 1)).to_string());
    let motif = form_text(&form, "motif");
    let delai = form_i64(&form, "delai_attente").filter(|d| *d >= 0);
    let note = form_text(&form, "note");
    let introuvable = |quoi: &str| {
        AppError::Invalid(format!(
            "{quoi} {} introuvable",
            numero.as_deref().unwrap_or("(numéro vide)")
        ))
    };
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let cible = match qui.as_str() {
        "truie" => {
            let id: i64 = match form_i64(&form, "truie_id") {
                Some(id) => sqlx::query_scalar("SELECT id FROM truie WHERE id=?").bind(id).fetch_optional(&mut *tx).await?,
                None => Some(
                    super::truie_recherche::truie_par_saisie(&mut *tx, numero.as_deref().unwrap_or(""), true)
                        .await
                        .map_err(AppError::Invalid)?
                        .0,
                ),
            }
            .ok_or_else(|| introuvable("Truie"))?;
            let bande: Option<i64> = sqlx::query_scalar("SELECT b.id FROM truie t JOIN bande b ON b.code=t.bande_code WHERE t.id=? ORDER BY b.active DESC,b.id DESC LIMIT 1")
                .bind(id).fetch_optional(&mut *tx).await?;
            let event = sqlx::query("INSERT INTO evenement(type,date,date_fin,truie_id,bande_id,produit,motif,delai_attente,nb_doses,note,suivi_actif) VALUES('traitement',?,?,?,?,?,?,?,?,?,0)")
                .bind(&date).bind(&date_fin).bind(id).bind(bande).bind(&produit).bind(&motif).bind(delai).bind(doses).bind(&note)
                .execute(&mut *tx).await?.last_insert_rowid();
            traitement_stock::appliquer(&mut tx, event).await?;
            format!("truie #{id}")
        }
        "verrat" => {
            let id: i64 = sqlx::query_scalar("SELECT id FROM verrat WHERE code=? ORDER BY actif DESC,id DESC LIMIT 1")
                .bind(&numero).fetch_optional(&mut *tx).await?.ok_or_else(|| introuvable("Verrat"))?;
            let event = sqlx::query("INSERT INTO evenement(type,date,date_fin,verrat_id,produit,motif,delai_attente,nb_doses,note,suivi_actif) VALUES('traitement',?,?,?,?,?,?,?,?,0)")
                .bind(&date).bind(&date_fin).bind(id).bind(&produit).bind(&motif).bind(delai).bind(doses).bind(&note)
                .execute(&mut *tx).await?.last_insert_rowid();
            traitement_stock::appliquer(&mut tx, event).await?;
            format!("verrat #{id}")
        }
        "porc" => {
            let saisi = numero.clone().unwrap_or_default();
            let interne = saisi.trim_start_matches('#').parse::<i64>().ok();
            let porc: Option<(i64, Option<String>)> = sqlx::query_as(
                "SELECT id,bande_code FROM porccharcutier WHERE rfid=? OR (? IS NOT NULL AND id=? AND ? LIKE '#%') ORDER BY id DESC LIMIT 1",
            )
            .bind(&saisi).bind(interne).bind(interne).bind(&saisi)
            .fetch_optional(&mut *tx).await?;
            let (id, bande) = porc.ok_or_else(|| introuvable("Porc"))?;
            let dose_txt = if jours > 1 { format!("{doses} dose(s) par jour pendant {jours} jours") } else { format!("{doses} dose(s)") };
            let tc = sqlx::query("INSERT INTO traitementcharcutier(charcutier_id,bande_code,date,produit,dose,motif,delai_attente,note) VALUES(?,?,?,?,?,?,?,?)")
                .bind(id).bind(&bande).bind(&date).bind(&produit).bind(dose_txt).bind(&motif).bind(delai).bind(&note)
                .execute(&mut *tx).await?.last_insert_rowid();
            traitement_stock::sortie(
                &mut tx, &produit, &date, (doses * jours) as f64,
                &format!("Soin porc #{tc} : {}", texte_soin(motif.as_deref(), doses, jours, delai, note.as_deref())),
                bande.as_deref(),
            ).await?;
            format!("porc #{id}")
        }
        "porcelets" => {
            // Le numéro d'une truie ou de sa vanne : sa portée ; le code d'une bande : toutes
            // ses portées sous la mère. Doses = doses par porcelet × porcelets.
            let portees: Vec<(i64, i64, Option<i64>, i64)> = sqlx::query_as(
                "SELECT pe.id,e.truie_id,e.bande_id,pe.presents FROM portee_effectif pe JOIN evenement e ON e.id=pe.id \
                 JOIN truie t ON t.id=e.truie_id LEFT JOIN bande b ON b.id=e.bande_id LEFT JOIN casesalle c ON c.id=COALESCE(e.case_id,t.case_id) \
                 WHERE pe.presents>0 AND (t.num_travail=?1 OR b.code=?1 OR (c.num_vanne IS NOT NULL AND CAST(c.num_vanne AS TEXT)=?1)) ORDER BY t.num_travail",
            )
            .bind(&numero)
            .fetch_all(&mut *tx)
            .await?;
            if portees.is_empty() {
                return Err(AppError::Invalid(format!(
                    "Aucune portée sous la mère pour « {} » : tapez le n° de vanne ou de la truie, ou le code de la bande pour toutes ses portées",
                    numero.as_deref().unwrap_or("")
                )));
            }
            let mut porcelets = 0;
            for (mise_bas, truie, bande, presents) in &portees {
                porcelets += presents;
                let texte = format!("{NOTE_PORCELETS}{presents} × {doses} dose(s)");
                let note_portee = match &note {
                    Some(n) => format!("{texte} · {n}"),
                    None => texte,
                };
                let event = sqlx::query("INSERT INTO evenement(type,date,date_fin,truie_id,bande_id,produit,motif,delai_attente,nb_doses,note,suivi_actif) VALUES('traitement',?,?,?,?,?,?,?,?,?,0)")
                    .bind(&date).bind(&date_fin).bind(truie).bind(bande).bind(&produit).bind(&motif).bind(delai).bind(doses * presents).bind(&note_portee)
                    .execute(&mut *tx).await?.last_insert_rowid();
                traitement_stock::appliquer(&mut tx, event).await?;
                // Le soin du plan sanitaire prévu pour cette portée avec ce produit est fait.
                sqlx::query("UPDATE soinportee SET date_realisee=? WHERE evenement_id=? AND date_realisee IS NULL AND protocole_id IN (SELECT id FROM acteprotocole WHERE lower(trim(produit))=lower(trim(?)))")
                    .bind(&date).bind(mise_bas).bind(&produit).execute(&mut *tx).await?;
            }
            format!("{} portée(s), {porcelets} porcelets", portees.len())
        }
        "bande" => {
            let code: String = sqlx::query_scalar("SELECT code FROM bande WHERE code=? ORDER BY active DESC,id DESC LIMIT 1")
                .bind(&numero).fetch_optional(&mut *tx).await?.ok_or_else(|| introuvable("Bande"))?;
            traitement_stock::sortie(
                &mut tx, &produit, &date, (doses * jours) as f64,
                &format!("{NOTE_BANDE} · {}", texte_soin(motif.as_deref(), doses, jours, delai, note.as_deref())),
                Some(&code),
            ).await?;
            format!("bande {code}")
        }
        _ => return Err(AppError::Invalid("Choisissez qui est soigné : truie, porcelets, bande, verrat ou porc".into())),
    };
    tx.commit().await?;
    db::journal(pool, &session.nom, "ajouter", "soin", &cible, "/soins").await;
    Ok(Redirect::to(&retour(&form, "/soins?ok=1")).into_response())
}

/// « Fait » sur une ligne de la partie À faire.
pub(super) async fn fait(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let acte = form_i64(&form, "acte_id").ok_or_else(|| AppError::Invalid("Acte manquant".into()))?;
    let bande = form_i64(&form, "bande_id").unwrap_or(0);
    let date = form_date_or_today(&form, "date")?;
    let doses = match form_text(&form, "doses") {
        None => 0.0,
        Some(_) => form_f64(&form, "doses")
            .filter(|d| *d >= 0.0)
            .ok_or_else(|| AppError::Invalid("Doses utilisées : un nombre".into()))?,
    };
    let acte_info: (String, Option<String>) = sqlx::query_as("SELECT libelle,produit FROM acteprotocole WHERE id=?")
        .bind(acte).fetch_optional(&state.pool).await?.ok_or(AppError::NotFound)?;
    let code: Option<String> = sqlx::query_scalar("SELECT code FROM bande WHERE id=?")
        .bind(bande).fetch_optional(&state.pool).await?;
    let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    if form.get("qui").map(String::as_str) == Some("cochettes") {
        // Une ligne « Cochettes » = les cochettes entrées le même jour : un
        // soin par cochette (sur sa fiche, une dose sortie du stock chacune).
        let prevue = form_text(&form, "prevue")
            .and_then(|d| parse_iso_date(&d))
            .ok_or_else(|| AppError::Invalid("Date prévue manquante".into()))?;
        let truies: Vec<(i64, Option<i64>)> = sqlx::query_as(&format!(
            "SELECT t.id,(SELECT b.id FROM bande b WHERE b.code=t.bande_code ORDER BY b.active DESC,b.id DESC LIMIT 1) \
             FROM acteprotocole a JOIN truie t ON {} WHERE a.id=? AND {} AND {}=? ORDER BY t.num_travail",
            conduite::COCHETTE_A_VACCINER,
            conduite::ACTE_COCHETTE,
            conduite::DATE_ACTE_COCHETTE
        ))
        .bind(acte)
        .bind(&prevue)
        .fetch_all(&mut *tx)
        .await?;
        if truies.is_empty() {
            return Err(AppError::Invalid("Plus aucune cochette à vacciner pour cette ligne".into()));
        }
        let note = format!("Plan sanitaire : {}", acte_info.0);
        for (truie, bande_truie) in &truies {
            let event = sqlx::query("INSERT INTO evenement(type,date,truie_id,bande_id,produit,motif,nb_doses,note,suivi_actif) VALUES('traitement',?,?,?,?,?,1,?,0)")
                .bind(&date).bind(truie).bind(bande_truie).bind(&acte_info.1).bind(&acte_info.0).bind(&note)
                .execute(&mut *tx).await?.last_insert_rowid();
            traitement_stock::appliquer(&mut tx, event).await?;
            sqlx::query("INSERT OR IGNORE INTO acterealisetruie(acte_id,truie_id,date_realise,evenement_id) VALUES(?,?,?,?)")
                .bind(acte).bind(truie).bind(&date).bind(event).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        db::journal(&state.pool, &session.nom, "ajouter", "soin", &format!("{} cochette(s) : {}", truies.len(), acte_info.0), "/soins").await;
        return Ok(Redirect::to(&retour(&form, "/soins?ok=fait")).into_response());
    }
    if form.get("qui").map(String::as_str) == Some("portees") {
        sqlx::query("UPDATE soinportee SET date_realisee=? WHERE protocole_id=? AND COALESCE(bande_id,0)=? AND date_realisee IS NULL AND date(date_prevue)<=date(?,'+7 day')")
            .bind(&date).bind(acte).bind(bande).bind(&date).execute(&mut *tx).await?;
    } else {
        if code.is_none() {
            return Err(AppError::Invalid("Bande manquante".into()));
        }
        let deja: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM acterealise WHERE acte_id=? AND bande_id=? AND date_realise=?")
            .bind(acte).bind(bande).bind(&date).fetch_one(&mut *tx).await?;
        if deja == 0 {
            sqlx::query("INSERT INTO acterealise(acte_id,bande_id,date_realise,note) VALUES(?,?,?,?)")
                .bind(acte).bind(bande).bind(&date).bind(format!("Page Soins ({})", session.identifiant))
                .execute(&mut *tx).await?;
        }
    }
    if doses > 0.0 {
        if let Some(produit) = acte_info.1.as_deref() {
            traitement_stock::sortie(
                &mut tx, produit, &date, doses,
                &format!("Plan sanitaire : {}", acte_info.0),
                code.as_deref(),
            ).await?;
        }
    }
    tx.commit().await?;
    Ok(Redirect::to(&retour(&form, "/soins?ok=fait")).into_response())
}

#[cfg(test)]
mod cochettes_tests {
    use super::*;

    #[tokio::test]
    async fn vaccin_des_cochettes_depuis_leur_entree() -> anyhow::Result<()> {
        let state = super::super::documents::tests::state().await;
        let session = super::super::documents::tests::session();
        let pool = &state.pool;
        let j = |n: i64| (Local::now().date_naive() + Duration::days(n)).to_string();
        // Entrées il y a 5 jours (2), il y a 6 jours (1) ; une truie qui a déjà mis bas ; une réformée.
        sqlx::query("INSERT INTO acteprotocole(id,libelle,cible,reference,jour,produit,actif) VALUES(901,'Parvo','Cochette','arrivee',7,'PARVO',1),(902,'Gesta','toutes_femelles','gestation',80,'X',1)")
            .execute(pool).await?;
        sqlx::query("INSERT INTO truie(id,num_travail,statut,rang,reformee,mere_cochette,date_entree) VALUES(1,'C1','active',0,0,0,?1),(2,'C2','active',0,0,0,?1),(3,'C3','active',0,0,0,?2),(4,'T4','active',2,0,0,?1),(5,'C5','reformee',0,1,0,?1)")
            .bind(j(-5)).bind(j(-6)).execute(pool).await?;
        let a_faire = conduite::soins_a_faire(pool, 7, 30).await?;
        let lignes: Vec<_> = a_faire.iter().filter(|l| l["qui"] == "cochettes").collect();
        assert_eq!(lignes.len(), 2, "{a_faire:?}");
        assert_eq!(lignes[0]["date"], j(1));
        assert_eq!(lignes[0]["nombre"], 1);
        assert_eq!(lignes[1]["date"], j(2));
        assert_eq!(lignes[1]["nombre"], 2);
        let form: HashMap<String, String> = [("csrf_token", "test".to_string()), ("acte_id", "901".into()), ("qui", "cochettes".into()), ("prevue", j(2)), ("date", j(0))]
            .into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        fait(State(state.clone()), Extension(session.clone()), Form(form.clone())).await.map_err(|e| anyhow::anyhow!("{e:?}"))?;
        let soins: Vec<(i64, Option<String>)> = sqlx::query_as("SELECT truie_id,produit FROM evenement WHERE type='traitement' ORDER BY truie_id").fetch_all(pool).await?;
        assert_eq!(soins, vec![(1, Some("PARVO".into())), (2, Some("PARVO".into()))]);
        let stock: f64 = sqlx::query_scalar("SELECT stock_actuel FROM produitpharmacie WHERE produit='PARVO'").fetch_one(pool).await?;
        assert_eq!(stock, -2.0);
        // Faites : la ligne disparaît, la cochette entrée un autre jour reste ; un second clic est refusé.
        let reste: Vec<_> = conduite::soins_a_faire(pool, 7, 30).await?.into_iter().filter(|l| l["qui"] == "cochettes").collect();
        assert_eq!(reste.len(), 1);
        assert_eq!(reste[0]["date"], j(1));
        assert!(fait(State(state.clone()), Extension(session), Form(form)).await.is_err());
        Ok(())
    }
}

/// Annule un soin de bande (remet les doses en stock).
pub(super) async fn annuler(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let id = form_i64(&form, "id").ok_or_else(|| AppError::Invalid("Soin manquant".into()))?;
    let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mouvementpharmacie WHERE id=? AND type='sortie' AND note LIKE 'Soin de bande%'")
        .bind(id).fetch_one(&mut *tx).await?;
    if n == 0 {
        return Err(AppError::NotFound);
    }
    traitement_stock::restituer(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Redirect::to("/soins?ok=annule#historique").into_response())
}

/// « Plus tard » : le soin reste à faire et passe au lendemain.
pub(super) async fn plus_tard(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let acte = form_i64(&form, "acte_id").ok_or_else(|| AppError::Invalid("Acte manquant".into()))?;
    let bande = form_i64(&form, "bande_id").unwrap_or(0);
    crate::db::soin_report_table(&state.pool).await?;
    sqlx::query("INSERT INTO soin_report(acte_id,bande_id,jour) VALUES(?,?,date('now','localtime','+1 day')) ON CONFLICT(acte_id,bande_id) DO UPDATE SET jour=excluded.jour")
        .bind(acte)
        .bind(bande)
        .execute(&state.pool)
        .await?;
    Ok(Redirect::to(&retour(&form, "/")).into_response())
}

/// Suppression d'un soin de porc : les doses sorties par la page Soins
/// reviennent en stock.
pub(super) async fn rendre_doses_porc(conn: &mut sqlx::SqliteConnection, id: i64) -> AppResult<()> {
    let mouvement: Option<i64> = sqlx::query_scalar("SELECT id FROM mouvementpharmacie WHERE type='sortie' AND note LIKE ? ORDER BY id DESC LIMIT 1")
        .bind(format!("Soin porc #{id} :%"))
        .fetch_optional(&mut *conn)
        .await?;
    if let Some(mouvement) = mouvement {
        traitement_stock::restituer(conn, mouvement).await?;
    }
    Ok(())
}
