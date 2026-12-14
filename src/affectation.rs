use sqlx::SqlitePool;

/// Présence historique prouvée par les entrées/sorties, par espèce et site.
/// Une bande.active actuelle ou une date de mise-bas ne prouve pas sa présence passée.
pub async fn present(pool: &SqlitePool, date: &str, sites: &[i64]) -> anyhow::Result<Vec<i64>> {
    chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")?;
    let json = serde_json::to_string(sites)?;
    Ok(sqlx::query_scalar(r#"WITH mouvements AS (
SELECT t.bande_id,t.espece,t.nombre AS n,sd.site_id FROM transfert t LEFT JOIN casesalle cd ON cd.id=t.case_dest_id JOIN salle sd ON sd.id=COALESCE(cd.salle_id,t.salle_dest_id) WHERE date(t.date)<=date(?)
UNION ALL
SELECT t.bande_id,t.espece,-t.nombre,ss.site_id FROM transfert t LEFT JOIN casesalle cs ON cs.id=t.case_source_id JOIN salle ss ON ss.id=COALESCE(cs.salle_id,t.salle_source_id) WHERE date(t.date)<=date(?)
UNION ALL
SELECT b.id,'porc',-d.nombre,s.site_id FROM declarationmort d JOIN bande b ON b.code=d.bande_code JOIN casesalle c ON c.id=d.case_id JOIN salle s ON s.id=c.salle_id WHERE date(d.date)<=date(?)
), presents AS (SELECT bande_id,site_id,espece FROM mouvements WHERE bande_id IS NOT NULL GROUP BY bande_id,site_id,espece HAVING SUM(COALESCE(n,0))>0)
SELECT DISTINCT bande_id FROM presents WHERE json_array_length(?)=0 OR site_id IN(SELECT value FROM json_each(?)) ORDER BY bande_id"#).bind(date).bind(date).bind(date).bind(&json).bind(&json).fetch_all(pool).await?)
}

/// Animaux de chaque bande présents ce jour-là sur les sites donnés (tous si
/// aucun), d'après les entrées/sorties ; `espece` restreint aux truies ou aux porcs.
pub async fn effectifs_sur_sites(
    pool: &SqlitePool,
    date: &str,
    sites: &[i64],
    espece: Option<&str>,
) -> anyhow::Result<std::collections::HashMap<i64, i64>> {
    chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")?;
    let json = serde_json::to_string(sites)?;
    let lignes: Vec<(i64, i64)> = sqlx::query_as(r#"WITH mouvements AS (
SELECT t.bande_id,COALESCE(t.espece,'porc') AS espece,t.nombre AS n,sd.site_id FROM transfert t LEFT JOIN casesalle cd ON cd.id=t.case_dest_id JOIN salle sd ON sd.id=COALESCE(cd.salle_id,t.salle_dest_id) WHERE date(t.date)<=date(?1)
UNION ALL
SELECT t.bande_id,COALESCE(t.espece,'porc'),-t.nombre,ss.site_id FROM transfert t LEFT JOIN casesalle cs ON cs.id=t.case_source_id JOIN salle ss ON ss.id=COALESCE(cs.salle_id,t.salle_source_id) WHERE date(t.date)<=date(?1)
UNION ALL
SELECT b.id,'porc',-d.nombre,s.site_id FROM declarationmort d JOIN bande b ON b.code=d.bande_code JOIN casesalle c ON c.id=d.case_id JOIN salle s ON s.id=c.salle_id WHERE date(d.date)<=date(?1)
), presents AS (SELECT bande_id,site_id,espece,SUM(COALESCE(n,0)) AS effectif FROM mouvements WHERE bande_id IS NOT NULL GROUP BY bande_id,site_id,espece HAVING SUM(COALESCE(n,0))>0)
SELECT bande_id,SUM(effectif) FROM presents WHERE (json_array_length(?2)=0 OR site_id IN(SELECT value FROM json_each(?2))) AND (?3 IS NULL OR espece=?3) GROUP BY bande_id"#)
        .bind(date)
        .bind(&json)
        .bind(espece)
        .fetch_all(pool)
        .await?;
    Ok(lignes.into_iter().collect())
}

pub async fn selected_sites(
    pool: &SqlitePool,
    raw: &str,
    legacy: Option<&str>,
) -> anyhow::Result<Vec<i64>> {
    let mut ids: Vec<i64> = serde_json::from_str(raw).unwrap_or_default();
    if ids.is_empty() {
        if let Some(name) = legacy.filter(|s| !s.trim().is_empty()) {
            ids=sqlx::query_scalar("SELECT id FROM site WHERE lower(trim(code))=lower(trim(?)) OR lower(trim(nom))=lower(trim(?))").bind(name).bind(name).fetch_all(pool).await?;
        }
    }
    ids.sort_unstable();
    ids.dedup();
    Ok(ids)
}

pub fn feed_stage(product: &str) -> &'static str {
    let p = product
        .to_uppercase()
        .replace(['É', 'È', 'Ê', 'Ë'], "E")
        .replace(['À', 'Â'], "A");
    let p = p
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let stages = [
        ("gestation", p.contains("GESTA")),
        ("lactation", p.contains("LACTA")),
        ("croissance", p.contains("CROISSANCE")),
        ("finition", p.contains("FINITION")),
        (
            "ps",
            p.contains("POST SEVRAGE")
                || p.contains("2EME AGE")
                || p.contains("2E AGE")
                || p.split_whitespace().any(|word| word == "PS"),
        ),
    ];
    let found: Vec<_> = stages.into_iter().filter(|(_, yes)| *yes).collect();
    if found.len() == 1 {
        found[0].0
    } else {
        "inconnu"
    }
}
pub fn valid_stage(stage: &str) -> bool {
    matches!(
        stage,
        "auto" | "gestation" | "lactation" | "sous_mere" | "ps" | "croissance" | "finition" | "tous" | "inconnu"
    )
}
fn stage_matches(stage: &str, age: i64, s: crate::routes::BandSchedule) -> bool {
    match stage {
        "gestation" => (-s.gestation..-s.maternity_before_farrowing).contains(&age),
        "lactation" => (-s.maternity_before_farrowing..s.weaning).contains(&age),
        // Aliment porcelets distribué sous la mère : de la mise-bas au sevrage.
        "sous_mere" => (0..s.weaning).contains(&age),
        "ps" => (s.weaning..s.transfer_finishing).contains(&age),
        "croissance" => (s.transfer_finishing..s.finishing_feed).contains(&age),
        "finition" => (s.finishing_feed..s.departure).contains(&age),
        // Produits vétérinaires des truies (vaccins, synchronisation) : de la
        // saillie au sevrage.
        "truies" => (-s.gestation..s.weaning).contains(&age),
        "tous" => true,
        _ => false,
    }
}
/// Bornes d'âge (en jours depuis la mise-bas) d'un stade, dans le même
/// référentiel que `stage_matches` — sert à mesurer un écart, pas juste un
/// oui/non.
fn stage_bounds(stage: &str, s: crate::routes::BandSchedule) -> Option<(i64, i64)> {
    match stage {
        "gestation" => Some((-s.gestation, -s.maternity_before_farrowing)),
        "lactation" => Some((-s.maternity_before_farrowing, s.weaning)),
        "sous_mere" => Some((0, s.weaning)),
        "ps" => Some((s.weaning, s.transfer_finishing)),
        "croissance" => Some((s.transfer_finishing, s.finishing_feed)),
        "finition" => Some((s.finishing_feed, s.departure)),
        "truies" => Some((-s.gestation, s.weaning)),
        _ => None,
    }
}

