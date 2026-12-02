//! Planning des départs (/departs/planning) : pour chaque bande en
//! engraissement, poids carcasse estimé semaine par semaine, porcs prêts,
//! porcs qui deviennent trop lourds, et la semaine où l'envoi rapporte le
//! plus (prix du porc et grille de poids, moins l'aliment d'une semaine de
//! plus). Aucun capteur : tout part des ventes déjà enregistrées.
//!
//! Croissance : les bandes terminées donnent le poids carcasse moyen à l'âge
//! moyen de départ (repère de l'élevage), puis + `gain` kg carcasse par jour.
//! Dans une bande, les poids suivent une loi normale d'écart-type `ecart`.
//! Après des départs, il ne reste que les retardataires : on repart du poids
//! moyen du dernier départ de la bande, moins un peu plus d'un demi-écart.

use super::*;

/// Écart au prix du cœur de gamme (€/kg carcasse) selon le poids chaud, relevé
/// sur un bon Cooperl (apport du 27/07/2026) : bornes hautes exclues.
const GRILLE: &[(f64, f64)] = &[
    (73.0, -0.33),
    (78.0, -0.18),
    (83.0, -0.06),
    (103.0, 0.0),
    (106.0, -0.07),
    (110.0, -0.12),
    (113.0, -0.20),
    (f64::INFINITY, -0.33),
];
/// Gamme de poids Cooperl (PBE) : 83 à 105 kg chaud.
const GAMME_MIN: f64 = 83.0;
const GAMME_MAX: f64 = 105.0;
/// Repères par défaut, modifiables sur la page.
const GAIN_DEFAUT: f64 = 0.62;
const ECART_DEFAUT: f64 = 9.0;
const CONSO_DEFAUT: f64 = 2.7;
/// Semaines simulées.
const SEMAINES: i64 = 8;

fn penalite(poids: f64) -> f64 {
    GRILLE.iter().find(|(borne, _)| poids < *borne).map_or(-0.33, |(_, p)| *p)
}

fn densite(x: f64) -> f64 {
    (-0.5 * x * x).exp() / (2.0 * std::f64::consts::PI).sqrt()
}

/// Fonction de répartition de la loi normale (Abramowitz et Stegun 7.1.26).
fn repartition(x: f64) -> f64 {
    let z = x.abs() / std::f64::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.327_591_1 * z);
    let erf = 1.0 - (((((1.061_405_429 * t - 1.453_152_027) * t) + 1.421_413_741) * t - 0.284_496_736) * t + 0.254_829_592) * t * (-z * z).exp();
    if x >= 0.0 { 0.5 * (1.0 + erf) } else { 0.5 * (1.0 - erf) }
}

#[cfg(test)]
fn quantile(p: f64) -> f64 {
    let (mut bas, mut haut) = (-8.0, 8.0);
    for _ in 0..80 {
        let milieu = (bas + haut) / 2.0;
        if repartition(milieu) < p { bas = milieu } else { haut = milieu }
    }
    (bas + haut) / 2.0
}

/// Après un départ, les porcs restants pèsent en moyenne un peu plus d'un
/// demi-écart de moins que ceux qui sont partis.
const RETARD_RESTANTS: f64 = 0.6;

/// Valeur moyenne d'un porc envoyé (€), parts légers / gamme / lourds.
fn valeur(moyenne: f64, ecart: f64, prix: f64) -> (f64, f64, f64) {
    let pas = 0.5;
    let mut v = 0.0;
    let mut x = moyenne - 4.0 * ecart;
    while x <= moyenne + 4.0 * ecart {
        let p = densite((x - moyenne) / ecart) / ecart * pas;
        v += p * x.max(0.0) * (prix + penalite(x));
        x += pas;
    }
    let legers = repartition((GAMME_MIN - moyenne) / ecart);
    let lourds = 1.0 - repartition((GAMME_MAX - moyenne) / ecart);
    (v, legers, lourds)
}

async fn reglage(pool: &SqlitePool, cle: &str, defaut: f64) -> f64 {
    sqlx::query_scalar::<_, Option<String>>("SELECT valeur FROM parametre WHERE cle=?")
        .bind(cle)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
        .flatten()
        .and_then(|v| v.replace(',', ".").trim().parse::<f64>().ok())
        .filter(|v| *v > 0.0)
        .unwrap_or(defaut)
}

