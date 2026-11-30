//! Diagramme résultat élevage (/diagramme-resultat) : l'arbre de marge sur
//! coût alimentaire et renouvellement, case par case (produits, aliment,
//! renouvellement et les chiffres techniques qui les expliquent), avec pour
//! chaque case la valeur de l'élevage, une valeur de comparaison et l'écart.
//!
//! La comparaison se choisit : la période précédente de même longueur,
//! les références nationales IFIP de la GTE, ou des chiffres de référence
//! (groupement, centre de gestion…) saisis à la main ou importés d'un
//! tableur (enregistrés dans `arbre_reference`).
//!
//! Les chiffres viennent des mêmes calculs que la GTE (`gte_periode`) :
//! le diagramme et la GTE donnent la même réponse sur la même période.

use super::*;
use std::collections::BTreeMap;

/// Une case du diagramme : clé, libellé, unité, décimales, sens (1 : plus
/// c'est haut mieux c'est, -1 : l'inverse, 0 : ni l'un ni l'autre),
/// famille (couleur) et clé de la référence IFIP s'il y en a une.
struct Case {
    cle: &'static str,
    libelle: &'static str,
    unite: &'static str,
    decimales: usize,
    sens: i8,
    famille: &'static str,
    ifip: Option<&'static str>,
    aide: &'static str,
}

const CASES: &[Case] = &[
    Case { cle: "marge", libelle: "Marge sur coût alimentaire et renouvellement", unite: "€", decimales: 0, sens: 1, famille: "marge", ifip: None, aide: "Produits animaux − aliment − renouvellement, par truie présente et par an." },
    Case { cle: "produit", libelle: "Produits animaux", unite: "€", decimales: 0, sens: 1, famille: "produit", ifip: None, aide: "Ventes + variation des porcs en bâtiment, par truie présente et par an." },
    Case { cle: "kg_vif", libelle: "Kg vif / truie", unite: "kg", decimales: 0, sens: 1, famille: "produit", ifip: Some("kg_vifs_truie_an"), aide: "Kilos vifs produits par truie présente et par an." },
    Case { cle: "porcs", libelle: "Porcs produits / truie", unite: "", decimales: 1, sens: 1, famille: "produit2", ifip: Some("porcs_truie_an"), aide: "Porcs produits par truie présente et par an." },
    Case { cle: "sevres_portee", libelle: "Sevrés / portée", unite: "", decimales: 1, sens: 1, famille: "produit2", ifip: None, aide: "Moyenne des porcelets sevrés par portée sevrée sur la période." },
    Case { cle: "pertes_sv", libelle: "% pertes sevrage-vente", unite: "%", decimales: 1, sens: -1, famille: "produit2", ifip: Some("sv_taux_pertes"), aide: "Morts et saisies du sevrage à la vente, sur les porcelets sevrés." },
    Case { cle: "poids_vente", libelle: "Poids de vente", unite: "kg", decimales: 1, sens: 1, famille: "produit2", ifip: Some("engr_poids_sortie"), aide: "Poids vif moyen des porcs vendus." },
    Case { cle: "gmq_sv", libelle: "GMQ sevrage-vente", unite: "g/j", decimales: 0, sens: 1, famille: "produit2", ifip: Some("sv_gmq_8_115"), aide: "Croissance du sevrage à la vente (durée selon les réglages de conduite)." },
    Case { cle: "prix_vente", libelle: "Prix de vente", unite: "€/kg", decimales: 3, sens: 1, famille: "produit", ifip: None, aide: "Montant HT des apports divisé par le poids carcasse (truies de réforme à part)." },
    Case { cle: "gamme", libelle: "% gamme", unite: "%", decimales: 1, sens: 1, famille: "produit2", ifip: Some("sv_pct_gamme"), aide: "Porcs dans la gamme de poids, d'après les bons d'apport." },
    Case { cle: "tmp", libelle: "TMP", unite: "", decimales: 1, sens: 1, famille: "produit2", ifip: Some("sv_tmp"), aide: "Taux de muscle des pièces moyen, d'après les bons d'apport." },
    Case { cle: "plus_value", libelle: "Plus-value", unite: "€/kg", decimales: 3, sens: 1, famille: "produit2", ifip: None, aide: "Plus-value moyenne des bons d'apport, pondérée par le poids." },
    Case { cle: "aliment", libelle: "Aliment", unite: "€", decimales: 0, sens: -1, famille: "aliment", ifip: None, aide: "Factures d'aliment par truie présente et par an." },
    Case { cle: "ic_global", libelle: "Indice global", unite: "", decimales: 2, sens: -1, famille: "aliment", ifip: Some("ic_global"), aide: "Tout l'aliment de l'élevage divisé par les kilos produits." },
    Case { cle: "aliment_total_truie", libelle: "Aliment / truie + porcs", unite: "kg", decimales: 0, sens: 0, famille: "aliment2", ifip: None, aide: "Tout l'aliment livré, par truie présente et par an." },
    Case { cle: "conso_truie", libelle: "Aliment truies / truie", unite: "kg", decimales: 0, sens: -1, famille: "aliment2", ifip: Some("aliment_truie_an"), aide: "Aliment gestante et allaitante par truie présente et par an." },
    Case { cle: "ic_sv", libelle: "IC sevrage-vente", unite: "", decimales: 2, sens: -1, famille: "aliment2", ifip: Some("sv_ic_8_115"), aide: "Aliment post-sevrage et engraissement divisé par les kilos produits." },
    Case { cle: "prix_aliment", libelle: "Prix aliment", unite: "€/t", decimales: 0, sens: -1, famille: "aliment", ifip: None, aide: "Prix moyen payé par tonne d'aliment livrée." },
    Case { cle: "cout_tonne_croit", libelle: "Coût aliment / tonne produite", unite: "€", decimales: 0, sens: -1, famille: "aliment2", ifip: None, aide: "Coût de l'aliment pour produire une tonne de porc vif." },
    Case { cle: "renouvellement", libelle: "Renouvellement", unite: "€", decimales: 0, sens: -1, famille: "renouv", ifip: None, aide: "Cochettes et semence par truie présente et par an." },
    Case { cle: "cout_ia", libelle: "Coût IA / truie", unite: "€", decimales: 0, sens: -1, famille: "renouv2", ifip: None, aide: "Factures de semence par truie présente et par an." },
    Case { cle: "pertes_truies", libelle: "% pertes truies / an", unite: "%", decimales: 1, sens: -1, famille: "renouv2", ifip: None, aide: "Truies mortes, euthanasiées ou accidentées, ramenées à l'année." },
    Case { cle: "cochette", libelle: "Cochettes (€/U)", unite: "€", decimales: 0, sens: -1, famille: "renouv2", ifip: None, aide: "Prix moyen d'une cochette achetée." },
    Case { cle: "reforme", libelle: "Réforme (€/U)", unite: "€", decimales: 0, sens: 1, famille: "renouv2", ifip: None, aide: "Prix moyen d'une truie de réforme vendue." },
];