/// Repli quand aucune bande ne correspond exactement au stade à la date de
/// la facture (§ demande de l'éleveur : « attribuer au plus proche, comme
/// une question posée à l'import, plutôt que de laisser en attente »).
/// Ne regarde que le site et l'âge par rapport à la mise-bas — ignore
/// l'historique des mouvements (`present()`), volontairement plus permissif
/// qu'un rapprochement exact, uniquement en dernier recours.
pub async fn nearest_band(
    pool: &SqlitePool,
    date: &str,
    sites: &[i64],
    stage: &str,
) -> anyhow::Result<Option<i64>> {
    let schedule = crate::routes::load_band_schedule(pool).await?;
    let Some((start, end)) = stage_bounds(stage, schedule) else {
        return Ok(None);
    };
    let day = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")?;
    let rows: Vec<(i64, Option<String>, i64)> = sqlx::query_as(
        "SELECT b.id,b.date_mb,EXISTS(SELECT 1 FROM site s WHERE s.id IN(SELECT value FROM json_each(?)) AND (lower(trim(b.site))=lower(trim(s.code)) OR lower(trim(b.site))=lower(trim(s.nom)))) FROM bande b WHERE b.date_mb IS NOT NULL",
    )
    .bind(serde_json::to_string(sites)?)
    .fetch_all(pool)
    .await?;
    let mut meilleur: Option<(i64, i64)> = None;
    for (id, mb, site_matches) in rows {
        if !sites.is_empty() && site_matches == 0 {
            continue;
        }
        let Some(age) = mb
            .as_deref()
            .and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
            .map(|d| (day - d).num_days())
        else {
            continue;
        };
        let ecart = if age < start {
            start - age
        } else if age >= end {
            age - end + 1
        } else {
            0
        };
        if meilleur.is_none_or(|(_, meilleur_ecart)| ecart < meilleur_ecart) {
            meilleur = Some((id, ecart));
        }
    }
    Ok(meilleur.map(|(id, _)| id))
}

/// Jours après la livraison où la bande doit encore être au stade du produit.
const JOURS_CONSOMMATION: i64 = 3;

/// Stade visé par un produit vétérinaire, d'après son nom : truies (vaccins
/// et synchronisation), porcelets sous la mère (fer, anticoccidien), post-
/// sevrage (vaccins des porcelets sevrés) ; sinon toutes les bandes du site.
pub fn veto_stage(produit: &str) -> &'static str {
    let p = produit.to_uppercase();
    let contient = |mots: &[&str]| mots.iter().any(|m| p.contains(m));
    if contient(&["ERYSENG", "PARVO", "SUIGEN", "VIRBAGEST", "REGUMATE", "ALTRENOGEST", "REPROGEL", "OXYTOCIN", "LITTERGUARD", "GRIPORK", "RESPIPORC FLU"]) {
        "truies"
    } else if contient(&["PREVIRON", "GLEPTOSIL", "FERRO", "FER DEXTRAN", "BAYCOX", "TOLTRAZURIL", "BAYPROCOX", "FARMASEC", "PORCELET"]) {
        "sous_mere"
    } else if contient(&["GLASSER", "CIRCOVAC", "INGELVAC", "MYCOFLEX", "PORCILIS PCV", "M HYO", "M+PAC", "COLIPROTEC"]) {
        "ps"
    } else {
        "tous"
    }
}