/// Ventes de porcs charcutiers (hors réformes) d'une bande ou de toutes.
const VENTES: &str = "SELECT b.code, julianday(v.date)-julianday(b.date_mb) AS age, v.nb_porcs, v.poids_moyen, b.active \
    FROM venteapport v JOIN bande b ON b.id=v.bande_id \
    WHERE v.nb_porcs>=10 AND v.poids_moyen>0 AND b.date_mb IS NOT NULL AND COALESCE(v.lots_json,'') NOT LIKE '%\"reforme\":true%'";

pub(super) async fn calculer(pool: &SqlitePool, aujourdhui: chrono::NaiveDate) -> AppResult<Value> {
    let gain = reglage(pool, "planning_gain_kg_jour", GAIN_DEFAUT).await;
    let ecart = reglage(pool, "planning_ecart_kg", ECART_DEFAUT).await;
    let conso = reglage(pool, "planning_conso_kg_jour", CONSO_DEFAUT).await;
    // Repère de croissance : les 6 dernières bandes terminées, sinon toutes.
    let ventes: Vec<(String, f64, i64, f64, i64)> = sqlx::query_as(VENTES).fetch_all(pool).await?;
    let recentes: Vec<String> = sqlx::query_scalar(
        "SELECT b.code FROM venteapport v JOIN bande b ON b.id=v.bande_id WHERE b.active=0 AND v.nb_porcs>=10 \
         GROUP BY b.code ORDER BY MAX(v.date) DESC LIMIT 6",
    )
    .fetch_all(pool)
    .await?;
    let terminees: Vec<_> = ventes.iter().filter(|v| v.4 == 0 && recentes.contains(&v.0)).collect();
    let base: Vec<_> = if terminees.is_empty() { ventes.iter().collect() } else { terminees };
    let porcs_ref: i64 = base.iter().map(|v| v.2).sum();
    let (age_ref, poids_ref, bandes_ref) = if porcs_ref > 0 {
        let n = porcs_ref as f64;
        let mut codes: Vec<String> = base.iter().map(|v| v.0.clone()).collect();
        codes.sort();
        codes.dedup();
        (
            base.iter().map(|v| v.1 * v.2 as f64).sum::<f64>() / n,
            base.iter().map(|v| v.3 * v.2 as f64).sum::<f64>() / n,
            codes,
        )
    } else {
        (185.0, 90.0, vec![])
    };
    // Prix : cours de base Cooperl + plus-value moyenne des 5 derniers départs.
    let cours: Option<(f64, String)> = sqlx::query_as("SELECT prix, date FROM cours_releve WHERE produit='porc_cooperl' ORDER BY date DESC LIMIT 1")
        .fetch_optional(pool)
        .await
        .unwrap_or(None);
    let plus_value: Option<f64> = sqlx::query_scalar(
        "SELECT AVG(plus_value) FROM (SELECT plus_value FROM venteapport WHERE nb_porcs>=10 AND plus_value BETWEEN 0 AND 1 ORDER BY date DESC LIMIT 5)",
    )
    .fetch_one(pool)
    .await
    .unwrap_or(None);
    let prix = cours.as_ref().map_or(1.60, |c| c.0) + plus_value.unwrap_or(0.0);
    // Aliment de finition : prix moyen des livraisons des 90 derniers jours.
    let prix_aliment: f64 = sqlx::query_scalar::<_, Option<f64>>(
        "SELECT SUM(montant_ht)/SUM(tonnage)/1000 FROM livraisonaliment WHERE upper(produit) LIKE '%FINITION%' AND tonnage>0 AND montant_ht>0 AND date>=date(?,'-90 day')",
    )
    .bind(aujourdhui.to_string())
    .fetch_one(pool)
    .await
    .ok()
    .flatten()
    .filter(|p| *p > 0.05 && *p < 2.0)
    .unwrap_or(0.30);
    let cout_semaine = conso * 7.0 * prix_aliment;

    let lignes: Vec<(i64, String, String, Option<i64>)> = sqlx::query_as(
        "SELECT id, code, date_mb, engraisseur_id FROM bande WHERE active=1 AND date_mb IS NOT NULL \
         AND julianday(?)-julianday(date_mb) BETWEEN 110 AND 300 ORDER BY date_mb",
    )
    .bind(aujourdhui.to_string())
    .fetch_all(pool)
    .await?;
    let mut bandes = Vec::new();
    for (id, code, date_mb, engraisseur) in lignes {
        let Some(naissance) = parse_stored_date(&date_mb) else { continue };
        let presents = band_stock_balance(pool, id, &code).await?.map_or(0, |(_, n)| n);
        if presents <= 0 {
            continue;
        }
        let vendus: i64 = ventes.iter().filter(|v| v.0 == code).map(|v| v.2).sum();
        // Dernier départ de la bande : (âge, poids moyen).
        let dernier = ventes.iter().filter(|v| v.0 == code).max_by(|a, b| a.1.total_cmp(&b.1)).map(|v| (v.1, v.3));
        let mut semaines = Vec::new();
        let mut meilleure = (0_i64, f64::MIN);
        for k in 0..=SEMAINES {
            let jour = aujourdhui + chrono::Duration::days(7 * k);
            let age = (jour - naissance).num_days() as f64;
            let (moyenne, ec) = match dernier {
                Some((age_depart, poids_depart)) => (poids_depart - RETARD_RESTANTS * ecart + gain * (age - age_depart), ecart * 0.8),
                None => (poids_ref + gain * (age - age_ref), ecart),
            };
            let (v, legers, lourds) = valeur(moyenne, ec, prix);
            let net = v - cout_semaine * k as f64;
            if net > meilleure.1 + 0.005 {
                meilleure = (k, net);
            }
            semaines.push(json!({
                "date": jour.to_string(), "age": age as i64, "poids": (moyenne * 10.0).round() / 10.0,
                "prets": ((1.0 - legers) * presents as f64).round() as i64,
                "lourds": (lourds * presents as f64).round() as i64,
                "legers": (legers * presents as f64).round() as i64,
                "valeur": (v * 100.0).round() / 100.0, "net": (net * 100.0).round() / 100.0,
            }));
        }
        let gain_semaine = semaines[1]["net"].as_f64().unwrap_or(0.0) - semaines[0]["net"].as_f64().unwrap_or(0.0);
        let conseil = &semaines[meilleure.0 as usize];
        bandes.push(json!({
            "code": code, "id": id, "age": semaines[0]["age"], "presents": presents, "vendus": vendus,
            "dehors": engraisseur.is_some(), "depuis_depart": dernier.is_some(),
            "poids": semaines[0]["poids"], "prets": semaines[0]["prets"], "lourds_s1": semaines[1]["lourds"],
            "conseil_semaine": meilleure.0, "conseil_date": conseil["date"], "conseil_poids": conseil["poids"],
            "gain_semaine": (gain_semaine * 100.0).round() / 100.0,
            "gain_total": ((gain_semaine * presents as f64) / 10.0).round() * 10.0,
            "semaines": semaines,
        }));
    }
    Ok(json!({
        "bandes": bandes,
        "repere": {"age": age_ref.round() as i64, "poids": (poids_ref * 10.0).round() / 10.0, "bandes": bandes_ref, "porcs": porcs_ref},
        "gain": gain, "ecart": ecart, "conso": conso,
        "prix": (prix * 1000.0).round() / 1000.0, "cours": cours.as_ref().map(|c| c.0), "cours_date": cours.map(|c| c.1),
        "plus_value": plus_value.map(|p| (p * 1000.0).round() / 1000.0),
        "prix_aliment": (prix_aliment * 1000.0).round() / 1000.0, "cout_semaine": (cout_semaine * 100.0).round() / 100.0,
        "gamme_min": GAMME_MIN, "gamme_max": GAMME_MAX,
    }))
}

