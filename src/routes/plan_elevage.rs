//! Plan de l'élevage en un coup d'œil (/ambiance/plan).
//!
//! Une image du plan (plan_reglage, 0015) sur laquelle on pose des repères
//! (plan_repere, 0029) : carte de salle, température, hygrométrie, % de
//! ventilation, mode de ventilation, éclairage. Un clic sur un repère ouvre
//! les réglages courants (consigne, ventilation mini/maxi, forçage de la
//! lumière) sans passer par la page complète de chaque module.
//!
//! Les valeurs viennent des mêmes sources que /ambiance et
//! /ambiance/eclairage : rien n'est lu directement sur l'automate ici.

use super::*;

const TYPES: [&str; 16] = [
    "camera",
    "compteur",
    "case",
    "zigbee",
    "relais",
    "salle",
    "temperature",
    "humidite",
    "ventil",
    "mode",
    "eclairage",
    "texte",
    "note",
    "operations",
    "a_venir",
    "tempo",
];

/// Encart « Dernières opérations » : les saisies récentes, regroupées par
/// jour (déplacements de truies par salle d'arrivée, transferts de porcs,
/// départs abattoir, mises-bas, sevrages, IA, échographies, soins, morts).
const OPERATIONS_SQL: &str = "SELECT jour, texte FROM (\
    SELECT date(t.date) AS jour, MAX(t.id) AS ordre, '🐖 '||COUNT(*)||CASE WHEN COUNT(*)>1 THEN ' truies déplacées' ELSE ' truie déplacée' END||COALESCE(' → '||sd.nom,'') AS texte \
      FROM transfert t LEFT JOIN salle sd ON sd.id=t.salle_dest_id WHERE t.espece='truie' GROUP BY date(t.date), t.salle_dest_id \
    UNION ALL SELECT date(t.date), MAX(t.id), '🐷 '||SUM(t.nombre)||' porcs '||COALESCE(ss.nom||' ','')||'→ '||sd.nom \
      FROM transfert t JOIN salle sd ON sd.id=t.salle_dest_id LEFT JOIN salle ss ON ss.id=t.salle_source_id \
      WHERE t.espece<>'truie' GROUP BY date(t.date), t.salle_source_id, t.salle_dest_id \
    UNION ALL SELECT date(t.date), MAX(t.id), '🚚 Départ abattoir : '||SUM(t.nombre)||' porcs' \
      FROM transfert t WHERE t.espece<>'truie' AND t.salle_dest_id IS NULL GROUP BY date(t.date) \
    UNION ALL SELECT date(v.date), MAX(v.id), '🚚 Abattoir : '||SUM(v.nb_porcs)||' porcs' FROM venteapport v \
      WHERE COALESCE(v.nb_porcs,0)>0 AND NOT EXISTS(SELECT 1 FROM transfert t WHERE date(t.date)=date(v.date) \
      AND t.espece<>'truie' AND t.salle_dest_id IS NULL) GROUP BY date(v.date) \
    UNION ALL SELECT date(e.date), MAX(e.id), CASE e.type \
      WHEN 'mise_bas' THEN '🐣 '||COUNT(*)||CASE WHEN COUNT(*)>1 THEN ' mises-bas' ELSE ' mise-bas' END||' · '||COALESCE(SUM(e.nes_vifs),0)||' nés vifs' \
      WHEN 'sevrage' THEN '🍼 Sevrage : '||COUNT(*)||CASE WHEN COUNT(*)>1 THEN ' truies' ELSE ' truie' END||' · '||COALESCE(SUM(e.nb_sevres),0)||' porcelets' \
      WHEN 'ia' THEN '❤️ IA : '||COUNT(DISTINCT e.truie_id)||CASE WHEN COUNT(DISTINCT e.truie_id)>1 THEN ' truies' ELSE ' truie' END \
      ELSE '🔎 Échographie : '||COUNT(*)||' ('||SUM(e.resultat='pleine')||' pleine'||CASE WHEN SUM(e.resultat='pleine')>1 THEN 's' ELSE '' END||')' END \
      FROM evenement e WHERE e.type IN ('mise_bas','sevrage','ia','echo','echographie') \
      GROUP BY date(e.date), CASE WHEN e.type='echographie' THEN 'echo' ELSE e.type END \
    UNION ALL SELECT date(e.date), MAX(e.id), '💊 '||COALESCE(NULLIF(trim(e.produit),''),'Soin')||' ('||COUNT(*)||')' \
      FROM evenement e WHERE e.type='traitement' GROUP BY date(e.date), e.produit \
    UNION ALL SELECT date(d.date), MAX(d.id), '✝️ '||SUM(d.nombre)||CASE WHEN SUM(d.nombre)>1 THEN ' morts' ELSE ' mort' END \
      FROM declarationmort d GROUP BY date(d.date) \
    ) WHERE jour IS NOT NULL AND jour<=date('now','localtime') ORDER BY jour DESC, ordre DESC LIMIT 15";

async fn operations(pool: &SqlitePool) -> AppResult<Vec<Value>> {
    let lignes: Vec<(String, String)> = sqlx::query_as(OPERATIONS_SQL).fetch_all(pool).await?;
    Ok(lignes
        .into_iter()
        .map(|(jour, texte)| {
            let quand = jour.get(8..10).zip(jour.get(5..7)).map(|(j, m)| format!("{j}/{m}")).unwrap_or_else(|| jour.clone());
            json!({"date": jour, "quand": quand, "texte": texte})
        })
        .collect())
}

async fn reperes(pool: &SqlitePool) -> AppResult<Vec<Value>> {
    generic_rows(
        pool,
        "SELECT id,type,ref_id,libelle,x,y,w,h FROM plan_repere ORDER BY id",
    )
    .await
}

pub(super) async fn page(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
) -> AppResult<Html<String>> {
    let (image, rotation): (i64, i64) = sqlx::query_as(
        "SELECT COUNT(image_data), COALESCE(MAX(rotation),0) FROM plan_reglage WHERE id=1",
    )
    .fetch_one(&state.pool)
    .await?;
    let salles = generic_rows(
        &state.pool,
        "SELECT s.id, s.nom FROM salle s JOIN site si ON si.id=s.site_id \
         ORDER BY si.code, s.ordre, s.nom",
    )
    .await?;
    let programmes = generic_rows(
        &state.pool,
        "SELECT id, nom FROM eclairage_programme ORDER BY nom",
    )
    .await?;
    let relais = generic_rows(
        &state.pool,
        "SELECT id, nom FROM ipx_point \
         WHERE pilotable=1 AND chemin_ecriture IS NOT NULL ORDER BY nom",
    )
    .await?;
    let zigbee = generic_rows(
        &state.pool,
        // Modules supprimés ou disparus de Zigbee2MQTT (present=0) : pas proposés.
        "SELECT ieee, nom, categorie FROM zigbee_appareil \
         WHERE COALESCE(categorie,'')<>'compteur' AND present=1 ORDER BY nom COLLATE NOCASE",
    )
    .await?;
    let compteurs = generic_rows(
        &state.pool,
        "SELECT ieee, nom FROM zigbee_appareil WHERE categorie='compteur' AND present=1 ORDER BY nom COLLATE NOCASE",
    )
    .await?;
    let cases = generic_rows(
        &state.pool,
        "SELECT c.id, c.salle_id, s.nom AS salle, c.nom, c.num_vanne FROM casesalle c \
         JOIN salle s ON s.id=c.salle_id ORDER BY s.nom, c.id",
    )
    .await?;
    let cameras = generic_rows(
        &state.pool,
        "SELECT id, nom FROM camera WHERE actif=1 ORDER BY nom",
    )
    .await?;
    let mut contexte = context(&session);
    contexte.insert("cameras".into(), Value::Array(cameras));
    contexte.insert("cases".into(), Value::Array(cases));
    contexte.insert("zigbee".into(), Value::Array(zigbee));
    contexte.insert("compteurs".into(), Value::Array(compteurs));
    contexte.insert("relais".into(), Value::Array(relais));
    contexte.insert("image".into(), json!(image > 0));
    contexte.insert("rotation".into(), json!(rotation));
    contexte.insert("salles".into(), Value::Array(salles));
    contexte.insert("programmes".into(), Value::Array(programmes));
    render(&state, "plan_elevage.html", Value::Object(contexte))
}