/// Forme de l'arbre : chaque case et ses cases filles, de gauche à droite.
const ENFANTS: &[(&str, &[&str])] = &[
    ("marge", &["produit", "aliment", "renouvellement"]),
    ("produit", &["kg_vif", "prix_vente"]),
    ("kg_vif", &["porcs", "poids_vente"]),
    ("porcs", &["sevres_portee", "pertes_sv"]),
    ("poids_vente", &["gmq_sv"]),
    ("prix_vente", &["gamme", "tmp", "plus_value"]),
    ("aliment", &["ic_global", "prix_aliment"]),
    ("ic_global", &["aliment_total_truie", "conso_truie", "ic_sv"]),
    ("prix_aliment", &["cout_tonne_croit"]),
    ("renouvellement", &["cout_ia", "pertes_truies", "cochette", "reforme"]),
];

const COMPARAISONS: [(&str, &str); 3] = [
    ("precedente", "Période précédente"),
    ("ifip", "Références IFIP (moyenne nationale)"),
    ("reference", "Chiffres de référence (saisis ou importés)"),
];

type Valeurs = BTreeMap<&'static str, Option<f64>>;

/// Nombre écrit à la française : espace pour les milliers, virgule.
pub(super) fn nombre_fr(v: f64, decimales: usize) -> String {
    let brut = format!("{:.*}", decimales, v.abs());
    let (entier, decimal) = match brut.split_once('.') {
        Some((e, d)) => (e.to_string(), Some(d.to_string())),
        None => (brut.clone(), None),
    };
    let mut groupes = String::new();
    for (i, c) in entier.chars().enumerate() {
        if i > 0 && (entier.len() - i) % 3 == 0 {
            groupes.push('\u{202f}');
        }
        groupes.push(c);
    }
    let signe = if v < 0.0 && brut.chars().any(|c| c.is_ascii_digit() && c != '0') { "-" } else { "" };
    match decimal {
        Some(d) => format!("{signe}{groupes},{d}"),
        None => format!("{signe}{groupes}"),
    }
}

fn avec_unite(v: f64, case: &Case, signe: bool) -> String {
    let n = nombre_fr(v, case.decimales);
    let n = if signe && v > 0.0 && n.chars().any(|c| c.is_ascii_digit() && c != '0') { format!("+{n}") } else { n };
    if case.unite.is_empty() { n } else if case.unite == "%" { format!("{n} %") } else { format!("{n} {}", case.unite) }
}

/// Classe de couleur de l'écart : « bon », « mauvais » ou « neutre ».
pub(super) fn classe_ecart(ecart: f64, sens: i8, decimales: usize) -> &'static str {
    let seuil = 0.5 * 10_f64.powi(-(decimales as i32));
    if ecart.abs() < seuil || sens == 0 {
        "neutre"
    } else if (ecart > 0.0) == (sens > 0) {
        "bon"
    } else {
        "mauvais"
    }
}

const EXTRAS_SQL: &str = "SELECT \
    (SELECT CAST(AVG(nb_sevres) AS REAL) FROM evenement WHERE type='sevrage' AND nb_sevres>0 AND date BETWEEN ?1 AND ?2),\
    (SELECT CAST(SUM(montant_ht) AS REAL)/NULLIF(SUM(poids_total),0) FROM venteapport WHERE date BETWEEN ?1 AND ?2 AND montant_ht>0 AND poids_total>0 AND COALESCE(lots_json,'') NOT LIKE '%\"reforme\":true%'),\
    (SELECT CAST(SUM(plus_value*poids_total) AS REAL)/NULLIF(SUM(poids_total),0) FROM venteapport WHERE date BETWEEN ?1 AND ?2 AND plus_value IS NOT NULL AND poids_total>0 AND COALESCE(lots_json,'') NOT LIKE '%\"reforme\":true%'),\
    (SELECT COUNT(*) FROM truie WHERE reformee=1 AND date(date_reforme) BETWEEN ?1 AND ?2 AND (lower(motif_sortie) LIKE '%mort%' OR lower(motif_sortie) LIKE '%euthan%' OR lower(motif_sortie) LIKE '%accident%')),\
    (SELECT CAST(SUM(montant_ht) AS REAL)/NULLIF(SUM(nb_animaux),0) FROM achatgenetique WHERE date BETWEEN ?1 AND ?2 AND nb_animaux>0 AND montant_ht>0),\
    (SELECT CAST(SUM(montant_ht) AS REAL)/NULLIF(SUM(nb_porcs),0) FROM venteapport WHERE date BETWEEN ?1 AND ?2 AND montant_ht>0 AND nb_porcs>0 AND COALESCE(lots_json,'') LIKE '%\"reforme\":true%')";

/// Valeur d'une ligne de la GTE, retrouvée par le titre du bloc et le début
/// du libellé.
fn ligne_gte(blocs: &[Value], titre: &str, debut: &str) -> Option<f64> {
    blocs
        .iter()
        .find(|b| b["titre"] == titre)?
        .get("lignes")?
        .as_array()?
        .iter()
        .find(|l| l["libelle"].as_str().is_some_and(|x| x.starts_with(debut)))?
        .get("valeur")?
        .as_f64()
}