/// Les mouvements priment ; à défaut, le cycle daté et le site de la bande
/// donnent une présence prévisionnelle. Aucun rapprochement entre sites par similarité.
pub async fn cycle_present(
    pool: &SqlitePool,
    date: &str,
    sites: &[i64],
    stage: &str,
) -> anyhow::Result<Vec<i64>> {
    let day = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")?;
    let schedule = crate::routes::load_band_schedule(pool).await?;
    let mut result = present(pool, date, sites).await?;
    let rows:Vec<(i64,Option<String>,i64,i64)>=sqlx::query_as("SELECT b.id,b.date_mb,EXISTS(SELECT 1 FROM transfert t WHERE t.bande_id=b.id AND date(t.date)<=date(?)),EXISTS(SELECT 1 FROM site s WHERE s.id IN(SELECT value FROM json_each(?)) AND (lower(trim(b.site))=lower(trim(s.code)) OR lower(trim(b.site))=lower(trim(s.nom)))) FROM bande b").bind(date).bind(serde_json::to_string(sites)?).fetch_all(pool).await?;
    for (id, mb, has_history, site_matches) in rows {
        let age = mb
            .and_then(|d| chrono::NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok())
            .map(|d| (day - d).num_days());
        if has_history == 0
            && (sites.is_empty() || site_matches == 1)
            && age.is_some_and(|a| (-schedule.gestation..schedule.departure).contains(&a))
        {
            result.push(id);
        }
        // L'aliment livré se mange les jours suivants : la bande doit encore
        // être à ce stade quelques jours après la livraison (des truies qui
        // passent en maternité le lendemain ne mangent plus l'aliment gestante).
        if stage != "tous" && !age.is_some_and(|a| stage_matches(stage, a + JOURS_CONSOMMATION, schedule)) {
            result.retain(|x| *x != id);
        }
    }
    result.sort_unstable();
    result.dedup();
    Ok(result)
}
/// Bandes retenues pour une ligne de facture : celles présentes ce jour-là
/// sur les sites livrés et au stade de l'aliment ; pour l'aliment, sans
/// site ou stade connu, aucune ; sans bande pile au stade, la plus proche en
/// âge sur le même site. Mêmes règles à l'import (bandes cochées d'office) et
/// dans l'affectation automatique.
pub async fn bandes_pour_facture(
    pool: &SqlitePool,
    category: &str,
    date: &str,
    sites: &[i64],
    stage: &str,
) -> anyhow::Result<Vec<i64>> {
    if category == "aliment" && (sites.is_empty() || stage == "inconnu") {
        return Ok(vec![]);
    }
    let trouvees = cycle_present(pool, date, sites, stage).await?;
    if trouvees.is_empty() && category == "aliment" {
        return Ok(nearest_band(pool, date, sites, stage).await?.into_iter().collect());
    }
    Ok(trouvees)
}
pub async fn boars(pool: &SqlitePool) -> anyhow::Result<u64> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM affectationfacturebande WHERE categorie='genetique' AND facture_id IN(SELECT id FROM achatgenetique WHERE toutes_bandes=1)").execute(&mut *tx).await?;
    let changed=sqlx::query("INSERT INTO affectationfacturebande(categorie,facture_id,bande_id,automatique) SELECT 'genetique',g.id,b.id,1 FROM achatgenetique g CROSS JOIN bande b WHERE g.toutes_bandes=1").execute(&mut *tx).await?.rows_affected();
    tx.commit().await?;
    Ok(changed)
}
/// Part de chaque bande au prorata de ses animaux présents ce jour-là : sur
/// les sites livrés d'abord (entrées/sorties), sinon d'après la présence
/// calculée de chaque bande.
async fn parts_presence(
    pool: &SqlitePool,
    bands: &[i64],
    date: Option<&str>,
    stage: &str,
    sites: &[i64],
) -> anyhow::Result<Vec<Option<f64>>> {
    let Some(day) = date.and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()) else {
        return Ok(vec![None; bands.len()]);
    };
    let espece = match stage {
        "gestation" | "lactation" | "sous_mere" | "truies" => Some("truie"),
        "ps" | "croissance" | "finition" => Some("porc"),
        _ => None,
    };
    let sur_site = effectifs_sur_sites(pool, &day.format("%Y-%m-%d").to_string(), sites, espece).await?;
    let poids_site: Vec<f64> = bands.iter().map(|b| *sur_site.get(b).unwrap_or(&0) as f64).collect();
    let total_site: f64 = poids_site.iter().sum();
    if total_site > 0.0 {
        return Ok(poids_site.iter().map(|p| Some(p / total_site)).collect());
    }
    // Aliment des truies : leurs déplacements sont rarement saisis comme
    // transferts ; on compte les truies rattachées à chaque bande ce jour-là
    // (entrées, pas encore sorties, sur un site livré quand leur salle est connue).
    if espece == Some("truie") {
        let jour = day.format("%Y-%m-%d").to_string();
        let json = serde_json::to_string(sites)?;
        let mut poids_truies = Vec::new();
        for band in bands {
            let n: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM truie t JOIN bande b ON b.code=t.bande_code WHERE b.id=?1 \
                 AND (t.reformee=0 OR (t.date_reforme IS NOT NULL AND date(t.date_reforme)>date(?2))) \
                 AND (t.date_entree IS NULL OR date(t.date_entree)<=date(?2)) \
                 AND (json_array_length(?3)=0 OR t.salle_id IS NULL \
                      OR (SELECT s.site_id FROM salle s WHERE s.id=t.salle_id) IN (SELECT value FROM json_each(?3)))",
            )
            .bind(band)
            .bind(&jour)
            .bind(&json)
            .fetch_one(pool)
            .await?;
            poids_truies.push(n as f64);
        }
        let total_truies: f64 = poids_truies.iter().sum();
        if total_truies > 0.0 {
            return Ok(poids_truies.iter().map(|p| Some(p / total_truies)).collect());
        }
    }
    let mut poids = Vec::new();
    for band in bands {
        let (truies, porcs) = match crate::routes::charger_presence(pool, *band).await.map_err(|e| anyhow::anyhow!("{e:?}"))? {
            Some(p) => p.effectifs(day),
            None => (0, 0),
        };
        poids.push(match stage {
            // Sous la mère : au prorata des portées (truies en maternité).
            "gestation" | "lactation" | "sous_mere" | "truies" => truies,
            "ps" | "croissance" | "finition" => porcs,
            _ => truies + porcs,
        } as f64);
    }
    let total: f64 = poids.iter().sum();
    Ok(if total > 0.0 {
        poids.iter().map(|p| Some(p / total)).collect()
    } else {
        vec![None; bands.len()]
    })
}