/// Tout ce que la page affiche, relu toutes les 30 secondes.
pub(super) async fn etat_json(State(state): State<AppState>) -> AppResult<Response> {
    let programmes: Vec<Value> = super::eclairage::charger_programmes(&state.pool, None)
        .await?
        .into_iter()
        .map(|p| {
            let allume = p
                .get("sorties")
                .and_then(Value::as_array)
                .map(|s| s.iter().any(|s| s.get("allume") == Some(&json!(true))))
                .unwrap_or(false);
            json!({
                "id": p.get("id"),
                "nom": p.get("nom"),
                "actif": p.get("actif"),
                "allume": allume,
                "forcage": p.get("forcage"),
            })
        })
        .collect();
    // Une salle sans mesure n'affiche rien plutôt que des zéros.
    // Salles hors régulation : valeurs des sondes et variateurs Zigbee
    // rattachés à la salle (ipx_point, hote 'zigbee').
    let zigbee_salle: Vec<(i64, String, f64, Option<String>, i64)> = sqlx::query_as(
        "SELECT p.salle_id, p.role, v.valeur, v.texte, v.ts FROM ipx_point p \
         JOIN zigbee_valeur v ON v.ieee || '/' || v.cle = p.chemin \
         WHERE p.hote='zigbee' AND p.actif=1 AND p.salle_id IS NOT NULL \
           AND p.role IN ('temperature','humidite','ventilation') AND v.valeur IS NOT NULL",
    )
    .fetch_all(&state.pool)
    .await?;
    let instant = chrono::Utc::now().timestamp();
    let mut salles = super::ambiance::salles(&state.pool).await?;
    for salle in &mut salles {
        if let Some(id) = salle.get("id").and_then(Value::as_i64) {
            let inoccupee = super::salles::inoccupee(&state.pool, id).await.unwrap_or(false);
            if let Some(objet) = salle.as_object_mut() {
                objet.insert("inoccupee".into(), json!(inoccupee));
                let manuel = variateur_manuel(&state.pool, id).await.is_some();
                let pilotee: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM ambiance_salle WHERE salle_id=? AND actif=1 AND pilote=1 AND TRIM(COALESCE(sortie_ventil,''))<>''",
                )
                .bind(id)
                .fetch_one(&state.pool)
                .await
                .unwrap_or(0);
                objet.insert("variateur_manuel".into(), json!(manuel));
                // Bouton « Maxi 24 h » : seulement là où un forçage peut agir.
                objet.insert("maxi_possible".into(), json!(manuel || pilotee > 0));
                objet.insert("ventil_manuel".into(), json!(vitesse_manuelle(&state.pool, id).await));
                // Sans porc et hors maternité, la bande notée par la régulation
                // est celle d'un lot déjà parti : ne pas l'afficher.
                let type_salle: Option<String> = sqlx::query_scalar("SELECT type FROM salle WHERE id=?")
                    .bind(id)
                    .fetch_optional(&state.pool)
                    .await?
                    .flatten();
                let porcs = super::salles::animaux(&state.pool, id).await?.1;
                if porcs == 0 && !type_salle.unwrap_or_default().to_lowercase().starts_with("mater") {
                    objet.insert("bande".into(), Value::Null);
                    objet.insert("jour_bande".into(), Value::Null);
                }
            }
        }
        if salle.get("a_mesure") == Some(&json!(true)) {
            continue;
        }
        let salle_id = salle.get("id").and_then(Value::as_i64);
        let Some(objet) = salle.as_object_mut() else { continue };
        for champ in ["t", "h", "lux", "ventil", "consigne", "mode", "mesure_age_texte"] {
            objet.insert(champ.into(), Value::Null);
        }
        let mut plus_recent: Option<i64> = None;
        for (_, role, valeur, _, ts) in zigbee_salle.iter().filter(|l| Some(l.0) == salle_id) {
            let (champ, valeur) = match role.as_str() {
                "temperature" => ("t", valeur.to_owned()),
                "humidite" => ("h", valeur.to_owned()),
                // Variateur : luminosité 0–254 → %.
                _ => ("ventil", (valeur / 254.0 * 100.0).round()),
            };
            objet.insert(champ.into(), json!(valeur));
            plus_recent = Some(plus_recent.map_or(*ts, |p| p.max(*ts)));
        }
        if let Some(ts) = plus_recent {
            let age = instant - ts;
            objet.insert("mode".into(), json!("zigbee"));
            objet.insert("mesure_agee".into(), json!(age > 3600));
            objet.insert(
                "mesure_age_texte".into(),
                json!(if age < 90 { "à l'instant".to_string() } else if age < 5400 { format!("il y a {} min", age / 60) } else if age < 172800 { format!("il y a {} h", age / 3600) } else { format!("il y a {} j", age / 86400) }),
            );
        }
    }
    // Relais posés sur le plan : état lu sur l'automate (ou Zigbee).
    let points: Vec<(i64, String, String, String)> = sqlx::query_as(
        "SELECT p.id, p.nom, p.hote, p.chemin FROM ipx_point p \
         WHERE p.id IN (SELECT ref_id FROM plan_repere WHERE type='relais')",
    )
    .fetch_all(&state.pool)
    .await?;
    let mut relais = Vec::with_capacity(points.len());
    for (id, nom, hote, chemin) in points {
        let valeur = super::ambiance::valeur_directe(&state.pool, &hote, &chemin).await;
        relais.push(json!({ "id": id, "nom": nom, "valeur": valeur }));
    }
    // Appareils Zigbee posés sur le plan (ieee dans `libelle`) : dernières
    // valeurs reçues de Zigbee2MQTT.
    let lignes: Vec<(String, String, String, Option<f64>, Option<String>, i64)> = sqlx::query_as(
        "SELECT a.ieee, a.nom, v.cle, v.valeur, v.texte, v.ts FROM zigbee_appareil a \
         JOIN zigbee_valeur v ON v.ieee=a.ieee \
         WHERE a.ieee IN (SELECT libelle FROM plan_repere WHERE type='zigbee') \
           AND v.cle IN ('temperature','humidity','brightness','state','vibration','contact','occupancy','water_leak')",
    )
    .fetch_all(&state.pool)
    .await?;
    let instant = chrono::Utc::now().timestamp();
    let mut zigbee = serde_json::Map::new();
    for (ieee, nom, cle, valeur, texte, ts) in lignes {
        let entree = zigbee
            .entry(ieee)
            .or_insert_with(|| json!({ "nom": nom, "age_s": Value::Null }));
        let Some(objet) = entree.as_object_mut() else { continue };
        let valeur = match cle.as_str() {
            "brightness" => valeur.map(|b| json!((b / 254.0 * 100.0).round())),
            "state" => Some(json!(texte.as_deref() == Some("ON"))),
            "vibration" | "contact" | "occupancy" | "water_leak" => valeur.map(|v| json!(v > 0.0)),
            _ => valeur.map(|v| json!(v)),
        };
        objet.insert(cle, valeur.unwrap_or(Value::Null));
        cle_mesure_age(objet, instant - ts);
    }
    // Sondes hors salle (frigo…) : seuils réglables ici, et leurs alarmes
    // (celles d'une salle arrivent déjà avec la salle).
    let sondes: Vec<(String, Option<f64>, Option<f64>)> = sqlx::query_as(
        "SELECT a.ieee,a.t_min,a.t_max FROM zigbee_appareil a WHERE a.categorie='sonde' \
         AND a.ieee IN (SELECT libelle FROM plan_repere WHERE type='zigbee') \
         AND NOT EXISTS(SELECT 1 FROM ipx_point p WHERE p.hote='zigbee' \
                        AND p.chemin LIKE a.ieee||'/%' AND p.salle_id IS NOT NULL)",
    )
    .fetch_all(&state.pool)
    .await?;
    for (ieee, t_min, t_max) in sondes {
        let alertes: Vec<(i64, String, String, String, Option<String>)> = sqlx::query_as(
            "SELECT a.id,a.type,a.gravite,a.message,strftime('%d/%m à %Hh%M', z.jusqu_a, 'localtime') \
             FROM ambiance_alerte a \
             LEFT JOIN alerte_sourdine z ON z.salle_id=0 AND z.type=a.type AND z.jusqu_a>datetime('now') \
             WHERE a.salle_id IS NULL AND a.fin IS NULL AND a.type LIKE 'zigbee%:'||? ORDER BY a.debut",
        )
        .bind(&ieee)
        .fetch_all(&state.pool)
        .await
        .unwrap_or_default();
        if let Some(objet) = zigbee.get_mut(&ieee).and_then(Value::as_object_mut) {
            objet.insert("seuils".into(), json!({ "min": t_min, "max": t_max }));
            objet.insert(
                "alertes".into(),
                json!(alertes
                    .into_iter()
                    .map(|(id, type_alerte, gravite, message, coupee)| json!({
                        "id": id, "salle_id": 0, "type": type_alerte, "gravite": gravite,
                        "message": message, "coupee_jusqu_a": coupee,
                    }))
                    .collect::<Vec<_>>()),
            );
        }
    }
    // Détecteurs de vibration (marche d'une machine : compresseur…) :
    // démarrages des dernières 24 h et ancienneté du dernier.
    let marches: Vec<(String, String, i64, Option<i64>)> = sqlx::query_as(
        "SELECT a.ieee, a.nom, \
           (SELECT COUNT(*) FROM zigbee_demarrage d WHERE d.ieee=a.ieee AND d.ts>=?1-86400), \
           (SELECT MAX(d.ts) FROM zigbee_demarrage d WHERE d.ieee=a.ieee) \
         FROM zigbee_appareil a WHERE a.categorie='vibration' \
           AND a.ieee IN (SELECT libelle FROM plan_repere WHERE type='zigbee')",
    )
    .bind(instant)
    .fetch_all(&state.pool)
    .await?;
    for (ieee, nom, jour, dernier) in marches {
        let entree = zigbee
            .entry(ieee)
            .or_insert_with(|| json!({ "nom": nom, "age_s": Value::Null }));
        if let Some(objet) = entree.as_object_mut() {
            objet.insert("demarrages_24h".into(), json!(jour));
            objet.insert("dernier_demarrage_s".into(), json!(dernier.map(|d| (instant - d).max(0))));
        }
    }
    // Interrupteurs Zigbee commandables (point pilotable sur leur `state`) :
    // toucher le repère allume ou éteint.
    let commandes: Vec<(String, i64)> = sqlx::query_as(
        "SELECT substr(chemin, 1, instr(chemin, '/') - 1), id FROM ipx_point \
         WHERE hote='zigbee' AND pilotable=1 AND chemin_ecriture IS NOT NULL \
           AND chemin LIKE '%/state'",
    )
    .fetch_all(&state.pool)
    .await?;
    for (ieee, point_id) in commandes {
        if let Some(objet) = zigbee.get_mut(&ieee).and_then(Value::as_object_mut) {
            objet.insert("point_id".into(), json!(point_id));
        }
    }
    // Cases posées sur le plan : nombre de porcs (inventaire + mouvements),
    // truies présentes et, en maternité, porcelets de la portée en cours.
    let case_ids: Vec<(i64, String, Option<String>, i64)> = sqlx::query_as(
        "SELECT id, nom, num_vanne, salle_id FROM casesalle \
         WHERE id IN (SELECT ref_id FROM plan_repere WHERE type='case')",
    )
    .fetch_all(&state.pool)
    .await?;
    let mut cases = serde_json::Map::new();
    for (case_id, nom, vanne, salle_id) in case_ids {
        let truies: Vec<(String, Option<i64>)> = sqlx::query_as(
            "SELECT t.num_travail, \
                    (SELECT p.presents FROM portee_effectif p WHERE p.truie_id=t.id \
                       AND p.cloturee=0 AND p.date<=date('now','localtime') \
                     ORDER BY p.date DESC, p.id DESC LIMIT 1) \
             FROM truie t WHERE t.reformee=0 AND t.case_id=? ORDER BY t.num_travail",
        )
        .bind(case_id)
        .fetch_all(&state.pool)
        .await?;
        let verrats: Vec<(i64, String)> =
            sqlx::query_as("SELECT id, code FROM verrat WHERE actif=1 AND case_id=? ORDER BY code")
                .bind(case_id)
                .fetch_all(&state.pool)
                .await?;
        cases.insert(
            case_id.to_string(),
            json!({
                "nom": nom,
                "vanne": vanne,
                "salle_id": salle_id,
                "porcs": case_pig_count(&state.pool, case_id).await?.max(0),
                "verrats": verrats.into_iter().map(|(id, code)| json!({"id": id, "code": code})).collect::<Vec<_>>(),
                "truies": truies.into_iter().map(|(num, porcelets)| json!({
                    "num": num,
                    "porcelets": porcelets,
                })).collect::<Vec<_>>(),
            }),
        );
    }
    // Compteurs électriques Zigbee posés sur le plan (ieee dans `libelle`) :
    // puissance instantanée et kWh des 10 derniers jours (elec_jour).
    let compteurs_plan: Vec<(String, String, Option<f64>, Option<i64>)> = sqlx::query_as(
        "SELECT a.ieee, a.nom, v.valeur, v.ts FROM zigbee_appareil a \
         LEFT JOIN zigbee_valeur v ON v.ieee=a.ieee AND v.cle='power' \
         WHERE a.ieee IN (SELECT libelle FROM plan_repere WHERE type='compteur')",
    )
    .fetch_all(&state.pool)
    .await?;
    let mut compteurs = serde_json::Map::new();
    for (ieee, nom, puissance, ts) in compteurs_plan {
        let jours: Vec<(String, f64)> = sqlx::query_as(
            "SELECT jour, kwh FROM elec_jour WHERE ieee=? \
               AND jour >= date('now','localtime','-10 day') \
               AND jour < date('now','localtime') ORDER BY jour",
        )
        .bind(&ieee)
        .fetch_all(&state.pool)
        .await?;
        let total: f64 = jours.iter().map(|(_, k)| k).sum();
        compteurs.insert(
            ieee,
            json!({
                "nom": nom,
                "w": puissance,
                "age_s": ts.map(|ts| instant - ts),
                "total_10j": total,
                "jours": jours.into_iter().map(|(jour, kwh)| json!({"jour": jour, "kwh": kwh})).collect::<Vec<_>>(),
            }),
        );
    }
    let cameras: Vec<(i64, String)> =
        sqlx::query_as("SELECT id, nom FROM camera WHERE actif=1")
            .fetch_all(&state.pool)
            .await?;
    let cameras: serde_json::Map<String, Value> =
        cameras.into_iter().map(|(id, nom)| (id.to_string(), json!(nom))).collect();
    // Encarts « Dernières opérations » et « À venir » : calculés seulement
    // s'ils sont posés sur le plan (la page se relit toutes les 30 s).
    let encarts: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT type FROM plan_repere WHERE type IN ('operations','a_venir','tempo')",
    )
    .fetch_all(&state.pool)
    .await?;
    let operations = if encarts.iter().any(|t| t == "operations") { operations(&state.pool).await? } else { vec![] };
    let a_venir = if encarts.iter().any(|t| t == "a_venir") { super::conduite::a_venir(&state.pool, 14).await? } else { vec![] };
    let tempo = if encarts.iter().any(|t| t == "tempo") { crate::tempo::encart(&state.pool).await } else { Value::Null };
    Ok(axum::Json(json!({
        "operations": operations,
        "a_venir": a_venir,
        "tempo": tempo,
        "cameras": cameras,
        "compteurs": compteurs,
        "cases": cases,
        "zigbee": zigbee,
        "relais": relais,
        "demon": super::ambiance::etat_demon(&state.pool).await,
        "salles": salles,
        "programmes": programmes,
        "reperes": reperes(&state.pool).await?,
    }))
    .into_response())
}