/// Toutes les cases de l'élevage pour une période.
pub(super) async fn indicateurs(
    pool: &SqlitePool,
    debut: &str,
    fin: &str,
    rendement: f64,
    conduite: gte_periode::Conduite,
    orientation: &Value,
) -> AppResult<Valeurs> {
    let jours = gte_periode::jours_periode(debut, fin).unwrap_or(0);
    let d = gte_periode::charger(pool, debut, fin).await?;
    let mut c = gte_periode::charger_couts(pool, debut, fin).await?;
    if let Some(kg_vifs) = gte_periode::poids_vif(d.poids_carcasse_kg, rendement).filter(|kg| *kg > 0.0) {
        c.produit_animaux += c.produit_animaux / kg_vifs * d.kg_variation_stock;
    }
    let blocs = gte_periode::tableau(&d, jours, rendement, conduite, orientation, true);
    let truies = d.truies_presentes();
    let an = |x: f64| gte_periode::par_truie_et_par_an(x, truies, jours);
    let sans_trou = d.aliment_trou.is_none();

    let produit = an(c.produit_animaux);
    let aliment = if sans_trou { an(c.aliment) } else { None };
    let renouvellement = an(c.genetique + c.semence);
    let marge = match (produit, aliment, renouvellement) {
        (Some(p), Some(a), Some(r)) => Some(p - a - r),
        _ => None,
    };
    let kg_vif = ligne_gte(&blocs, "Résultats techniques", "Kilos vifs");
    let (sevres_portee, prix_vente, plus_value, truies_mortes, cochette, reforme): (
        Option<f64>,
        Option<f64>,
        Option<f64>,
        i64,
        Option<f64>,
        Option<f64>,
    ) = sqlx::query_as(EXTRAS_SQL).bind(debut).bind(fin).fetch_one(pool).await?;
    let pertes_truies = (truies > 0.0 && jours > 0).then(|| truies_mortes as f64 / truies * 365.0 / jours as f64 * 100.0);
    let prix_aliment = (sans_trou && d.aliment_total_kg > 0.0).then(|| c.aliment / (d.aliment_total_kg / 1000.0));
    let cout_tonne_croit = aliment.zip(kg_vif).filter(|(_, kg)| *kg > 0.0).map(|(a, kg)| a / kg * 1000.0);

    let mut v = Valeurs::new();
    v.insert("marge", marge);
    v.insert("produit", produit);
    v.insert("kg_vif", kg_vif);
    v.insert("porcs", ligne_gte(&blocs, "Résultats techniques", "Porcs produits"));
    v.insert("sevres_portee", sevres_portee);
    v.insert("pertes_sv", ligne_gte(&blocs, "Sevrage-vente", "Taux de pertes"));
    v.insert("poids_vente", ligne_gte(&blocs, "Engraissement", "Poids moyen de sortie"));
    v.insert("gmq_sv", ligne_gte(&blocs, "Sevrage-vente", "GMQ réel"));
    v.insert("prix_vente", prix_vente);
    v.insert("gamme", d.pct_gamme);
    v.insert("tmp", d.tmp);
    v.insert("plus_value", plus_value);
    v.insert("aliment", aliment);
    v.insert("ic_global", ligne_gte(&blocs, "Résultats techniques", "Indice de consommation global"));
    v.insert("aliment_total_truie", if sans_trou { an(d.aliment_total_kg) } else { None });
    v.insert("conso_truie", ligne_gte(&blocs, "Résultats techniques", "Consommation aliment truies"));
    v.insert("ic_sv", ligne_gte(&blocs, "Sevrage-vente", "Indice de consommation réel"));
    v.insert("prix_aliment", prix_aliment);
    v.insert("cout_tonne_croit", cout_tonne_croit);
    v.insert("renouvellement", renouvellement);
    v.insert("cout_ia", an(c.semence));
    v.insert("pertes_truies", pertes_truies);
    v.insert("cochette", cochette);
    v.insert("reforme", reforme);
    // Une valeur non finie (division par zéro) ne s'affiche pas.
    for valeur in v.values_mut() {
        if valeur.is_some_and(|x| !x.is_finite()) {
            *valeur = None;
        }
    }
    Ok(v)
}

/// Construit l'arbre (récursif) pour le gabarit.
fn noeud(cle: &str, moi: &Valeurs, comp: &Valeurs) -> Value {
    let case = CASES.iter().find(|c| c.cle == cle).expect("case connue");
    let a = moi.get(case.cle).copied().flatten();
    let b = comp.get(case.cle).copied().flatten();
    let ecart = a.zip(b).map(|(a, b)| a - b);
    let enfants: Vec<Value> = ENFANTS
        .iter()
        .find(|(p, _)| *p == cle)
        .map(|(_, e)| e.iter().map(|k| noeud(k, moi, comp)).collect())
        .unwrap_or_default();
    json!({
        "cle": case.cle,
        "libelle": case.libelle,
        "famille": case.famille,
        "aide": case.aide,
        "moi": a.map(|x| avec_unite(x, case, false)),
        "comp": b.map(|x| avec_unite(x, case, false)),
        "ecart": ecart.map(|x| avec_unite(x, case, true)),
        "classe": ecart.map(|x| classe_ecart(x, case.sens, case.decimales)).unwrap_or("neutre"),
        "enfants": enfants,
    })
}

async fn reference_saisie(pool: &SqlitePool) -> AppResult<(Valeurs, Option<String>)> {
    let lignes: Vec<(String, Option<f64>)> =
        sqlx::query_as("SELECT cle,CAST(valeur AS REAL) FROM arbre_reference").fetch_all(pool).await?;
    let mut v = Valeurs::new();
    for case in CASES {
        v.insert(case.cle, lignes.iter().find(|(k, _)| k == case.cle).and_then(|(_, x)| *x));
    }
    let libelle: Option<String> =
        sqlx::query_scalar("SELECT valeur FROM parametre WHERE cle='arbre_reference_libelle'")
            .fetch_optional(pool)
            .await?
            .flatten();
    Ok((v, libelle))
}

fn date_fr(iso: &str) -> String {
    NaiveDate::parse_from_str(iso, "%Y-%m-%d").map(|d| d.format("%d/%m/%Y").to_string()).unwrap_or_else(|_| iso.to_string())
}