pub(super) async fn page(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Query(query): Query<HashMap<String, String>>,
) -> AppResult<Html<String>> {
    let mut ctx = context(&session);
    ctx.insert("planning".into(), calculer(&state.pool, Local::now().date_naive()).await?);
    ctx.insert("ok".into(), json!(query.get("ok")));
    render(&state, "planning_departs.html", Value::Object(ctx))
}

/// Repères de croissance et de consommation, réglables par l'éleveur.
pub(super) async fn reglages(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    for (cle, min, max) in [("planning_gain_kg_jour", 0.3, 1.2), ("planning_ecart_kg", 3.0, 20.0), ("planning_conso_kg_jour", 1.0, 5.0)] {
        let Some(texte) = form_text(&form, cle) else { continue };
        let v = texte
            .replace(',', ".")
            .parse::<f64>()
            .ok()
            .filter(|v| (min..=max).contains(v))
            .ok_or_else(|| AppError::Invalid(format!("Valeur hors limites ({min} à {max})")))?;
        sqlx::query("INSERT INTO parametre(cle,valeur) VALUES(?,?) ON CONFLICT(cle) DO UPDATE SET valeur=excluded.valeur")
            .bind(cle)
            .bind(v.to_string())
            .execute(&state.pool)
            .await?;
    }
    Ok(Redirect::to("/departs/planning?ok=1").into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Calcul sur une copie de la base de l'élevage (lecture seule) :
    /// EO_PLANNING_BASE=/chemin/copie.db cargo test planning_sur_une_copie -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn planning_sur_une_copie() {
        let chemin = std::env::var("EO_PLANNING_BASE").expect("EO_PLANNING_BASE");
        let options = sqlx::sqlite::SqliteConnectOptions::new().filename(chemin).read_only(true);
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect_with(options).await.unwrap();
        let p = calculer(&pool, chrono::Local::now().date_naive()).await.unwrap();
        println!("{}", serde_json::to_string_pretty(&p).unwrap());
    }

    #[test]
    fn loi_normale_et_grille() {
        assert!((repartition(0.0) - 0.5).abs() < 1e-6);
        assert!((repartition(1.96) - 0.975).abs() < 1e-3);
        assert!((quantile(0.975) - 1.96).abs() < 1e-2);
        assert_eq!(penalite(90.0), 0.0);
        assert_eq!(penalite(80.0), -0.06);
        assert_eq!(penalite(107.0), -0.12);
        // Une bande centrée à 94 kg vaut plus qu'une bande à 78 kg.
        assert!(valeur(94.0, 9.0, 1.6).0 > valeur(78.0, 9.0, 1.6).0 * 1.15);
    }

    #[tokio::test]
    async fn planning_d_une_bande_en_finition() {
        let state = crate::routes::documents::tests::state().await;
        let pool = &state.pool;
        sqlx::raw_sql(include_str!("../../migrations/0030_cours.sql")).execute(pool).await.unwrap();
        sqlx::raw_sql(
            "INSERT INTO bande(id,code,date_mb,active) VALUES(50,'B-OLD','2026-01-01',0),(51,'B-FIN','2026-05-20',1),(52,'B-JEUNE','2026-10-01',1); \
             INSERT INTO venteapport(id,date,bande_id,nb_porcs,poids_moyen,plus_value) VALUES(1,'2026-07-08',50,100,88.0,0.28),(2,'2026-07-22',50,100,90.0,0.30); \
             INSERT INTO mouvementstock(date,bande_code,nombre,est_stock,libelle) VALUES('2026-08-01','B-FIN',250,1,'Inventaire'); \
             INSERT INTO cours_releve(produit,date,prix,releve_le) VALUES('porc_cooperl','2026-11-30',1.32,'2026-11-30'); \
             INSERT INTO livraisonaliment(id,date,produit,tonnage,montant_ht) VALUES(1,'2026-11-25','MULTI BE FINITION C FE',4.0,1220.0);",
        )
        .execute(pool)
        .await
        .unwrap();
        let p = calculer(pool, chrono::NaiveDate::from_ymd_opt(2026, 12, 2).unwrap()).await.unwrap();
        // Repère : 89 kg à 195 jours (bande terminée B-OLD).
        assert_eq!(p["repere"]["poids"], 89.0);
        assert_eq!(p["repere"]["age"], 195);
        assert_eq!(p["prix"], 1.61, "cours 1,32 + plus-value 0,29");
        assert_eq!(p["prix_aliment"], 0.305);
        let bandes = p["bandes"].as_array().unwrap();
        assert_eq!(bandes.len(), 1, "la bande jeune n'est pas encore en finition : {bandes:?}");
        let b = &bandes[0];
        assert_eq!(b["code"], "B-FIN");
        assert_eq!(b["presents"], 250);
        // 196 jours : environ 89,6 kg, la plupart dans la gamme.
        assert!((b["poids"].as_f64().unwrap() - 89.6).abs() < 0.3, "{b}");
        assert!(b["prets"].as_i64().unwrap() > 180);
        assert_eq!(b["semaines"].as_array().unwrap().len(), 9);
        // Après un départ (90 kg le 25/11 à 189 jours), on repart de ce poids.
        sqlx::query("INSERT INTO venteapport(id,date,bande_id,nb_porcs,poids_moyen,plus_value) VALUES(3,'2026-11-25',51,60,90.0,0.29)").execute(pool).await.unwrap();
        let p = calculer(pool, chrono::NaiveDate::from_ymd_opt(2026, 12, 2).unwrap()).await.unwrap();
        let b = &p["bandes"][0];
        assert_eq!(b["vendus"], 60);
        assert!((b["poids"].as_f64().unwrap() - (90.0 - 5.4 + 0.62 * 7.0)).abs() < 0.2, "{b}");
    }
}