/// Garde l'âge de la valeur la plus récente d'un appareil Zigbee.
fn cle_mesure_age(objet: &mut serde_json::Map<String, Value>, age: i64) -> bool {
    let plus_recent = objet
        .get("age_s")
        .and_then(Value::as_i64)
        .map_or(true, |actuel| age < actuel);
    if plus_recent {
        objet.insert("age_s".into(), json!(age));
    }
    plus_recent
}

/// Historique d'un repère pour le graphique de l'encart : séries
/// moyennées sur au plus ~300 points, `jours` = 1, 7 ou 30.
pub(super) async fn historique_json(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> AppResult<Response> {
    let jours: i64 = params
        .get("jours")
        .and_then(|j| j.parse().ok())
        .filter(|j| [1, 7, 30].contains(j))
        .unwrap_or(1);
    let depuis = chrono::Utc::now().timestamp() - jours * 86400;
    let pas = (jours * 86400 / 300).max(60);
    let type_repere = params.get("type").map(String::as_str).unwrap_or("");
    let id: Option<i64> = params.get("id").and_then(|v| v.parse().ok());
    let ieee = params.get("ieee").cloned().unwrap_or_default();

    let mut series: Vec<Value> = Vec::new();
    fn ajouter(series: &mut Vec<Value>, libelle: &str, unite: &str, points: Vec<(i64, f64)>) {
        if !points.is_empty() {
            series.push(json!({ "nom": libelle, "unite": unite, "points": points }));
        }
    }
    let zigbee = |ieee: String, cle: &'static str| {
        let pool = state.pool.clone();
        async move {
            sqlx::query_as::<_, (i64, f64)>(
                "SELECT (ts/?)*? AS t, AVG(valeur) FROM zigbee_mesure \
                 WHERE ieee=? AND cle=? AND ts>=? GROUP BY t ORDER BY t",
            )
            .bind(pas)
            .bind(pas)
            .bind(ieee)
            .bind(cle)
            .bind(depuis)
            .fetch_all(&pool)
            .await
            .unwrap_or_default()
        }
    };
    match type_repere {
        "zigbee" => {
            ajouter(&mut series, "Température", "°C", zigbee(ieee.clone(), "temperature").await);
            ajouter(&mut series, "Hygrométrie", "%", zigbee(ieee.clone(), "humidity").await);
            let vitesse = zigbee(ieee.clone(), "brightness").await;
            let vitesse = vitesse.into_iter().map(|(t, v)| (t, (v / 254.0 * 100.0).round())).collect();
            ajouter(&mut series, "Vitesse", "%", vitesse);
        }
        "compteur" => {
            ajouter(&mut series, "Puissance", "W", zigbee(ieee.clone(), "power").await);
        }
        _ => {
            let salle_id = id.ok_or(AppError::NotFound)?;
            for (grandeur, libelle, unite) in [
                ("t", "Température", "°C"),
                ("consigne", "Consigne", "°C"),
                ("h", "Hygrométrie", "%"),
                ("ventil", "Ventilation", "%"),
            ] {
                let points: Vec<(i64, f64)> = sqlx::query_as(
                    "SELECT (ts/?)*? AS t, AVG(valeur)/10.0 FROM ambiance_mesure \
                     WHERE salle_id=? AND grandeur=? AND ts>=? GROUP BY t ORDER BY t",
                )
                .bind(pas)
                .bind(pas)
                .bind(salle_id)
                .bind(grandeur)
                .bind(depuis)
                .fetch_all(&state.pool)
                .await?;
                ajouter(&mut series, libelle, unite, points);
            }
            // Salle hors régulation : sondes Zigbee rattachées à la salle.
            if series.is_empty() {
                let sondes: Vec<(String, String)> = sqlx::query_as(
                    "SELECT chemin, role FROM ipx_point WHERE hote='zigbee' AND salle_id=? \
                     AND role IN ('temperature','humidite','ventilation') \
                     ORDER BY CASE role WHEN 'temperature' THEN 0 WHEN 'humidite' THEN 1 ELSE 2 END",
                )
                .bind(salle_id)
                .fetch_all(&state.pool)
                .await?;
                for (chemin, role) in sondes {
                    let Some((ieee, _)) = chemin.split_once('/') else { continue };
                    match role.as_str() {
                        "temperature" => ajouter(&mut series, "Température", "°C", zigbee(ieee.to_string(), "temperature").await),
                        "humidite" => ajouter(&mut series, "Hygrométrie", "%", zigbee(ieee.to_string(), "humidity").await),
                        // Variateur : luminosité 0–254 → %.
                        _ => {
                            let points = zigbee(ieee.to_string(), "brightness").await;
                            let points = points.into_iter().map(|(t, v)| (t, (v / 254.0 * 100.0).round())).collect();
                            ajouter(&mut series, "Ventilation", "%", points);
                        }
                    }
                }
            }
        }
    }
    Ok(axum::Json(json!({ "jours": jours, "series": series })).into_response())
}