pub(super) async fn page(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Query(query): Query<HashMap<String, String>>,
) -> AppResult<Html<String>> {
    let lire = |nom: &str| -> AppResult<Option<String>> {
        match query.get(nom).map(|v| v.trim()).filter(|v| !v.is_empty()) {
            Some(v) => parse_stored_date(v)
                .map(|d| Some(d.format("%Y-%m-%d").to_string()))
                .ok_or_else(|| AppError::Invalid(format!("Date {nom} invalide"))),
            None => Ok(None),
        }
    };
    let (defaut_debut, defaut_fin) = gte_periode::periode_par_defaut();
    let debut = lire("debut")?.unwrap_or(defaut_debut);
    let fin = lire("fin")?.unwrap_or(defaut_fin);
    if debut > fin {
        return Err(AppError::Invalid("La date de début doit précéder la date de fin".into()));
    }
    let comparer = query
        .get("comparer")
        .map(String::as_str)
        // Ancien nom de la colonne saisie (liens enregistrés avant 2.87.1).
        .map(|c| if c == "cooperl" { "reference" } else { c })
        .filter(|c| COMPARAISONS.iter().any(|(k, _)| k == c))
        .unwrap_or("precedente")
        .to_string();

    let (orientation, _livret, rendement_defaut) = gte_periode::references(&session.type_elevage)?;
    let rendement = reglage_i64(&state.pool, "rendement_carcasse_pct", 0)
        .await
        .ok()
        .filter(|v| *v > 0)
        .map(|v| v as f64)
        .unwrap_or(rendement_defaut);
    let conduite = gte_periode::Conduite {
        sevrage_j: reglage_i64(&state.pool, "sevrage", 28).await?,
        transfert_engraissement_j: reglage_i64(&state.pool, "transfert_engr", 71).await?,
        depart_j: reglage_i64(&state.pool, "depart", 215).await?,
    };
    let moi = indicateurs(&state.pool, &debut, &fin, rendement, conduite, &orientation).await?;

    let (reference, reference_libelle) = reference_saisie(&state.pool).await?;
    let (comp, comp_libelle) = match comparer.as_str() {
        "ifip" => {
            let mut v = Valeurs::new();
            for case in CASES {
                v.insert(
                    case.cle,
                    case.ifip.and_then(|k| orientation.get("valeurs")?.get(k)?.as_f64()),
                );
            }
            (v, "IFIP GT-Porc 2024".to_string())
        }
        "reference" => (
            reference.clone(),
            reference_libelle.clone().unwrap_or_else(|| "Chiffres de référence".into()),
        ),
        _ => {
            let periodes = gte_periode::periodes_precedentes(&debut, &fin, 2);
            match periodes.get(1) {
                Some((d, f)) => (
                    indicateurs(&state.pool, d, f, rendement, conduite, &orientation).await?,
                    format!("Du {} au {}", date_fr(d), date_fr(f)),
                ),
                None => (Valeurs::new(), "Période précédente".into()),
            }
        }
    };

    let arbre = noeud("marge", &moi, &comp);
    let saisie: Vec<Value> = CASES
        .iter()
        .map(|c| {
            json!({
                "cle": c.cle,
                "libelle": c.libelle,
                "unite": c.unite,
                "valeur": reference.get(c.cle).copied().flatten(),
            })
        })
        .collect();
    let nom_elevage: Option<String> =
        sqlx::query_scalar("SELECT valeur FROM parametre WHERE cle='nom_elevage'")
            .fetch_optional(&state.pool)
            .await?
            .flatten();

    let mut ctx = context(&session);
    ctx.insert("arbre".into(), arbre);
    ctx.insert("debut".into(), json!(debut));
    ctx.insert("fin".into(), json!(fin));
    ctx.insert("debut_fr".into(), json!(date_fr(&debut)));
    ctx.insert("fin_fr".into(), json!(date_fr(&fin)));
    ctx.insert("comparer".into(), json!(comparer));
    ctx.insert(
        "comparaisons".into(),
        json!(COMPARAISONS.iter().map(|(k, l)| json!({"cle": k, "libelle": l})).collect::<Vec<_>>()),
    );
    ctx.insert("comp_libelle".into(), json!(comp_libelle));
    ctx.insert("saisie".into(), json!(saisie));
    ctx.insert("reference_libelle".into(), json!(reference_libelle));
    ctx.insert("reference_vide".into(), json!(reference.values().all(Option::is_none)));
    // Retour du bouton « moyennes nationales » : les cases remplies.
    if let Some(liste) = query.get("remplies") {
        let cases: Vec<&str> = liste
            .split(',')
            .filter_map(|k| CASES.iter().find(|c| c.cle == k))
            .map(|c| c.libelle)
            .collect();
        ctx.insert("remplies".into(), json!(cases));
    }
    ctx.insert("moyennes_source".into(), json!(moyennes_source(&session.type_elevage)));
    // Retour d'un import de tableur : les cases reconnues.
    if let Some(liste) = query.get("importees") {
        let cases: Vec<&str> = liste
            .split(',')
            .filter_map(|k| CASES.iter().find(|c| c.cle == k))
            .map(|c| c.libelle)
            .collect();
        ctx.insert("importees".into(), json!(cases));
    }
    ctx.insert("nom_elevage".into(), json!(nom_elevage));
    render(&state, "diagramme_resultat.html", Value::Object(ctx))
}

/// Enregistre les chiffres de référence saisis (une valeur par case ; une
/// case vide efface la valeur).
pub(super) async fn enregistrer_reference(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let mut tx = state.pool.begin().await?;
    for case in CASES {
        match form_f64(&form, &format!("ref_{}", case.cle)) {
            Some(v) => {
                sqlx::query("INSERT INTO arbre_reference(cle,valeur) VALUES(?,?) ON CONFLICT(cle) DO UPDATE SET valeur=excluded.valeur")
                    .bind(case.cle)
                    .bind(v)
                    .execute(&mut *tx)
                    .await?;
            }
            None => {
                sqlx::query("DELETE FROM arbre_reference WHERE cle=?").bind(case.cle).execute(&mut *tx).await?;
            }
        }
    }
    match form_text(&form, "libelle") {
        Some(l) => {
            sqlx::query("INSERT INTO parametre(cle,valeur) VALUES('arbre_reference_libelle',?) ON CONFLICT(cle) DO UPDATE SET valeur=excluded.valeur")
                .bind(l)
                .execute(&mut *tx)
                .await?;
        }
        None => {
            sqlx::query("DELETE FROM parametre WHERE cle='arbre_reference_libelle'").execute(&mut *tx).await?;
        }
    }
    tx.commit().await?;
    let retour = |k: &str| form_text(&form, k).unwrap_or_default();
    let url = format!(
        "/diagramme-resultat?debut={}&fin={}&comparer=reference",
        retour("debut"),
        retour("fin")
    );
    Ok(Redirect::to(&url).into_response())
}

/// Marge sur coût alimentaire et renouvellement des naisseurs-engraisseurs
/// publiée par l'IFIP (indicateur de marge mensuel, article du 09/11/2026 :
/// « 1 771 € par truie présente et par an » en octobre 2026). Le détail en €
/// (produits, aliment, renouvellement) est réservé aux abonnés : il n'est
/// pas repris.
const MARGE_IFIP: (f64, &str) = (1771.0, "marge IFIP octobre 2026");

/// D'où viennent les moyennes nationales proposées pour cette orientation.
fn moyennes_source(type_elevage: &str) -> String {
    if type_elevage == "naisseur_engraisseur" {
        format!("IFIP GT-Porc 2024 (technique) et {}", MARGE_IFIP.1)
    } else {
        "IFIP GT-Porc 2024 (technique)".into()
    }
}

