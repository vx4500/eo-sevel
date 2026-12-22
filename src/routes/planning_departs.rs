//! Planning des départs (/departs/planning) : le poids carcasse à viser au
//! tri, puis pour chaque bande en engraissement combien de porcs charger
//! chaque semaine. Aucun capteur : tout part des ventes déjà enregistrées.
//!
//! Poids à viser : un jour de plus rapporte `gain` kg carcasse payés au prix
//! de la grille, et coûte l'aliment de ce jour (indice de consommation qui
//! monte avec le poids). L'optimum est le poids où la marge est la plus haute,
//! la plage à viser couvre les poids à moins de 2 € de cet optimum.
//!
//! Départs : chaque porc de la bande est simulé (poids répartis en loi normale
//! d'écart-type `ecart` autour du poids moyen estimé). Chaque semaine, les
//! porcs qui paraissent au-dessus du bas de la plage partent, avec une erreur
//! de tri de ± `tri` kg ; les autres grossissent d'une semaine.
//! Poids moyen : repère des dernières bandes terminées (poids moyen à l'âge
//! moyen de départ), ou dernier départ de la bande moins un peu plus d'un
//! demi-écart (il ne reste que les retardataires).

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
/// Rendement carcasse (poids chaud / poids vif).
const RENDEMENT: f64 = 0.765;
/// Repères par défaut, modifiables sur la page.
const GAIN_DEFAUT: f64 = 0.62;
const ECART_DEFAUT: f64 = 9.0;
const TRI_DEFAUT: f64 = 6.5;
const IC_DEFAUT: f64 = 2.9;
/// Semaines simulées.
const SEMAINES: i64 = 8;
/// Après un départ, les porcs restants pèsent en moyenne un peu plus d'un
/// demi-écart de moins que ceux qui sont partis.
const RETARD_RESTANTS: f64 = 0.6;

fn penalite(poids: f64) -> f64 {
    GRILLE.iter().find(|(borne, _)| poids < *borne).map_or(-0.33, |(_, p)| *p)
}

/// Fonction de répartition de la loi normale (Abramowitz et Stegun 7.1.26).
fn repartition(x: f64) -> f64 {
    let z = x.abs() / std::f64::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.327_591_1 * z);
    let erf = 1.0 - (((((1.061_405_429 * t - 1.453_152_027) * t) + 1.421_413_741) * t - 0.284_496_736) * t + 0.254_829_592) * t * (-z * z).exp();
    if x >= 0.0 { 0.5 * (1.0 + erf) } else { 0.5 * (1.0 - erf) }
}

fn quantile(p: f64) -> f64 {
    let (mut bas, mut haut) = (-8.0, 8.0);
    for _ in 0..60 {
        let milieu = (bas + haut) / 2.0;
        if repartition(milieu) < p { bas = milieu } else { haut = milieu }
    }
    (bas + haut) / 2.0
}

/// Indice de consommation au poids carcasse `poids` : il monte avec le poids
/// (+1 % par kg au-dessus de 90 kg).
fn ic(base: f64, poids: f64) -> f64 {
    base * (1.0 + 0.01 * (poids - 90.0)).max(0.8)
}

/// Aliment (€) pour faire prendre 1 kg carcasse à un porc de `poids` kg.
fn aliment_par_kg(base_ic: f64, poids: f64, prix_aliment: f64) -> f64 {
    ic(base_ic, poids) / RENDEMENT * prix_aliment
}

/// Écart de marge toléré autour de l'optimum pour la plage à viser (€/porc).
const TOLERANCE_PLAGE: f64 = 2.0;

/// Poids à viser : (optimum, bas de plage, haut de plage).
fn poids_a_viser(prix: f64, prix_aliment: f64, base_ic: f64) -> (f64, f64, f64) {
    let mut marges = Vec::new();
    let mut aliment = 0.0;
    for dixieme in 750..=1200 {
        let w = f64::from(dixieme) / 10.0;
        marges.push((w, w * (prix + penalite(w)) - aliment));
        aliment += aliment_par_kg(base_ic, w, prix_aliment) * 0.1;
    }
    let meilleur = marges.iter().copied().fold((75.0, f64::MIN), |m, x| if x.1 > m.1 { x } else { m });
    let proches: Vec<f64> = marges.iter().filter(|x| x.1 >= meilleur.1 - TOLERANCE_PLAGE).map(|x| x.0).collect();
    let bas = proches.iter().copied().fold(f64::MAX, f64::min);
    let haut = proches.iter().copied().fold(f64::MIN, f64::max);
    ((meilleur.0 * 10.0).round() / 10.0, (bas * 2.0).round() / 2.0, (haut * 2.0).round() / 2.0)
}