pub(super) async fn image(State(state): State<AppState>) -> AppResult<Response> {
    let image: Option<(Vec<u8>, String)> = sqlx::query_as(
        "SELECT image_data,image_mime FROM plan_reglage \
         WHERE id=1 AND image_data IS NOT NULL AND image_mime IS NOT NULL",
    )
    .fetch_optional(&state.pool)
    .await?;
    let Some((bytes, mime)) = image else {
        return Err(AppError::NotFound);
    };
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&mime).map_err(|_| AppError::Invalid("Image invalide".into()))?,
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    Ok((headers, bytes).into_response())
}

pub(super) async fn image_maj(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    multipart: Multipart,
) -> AppResult<Response> {
    require_writer(&session)?;
    let (form, file, _) = parity::multipart_fields(multipart, "image").await?;
    verify_csrf(&session, &form)?;
    sqlx::query("INSERT OR IGNORE INTO plan_reglage(id) VALUES(1)")
        .execute(&state.pool)
        .await?;
    if form.contains_key("supprimer") {
        sqlx::query("UPDATE plan_reglage SET image_data=NULL,image_mime=NULL WHERE id=1")
            .execute(&state.pool)
            .await?;
    } else {
        let bytes = file.ok_or_else(|| AppError::Invalid("Image du plan obligatoire".into()))?;
        let mime = detect_image_mime(&bytes)?;
        let mut tx = state.pool.begin().await?;
        sqlx::query("UPDATE plan_reglage SET image_data=?,image_mime=? WHERE id=1")
            .bind(bytes)
            .bind(mime)
            .execute(&mut *tx)
            .await?;
        // Image recadrée dans le navigateur : les repères gardent leur place
        // sur le dessin.
        let cadre = ["crop_x", "crop_y", "crop_w", "crop_h", "orig_w", "orig_h"]
            .map(|cle| form_f64(&form, cle));
        if let [Some(cx), Some(cy), Some(cw), Some(ch), Some(ow), Some(oh)] = cadre {
            if cw > 0.0 && ch > 0.0 && ow > 0.0 && oh > 0.0 && (cw < ow || ch < oh) {
                let rotation: i64 =
                    sqlx::query_scalar("SELECT rotation FROM plan_reglage WHERE id=1")
                        .fetch_one(&mut *tx)
                        .await?;
                let reperes: Vec<(i64, f64, f64)> =
                    sqlx::query_as("SELECT id,x,y FROM plan_repere")
                        .fetch_all(&mut *tx)
                        .await?;
                for (id, x, y) in reperes {
                    let (x, y) = recadrer(x, y, rotation, [cx, cy, cw, ch, ow, oh]);
                    sqlx::query("UPDATE plan_repere SET x=?,y=? WHERE id=?")
                        .bind(x)
                        .bind(y)
                        .bind(id)
                        .execute(&mut *tx)
                        .await?;
                }
            }
        }
        tx.commit().await?;
    }
    Ok(Redirect::to("/ambiance/plan?travaux=1").into_response())
}

/// Position d'un repère (en % du plan affiché, pivoté de `rotation`) après
/// recadrage de l'image d'origine sur [x, y, largeur, hauteur] en pixels.
fn recadrer(x: f64, y: f64, rotation: i64, [cx, cy, cw, ch, ow, oh]: [f64; 6]) -> (f64, f64) {
    let quarts = rotation.rem_euclid(360) / 90;
    // Retour dans le repère de l'image non pivotée : inverse de (x,y)→(100−y,x).
    let (mut u, mut v) = (x, y);
    for _ in 0..quarts {
        (u, v) = (v, 100.0 - u);
    }
    u = ((u / 100.0 * ow - cx) / cw * 100.0).clamp(0.0, 100.0);
    v = ((v / 100.0 * oh - cy) / ch * 100.0).clamp(0.0, 100.0);
    for _ in 0..quarts {
        (u, v) = (100.0 - v, u);
    }
    (u, v)
}

/// Fait pivoter le plan d'un quart de tour dans le sens des aiguilles d'une
/// montre. Les repères tournent avec : (x, y) devient (100 − y, x).
pub(super) async fn pivoter(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let mut tx = state.pool.begin().await?;
    sqlx::query("INSERT OR IGNORE INTO plan_reglage(id) VALUES(1)")
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE plan_reglage SET rotation=(rotation+90)%360 WHERE id=1")
        .execute(&mut *tx)
        .await?;
    // SQLite évalue les deux membres avec les anciennes valeurs de la ligne.
    sqlx::query("UPDATE plan_repere SET x=100-y, y=x")
        .execute(&mut *tx)
        .await?;
    let rotation: i64 = sqlx::query_scalar("SELECT rotation FROM plan_reglage WHERE id=1")
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(axum::Json(json!({ "rotation": rotation })).into_response())
}