/// Moyennes nationales connues, case par case : les références techniques
/// IFIP de l'orientation et, pour les naisseurs-engraisseurs, la marge IFIP.
fn moyennes_nationales(type_elevage: &str) -> AppResult<BTreeMap<&'static str, f64>> {
    let (orientation, _, _) = gte_periode::references(type_elevage)?;
    let mut v = BTreeMap::new();
    for case in CASES {
        if let Some(x) = case.ifip.and_then(|k| orientation.get("valeurs")?.get(k)?.as_f64()) {
            v.insert(case.cle, x);
        }
    }
    if type_elevage == "naisseur_engraisseur" {
        v.insert("marge", MARGE_IFIP.0);
    }
    Ok(v)
}

/// Remplit les cases de référence encore vides avec les moyennes nationales.
/// Une case déjà saisie ou importée n'est jamais remplacée.
pub(super) async fn remplir_moyennes(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let moyennes = moyennes_nationales(&session.type_elevage)?;
    let mut remplies = Vec::new();
    let mut tx = state.pool.begin().await?;
    for (cle, v) in &moyennes {
        let fait = sqlx::query(
            "INSERT INTO arbre_reference(cle,valeur) VALUES(?,?) ON CONFLICT(cle) DO UPDATE SET valeur=excluded.valeur WHERE arbre_reference.valeur IS NULL",
        )
        .bind(*cle)
        .bind(*v)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if fait > 0 {
            remplies.push(*cle);
        }
    }
    if !remplies.is_empty() {
        sqlx::query("INSERT INTO parametre(cle,valeur) VALUES('arbre_reference_libelle',?) ON CONFLICT(cle) DO NOTHING")
            .bind(format!("Moyennes nationales ({})", moyennes_source(&session.type_elevage)))
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    let retour = |k: &str| form_text(&form, k).unwrap_or_default();
    let url = format!(
        "/diagramme-resultat?debut={}&fin={}&comparer=reference&remplies={}",
        retour("debut"),
        retour("fin"),
        if remplies.is_empty() { "aucune".to_string() } else { remplies.join(",") }
    );
    Ok(Redirect::to(&url).into_response())
}

/// Autres noms d'une case dans les tableurs de référence (groupements,
/// centres de gestion). Écrits sans accents ni petits mots, comme
/// `normaliser` les rend ; le libellé de la case est toujours accepté.
const NOMS: &[(&str, &[&str])] = &[
    ("marge", &["marge", "marge cout alimentaire renouvellement", "marge cout alimentaire", "marge cout aliment renouvellement", "mcar"]),
    ("produit", &["produits animaux", "produit animaux", "produit animal", "produits", "produit"]),
    ("kg_vif", &["kg vif truie", "kg vifs truie", "kg vif", "kg vifs", "kg vifs produits truie", "kg produits truie"]),
    ("porcs", &["porcs produits truie", "porcs produits", "porcs truie", "nb porcs produits truie"]),
    ("sevres_portee", &["sevres portee", "sevres", "porcelets sevres portee"]),
    ("pertes_sv", &["pertes sevrage vente", "pertes sv", "perte sevrage vente", "mortalite sevrage vente", "pertes sevrage vente %"]),
    ("poids_vente", &["poids vente", "poids vif vente", "poids moyen vente", "poids vif moyen vente"]),
    ("gmq_sv", &["gmq sevrage vente", "gmq sv", "gmq"]),
    ("prix_vente", &["prix vente", "prix moyen vente", "prix porc", "prix moyen porc"]),
    ("gamme", &["gamme", "porcs gamme", "taux gamme", "pct gamme"]),
    ("tmp", &["tmp", "taux muscle pieces", "taux muscle"]),
    ("plus_value", &["plus value", "plus values", "plus value tech qt"]),
    ("aliment", &["aliment", "cout aliment", "cout alimentaire", "alimentation", "cout alimentation"]),
    ("ic_global", &["indice global", "ic global", "indice consommation global", "ic elevage", "indice elevage"]),
    ("aliment_total_truie", &["aliment truie porcs", "aliment total truie", "aliment total", "aliment truie porc"]),
    ("conso_truie", &["aliment truies truie", "aliment truies", "aliment truie", "conso truie", "consommation truie", "aliment truie an"]),
    ("ic_sv", &["ic sevrage vente", "ic sv", "indice sevrage vente", "indice consommation sevrage vente"]),
    ("prix_aliment", &["prix aliment", "prix moyen aliment", "prix aliment tonne"]),
    ("cout_tonne_croit", &["cout aliment tonne produite", "cout tonne produite", "cout alimentaire tonne", "cout aliment tonne", "cout tonne croit", "cout aliment tonne croit"]),
    ("renouvellement", &["renouvellement", "cout renouvellement"]),
    ("cout_ia", &["cout ia truie", "cout ia", "semence", "cout semence", "cout insemination"]),
    ("pertes_truies", &["pertes truies an", "pertes truies", "pertes truie", "mortalite truies", "truies mortes"]),
    ("cochette", &["cochettes", "cochette", "prix cochette", "prix cochettes"]),
    ("reforme", &["reforme", "reformes", "prix reforme", "truies reforme", "prix truie reforme"]),
];

/// Texte réduit pour comparer des libellés : minuscules, sans accents, sans
/// parenthèses, sans ponctuation ni petits mots.
fn normaliser(texte: &str) -> String {
    let mut sans_parentheses = String::new();
    let mut profondeur = 0;
    for c in texte.chars() {
        match c {
            '(' => profondeur += 1,
            ')' => profondeur = (profondeur - 1).max(0),
            _ if profondeur == 0 => sans_parentheses.push(c),
            _ => {}
        }
    }
    let simple: String = sans_parentheses
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'œ' => 'o',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect();
    const PETITS: &[&str] = &["de", "du", "des", "la", "le", "les", "l", "par", "sur", "et", "en", "a", "au", "aux", "d", "u", "pour", "nb"];
    simple.split_whitespace().filter(|m| !PETITS.contains(m)).collect::<Vec<_>>().join(" ")
}

/// Mots qu'un libellé peut avoir en plus d'un nom connu sans changer de
/// sens (« Coût aliment / truie / an » reste l'aliment).
const MOTS_EN_PLUS: &[&str] = &[
    "truie", "truies", "an", "annee", "moyen", "moyenne", "total", "presente", "presentes", "eur", "euros", "kg", "t",
    "tonne", "unite", "valeur", "ref", "reference", "moi", "elevage", "ht",
];

/// Case désignée par un libellé de tableur : un nom connu contenu mot pour
/// mot dans le libellé, sans autre mot que ceux de `MOTS_EN_PLUS`
/// (« Produits vétérinaires » n'est pas « Produits »). Le nom le plus long
/// l'emporte.
fn case_du_libelle(libelle: &str) -> Option<&'static str> {
    let texte = normaliser(libelle);
    if texte.is_empty() || texte.len() > 80 {
        return None;
    }
    let entoure = format!(" {texte} ");
    let mut meilleur: Option<(&'static str, usize, bool)> = None;
    for case in CASES {
        let noms = NOMS.iter().find(|(k, _)| *k == case.cle).map(|(_, n)| *n).unwrap_or(&[]);
        let libelle_case = normaliser(case.libelle);
        for nom in noms.iter().map(|n| normaliser(n)).chain(std::iter::once(libelle_case)) {
            if nom.is_empty() || !entoure.contains(&format!(" {nom} ")) {
                continue;
            }
            let mots_nom: Vec<&str> = nom.split_whitespace().collect();
            if !texte.split_whitespace().all(|m| mots_nom.contains(&m) || MOTS_EN_PLUS.contains(&m)) {
                continue;
            }
            let exact = nom == texte;
            let mieux = match meilleur {
                None => true,
                Some((_, longueur, deja_exact)) => (exact && !deja_exact) || (exact == deja_exact && nom.len() > longueur),
            };
            if mieux {
                meilleur = Some((case.cle, nom.len(), exact));
            }
        }
    }
    meilleur.map(|(cle, _, _)| cle)
}

/// Nombre écrit dans une cellule : « 2 684 », « 1,751 », « -12,5 % »,
/// « 301 €/t »… `None` si la cellule n'est pas un nombre.
fn nombre_cellule(cellule: &str) -> Option<f64> {
    let compact: String = cellule
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '\u{202f}' && *c != '\u{a0}')
        .collect();
    let compact = compact.trim_start_matches(['+', '€']);
    let fin = compact.char_indices().rev().find(|(_, c)| c.is_ascii_digit()).map(|(i, _)| i + 1)?;
    let (chiffres, unite) = compact.split_at(fin);
    if !unite.chars().all(|c| "€%/kgtjUuneroatvif.".contains(c)) {
        return None;
    }
    let chiffres = if chiffres.contains(',') { chiffres.replace('.', "").replace(',', ".") } else { chiffres.to_string() };
    let ok = chiffres.trim_start_matches('-').chars().all(|c| c.is_ascii_digit() || c == '.')
        && chiffres.chars().filter(|c| *c == '.').count() <= 1;
    if !ok {
        return None;
    }
    chiffres.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Colonne des chiffres de référence quand le tableur en a plusieurs
/// (ex. « Moi » et « Réf. ») : l'en-tête qui parle de référence ou de
/// moyenne.
fn colonne_reference(grille: &[Vec<String>]) -> Option<usize> {
    for ligne in grille {
        for (i, cellule) in ligne.iter().enumerate() {
            let n = normaliser(cellule);
            let mots: Vec<&str> = n.split_whitespace().collect();
            if !mots.is_empty()
                && mots.len() <= 4
                && mots.iter().any(|m| {
                    ["ref", "refs", "reference", "references", "moyenne", "moy", "groupe", "groupement", "objectif", "objectifs"].contains(m)
                })
                && case_du_libelle(cellule).is_none()
            {
                return Some(i);
            }
        }
    }
    None
}

/// Valeurs reconnues dans un tableur : pour chaque ligne dont une cellule
/// nomme une case, le nombre de la colonne de référence s'il y en a une,
/// sinon le premier nombre à droite du libellé, sinon celui juste dessous.
/// La première valeur trouvée pour une case est gardée.
pub(super) fn valeurs_du_tableur(grille: &[Vec<String>]) -> BTreeMap<&'static str, f64> {
    let colonne_ref = colonne_reference(grille);
    let mut valeurs = BTreeMap::new();
    for (l, ligne) in grille.iter().enumerate() {
        for (i, cellule) in ligne.iter().enumerate() {
            if nombre_cellule(cellule).is_some() {
                continue;
            }
            let Some(cle) = case_du_libelle(cellule) else { continue };
            if valeurs.contains_key(cle) {
                continue;
            }
            let dans_colonne_ref = colonne_ref.filter(|c| *c > i).and_then(|c| ligne.get(c)).and_then(|v| nombre_cellule(v));
            let a_droite = || ligne[i + 1..].iter().take_while(|v| case_du_libelle(v).is_none()).find_map(|v| nombre_cellule(v));
            let dessous = || grille.get(l + 1).and_then(|s| s.get(i)).and_then(|v| nombre_cellule(v));
            let valeur = match colonne_ref {
                Some(c) if c > i => dans_colonne_ref,
                _ => a_droite().or_else(dessous),
            };
            if let Some(v) = valeur {
                valeurs.insert(cle, v);
            }
        }
    }
    valeurs
}