pub async fn refresh(pool: &SqlitePool, category: &str, table: &str) -> anyhow::Result<u64> {
    // Achats véto : stade enregistré à l'import (colonne absente des bases
    // antérieures à 2.97.0 tant qu'elles n'ont pas été migrées).
    let extra = if category == "aliment" {
        "stade_aliment"
    } else if crate::db::colonne_presente(pool, table, "stade").await? {
        "COALESCE(stade,'tous')"
    } else {
        "'tous'"
    };
    type InvoiceContext = (
        i64,
        Option<String>,
        String,
        Option<String>,
        Option<String>,
        String,
    );
    let rows:Vec<InvoiceContext>=sqlx::query_as(&format!("SELECT id,COALESCE(NULLIF(trim(date_reference),''),trim(date)),sites_json,site,produit,{extra} FROM {table} x WHERE NOT EXISTS(SELECT 1 FROM affectationfacturecontrole c WHERE c.categorie=? AND c.facture_id=x.id AND c.verrou_manuel=1) AND NOT EXISTS(SELECT 1 FROM affectationfacturebande a WHERE a.categorie=? AND a.facture_id=x.id AND a.automatique=0)")).bind(category).bind(category).fetch_all(pool).await?;
    let mut count = 0;
    for (id, date, raw, site, product, stage) in rows {
        let date_livraison = date.clone();
        let sites = selected_sites(pool, &raw, site.as_deref()).await?;
        let stage = if stage == "auto" {
            feed_stage(product.as_deref().unwrap_or_default())
        } else {
            &stage
        };
        let bands = if let Some(date) =
            date.filter(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok())
        {
            bandes_pour_facture(pool, category, &date, &sites, stage).await?
        } else {
            vec![]
        };
        // Aliment : chaque bande reçoit une part proportionnelle à ses animaux
        // présents le jour de la livraison (truies pour gestation/lactation,
        // porcs pour post-sevrage/croissance/finition, tous sinon). Sans
        // effectif connu, parts égales (part NULL).
        let parts = if category == "aliment" {
            parts_presence(pool, &bands, date_livraison.as_deref(), stage, &sites).await?
        } else {
            vec![None; bands.len()]
        };
        let mut tx = pool.begin().await?;
        sqlx::query("DELETE FROM affectationfacturebande WHERE categorie=? AND facture_id=? AND automatique=1").bind(category).bind(id).execute(&mut *tx).await?;
        for (band, part) in bands.into_iter().zip(parts) {
            count+=sqlx::query("INSERT OR IGNORE INTO affectationfacturebande(categorie,facture_id,bande_id,automatique,part) VALUES(?,?,?,1,?)").bind(category).bind(id).bind(band).bind(part).execute(&mut *tx).await?.rows_affected();
        }
        tx.commit().await?;
    }
    if category == "aliment" {
        // Factures partagées à la main entre plusieurs bandes : le choix des
        // bandes reste celui de l'éleveur, seule la part suit la présence.
        let partagees: Vec<i64> = sqlx::query_scalar(
            "SELECT x.id FROM livraisonaliment x \
             WHERE (SELECT COUNT(*) FROM affectationfacturebande a WHERE a.categorie='aliment' AND a.facture_id=x.id)>1 \
             AND EXISTS(SELECT 1 FROM affectationfacturebande a WHERE a.categorie='aliment' AND a.facture_id=x.id AND a.automatique=0)",
        )
        .fetch_all(pool)
        .await?;
        for id in partagees {
            repartir_aliment(pool, id).await?;
        }
    }
    Ok(count)
}