/// Erreur de tri du porc n° `i` : suite régulière de la loi normale, mélangée.
fn erreur_tri(i: usize, n: usize, tri: f64) -> f64 {
    let u = ((i as f64 * 0.618_033_988_75 + 0.5 / n as f64) % 1.0).clamp(0.001, 0.999);
    tri / 2.0 * quantile(u)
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

/// Ventes de porcs charcutiers (hors réformes).
const VENTES: &str = "SELECT b.code, julianday(v.date)-julianday(b.date_mb) AS age, v.nb_porcs, v.poids_moyen, b.active \
    FROM venteapport v JOIN bande b ON b.id=v.bande_id \
    WHERE v.nb_porcs>=10 AND v.poids_moyen>0 AND b.date_mb IS NOT NULL AND COALESCE(v.lots_json,'') NOT LIKE '%\"reforme\":true%'";

fn arrondi(x: f64, n: i32) -> f64 {
    let f = 10_f64.powi(n);
    (x * f).round() / f
}

pub(super) async fn calculer(pool: &SqlitePool, aujourdhui: chrono::NaiveDate) -> AppResult<Value> {
    let gain = reglage(pool, "planning_gain_kg_jour", GAIN_DEFAUT).await;
    let ecart = reglage(pool, "planning_ecart_kg", ECART_DEFAUT).await;
    let tri = reglage(pool, "planning_tri_kg", TRI_DEFAUT).await;
    let base_ic = reglage(pool, "planning_ic", IC_DEFAUT).await;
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
    let (optimum, bas, haut) = poids_a_viser(prix, prix_aliment, base_ic);
    let cout_semaine = gain * 7.0 * aliment_par_kg(base_ic, optimum, prix_aliment);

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
        let bilan = band_stock_balance(pool, id, &code).await?.map_or(0, |(_, n)| n);
        let vendus: i64 = ventes.iter().filter(|v| v.0 == code).map(|v| v.2).sum();
        // Départs confirmés (« Départ du … ») depuis le stock : ils ont quitté la salle
        // mais leur bon d'apport n'est pas encore là. Un bon déjà saisi les couvre :
        // on ne retire que ce qui dépasse les ventes, pour ne pas compter deux fois.
        let partis: i64 = sqlx::query_scalar(
            "SELECT CAST(COALESCE(SUM(t.nombre),0) AS INTEGER) FROM transfert t WHERE t.bande_id=? AND t.espece='porc' \
             AND t.case_source_id IS NOT NULL AND t.case_dest_id IS NULL AND t.note LIKE 'Départ du%' \
             AND t.date > COALESCE((SELECT MAX(date) FROM mouvementstock WHERE est_stock=1 AND bande_code=?),'0000-00-00')",
        )
        .bind(id)
        .bind(&code)
        .fetch_one(pool)
        .await?;
        let presents = (bilan - (partis - vendus).max(0)).max(0);
        if presents <= 0 {
            continue;
        }
        let dernier = ventes.iter().filter(|v| v.0 == code).max_by(|a, b| a.1.total_cmp(&b.1)).map(|v| (v.1, v.3));
        let age0 = (aujourdhui - naissance).num_days() as f64;
        let (moyenne, ec) = match dernier {
            Some((age_depart, poids_depart)) => (poids_depart - RETARD_RESTANTS * ecart + gain * (age0 - age_depart), ecart * 0.8),
            None => (poids_ref + gain * (age0 - age_ref), ecart),
        };
        // Un porc simulé par porc présent, poids répartis sur la loi normale.
        let n = presents as usize;
        let mut porcs: Vec<(f64, f64)> = (0..n)
            .map(|i| (moyenne + ec * quantile((i as f64 + 0.5) / n as f64), erreur_tri(i, n, tri)))
            .collect();
        let mut semaines = Vec::new();
        let mut premiere: Option<usize> = None;
        for k in 0..=SEMAINES {
            let jour = aujourdhui + chrono::Duration::days(7 * k);
            let moyenne_avant = if porcs.is_empty() { 0.0 } else { porcs.iter().map(|p| p.0).sum::<f64>() / porcs.len() as f64 };
            let (partent, restent): (Vec<(f64, f64)>, Vec<(f64, f64)>) = porcs.iter().partition(|p| p.0 + p.1 >= bas);
            let nb = partent.len();
            let poids_envoyes = if nb > 0 { partent.iter().map(|p| p.0).sum::<f64>() / nb as f64 } else { 0.0 };
            let legers = partent.iter().filter(|p| p.0 < GAMME_MIN).count();
            let lourds = partent.iter().filter(|p| p.0 >= GAMME_MAX).count();
            let dans_plage = partent.iter().filter(|p| p.0 >= bas && p.0 <= haut).count();
            let penalites: f64 = partent.iter().map(|p| p.0 * penalite(p.0)).sum();
            if nb > 0 && premiere.is_none() {
                premiere = Some(k as usize);
            }
            semaines.push(json!({
                "date": jour.to_string(), "age": (age0 as i64) + 7 * k, "poids_moyen": arrondi(moyenne_avant, 1),
                "envoyer": nb, "poids_envoyes": arrondi(poids_envoyes, 1), "dans_plage": dans_plage,
                "legers": legers, "lourds": lourds, "penalites": arrondi(penalites, 0), "restent": restent.len(),
            }));
            porcs = restent.into_iter().map(|(w, e)| (w + 7.0 * gain, e)).collect();
            if porcs.is_empty() {
                break;
            }
        }
        bandes.push(json!({
            "code": code, "id": id, "age": age0 as i64, "presents": presents, "vendus": vendus,
            "dehors": engraisseur.is_some(), "depuis_depart": dernier.is_some(),
            "poids": arrondi(moyenne, 1),
            "premiere": premiere, "premiere_date": premiere.map(|k| semaines[k]["date"].clone()),
            "premiere_nb": premiere.map(|k| semaines[k]["envoyer"].clone()),
            "semaines": semaines, "restent_fin": porcs.len(),
        }));
    }
    Ok(json!({
        "bandes": bandes,
        "repere": {"age": age_ref.round() as i64, "poids": arrondi(poids_ref, 1), "bandes": bandes_ref, "porcs": porcs_ref},
        "gain": gain, "ecart": ecart, "tri": tri, "ic": base_ic,
        "optimum": optimum, "bas": bas, "haut": haut,
        "prix": arrondi(prix, 3), "cours": cours.as_ref().map(|c| c.0), "cours_date": cours.map(|c| c.1),
        "plus_value": plus_value.map(|p| arrondi(p, 3)),
        "prix_aliment": arrondi(prix_aliment, 3), "cout_semaine": arrondi(cout_semaine, 2),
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

/// Repères de croissance, de tri et de consommation, réglables par l'éleveur.
pub(super) async fn reglages(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    for (cle, min, max) in [("planning_gain_kg_jour", 0.3, 1.2), ("planning_ecart_kg", 3.0, 20.0), ("planning_tri_kg", 1.0, 20.0), ("planning_ic", 2.0, 4.5)] {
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
    fn loi_normale_grille_et_poids_a_viser() {
        assert!((repartition(0.0) - 0.5).abs() < 1e-6);
        assert!((repartition(1.96) - 0.975).abs() < 1e-3);
        assert!((quantile(0.975) - 1.96).abs() < 1e-2);
        assert_eq!(penalite(90.0), 0.0);
        assert_eq!(penalite(80.0), -0.06);
        assert_eq!(penalite(107.0), -0.12);
        // Porc à 1,61 €, aliment à 0,30 € : l'optimum est juste sous 103 kg,
        // où la grille commence à pénaliser.
        let (optimum, bas, haut) = poids_a_viser(1.61, 0.30, 2.9);
        assert!((99.0..103.0).contains(&optimum), "{optimum}");
        assert!(bas < optimum && haut >= optimum && haut <= 103.0, "{bas} {haut}");
        // Aliment très cher : on vise plus léger.
        let (cher, _, _) = poids_a_viser(1.61, 0.60, 2.9);
        assert!(cher < optimum, "{cher} < {optimum}");
        // L'erreur de tri est centrée.
        let moyenne: f64 = (0..200).map(|i| erreur_tri(i, 200, 6.5)).sum::<f64>() / 200.0;
        assert!(moyenne.abs() < 0.3);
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
        assert_eq!(p["repere"]["poids"], 89.0);
        assert_eq!(p["repere"]["age"], 195);
        assert_eq!(p["prix"], 1.61, "cours 1,32 + plus-value 0,29");
        assert_eq!(p["prix_aliment"], 0.305);
        let bandes = p["bandes"].as_array().unwrap();
        assert_eq!(bandes.len(), 1, "la bande jeune n'est pas encore en finition : {bandes:?}");
        let b = &bandes[0];
        assert_eq!(b["code"], "B-FIN");
        assert!((b["poids"].as_f64().unwrap() - 89.6).abs() < 0.3, "{b}");
        // Tous les porcs partent une fois et une seule sur les semaines simulées.
        let semaines = b["semaines"].as_array().unwrap();
        let envoyes: i64 = semaines.iter().map(|s| s["envoyer"].as_i64().unwrap()).sum();
        assert_eq!(envoyes + b["restent_fin"].as_i64().unwrap(), 250);
        // Les porcs envoyés pèsent autour de la plage à viser.
        let bas = p["bas"].as_f64().unwrap();
        for s in semaines.iter().filter(|s| s["envoyer"].as_i64().unwrap() > 20) {
            let w = s["poids_envoyes"].as_f64().unwrap();
            assert!(w > bas - 2.0 && w < 110.0, "{s}");
        }
        // Après un départ (90 kg le 25/11 à 189 jours), on repart de ce poids.
        sqlx::query("INSERT INTO venteapport(id,date,bande_id,nb_porcs,poids_moyen,plus_value) VALUES(3,'2026-11-25',51,60,90.0,0.29)").execute(pool).await.unwrap();
        let p = calculer(pool, chrono::NaiveDate::from_ymd_opt(2026, 12, 2).unwrap()).await.unwrap();
        let b = &p["bandes"][0];
        assert_eq!(b["vendus"], 60);
        assert!((b["poids"].as_f64().unwrap() - (90.0 - 5.4 + 0.62 * 7.0)).abs() < 0.2, "{b}");
    }
}