/// Contenu du modèle de tableur : une ligne par case (nom, unité, chiffre
/// de référence actuel), avec l'en-tête « Référence » que l'import
/// reconnaît comme colonne des chiffres. Le fichier rempli se réimporte tel
/// quel.
fn modele_csv(valeurs: &Valeurs) -> String {
    // BOM UTF-8 + point-virgule + virgule décimale : Excel et LibreOffice
    // en français l'ouvrent directement en colonnes.
    let mut body = String::from("\u{feff}Case;Unité;Référence\r\n");
    for case in CASES {
        let v = valeurs
            .get(case.cle)
            .copied()
            .flatten()
            .map(|x| format!("{:.*}", case.decimales, x).replace('.', ","))
            .unwrap_or_default();
        body.push_str(&format!("{};{};{}\r\n", case.libelle, case.unite, v));
    }
    body
}

/// Télécharge le modèle de tableur des chiffres de référence, déjà rempli
/// avec les chiffres enregistrés.
pub(super) async fn modele_reference(State(state): State<AppState>) -> AppResult<Response> {
    let (valeurs, _) = reference_saisie(&state.pool).await?;
    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/csv; charset=utf-8"));
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=modele_chiffres_reference.csv"),
    );
    Ok((headers, modele_csv(&valeurs)).into_response())
}