/// Crée un repère (sans `id`) ou le déplace (avec `id`). Répond le repère.
pub(super) async fn repere(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let x = form_f64(&form, "x").unwrap_or(50.0).clamp(0.0, 100.0);
    let y = form_f64(&form, "y").unwrap_or(50.0).clamp(0.0, 100.0);
    let id = if let Some(id) = form_i64(&form, "id") {
        sqlx::query("UPDATE plan_repere SET x=?,y=? WHERE id=?")
            .bind(x)
            .bind(y)
            .bind(id)
            .execute(&state.pool)
            .await?;
        // Encart redimensionné (w et h vides = revenir à la taille du contenu).
        if form.contains_key("w") {
            let w = form_f64(&form, "w").map(|v| v.clamp(0.5, 100.0));
            let h = form_f64(&form, "h").map(|v| v.clamp(0.5, 100.0));
            sqlx::query("UPDATE plan_repere SET w=?,h=? WHERE id=?")
                .bind(w)
                .bind(h)
                .bind(id)
                .execute(&state.pool)
                .await?;
        }
        id
    } else {
        let type_repere = form_text(&form, "type")
            .filter(|t| TYPES.contains(&t.as_str()))
            .ok_or_else(|| AppError::Invalid("Type de repère inconnu".into()))?;
        let ref_id = form_i64(&form, "ref_id");
        let libelle = form_text(&form, "libelle");
        if type_repere == "compteur" && libelle.is_none() {
            return Err(AppError::Invalid("Choisissez le compteur".into()));
        }
        if type_repere == "zigbee" && libelle.is_none() {
            return Err(AppError::Invalid("Choisissez l'appareil Zigbee".into()));
        }
        if type_repere == "texte" && libelle.is_none() {
            return Err(AppError::Invalid("Écrivez le texte du repère".into()));
        }
        if !matches!(type_repere.as_str(), "texte" | "note" | "zigbee" | "compteur" | "operations" | "a_venir" | "tempo")
            && ref_id.is_none()
        {
            return Err(AppError::Invalid(
                if type_repere == "camera" {
                    "Choisissez la caméra"
                } else if type_repere == "case" {
                    "Choisissez la case"
                } else if type_repere == "eclairage" {
                    "Choisissez le programme d'éclairage"
                } else if type_repere == "relais" {
                    "Choisissez le relais"
                } else {
                    "Choisissez la salle"
                }
                .into(),
            ));
        }
        sqlx::query("INSERT INTO plan_repere(type,ref_id,libelle,x,y) VALUES(?,?,?,?,?)")
            .bind(&type_repere)
            .bind(ref_id)
            .bind(libelle)
            .bind(x)
            .bind(y)
            .execute(&state.pool)
            .await?
            .last_insert_rowid()
    };
    Ok(axum::Json(json!({ "id": id })).into_response())
}

/// Pose d'un coup toutes les cases d'une salle, en grille autour du point
/// donné ; les cases déjà sur le plan ne sont pas reposées.
pub(super) async fn cases_salle(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let salle_id = form_i64(&form, "salle_id")
        .ok_or_else(|| AppError::Invalid("Choisissez la salle".into()))?;
    let ids: Vec<i64> = sqlx::query_scalar(
        "SELECT id FROM casesalle WHERE salle_id=? \
           AND id NOT IN (SELECT ref_id FROM plan_repere WHERE type='case' AND ref_id IS NOT NULL) \
         ORDER BY CAST(num_vanne AS INTEGER), num_vanne, id",
    )
    .bind(salle_id)
    .fetch_all(&state.pool)
    .await?;
    if ids.is_empty() {
        return Err(AppError::Invalid(
            "Aucune case à ajouter : la salle n'en a pas, ou elles sont déjà sur le plan".into(),
        ));
    }
    let colonnes = (ids.len() as f64).sqrt().ceil().max(1.0) as usize;
    for (rang, id) in ids.iter().enumerate() {
        let x = 25.0 + (rang % colonnes) as f64 * 11.0;
        let y = 15.0 + (rang / colonnes) as f64 * 9.0;
        sqlx::query("INSERT INTO plan_repere(type,ref_id,x,y) VALUES('case',?,?,?)")
            .bind(id)
            .bind(x.min(98.0))
            .bind(y.min(98.0))
            .execute(&state.pool)
            .await?;
    }
    Ok(axum::Json(json!({ "ajoutees": ids.len() })).into_response())
}

/// Texte d'une note posée sur le plan, écrit ou dicté depuis le panneau.
pub(super) async fn repere_texte(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let texte = form_text(&form, "libelle");
    if texte.as_deref().is_some_and(|t| t.chars().count() > 4000) {
        return Err(AppError::Invalid("Note trop longue (4 000 caractères au plus)".into()));
    }
    let fait = sqlx::query("UPDATE plan_repere SET libelle=? WHERE id=? AND type='note'")
        .bind(texte)
        .bind(id)
        .execute(&state.pool)
        .await?;
    if fait.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(axum::Json(json!({ "ok": true })).into_response())
}

pub(super) async fn repere_supprimer(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    sqlx::query("DELETE FROM plan_repere WHERE id=?")
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(axum::Json(json!({ "ok": true })).into_response())
}