/// Recalcule la part de chaque bande d'une livraison d'aliment (bandes
/// choisies à la main ou proposées) selon les animaux présents sur les
/// sites livrés à la date de livraison.
pub async fn repartir_aliment(pool: &SqlitePool, id: i64) -> anyhow::Result<()> {
    type Ligne = (Option<String>, Option<String>, Option<String>, Option<String>, Option<String>);
    let ligne: Option<Ligne> = sqlx::query_as(
        "SELECT COALESCE(NULLIF(trim(date_reference),''),trim(date)),stade_aliment,produit,sites_json,site FROM livraisonaliment WHERE id=?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    let Some((date, stade, produit, brut, site)) = ligne else { return Ok(()) };
    let sites = selected_sites(pool, brut.as_deref().unwrap_or("[]"), site.as_deref()).await?;
    let stade = stade.unwrap_or_else(|| "auto".into());
    let stage = if stade == "auto" { feed_stage(produit.as_deref().unwrap_or_default()) } else { stade.as_str() };
    let bands: Vec<i64> = sqlx::query_scalar(
        "SELECT bande_id FROM affectationfacturebande WHERE categorie='aliment' AND facture_id=? ORDER BY id",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    let parts = if bands.len() > 1 {
        parts_presence(pool, &bands, date.as_deref(), stage, &sites).await?
    } else {
        vec![None; bands.len()]
    };
    for (band, part) in bands.into_iter().zip(parts) {
        sqlx::query("UPDATE affectationfacturebande SET part=? WHERE categorie='aliment' AND facture_id=? AND bande_id=?")
            .bind(part)
            .bind(id)
            .bind(band)
            .execute(pool)
            .await?;
    }
    Ok(())
}

/// Explique les prérequis manquants sans modifier les choix de l'éleveur.
pub async fn explain_unassigned(
    pool: &SqlitePool,
    category: &str,
    invoices: &mut [serde_json::Value],
) -> anyhow::Result<()> {
    let locked: Vec<i64> = sqlx::query_scalar(
        "SELECT facture_id FROM affectationfacturecontrole WHERE categorie=? AND verrou_manuel=1",
    )
    .bind(category)
    .fetch_all(pool)
    .await?;
    for invoice in invoices {
        let sites = selected_sites(
            pool,
            invoice["sites_json"].as_str().unwrap_or("[]"),
            invoice["site"].as_str(),
        )
        .await?;
        // Les anciens sites textuels doivent aussi être cochés dans le formulaire.
        invoice["sites_ids"] = serde_json::json!(sites
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(","));
        if !invoice["bandes_ids"]
            .as_str()
            .unwrap_or_default()
            .is_empty()
        {
            continue;
        }
        let mut reasons = Vec::new();
        if invoice["id"]
            .as_i64()
            .is_some_and(|id| locked.contains(&id))
        {
            reasons.push("Sans bande par choix manuel. Le recalcul automatique conserve ce choix.");
        } else {
            if invoice["date_reference"]
                .as_str()
                .is_none_or(|date| chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_err())
            {
                reasons.push("Date manquante ou invalide : renseignez la date de référence.");
            }
            if category == "aliment" {
                if sites.is_empty() {
                    reasons.push(
                        "Site de livraison manquant ou non reconnu : cochez le site concerné.",
                    );
                }
                let stage = invoice["stade_aliment"].as_str().unwrap_or("auto");
                if stage == "inconnu"
                    || (stage == "auto"
                        && feed_stage(invoice["produit"].as_str().unwrap_or_default()) == "inconnu")
                {
                    reasons.push(
                        "Stade d’aliment non reconnu : choisissez la destination de l’aliment.",
                    );
                }
            }
            if reasons.is_empty() {
                reasons.push("Aucune affectation enregistrée : vérifiez les sites, les dates de cycle et les mouvements des bandes, puis relancez le recalcul.");
            }
        }
        invoice["affectation_message"] = serde_json::json!(reasons.join(" "));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn libelles_post_sevrage_et_ambiguite() {
        for label in [
            "POST-SEVRAGE",
            "Post–sevrage",
            "POST  SEVRAGE",
            "2ème âge",
            "2e âge",
            "ALIMENT PS",
        ] {
            assert_eq!(feed_stage(label), "ps", "{label}");
        }
        for label in ["ACTI PLUS B", "PS FINITION", "GESTA LACTA", "CAPSULE"] {
            assert_eq!(feed_stage(label), "inconnu", "{label}");
        }
    }

    #[tokio::test]
    async fn date_reference_vide_et_diagnostic_sans_ecraser_choix_manuel() -> anyhow::Result<()> {
        let state = crate::routes::documents::tests::state().await;
        let p = &state.pool;
        sqlx::raw_sql("INSERT INTO site(id,code) VALUES(1,'S1'); INSERT INTO bande(id,code,site,date_mb) VALUES(1,'PS','S1','2026-05-15'); INSERT INTO livraisonaliment(id,date,date_reference,site,produit) VALUES(1,'2026-07-01','  ','S1','2e âge'),(2,'2026-07-01',NULL,NULL,'ACTI PLUS B'),(3,'2026-07-01',NULL,'S1','2e âge'); INSERT INTO affectationfacturecontrole(categorie,facture_id,verrou_manuel) VALUES('aliment',3,1);").execute(p).await?;
        for _ in 0..2 {
            crate::db::auto_assign_economic_invoices(p).await?;
            let assigned: Vec<(i64, i64)> = sqlx::query_as("SELECT facture_id,bande_id FROM affectationfacturebande WHERE categorie='aliment' ORDER BY facture_id").fetch_all(p).await?;
            assert_eq!(assigned, vec![(1, 1)]);
        }
        let mut invoices = vec![
            serde_json::json!({"id":1,"site":"S1","bandes_ids":"1"}),
            serde_json::json!({"id":2,"date_reference":"2026-07-01","stade_aliment":"auto","produit":"ACTI PLUS B"}),
            serde_json::json!({"id":3,"site":"S1"}),
        ];
        explain_unassigned(p, "aliment", &mut invoices).await?;
        assert_eq!(invoices[0]["sites_ids"], "1");
        assert!(invoices[0]["affectation_message"].is_null());
        let message = invoices[1]["affectation_message"].as_str().unwrap();
        assert!(message.contains("Site de livraison manquant"));
        assert!(message.contains("Stade d’aliment non reconnu"));
        assert!(invoices[2]["affectation_message"]
            .as_str()
            .unwrap()
            .contains("choix manuel"));
        Ok(())
    }

    #[tokio::test]
    async fn stades_et_sites_selon_le_cycle() -> anyhow::Result<()> {
        let state = crate::routes::documents::tests::state().await;
        let p = &state.pool;
        sqlx::raw_sql("INSERT INTO site(id,code,nom) VALUES(1,'A','Site A'),(2,'B','Site B'); INSERT INTO bande(id,code,site,date_mb) VALUES(1,'GEST','A','2026-08-01'),(2,'LACT','A','2026-06-20'),(3,'PS','A','2026-05-15'),(4,'CROISS','A','2026-04-01'),(5,'FIN','A','2026-01-15'),(6,'AUTRESITE','B','2026-08-01');").execute(p).await?;
        for (product, id) in [
            ("GESTA PLUS FE", 1),
            ("LACTA SAFE FE", 2),
            ("POST SEVRAGE", 3),
            ("MULTI BE CROISSANCE B", 4),
            ("MULTI BE FINITION C", 5),
        ] {
            assert_eq!(
                cycle_present(p, "2026-07-01", &[1], feed_stage(product)).await?,
                vec![id]
            );
        }
        // Aliment sous la mère : seulement la bande entre mise-bas et sevrage.
        assert!(valid_stage("sous_mere"));
        assert_eq!(
            cycle_present(p, "2026-07-01", &[1], "sous_mere").await?,
            vec![2]
        );
        assert_eq!(
            cycle_present(p, "2026-07-01", &[1, 2], "gestation").await?,
            vec![1, 6]
        );
        assert_eq!(
            cycle_present(p, "2026-07-01", &[], "tous").await?,
            vec![1, 2, 3, 4, 5, 6]
        );
        assert!(
            cycle_present(p, "2026-07-01", &[1], feed_stage("ACTI PLUS B"))
                .await?
                .is_empty()
        );
        sqlx::query("INSERT OR REPLACE INTO reglage(cle,valeur,libelle) VALUES('aliment_finition',80,'Finition')")
            .execute(p)
            .await?;
        assert_eq!(
            cycle_present(p, "2026-07-01", &[1], "finition").await?,
            vec![4, 5]
        );
        // Un départ enregistré prime sur le calendrier prévisionnel.
        sqlx::raw_sql("INSERT INTO salle(id,site_id,nom) VALUES(1,1,'R'); INSERT INTO transfert(date,bande_id,salle_dest_id,nombre) VALUES('2026-06-01',4,1,10); INSERT INTO transfert(date,bande_id,salle_source_id,nombre) VALUES('2026-06-30',4,1,10);").execute(p).await?;
        assert_eq!(
            cycle_present(p, "2026-07-01", &[1], "finition").await?,
            vec![5]
        );
        Ok(())
    }
    #[tokio::test]
    async fn verrat_reparti_sans_multiplier_le_ht() -> anyhow::Result<()> {
        let state = crate::routes::documents::tests::state().await;
        let p = &state.pool;
        sqlx::raw_sql("INSERT INTO bande(id,code) VALUES(1,'B1'),(2,'B2'); INSERT INTO achatgenetique(id,num_facture,montant_ht,toutes_bandes) VALUES(1,'VERRAT',697.44,1);").execute(p).await?;
        crate::db::auto_assign_economic_invoices(p).await?;
        crate::db::auto_assign_economic_invoices(p).await?;
        let n: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM affectationfacturebande WHERE categorie='genetique'",
        )
        .fetch_one(p)
        .await?;
        assert_eq!(n, 2);
        sqlx::query("INSERT INTO bande(id,code) VALUES(3,'B3')")
            .execute(p)
            .await?;
        boars(p).await?;
        let n: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM affectationfacturebande WHERE categorie='genetique'",
        )
        .fetch_one(p)
        .await?;
        assert_eq!(n, 3);
        let total:f64=sqlx::query_scalar("SELECT SUM(g.montant_ht/(SELECT COUNT(*) FROM affectationfacturebande z WHERE z.categorie='genetique' AND z.facture_id=g.id)) FROM achatgenetique g JOIN affectationfacturebande a ON a.categorie='genetique' AND a.facture_id=g.id").fetch_one(p).await?;
        assert!((total - 697.44).abs() < 0.001);
        Ok(())
    }
    #[tokio::test]
    async fn plusieurs_sites_presence_historique_et_sortie() -> anyhow::Result<()> {
        let p = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await?;
        sqlx::raw_sql(include_str!("../migrations/0001_schema.sql"))
            .execute(&p)
            .await?;
        sqlx::raw_sql("INSERT INTO site(id,code) VALUES(1,'S1'),(2,'S2'); INSERT INTO salle(id,site_id,nom) VALUES(1,1,'A'),(2,2,'B'); INSERT INTO bande(id,code) VALUES(1,'B1'),(2,'B2'),(3,'B3'); INSERT INTO transfert(date,bande_id,salle_dest_id,nombre) VALUES('2026-01-01',1,1,10),('2026-01-01',2,1,20),('2026-01-01',3,2,30); INSERT INTO transfert(date,bande_id,salle_source_id,salle_dest_id,nombre) VALUES('2026-02-01',1,1,2,10); INSERT INTO transfert(date,bande_id,salle_source_id,nombre) VALUES('2026-03-01',1,2,10);").execute(&p).await?;
        assert_eq!(present(&p, "2026-01-15", &[1]).await?, vec![1, 2]);
        assert_eq!(present(&p, "2026-01-15", &[1, 2]).await?, vec![1, 2, 3]);
        assert_eq!(present(&p, "2026-02-15", &[1]).await?, vec![2]);
        assert_eq!(present(&p, "2026-02-15", &[2]).await?, vec![1, 3]);
        assert_eq!(present(&p, "2026-03-15", &[]).await?, vec![2, 3]);
        assert!(present(&p, "2025-12-31", &[]).await?.is_empty());
        sqlx::query("INSERT INTO livraisonaliment(id,date,montant_ht,sites_json,stade_aliment) VALUES(1,'2026-01-15',300,'[1,2]','tous'),(2,'2026-01-15',100,'[]','tous')").execute(&p).await?;
        crate::db::auto_assign_economic_invoices(&p).await?;
        crate::db::auto_assign_economic_invoices(&p).await?;
        let count:i64=sqlx::query_scalar("SELECT COUNT(*) FROM affectationfacturebande WHERE categorie='aliment' AND facture_id=1 AND automatique=1").fetch_one(&p).await?;
        assert_eq!(count, 3);
        let count:i64=sqlx::query_scalar("SELECT COUNT(*) FROM affectationfacturebande WHERE categorie='aliment' AND facture_id=2").fetch_one(&p).await?;
        assert_eq!(count, 0);
        sqlx::raw_sql("INSERT INTO casesalle(id,salle_id,nom) VALUES(1,1,'C1'); INSERT INTO declarationmort(bande_code,date,case_id,nombre) VALUES('B2','2026-04-01',1,20);").execute(&p).await?;
        assert_eq!(present(&p, "2026-04-02", &[]).await?, vec![3]);
        Ok(())
    }

    #[tokio::test]
    async fn aliment_reparti_selon_les_porcs_du_site_livre() -> anyhow::Result<()> {
        let p = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await?;
        sqlx::raw_sql(include_str!("../migrations/0001_schema.sql")).execute(&p).await?;
        // Site 2 : B1 231 porcs, B2 87 ; site 1 : B1 72 porcs (non compté pour une livraison au site 2).
        sqlx::raw_sql("INSERT INTO site(id,code) VALUES(1,'S1'),(2,'S2'); INSERT INTO salle(id,site_id,nom) VALUES(1,1,'A'),(2,2,'B'); \
            INSERT INTO bande(id,code) VALUES(1,'B1'),(2,'B2'),(3,'B3'); \
            INSERT INTO transfert(date,bande_id,salle_dest_id,nombre,espece) VALUES('2026-11-01',1,2,231,'porc'),('2026-11-01',2,2,154,'porc'),('2026-11-01',1,1,72,'porc'); \
            INSERT INTO transfert(date,bande_id,salle_source_id,nombre,espece) VALUES('2026-12-05',2,2,67,'porc'); \
            INSERT INTO livraisonaliment(id,date,montant_ht,sites_json,stade_aliment,produit) VALUES(7,'2026-12-09',2477.44,'[2]','finition','FINITION');").execute(&p).await?;
        let e = effectifs_sur_sites(&p, "2026-12-09", &[2], Some("porc")).await?;
        assert_eq!((e.get(&1), e.get(&2)), (Some(&231), Some(&87)));
        // Choix manuel de B1, B2 et B3 (absente du site) : part au prorata, B3 à 0.
        sqlx::raw_sql("INSERT INTO affectationfacturebande(categorie,facture_id,bande_id,automatique) VALUES('aliment',7,1,0),('aliment',7,2,0),('aliment',7,3,0);").execute(&p).await?;
        repartir_aliment(&p, 7).await?;
        let parts: Vec<(i64, Option<f64>)> = sqlx::query_as("SELECT bande_id,part FROM affectationfacturebande WHERE facture_id=7 ORDER BY bande_id").fetch_all(&p).await?;
        assert!((parts[0].1.unwrap() - 231.0 / 318.0).abs() < 1e-9);
        assert!((parts[1].1.unwrap() - 87.0 / 318.0).abs() < 1e-9);
        assert_eq!(parts[2].1, Some(0.0));
        Ok(())
    }

    #[tokio::test]
    async fn aliment_truies_reparti_selon_les_truies_de_la_bande() -> anyhow::Result<()> {
        let p = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await?;
        sqlx::raw_sql(include_str!("../migrations/0001_schema.sql")).execute(&p).await?;
        // B1 : 3 truies (dont une réformée avant, une entrée après) → 1 ; B2 : 3 truies, une à l'autre site → 2.
        sqlx::raw_sql("INSERT INTO site(id,code) VALUES(1,'S1'),(2,'S2'); INSERT INTO salle(id,site_id,nom) VALUES(1,1,'G'),(2,2,'G2'); \
            INSERT INTO bande(id,code) VALUES(1,'B1'),(2,'B2'); \
            INSERT INTO truie(id,num_travail,statut,rang,reformee,mere_cochette,bande_code,date_entree,date_reforme,salle_id) VALUES \
              (1,'T1','active',1,0,0,'B1','2026-01-01',NULL,1),(2,'T2','reformee',1,1,0,'B1','2026-01-01','2026-11-01',1),(3,'T3','active',0,0,0,'B1','2026-12-14',NULL,NULL), \
              (4,'T4','active',1,0,0,'B2',NULL,NULL,1),(5,'T5','active',1,0,0,'B2',NULL,NULL,NULL),(6,'T6','active',1,0,0,'B2',NULL,NULL,2); \
            INSERT INTO livraisonaliment(id,date,montant_ht,sites_json,stade_aliment,produit) VALUES(8,'2026-11-25',900,'[1]','gestation','GESTA'); \
            INSERT INTO affectationfacturebande(categorie,facture_id,bande_id,automatique) VALUES('aliment',8,1,0),('aliment',8,2,0);").execute(&p).await?;
        repartir_aliment(&p, 8).await?;
        let parts: Vec<Option<f64>> = sqlx::query_scalar("SELECT part FROM affectationfacturebande WHERE facture_id=8 ORDER BY bande_id").fetch_all(&p).await?;
        assert!((parts[0].unwrap() - 1.0 / 3.0).abs() < 1e-9);
        assert!((parts[1].unwrap() - 2.0 / 3.0).abs() < 1e-9);
        Ok(())
    }

    #[test]
    fn stade_des_produits_veto() {
        assert_eq!(veto_stage("ERYSENG PARVO FL 25D"), "truies");
        assert_eq!(veto_stage("SUIGEN ENTERO 3 FL 50ML/25D"), "truies");
        assert_eq!(veto_stage("VIRBAGEST FL 900ML"), "truies");
        assert_eq!(veto_stage("PREVIRON 200MG/ML FL 100ML"), "sous_mere");
        assert_eq!(veto_stage("PORCILIS GLASSER FL 50 ML/25D"), "ps");
        assert_eq!(veto_stage("TAIL GUARD FLACON DE 500ML"), "tous");
    }

    /// Simulation en lecture seule sur une copie de la base (variable
    /// EO_AFFECTATION_BASE) : bandes proposées à l'import avant et après.
    #[tokio::test]
    #[ignore]
    async fn propositions_sur_une_copie() -> anyhow::Result<()> {
        let Ok(chemin) = std::env::var("EO_AFFECTATION_BASE") else { return Ok(()) };
        let p = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&chemin).read_only(true))
            .await?;
        let code = |ids: &[i64]| -> String { ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",") };
        for (table, cat) in [("livraisonaliment", "aliment"), ("achatveto", "veto")] {
            let extra = if cat == "aliment" { "stade_aliment" } else { "'tous'" };
            let lignes: Vec<(i64, String, String, Option<String>, String)> = sqlx::query_as(&format!(
                "SELECT id,COALESCE(NULLIF(trim(date_reference),''),trim(date)),sites_json,produit,{extra} FROM {table} ORDER BY date DESC,id DESC LIMIT 30"
            ))
            .fetch_all(&p)
            .await?;
            for (id, date, sites_json, produit, stade) in lignes {
                let sites: Vec<i64> = serde_json::from_str(&sites_json).unwrap_or_default();
                let stade = if stade == "auto" { feed_stage(produit.as_deref().unwrap_or_default()) } else { stade.as_str() };
                let stade_import = if matches!(stade, "inconnu" | "auto") { "tous" } else { stade };
                let avant = cycle_present(&p, &date, &[], stade_import).await?;
                let stade = if cat == "veto" { veto_stage(produit.as_deref().unwrap_or_default()) } else { stade };
                let apres = bandes_pour_facture(&p, cat, &date, &sites, stade).await?;
                let actuelles: Vec<String> = sqlx::query_scalar("SELECT bande_id||CASE WHEN automatique=1 THEN 'a' ELSE '' END FROM affectationfacturebande WHERE categorie=? AND facture_id=? ORDER BY bande_id")
                    .bind(cat).bind(id).fetch_all(&p).await?;
                println!("{cat} {id} {date} {stade} sites={sites_json} {:?} | import avant=[{}] apres=[{}] enregistrees=[{}]",
                    produit.unwrap_or_default(), code(&avant), code(&apres), actuelles.join(","));
            }
        }
        let bandes: Vec<(i64, String)> = sqlx::query_as("SELECT id,code FROM bande ORDER BY id").fetch_all(&p).await?;
        println!("BANDES {}", bandes.iter().map(|(i, c)| format!("{i}={c}")).collect::<Vec<_>>().join(" "));
        Ok(())
    }
}