/// Importe les chiffres de référence d'un tableur déposé ou de cellules
/// collées. Seules les cases reconnues sont remplacées ; les autres gardent
/// leur valeur.
pub(super) async fn importer_reference(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    multipart: Multipart,
) -> AppResult<Response> {
    require_writer(&session)?;
    let (form, fichier, nom) = parity::multipart_fields(multipart, "fichier").await?;
    verify_csrf(&session, &form)?;
    let fichier = fichier.filter(|f| !f.is_empty());
    let collage = form_text(&form, "collage");
    let grille = match (&fichier, &collage) {
        (Some(octets), _) => {
            if octets.len() > 10 * 1024 * 1024 {
                return Err(AppError::Invalid("Fichier trop volumineux (10 Mo au plus).".into()));
            }
            tableur::lire(octets, nom.as_deref().unwrap_or("")).map_err(AppError::Invalid)?
        }
        (None, Some(texte)) => tableur::lire_texte(texte),
        (None, None) => {
            return Err(AppError::Invalid("Choisissez un tableur ou collez les cellules copiées.".into()));
        }
    };
    let valeurs = valeurs_du_tableur(&grille);
    let mut tx = state.pool.begin().await?;
    for (cle, v) in &valeurs {
        sqlx::query("INSERT INTO arbre_reference(cle,valeur) VALUES(?,?) ON CONFLICT(cle) DO UPDATE SET valeur=excluded.valeur")
            .bind(*cle)
            .bind(*v)
            .execute(&mut *tx)
            .await?;
    }
    if let Some(l) = form_text(&form, "libelle") {
        sqlx::query("INSERT INTO parametre(cle,valeur) VALUES('arbre_reference_libelle',?) ON CONFLICT(cle) DO UPDATE SET valeur=excluded.valeur")
            .bind(l)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    let retour = |k: &str| form_text(&form, k).unwrap_or_default();
    let url = format!(
        "/diagramme-resultat?debut={}&fin={}&comparer=reference&importees={}",
        retour("debut"),
        retour("fin"),
        if valeurs.is_empty() { "aucune".to_string() } else { valeurs.keys().copied().collect::<Vec<_>>().join(",") }
    );
    Ok(Redirect::to(&url).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nombres_et_couleurs_des_ecarts() {
        assert_eq!(nombre_fr(2684.4, 0), "2\u{202f}684");
        assert_eq!(nombre_fr(-1482.0, 0), "-1\u{202f}482");
        assert_eq!(nombre_fr(1.7514, 3), "1,751");
        assert_eq!(nombre_fr(-0.0001, 2), "0,00");
        // Indice global plus haut que la référence : mauvais.
        assert_eq!(classe_ecart(0.18, -1, 2), "mauvais");
        // Prix de vente plus haut : bon.
        assert_eq!(classe_ecart(0.083, 1, 3), "bon");
        assert_eq!(classe_ecart(0.0004, 1, 3), "neutre");
        assert_eq!(classe_ecart(500.0, 0, 0), "neutre");
    }

    #[test]
    fn chaque_case_de_l_arbre_existe_une_seule_fois() {
        let mut vues = vec!["marge"];
        for (parent, enfants) in ENFANTS {
            assert!(CASES.iter().any(|c| c.cle == *parent), "{parent}");
            for e in *enfants {
                assert!(CASES.iter().any(|c| c.cle == *e), "{e}");
                assert!(!vues.contains(e), "{e} deux fois");
                vues.push(e);
            }
        }
        assert_eq!(vues.len(), CASES.len(), "toutes les cases sont dans l'arbre");
    }

    #[tokio::test]
    async fn calcul_sur_une_base_avec_ventes_et_achats() {
        let state = crate::routes::documents::tests::state().await;
        let p = &state.pool;
        sqlx::raw_sql(
            "INSERT INTO venteapport(id,date,nb_porcs,poids_total,montant_ht,plus_value,tmp,lots_json) VALUES\
             (1,'2026-05-10',60,5700,10000,0.25,61.5,'[]'),(2,'2026-05-20',2,400,500,NULL,NULL,'[{\"reforme\":true}]');\
             INSERT INTO achatgenetique(id,date,designation,nb_animaux,montant_ht) VALUES(1,'2026-05-02','Cochettes',4,1400);",
        )
        .execute(p)
        .await
        .unwrap();
        let (orientation, _, rendement) = gte_periode::references("naisseur_engraisseur").unwrap();
        let conduite = gte_periode::Conduite { sevrage_j: 28, transfert_engraissement_j: 71, depart_j: 215 };
        let v = indicateurs(p, "2026-04-01", "2026-09-30", rendement, conduite, &orientation).await.unwrap();
        assert!((v["prix_vente"].unwrap() - 10000.0 / 5700.0).abs() < 1e-9);
        assert!((v["plus_value"].unwrap() - 0.25).abs() < 1e-9);
        assert_eq!(v["cochette"], Some(350.0));
        assert_eq!(v["reforme"], Some(250.0));
        assert_eq!(v.len(), CASES.len());
        let arbre = noeud("marge", &v, &Valeurs::new());
        assert_eq!(arbre["enfants"].as_array().unwrap().len(), 3);
    }

    fn session() -> SessionData {
        SessionData {
            uid: 1,
            identifiant: "test".into(),
            nom: "Test".into(),
            role: "admin".into(),
            sections: vec![],
            csrf: "test".into(),
            doit_changer_mdp: false,
            type_elevage: "naisseur_engraisseur".into(),
            module_genetique: false,
            module_prestataires: false,
            module_charcutiers_rfid: false,
            module_vente_directe: false,
            module_equipements: false,
        }
    }

    #[test]
    fn libelles_de_tableur_reconnus() {
        assert_eq!(case_du_libelle("Marge sur coût alimentaire et renouvellement"), Some("marge"));
        assert_eq!(case_du_libelle("Aliment / truie + porcs"), Some("aliment_total_truie"));
        assert_eq!(case_du_libelle("Aliment truies / truie"), Some("conso_truie"));
        assert_eq!(case_du_libelle("Coût aliment / tonne produite"), Some("cout_tonne_croit"));
        assert_eq!(case_du_libelle("Coût aliment / truie / an"), Some("aliment"));
        assert_eq!(case_du_libelle("PRIX ALIMENT (€/t)"), Some("prix_aliment"));
        assert_eq!(case_du_libelle("% pertes sevrage-vente"), Some("pertes_sv"));
        assert_eq!(case_du_libelle("Plus-value"), Some("plus_value"));
        assert_eq!(case_du_libelle("Réforme (€/U)"), Some("reforme"));
        assert_eq!(case_du_libelle("Kg vif / truie"), Some("kg_vif"));
        assert_eq!(case_du_libelle("Produits vétérinaires"), None);
        assert_eq!(case_du_libelle("Taux de réforme"), None);
        assert_eq!(case_du_libelle("Nb IA / truie"), None);
        assert_eq!(case_du_libelle("GMQ post-sevrage"), None);
        for case in CASES {
            assert_eq!(case_du_libelle(case.libelle), Some(case.cle), "{}", case.libelle);
        }
    }

    #[test]
    fn le_modele_rempli_se_reimporte() {
        let mut valeurs = Valeurs::new();
        for case in CASES {
            valeurs.insert(case.cle, None);
        }
        valeurs.insert("prix_aliment", Some(301.0));
        valeurs.insert("tmp", Some(60.9));
        valeurs.insert("ic_global", Some(2.61));
        let csv = modele_csv(&valeurs);
        assert!(csv.starts_with("\u{feff}Case;Unité;Référence\r\n"));
        assert_eq!(csv.lines().count(), CASES.len() + 1);
        assert!(csv.contains("Prix aliment;€/t;301\r\n"));
        // Fichier vierge : rien n'est importé.
        let vide = modele_csv(&CASES.iter().map(|c| (c.cle, None)).collect());
        assert!(valeurs_du_tableur(&tableur::lire_texte(&vide)).is_empty());
        // Chaque case remplie revient à sa place.
        let mut rempli = String::new();
        for (i, ligne) in vide.lines().enumerate() {
            rempli.push_str(ligne);
            if i > 0 {
                rempli.push_str(&format!("{},5", i * 10));
            }
            rempli.push('\n');
        }
        let lu = valeurs_du_tableur(&tableur::lire_texte(&rempli));
        assert_eq!(lu.len(), CASES.len());
        for (i, case) in CASES.iter().enumerate() {
            assert_eq!(lu.get(case.cle), Some(&((i + 1) as f64 * 10.0 + 0.5)), "{}", case.libelle);
        }
        let lu = valeurs_du_tableur(&tableur::lire_texte(&csv));
        assert_eq!(lu.get("prix_aliment"), Some(&301.0));
        assert_eq!(lu.get("tmp"), Some(&60.9));
        assert_eq!(lu.get("ic_global"), Some(&2.61));
        assert_eq!(lu.len(), 3);
    }

    #[test]
    fn nombres_des_cellules() {
        assert_eq!(nombre_cellule("2 684"), Some(2684.0));
        assert_eq!(nombre_cellule("2\u{202f}684 €"), Some(2684.0));
        assert_eq!(nombre_cellule("1,751"), Some(1.751));
        assert_eq!(nombre_cellule("-12,5 %"), Some(-12.5));
        assert_eq!(nombre_cellule("301 €/t"), Some(301.0));
        assert_eq!(nombre_cellule("2.684,5"), Some(2684.5));
        assert_eq!(nombre_cellule("116.1"), Some(116.1));
        assert_eq!(nombre_cellule("01/04/26"), None);
        assert_eq!(nombre_cellule("B1"), None);
        assert_eq!(nombre_cellule("TMP"), None);
    }

    #[test]
    fn tableau_avec_colonne_moi_et_reference() {
        let g = tableur::lire_texte(
            "Indicateur\tMoi\tRéf. groupement\n\
             Marge sur coût alimentaire et renouvellement\t2 684\t2 790\n\
             Prix aliment\t301\t305\n\
             TMP\t61,0\t60,9\n\
             Produits vétérinaires\t40\t35\n",
        );
        let v = valeurs_du_tableur(&g);
        assert_eq!(v.get("marge"), Some(&2790.0));
        assert_eq!(v.get("prix_aliment"), Some(&305.0));
        assert_eq!(v.get("tmp"), Some(&60.9));
        assert_eq!(v.len(), 3);
        // Deux colonnes seulement : le nombre à droite du libellé.
        let v = valeurs_du_tableur(&tableur::lire_texte("Kg vif / truie;2 950\nCochettes (€/U);355\n"));
        assert_eq!(v.get("kg_vif"), Some(&2950.0));
        assert_eq!(v.get("cochette"), Some(&355.0));
        // Libellé au-dessus du nombre.
        let v = valeurs_du_tableur(&tableur::lire_texte("TMP\tPrix de vente\n60,9\t1,751\n"));
        assert_eq!(v.get("tmp"), Some(&60.9));
        assert_eq!(v.get("prix_vente"), Some(&1.751));
    }

    #[tokio::test]
    async fn moyennes_nationales_sans_ecraser_les_chiffres_saisis() {
        let state = crate::routes::documents::tests::state().await;
        let p = &state.pool;
        sqlx::raw_sql(
            "CREATE TABLE IF NOT EXISTS arbre_reference(cle TEXT PRIMARY KEY, valeur REAL);\
             INSERT INTO arbre_reference(cle,valeur) VALUES('tmp',60.9);",
        )
        .execute(p)
        .await
        .unwrap();
        let form: HashMap<String, String> =
            [("csrf_token".to_string(), "test".to_string()), ("debut".to_string(), "2026-01-01".to_string()), ("fin".to_string(), "2026-06-30".to_string())]
                .into_iter()
                .collect();
        let r = remplir_moyennes(State(state.clone()), Extension(session()), Form(form.clone())).await.unwrap();
        let lieu = r.headers().get("location").unwrap().to_str().unwrap().to_string();
        assert!(lieu.contains("remplies=") && lieu.contains("marge") && !lieu.contains("tmp"), "{lieu}");
        let tmp: f64 = sqlx::query_scalar("SELECT valeur FROM arbre_reference WHERE cle='tmp'").fetch_one(p).await.unwrap();
        assert_eq!(tmp, 60.9);
        let marge: f64 = sqlx::query_scalar("SELECT valeur FROM arbre_reference WHERE cle='marge'").fetch_one(p).await.unwrap();
        assert_eq!(marge, 1771.0);
        let porcs: f64 = sqlx::query_scalar("SELECT valeur FROM arbre_reference WHERE cle='porcs'").fetch_one(p).await.unwrap();
        assert_eq!(porcs, 25.9);
        // Deuxième clic : tout est déjà rempli.
        let r = remplir_moyennes(State(state.clone()), Extension(session()), Form(form)).await.unwrap();
        assert!(r.headers().get("location").unwrap().to_str().unwrap().ends_with("remplies=aucune"));
    }

    #[tokio::test]
    async fn la_page_s_affiche_pour_les_trois_comparaisons() {
        let state = crate::routes::documents::tests::state().await;
        for comparer in ["precedente", "ifip", "reference", "cooperl"] {
            let q: HashMap<String, String> = [
                ("debut".to_string(), "2026-04-01".to_string()),
                ("fin".to_string(), "2026-10-12".to_string()),
                ("comparer".to_string(), comparer.to_string()),
            ]
            .into_iter()
            .collect();
            let Html(page_html) = page(State(state.clone()), Extension(session()), Query(q)).await.unwrap();
            assert!(page_html.contains("Marge sur coût alimentaire et renouvellement"), "{comparer}");
            assert!(page_html.contains("Cochettes"), "{comparer}");
        }
    }
}