/// Réglages courants d'une salle depuis le plan : seulement les champs
/// envoyés sont modifiés, le reste de la configuration (/ambiance) est gardé.
pub(super) async fn salle_reglage(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(salle_id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    if let Some(pct) = form_f64(&form, "ventil_manuel") {
        commander_vitesse(&state.pool, salle_id, pct, &session.identifiant).await?;
        return Ok(axum::Json(json!({ "ok": true })).into_response());
    }
    if let Some(maxi) = form.get("maxi24") {
        ventilation_maxi(&state.pool, salle_id, maxi == "1", &session.identifiant).await?;
        return Ok(axum::Json(json!({ "ok": true })).into_response());
    }
    if ["pas_consigne", "pas_hygro", "mini", "maxi", "raz"].iter().any(|c| form.contains_key(*c)) {
        ajuster_salle(&state.pool, salle_id, &form).await?;
        return Ok(axum::Json(json!({ "ok": true })).into_response());
    }
    let actuel: Option<(f64, f64, f64, f64)> = sqlx::query_as(
        "SELECT t_cible_fixe,plage,ventil_min,ventil_max FROM ambiance_salle WHERE salle_id=?",
    )
    .bind(salle_id)
    .fetch_optional(&state.pool)
    .await?;
    let Some((cible, plage, vmin, vmax)) = actuel else {
        return Err(AppError::Invalid(
            "Cette salle n'est pas encore raccordée : réglez-la d'abord dans Températures et ventilation"
                .into(),
        ));
    };
    let cible = form_f64(&form, "t_cible_fixe").unwrap_or(cible);
    if !(0.0..=45.0).contains(&cible) {
        return Err(AppError::Invalid(
            "La température de consigne doit rester entre 0 et 45 °C".into(),
        ));
    }
    let plage = form_f64(&form, "plage").unwrap_or(plage);
    if plage <= 0.0 {
        return Err(AppError::Invalid(
            "La plage de régulation doit être supérieure à zéro".into(),
        ));
    }
    let vmin = form_f64(&form, "ventil_min").unwrap_or(vmin).clamp(0.0, 100.0);
    let vmax = form_f64(&form, "ventil_max").unwrap_or(vmax).clamp(vmin, 100.0);
    sqlx::query(
        "UPDATE ambiance_salle SET t_cible_fixe=?,plage=?,ventil_min=?,ventil_max=? WHERE salle_id=?",
    )
    .bind(cible)
    .bind(plage)
    .bind(vmin)
    .bind(vmax)
    .bind(salle_id)
    .execute(&state.pool)
    .await?;
    Ok(axum::Json(json!({ "ok": true })).into_response())
}

/// Seuils d'alerte d'une sonde hors salle (frigo…), réglés depuis le plan.
pub(super) async fn sonde_seuils(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(ieee): Path<String>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    regler_seuils(&state.pool, &ieee, form_f64(&form, "t_min"), form_f64(&form, "t_max"), &session.identifiant).await?;
    Ok(axum::Json(json!({ "ok": true })).into_response())
}

/// Seul le seuil envoyé change.
async fn regler_seuils(
    pool: &SqlitePool,
    ieee: &str,
    t_min: Option<f64>,
    t_max: Option<f64>,
    auteur: &str,
) -> AppResult<()> {
    let actuel: Option<(String, Option<f64>, Option<f64>)> = sqlx::query_as(
        "SELECT a.nom,a.t_min,a.t_max FROM zigbee_appareil a WHERE a.ieee=?1 AND a.categorie='sonde' \
         AND NOT EXISTS(SELECT 1 FROM ipx_point p WHERE p.hote='zigbee' \
                        AND p.chemin LIKE ?1||'/%' AND p.salle_id IS NOT NULL)",
    )
    .bind(ieee)
    .fetch_optional(pool)
    .await?;
    let Some((nom, bas, haut)) = actuel else {
        return Err(AppError::Invalid("Cette sonde se règle avec sa salle".into()));
    };
    let bas = t_min.or(bas);
    let haut = t_max.or(haut);
    if [bas, haut].iter().flatten().any(|v| !(-40.0..=60.0).contains(v)) {
        return Err(AppError::Invalid("Un seuil reste entre -40 et 60 °C".into()));
    }
    if matches!((bas, haut), (Some(b), Some(h)) if b >= h) {
        return Err(AppError::Invalid("Le seuil bas doit rester sous le seuil haut".into()));
    }
    sqlx::query("UPDATE zigbee_appareil SET t_min=?,t_max=? WHERE ieee=?")
        .bind(bas)
        .bind(haut)
        .bind(ieee)
        .execute(pool)
        .await?;
    let texte = |v: Option<f64>| v.map_or("—".to_string(), |v| format!("{v}"));
    sqlx::query(
        "INSERT INTO journal(horodatage,utilisateur,action,objet,detail,chemin) \
         VALUES(CURRENT_TIMESTAMP,?,'seuils_sonde',?,?,'/ambiance/plan')",
    )
    .bind(auteur)
    .bind(nom)
    .bind(format!("{} à {} °C", texte(bas), texte(haut)))
    .execute(pool)
    .await?;
    Ok(())
}

/// Variateur d'une salle sans régulation : sa vitesse se règle à la main.
/// Rend son chemin Zigbee, ou rien si la salle est régulée ou sans variateur.
async fn variateur_manuel(pool: &SqlitePool, salle_id: i64) -> Option<String> {
    let actif: Option<i64> = sqlx::query_scalar("SELECT actif FROM ambiance_salle WHERE salle_id=?")
        .bind(salle_id)
        .fetch_optional(pool)
        .await
        .ok()?;
    if actif.unwrap_or(0) != 0 {
        return None;
    }
    let chemin = super::mcp::variateur_zigbee(pool, salle_id).await.ok().flatten()?;
    chemin.trim().ends_with("/brightness").then_some(chemin)
}

/// Vitesse à afficher : la commande qui vient de partir tant que l'appareil
/// n'a pas répondu, sinon la dernière valeur reçue.
async fn vitesse_manuelle(pool: &SqlitePool, salle_id: i64) -> Option<f64> {
    let chemin = variateur_manuel(pool, salle_id).await?;
    let ieee = chemin.trim().strip_suffix("/brightness")?;
    let en_route: Option<String> = sqlx::query_scalar(
        "SELECT charge FROM zigbee_commande WHERE ieee=?1 AND demande>=?2 AND charge LIKE '%brightness%' \
         AND demande>=COALESCE((SELECT ts FROM zigbee_valeur WHERE ieee=?1 AND cle='brightness'),0) \
         ORDER BY id DESC LIMIT 1",
    )
    .bind(ieee)
    .bind(chrono::Utc::now().timestamp() - 30)
    .fetch_optional(pool)
    .await
    .ok()
    .flatten();
    let envoyee = en_route
        .and_then(|charge| serde_json::from_str::<Value>(&charge).ok())
        .and_then(|charge| charge["brightness"].as_f64());
    match envoyee {
        Some(valeur) => Some(crate::regul_core::variateur_vers_pourcent(valeur)),
        None => match super::mcp::pourcent_variateur(pool, &chemin).await {
            Some(valeur) => Some(valeur),
            // Certains variateurs n'annoncent jamais leur vitesse : on montre
            // alors la dernière demandée.
            None => super::mcp::derniere_demande(pool, &chemin).await,
        },
    }
}

async fn commander_vitesse(pool: &SqlitePool, salle_id: i64, pct: f64, auteur: &str) -> AppResult<()> {
    let Some(chemin) = variateur_manuel(pool, salle_id).await else {
        return Err(AppError::Invalid(
            "Cette salle n'a pas de ventilateur réglable à la main".into(),
        ));
    };
    if super::ambiance::etat_demon(pool).await["actif"].as_bool() != Some(true) {
        return Err(AppError::Invalid(
            "La régulation ne tourne pas : la commande ne partirait pas".into(),
        ));
    }
    let pct = if pct.is_finite() { pct.clamp(0.0, 100.0).round() } else { return Ok(()) };
    let eteint = super::mcp::pourcent_variateur(pool, &chemin).await == Some(0.0);
    // Un forçage en cours remettrait l'ancienne vitesse à son échéance.
    sqlx::query("UPDATE ambiance_salle SET forcage_pct=NULL,forcage_fin=NULL,forcage_retour=NULL WHERE salle_id=?")
        .bind(salle_id)
        .execute(pool)
        .await?;
    let envoi = |e: String| AppError::Invalid(format!("Commande impossible : {e}"));
    super::mcp::commander_variateur(pool, &chemin, pct).await.map_err(envoi)?;
    if eteint && pct > 0.0 {
        let marche = chemin.trim().replace("/brightness", "/state");
        super::mcp::commander_variateur(pool, &marche, 1.0).await.map_err(envoi)?;
    }
    sqlx::query(
        "INSERT INTO journal(horodatage,utilisateur,action,objet,detail,chemin) \
         VALUES(CURRENT_TIMESTAMP,?,'ventilation_manuelle',(SELECT nom FROM salle WHERE id=?),?,'/ambiance/plan')",
    )
    .bind(auteur)
    .bind(salle_id)
    .bind(format!("{pct:.0} %"))
    .execute(pool)
    .await?;
    Ok(())
}

/// Bouton « Maxi 24 h » : 100 % pendant une journée au plus, puis retour à la
/// régulation (ou à la vitesse d'avant).
async fn ventilation_maxi(pool: &SqlitePool, salle_id: i64, marche: bool, auteur: &str) -> AppResult<()> {
    let nom: String = sqlx::query_scalar("SELECT nom FROM salle WHERE id=?")
        .bind(salle_id)
        .fetch_one(pool)
        .await?;
    let (action, resume) = if marche {
        ("forcer_ventilation", super::mcp::poser_forcage(pool, salle_id, &nom, 100.0, crate::regul_core::FORCAGE_MAX_MIN, true).await)
    } else {
        ("arreter_forcage", super::mcp::lever_forcage(pool, salle_id, &nom, true).await)
    };
    let resume = resume.map_err(AppError::Invalid)?;
    sqlx::query(
        "INSERT INTO journal(horodatage,utilisateur,action,objet,detail,chemin) \
         VALUES(CURRENT_TIMESTAMP,?,?,?,?,'/ambiance/plan')",
    )
    .bind(auteur)
    .bind(action)
    .bind(nom)
    .bind(resume)
    .execute(pool)
    .await?;
    Ok(())
}

/// Vignettes d'une salle : la consigne et le seuil d'hygrométrie bougent d'un
/// pas, la ventilation mini et maxi reçoivent la valeur choisie. Une salle qui
/// suit une courbe la garde : seul l'écart à la courbe change.
async fn ajuster_salle(
    pool: &SqlitePool,
    salle_id: i64,
    form: &HashMap<String, String>,
) -> AppResult<()> {
    type Ligne = (Option<i64>, f64, f64, f64, Option<f64>, f64, f64, f64, f64);
    let ligne: Option<Ligne> = sqlx::query_as(
        "SELECT courbe_id,t_cible_fixe,ventil_min,ventil_max,hygro_cible,hygro_influence,\
         courbe_ecart,courbe_ecart_ventil,courbe_ecart_maxi FROM ambiance_salle WHERE salle_id=?",
    )
    .bind(salle_id)
    .fetch_optional(pool)
    .await?;
    let Some((courbe_id, mut fixe, mut mini, mut maxi, mut hygro, influence, mut ecart, mut ecart_ventil, mut ecart_maxi)) = ligne
    else {
        return Err(AppError::Invalid(
            "Cette salle n'est pas encore raccordée : réglez-la d'abord dans Températures et ventilation".into(),
        ));
    };
    let jour: Option<i64> = sqlx::query_scalar::<_, Option<i64>>("SELECT jour_bande FROM ambiance_etat WHERE salle_id=?")
        .bind(salle_id)
        .fetch_optional(pool)
        .await?
        .flatten();
    let courbe = super::ambiance::courbe_du_jour(pool, courbe_id, jour).await;
    let pas = |champ: &str, limite: f64| {
        form_f64(form, champ)
            .filter(|v| v.is_finite())
            .unwrap_or(0.0)
            .clamp(-limite, limite)
    };
    let dixieme = |v: f64| (v * 10.0).round() / 10.0;

    let d = pas("pas_consigne", 5.0);
    if d != 0.0 {
        if courbe.is_some() {
            ecart = dixieme((ecart + d).clamp(-5.0, 5.0));
        } else {
            fixe = dixieme((fixe + d).clamp(5.0, 40.0));
        }
    }
    // Mini et maxi au choix entre 0 et 100 ; s'ils se croisent, l'autre suit.
    let choisi = |champ: &str| form_f64(form, champ).filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 100.0));
    let (nouveau_mini, nouveau_maxi) = (choisi("mini"), choisi("maxi"));
    if nouveau_mini.is_some() || nouveau_maxi.is_some() {
        let base = courbe.as_ref().map(|c| (c.ventil_min.unwrap_or(mini), c.ventil_max.unwrap_or(maxi)));
        let (mut bas, mut haut) = match base {
            Some((b, h)) => {
                let bas = (b + ecart_ventil).clamp(0.0, 100.0);
                (bas, (h + ecart_maxi).clamp(0.0, 100.0).max(bas))
            }
            None => (mini, maxi),
        };
        if let Some(v) = nouveau_mini {
            bas = v;
            haut = haut.max(v);
        }
        if let Some(v) = nouveau_maxi {
            haut = v;
            bas = bas.min(v);
        }
        match base {
            Some((b, h)) => {
                ecart_ventil = dixieme(bas - b);
                ecart_maxi = dixieme(haut - h);
            }
            None => (mini, maxi) = (bas, haut),
        }
    }
    let d = pas("pas_hygro", 20.0);
    if d != 0.0 && influence > 0.0 {
        hygro = hygro.map(|cible| (cible + d).clamp(40.0, 90.0));
    }
    match form.get("raz").map(String::as_str) {
        Some("consigne") => ecart = 0.0,
        Some("ventil") => (ecart_ventil, ecart_maxi) = (0.0, 0.0),
        _ => {}
    }
    sqlx::query(
        "UPDATE ambiance_salle SET t_cible_fixe=?,ventil_min=?,ventil_max=?,hygro_cible=?,\
         courbe_ecart=?,courbe_ecart_ventil=?,courbe_ecart_maxi=? WHERE salle_id=?",
    )
    .bind(fixe)
    .bind(mini)
    .bind(maxi)
    .bind(hygro)
    .bind(ecart)
    .bind(ecart_ventil)
    .bind(ecart_maxi)
    .bind(salle_id)
    .execute(pool)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn le_recadrage_garde_les_reperes_sur_le_dessin() {
        // Image 1000×500, dessin de 250 à 750 en x et 100 à 400 en y.
        let cadre = [250.0, 100.0, 500.0, 300.0, 1000.0, 500.0];
        assert_eq!(super::recadrer(50.0, 50.0, 0, cadre), (50.0, 50.0));
        assert_eq!(super::recadrer(25.0, 20.0, 0, cadre), (0.0, 0.0));
        // Pivoté d'un quart de tour : le coin haut-gauche du dessin est en
        // haut à droite de l'affichage.
        assert_eq!(super::recadrer(80.0, 25.0, 90, cadre), (100.0, 0.0));
    }

    #[test]
    fn le_gabarit_se_compile() {
        let mut env = minijinja::Environment::new();
        env.add_template("base.html", "{% block content %}{% endblock %}").unwrap();
        env.add_template(
            "plan_elevage.html",
            include_str!("../../templates/plan_elevage.html"),
        )
        .unwrap();
        let rendu = env
            .get_template("plan_elevage.html")
            .unwrap()
            .render(minijinja::context! {
                session => minijinja::context! { peut_modifier => true, csrf => "x" },
                image => false,
                rotation => 90,
                salles => vec![minijinja::context! { id => 1, nom => "Mater 1" }],
                programmes => Vec::<i32>::new(),
                relais => Vec::<i32>::new(),
                zigbee => Vec::<i32>::new(),
                cases => Vec::<i32>::new(),
                compteurs => Vec::<i32>::new(),
                cameras => Vec::<i32>::new(),
            })
            .unwrap();
        assert!(rendu.contains("Mater 1"));
    }

    /// Encarts « Dernières opérations » et « À venir » sur une base neuve.
    #[tokio::test]
    async fn les_encarts_operations_et_a_venir() -> anyhow::Result<()> {
        // db::init exige le mode WAL : base dans un fichier temporaire.
        let chemin = std::env::temp_dir().join(format!("eo-plan-encarts-{}.db", std::process::id()));
        let options = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(&chemin)
            .create_if_missing(true)
            .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal);
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect_with(options).await?;
        crate::db::init(&pool).await?;
        let demain = (chrono::Local::now().date_naive() + chrono::Duration::days(1)).to_string();
        sqlx::raw_sql(&format!(
            "INSERT INTO site(id,code) VALUES(1,'S');\
             INSERT INTO salle(id,site_id,nom,type) VALUES(1,1,'Gestante','gestante'),(2,1,'PS1','ps'),(3,1,'Engraissement 1','engraissement');\
             INSERT INTO truie(id,num_travail,date_entree,statut,reformee,rang,mere_cochette) VALUES(1,'T1','2025-01-01','active',0,1,0),(2,'T2','2025-01-01','active',0,1,0);\
             INSERT INTO transfert(date,espece,salle_dest_id,nombre,truie_id) VALUES('2026-10-20','truie',1,1,1),('2026-10-20','truie',1,1,2);\
             INSERT INTO transfert(date,espece,salle_source_id,salle_dest_id,nombre) VALUES('2026-10-21','porc',2,3,40);\
             INSERT INTO transfert(date,espece,salle_source_id,nombre) VALUES('2026-10-22','porc',3,30);\
             INSERT INTO evenement(type,date,truie_id,nes_vifs,suivi_actif) VALUES('mise_bas','2026-10-23',1,14,0),('mise_bas','2026-10-23',2,12,0);\
             INSERT INTO tache(titre,type,echeance,fait) VALUES('Laver PS1','Rappel','{demain}',0);\
             INSERT INTO depart_prevu(date_heure,nombre,note,fait) VALUES('{demain}T02:00',66,'Cooperl',0);"
        ))
        .execute(&pool)
        .await?;
        let ops = super::operations(&pool).await?;
        let textes: Vec<&str> = ops.iter().filter_map(|o| o["texte"].as_str()).collect();
        assert_eq!(
            textes,
            [
                "🐣 2 mises-bas · 26 nés vifs",
                "🚚 Départ abattoir : 30 porcs",
                "🐷 40 porcs PS1 → Engraissement 1",
                "🐖 2 truies déplacées → Gestante",
            ]
        );
        assert_eq!(ops[0]["quand"], "23/10");
        let a_venir = super::super::conduite::a_venir(&pool, 14).await?;
        let textes: Vec<&str> = a_venir.iter().filter_map(|o| o["texte"].as_str()).collect();
        assert!(textes.contains(&"📌 Laver PS1"), "{textes:?}");
        assert!(textes.contains(&"🚚 Départ abattoir : 66 porcs (Cooperl)"), "{textes:?}");
        assert!(a_venir.iter().all(|o| o["quand"] == "demain"), "{a_venir:?}");
        pool.close().await;
        for suffixe in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffixe}", chemin.display()));
        }
        Ok(())
    }

    /// Les boutons − / + : une courbe garde la main (seul l'écart bouge), une
    /// salle sans courbe change sa valeur fixe, une ventilation fixe reste fixe.
    #[tokio::test]
    async fn les_vignettes_ajustent_la_salle() -> anyhow::Result<()> {
        let chemin = std::env::temp_dir().join(format!("eo-plan-vignettes-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&chemin);
        let options = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(&chemin)
            .create_if_missing(true)
            .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal);
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect_with(options).await?;
        crate::db::init(&pool).await?;
        sqlx::raw_sql(
            "INSERT INTO site(id,code) VALUES(1,'S');\
             INSERT INTO salle(id,site_id,nom,type) VALUES(1,1,'Mater','maternite'),(2,1,'Verraterie','verraterie');\
             INSERT INTO ambiance_courbe(id,nom) VALUES(90,'Essai');\
             INSERT INTO ambiance_courbe_point(courbe_id,jour,t_cible,ventil_min,ventil_max) VALUES(90,0,22,20,100);\
             INSERT INTO ambiance_salle(salle_id,courbe_id,t_cible_fixe,ventil_min,ventil_max,hygro_cible,hygro_influence) \
               VALUES(1,90,21,10,100,60,1),(2,NULL,21,35,35,NULL,0);\
             INSERT INTO ambiance_etat(salle_id,ts,jour_bande) VALUES(1,0,3);",
        )
        .execute(&pool)
        .await?;
        let form = |paires: &[(&str, &str)]| -> std::collections::HashMap<String, String> {
            paires.iter().map(|(c, v)| (c.to_string(), v.to_string())).collect()
        };
        super::ajuster_salle(&pool, 1, &form(&[("pas_consigne", "0.5"), ("mini", "25"), ("maxi", "80"), ("pas_hygro", "5")])).await?;
        let (fixe, ecart, ecart_ventil, hygro): (f64, f64, f64, f64) = sqlx::query_as(
            "SELECT t_cible_fixe,courbe_ecart,courbe_ecart_ventil,hygro_cible FROM ambiance_salle WHERE salle_id=1",
        )
        .fetch_one(&pool)
        .await?;
        assert_eq!((fixe, ecart, ecart_ventil, hygro), (21.0, 0.5, 5.0, 65.0));
        let maxi: f64 = sqlx::query_scalar("SELECT courbe_ecart_maxi FROM ambiance_salle WHERE salle_id=1").fetch_one(&pool).await?;
        assert_eq!(maxi, -20.0);
        super::ajuster_salle(&pool, 1, &form(&[("raz", "consigne")])).await?;
        let ecart: f64 = sqlx::query_scalar("SELECT courbe_ecart FROM ambiance_salle WHERE salle_id=1")
            .fetch_one(&pool)
            .await?;
        assert_eq!(ecart, 0.0);
        super::ajuster_salle(&pool, 2, &form(&[("pas_consigne", "-0.5"), ("mini", "40")])).await?;
        let fixe: (f64, f64, f64) = sqlx::query_as(
            "SELECT t_cible_fixe,ventil_min,ventil_max FROM ambiance_salle WHERE salle_id=2",
        )
        .fetch_one(&pool)
        .await?;
        assert_eq!(fixe, (20.5, 40.0, 40.0));
        // Chacun se règle à part, et l'autre suit quand ils se croisent.
        let ventil = "SELECT ventil_min,ventil_max FROM ambiance_salle WHERE salle_id=2";
        super::ajuster_salle(&pool, 2, &form(&[("maxi", "90")])).await?;
        assert_eq!(sqlx::query_as::<_, (f64, f64)>(ventil).fetch_one(&pool).await?, (40.0, 90.0));
        super::ajuster_salle(&pool, 2, &form(&[("maxi", "15")])).await?;
        assert_eq!(sqlx::query_as::<_, (f64, f64)>(ventil).fetch_one(&pool).await?, (15.0, 15.0));
        pool.close().await;
        let _ = std::fs::remove_file(&chemin);
        Ok(())
    }

    /// « Maxi 24 h » : 100 % avec une échéance, et la vitesse d'avant gardée
    /// pour une salle sans régulation.
    #[tokio::test]
    async fn la_ventilation_maxi_s_arrete_au_bout_de_24_h() -> anyhow::Result<()> {
        let chemin = std::env::temp_dir().join(format!("eo-plan-maxi-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&chemin);
        let options = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(&chemin)
            .create_if_missing(true)
            .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal);
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect_with(options).await?;
        crate::db::init(&pool).await?;
        sqlx::raw_sql(
            "INSERT INTO site(id,code) VALUES(1,'S');\
             INSERT INTO salle(id,site_id,nom,type) VALUES(1,1,'E1','engraissement'),(2,1,'G','gestante');\
             INSERT INTO ambiance_salle(salle_id,actif,pilote,ipx_hote,sortie_ventil,ventil_min) VALUES(1,0,0,'zigbee','0xaa/brightness',30),(2,1,1,'h','api/x',35);\
             INSERT INTO ipx_point(hote,chemin,nom,role,salle_id) VALUES('zigbee','0xaa/brightness','v1','ventilation',1);\
             INSERT OR REPLACE INTO ambiance_heartbeat(id,ts,cycles,erreurs) VALUES(1,strftime('%s','now'),1,0);",
        )
        .execute(&pool)
        .await?;
        let lire = |id: i64| {
            let pool = pool.clone();
            async move {
                sqlx::query_as::<_, (Option<f64>, Option<f64>, Option<f64>)>(
                    "SELECT forcage_pct,forcage_retour,(julianday(forcage_fin)-julianday('now'))*24 FROM ambiance_salle WHERE salle_id=?",
                )
                .bind(id)
                .fetch_one(&pool)
                .await
            }
        };
        for id in [1, 2] {
            super::ventilation_maxi(&pool, id, true, "essai").await?;
        }
        // Variateur qui n'annonce rien : le mini de la salle sera remis.
        let (pct, retour, heures) = lire(1).await?;
        assert_eq!((pct, retour), (Some(100.0), Some(30.0)));
        assert!(heures.is_some_and(|h| h > 23.9 && h <= 24.0));
        assert_eq!((lire(2).await?.0, lire(2).await?.1), (Some(100.0), None));
        for id in [1, 2] {
            super::ventilation_maxi(&pool, id, false, "essai").await?;
            assert_eq!(lire(id).await?.0, None);
        }
        pool.close().await;
        let _ = std::fs::remove_file(&chemin);
        Ok(())
    }

    /// Sans régulation, le variateur se commande à la main ; une salle régulée
    /// reste à la régulation.
    #[tokio::test]
    async fn le_ventilateur_se_regle_a_la_main_sans_regulation() -> anyhow::Result<()> {
        let chemin = std::env::temp_dir().join(format!("eo-plan-manuel-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&chemin);
        let options = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(&chemin)
            .create_if_missing(true)
            .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal);
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect_with(options).await?;
        crate::db::init(&pool).await?;
        sqlx::raw_sql(
            "INSERT INTO site(id,code) VALUES(1,'S');\
             INSERT INTO salle(id,site_id,nom,type) VALUES(1,1,'E1','engraissement'),(2,1,'E2','engraissement');\
             INSERT INTO ambiance_salle(salle_id,actif) VALUES(1,0),(2,1);\
             INSERT INTO ipx_point(hote,chemin,nom,role,salle_id) VALUES('zigbee','0xaa/brightness','v1','ventilation',1),('zigbee','0xbb/brightness','v2','ventilation',2);\
             INSERT INTO zigbee_valeur(ieee,cle,valeur,ts) VALUES('0xaa','brightness',51,1);\
             INSERT OR REPLACE INTO ambiance_heartbeat(id,ts,cycles,erreurs) VALUES(1,strftime('%s','now'),1,0);",
        )
        .execute(&pool)
        .await?;
        assert_eq!(super::vitesse_manuelle(&pool, 1).await, Some(20.0));
        super::commander_vitesse(&pool, 1, 40.0, "essai").await?;
        let charge: String = sqlx::query_scalar("SELECT charge FROM zigbee_commande ORDER BY id DESC LIMIT 1")
            .fetch_one(&pool)
            .await?;
        assert_eq!(charge, "{\"brightness\":102}");
        assert_eq!(super::vitesse_manuelle(&pool, 1).await, Some(40.0));
        assert_eq!(super::vitesse_manuelle(&pool, 2).await, None);
        assert!(super::commander_vitesse(&pool, 2, 40.0, "essai").await.is_err());
        // Un variateur muet sur sa vitesse reste réglable : on retient la
        // dernière demandée, même ancienne.
        sqlx::raw_sql(
            "INSERT INTO salle(id,site_id,nom,type) VALUES(3,1,'PS3','ps');\
             INSERT INTO ipx_point(hote,chemin,nom,role,salle_id) VALUES('zigbee','0xcc/brightness','v3','ventilation',3);",
        )
        .execute(&pool)
        .await?;
        assert!(super::variateur_manuel(&pool, 3).await.is_some());
        assert_eq!(super::vitesse_manuelle(&pool, 3).await, None);
        super::commander_vitesse(&pool, 3, 25.0, "essai").await?;
        sqlx::query("UPDATE zigbee_commande SET demande=1").execute(&pool).await?;
        assert_eq!(super::vitesse_manuelle(&pool, 3).await, Some(25.0));
        pool.close().await;
        let _ = std::fs::remove_file(&chemin);
        Ok(())
    }

    /// Seuils d'une sonde hors salle : un seul côté change, le bas reste sous
    /// le haut, une sonde de salle ne se règle pas ici.
    #[tokio::test]
    async fn les_seuils_dune_sonde_seule_se_reglent() -> anyhow::Result<()> {
        let chemin = std::env::temp_dir().join(format!("eo-plan-seuils-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&chemin);
        let options = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(&chemin)
            .create_if_missing(true)
            .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal);
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect_with(options).await?;
        crate::db::init(&pool).await?;
        sqlx::raw_sql(
            "INSERT INTO site(id,code) VALUES(1,'S');\
             INSERT INTO salle(id,site_id,nom,type) VALUES(1,1,'E1','engraissement');\
             INSERT INTO zigbee_appareil(ieee,nom,categorie,t_min,t_max) VALUES('0xf1','Frigo','sonde',2,8),('0xf2','S1','sonde',NULL,NULL);\
             INSERT INTO ipx_point(hote,chemin,nom,role,salle_id) VALUES('zigbee','0xf2/temperature','t','temperature',1);",
        )
        .execute(&pool)
        .await?;
        super::regler_seuils(&pool, "0xf1", Some(1.5), None, "essai").await?;
        let seuils: (f64, f64) = sqlx::query_as("SELECT t_min,t_max FROM zigbee_appareil WHERE ieee='0xf1'")
            .fetch_one(&pool)
            .await?;
        assert_eq!(seuils, (1.5, 8.0));
        assert!(super::regler_seuils(&pool, "0xf1", Some(9.0), None, "essai").await.is_err());
        assert!(super::regler_seuils(&pool, "0xf2", Some(10.0), None, "essai").await.is_err());
        pool.close().await;
        let _ = std::fs::remove_file(&chemin);
        Ok(())
    }
}
