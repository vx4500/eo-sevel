use sqlx::SqlitePool;

/// Présence historique prouvée par les entrées/sorties, par espèce et site.
/// Une bande.active actuelle ou une date de mise-bas ne prouve pas sa présence passée.
pub async fn present(pool: &SqlitePool, date: &str, sites: &[i64]) -> anyhow::Result<Vec<i64>> {
    chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")?;
    let json = serde_json::to_string(sites)?;
    // Bilan par salle puis par site : les porcelets nés sur place
    // n'ont pas d'entrée, leur sortie de maternité ne doit pas annuler leur
    // entrée en post-sevrage ou en engraissement du même site.
    Ok(sqlx::query_scalar(r#"WITH mouvements AS (
SELECT t.bande_id,t.espece,t.nombre AS n,sd.site_id,sd.id AS lieu FROM transfert t LEFT JOIN casesalle cd ON cd.id=t.case_dest_id JOIN salle sd ON sd.id=COALESCE(cd.salle_id,t.salle_dest_id) WHERE date(t.date)<=date(?)
UNION ALL
SELECT t.bande_id,t.espece,-t.nombre,ss.site_id,ss.id FROM transfert t LEFT JOIN casesalle cs ON cs.id=t.case_source_id JOIN salle ss ON ss.id=COALESCE(cs.salle_id,t.salle_source_id) WHERE date(t.date)<=date(?)
UNION ALL
SELECT b.id,'porc',-d.nombre,s.site_id,s.id FROM declarationmort d JOIN bande b ON b.code=d.bande_code JOIN casesalle c ON c.id=d.case_id JOIN salle s ON s.id=c.salle_id WHERE date(d.date)<=date(?)
), lieux AS (SELECT bande_id,site_id,espece,MAX(SUM(COALESCE(n,0)),0) AS effectif FROM mouvements WHERE bande_id IS NOT NULL GROUP BY bande_id,site_id,espece,lieu),
presents AS (SELECT bande_id,site_id,espece FROM lieux GROUP BY bande_id,site_id,espece HAVING SUM(effectif)>0)
SELECT DISTINCT bande_id FROM presents WHERE json_array_length(?)=0 OR site_id IN(SELECT value FROM json_each(?)) ORDER BY bande_id"#).bind(date).bind(date).bind(date).bind(&json).bind(&json).fetch_all(pool).await?)
}

/// Animaux de chaque bande présents ce jour-là sur les sites donnés (tous si
/// aucun), d'après les entrées/sorties ; `espece` restreint aux truies ou aux porcs.
/// Porcs de chaque bande, site par site, à la date donnée. Une bande peut être
/// à cheval sur deux sites : le champ « site » de la bande n'en donne qu'un.
/// Retourne, par id de bande, un texte prêt à afficher :
/// « Basse Chevrie : 43 porcs · La Berru : 261 porcs ».
pub async fn porcs_par_site(
    pool: &SqlitePool,
    date: &str,
) -> anyhow::Result<std::collections::HashMap<i64, String>> {
    chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")?;
    let lignes: Vec<(i64, String, String, String, i64)> = sqlx::query_as(
        r#"WITH mouvements AS (
SELECT t.bande_id,t.nombre AS n,sd.site_id,sd.id AS lieu FROM transfert t LEFT JOIN casesalle cd ON cd.id=t.case_dest_id JOIN salle sd ON sd.id=COALESCE(cd.salle_id,t.salle_dest_id) WHERE COALESCE(t.espece,'porc')='porc' AND date(t.date)<=date(?1)
UNION ALL
SELECT t.bande_id,-t.nombre,ss.site_id,ss.id FROM transfert t LEFT JOIN casesalle cs ON cs.id=t.case_source_id JOIN salle ss ON ss.id=COALESCE(cs.salle_id,t.salle_source_id) WHERE COALESCE(t.espece,'porc')='porc' AND date(t.date)<=date(?1)
UNION ALL
SELECT b.id,-d.nombre,s.site_id,s.id FROM declarationmort d JOIN bande b ON b.code=d.bande_code JOIN casesalle c ON c.id=d.case_id JOIN salle s ON s.id=c.salle_id WHERE date(d.date)<=date(?1)
), lieux AS (SELECT bande_id,site_id,lieu,MAX(SUM(COALESCE(n,0)),0) AS effectif FROM mouvements WHERE bande_id IS NOT NULL GROUP BY bande_id,site_id,lieu)
SELECT l.bande_id,b.code,si.code,COALESCE(NULLIF(trim(si.nom),''),si.code),CAST(SUM(l.effectif) AS INTEGER) FROM lieux l JOIN site si ON si.id=l.site_id JOIN bande b ON b.id=l.bande_id GROUP BY l.bande_id,l.site_id HAVING SUM(l.effectif)>0 ORDER BY l.bande_id,l.site_id"#,
    )
    .bind(date)
    .fetch_all(pool)
    .await?;
    let mut par_bande: std::collections::HashMap<i64, Vec<String>> = std::collections::HashMap::new();
    for (bande, code, site_code, site, porcs) in lignes {
        // Le n° de marquage suit le site : un numéro par site où la bande a des porcs.
        let texte = match crate::routes::auto_marking_number(&code, &site_code) {
            Some(numero) => format!("{site} : {porcs} porcs ({numero})"),
            None => format!("{site} : {porcs} porcs"),
        };
        par_bande.entry(bande).or_default().push(texte);
    }
    Ok(par_bande
        .into_iter()
        .map(|(bande, morceaux)| (bande, morceaux.join(" · ")))
        .collect())
}

pub async fn effectifs_sur_sites(
    pool: &SqlitePool,
    date: &str,
    sites: &[i64],
    espece: Option<&str>,
) -> anyhow::Result<std::collections::HashMap<i64, i64>> {
    chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")?;
    let json = serde_json::to_string(sites)?;
    let lignes: Vec<(i64, i64)> = sqlx::query_as(r#"WITH mouvements AS (
SELECT t.bande_id,COALESCE(t.espece,'porc') AS espece,t.nombre AS n,sd.site_id,sd.id AS lieu FROM transfert t LEFT JOIN casesalle cd ON cd.id=t.case_dest_id JOIN salle sd ON sd.id=COALESCE(cd.salle_id,t.salle_dest_id) WHERE date(t.date)<=date(?1)
UNION ALL
SELECT t.bande_id,COALESCE(t.espece,'porc'),-t.nombre,ss.site_id,ss.id FROM transfert t LEFT JOIN casesalle cs ON cs.id=t.case_source_id JOIN salle ss ON ss.id=COALESCE(cs.salle_id,t.salle_source_id) WHERE date(t.date)<=date(?1)
UNION ALL
SELECT b.id,'porc',-d.nombre,s.site_id,s.id FROM declarationmort d JOIN bande b ON b.code=d.bande_code JOIN casesalle c ON c.id=d.case_id JOIN salle s ON s.id=c.salle_id WHERE date(d.date)<=date(?1)
), lieux AS (SELECT bande_id,site_id,espece,MAX(SUM(COALESCE(n,0)),0) AS effectif FROM mouvements WHERE bande_id IS NOT NULL GROUP BY bande_id,site_id,espece,lieu),
presents AS (SELECT bande_id,site_id,espece,SUM(effectif) AS effectif FROM lieux GROUP BY bande_id,site_id,espece HAVING SUM(effectif)>0)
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
        let mange = if matches!(stage, "croissance" | "finition") {
            mange_aliment(pool, stage, age, day, sites, schedule).await?
        } else {
            age.is_some_and(|a| stage_matches(stage, a + JOURS_CONSOMMATION, schedule))
        };
        if stage != "tous" && !mange {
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
/// Jours autour de la facture où une truie entrée est une cochette de cette facture.
const JOURS_ENTREE_COCHETTES: i64 = 20;

/// Factures de cochettes : chaque cochette achetée paie sa part dans la bande
/// où elle entre (bande de sa première IA). Les cochettes de la facture sont
/// les truies entrées à 20 jours près, les plus proches de la date, autant
/// que d'animaux facturés. Une cochette réformée sans IA ne compte pas ; une
/// cochette pas encore inséminée garde sa part en attente (non affectée).
/// Les factures vérifiées à la main ne sont pas touchées.
pub async fn repartir_cochettes(pool: &SqlitePool) -> anyhow::Result<u64> {
    let factures: Vec<(i64, String, i64)> = sqlx::query_as(
        "SELECT g.id,g.date,ABS(g.nb_animaux) FROM achatgenetique g WHERE g.toutes_bandes=0 AND COALESCE(g.nb_animaux,0)<>0 \
         AND lower(COALESCE(g.designation,'')) LIKE '%cochette%' AND g.date IS NOT NULL \
         AND NOT EXISTS(SELECT 1 FROM affectationfacturecontrole c WHERE c.categorie='genetique' AND c.facture_id=g.id AND c.verrou_manuel=1)",
    )
    .fetch_all(pool)
    .await?;
    let mut changed = 0;
    for (id, date, nombre) in factures {
        // (bande de la première IA, réformée)
        let cochettes: Vec<(Option<i64>, i64)> = sqlx::query_as(
            "SELECT (SELECT e.bande_id FROM evenement e WHERE e.truie_id=t.id AND e.type='ia' AND e.bande_id IS NOT NULL ORDER BY e.date,e.id LIMIT 1),t.reformee \
             FROM truie t WHERE t.date_entree IS NOT NULL AND ABS(julianday(t.date_entree)-julianday(?1))<=?2 \
             ORDER BY ABS(julianday(t.date_entree)-julianday(?1)),t.id LIMIT ?3",
        )
        .bind(&date)
        .bind(JOURS_ENTREE_COCHETTES)
        .bind(nombre)
        .fetch_all(pool)
        .await?;
        let comptees: Vec<Option<i64>> = cochettes.into_iter().filter(|(b, r)| b.is_some() || *r == 0).map(|(b, _)| b).collect();
        if comptees.is_empty() {
            continue;
        }
        let total = comptees.len() as f64;
        let mut parts: std::collections::BTreeMap<i64, f64> = Default::default();
        for b in comptees.into_iter().flatten() {
            *parts.entry(b).or_default() += 1.0 / total;
        }
        let actuelles: Vec<(i64, Option<f64>, i64)> = sqlx::query_as(
            "SELECT bande_id,part,automatique FROM affectationfacturebande WHERE categorie='genetique' AND facture_id=? ORDER BY bande_id",
        )
        .bind(id)
        .fetch_all(pool)
        .await?;
        let voulues: Vec<(i64, Option<f64>, i64)> = parts.iter().map(|(b, p)| (*b, Some(*p), 1)).collect();
        let pareil = actuelles.len() == voulues.len()
            && actuelles.iter().zip(&voulues).all(|(a, v)| a.0 == v.0 && a.2 == 1 && a.1.zip(v.1).is_some_and(|(x, y)| (x - y).abs() < 1e-9));
        if pareil {
            continue;
        }
        let mut tx = pool.begin().await?;
        sqlx::query("DELETE FROM affectationfacturebande WHERE categorie='genetique' AND facture_id=?").bind(id).execute(&mut *tx).await?;
        for (b, p) in &parts {
            sqlx::query("INSERT INTO affectationfacturebande(categorie,facture_id,bande_id,automatique,part) VALUES('genetique',?,?,1,?)")
                .bind(id)
                .bind(b)
                .bind(p)
                .execute(&mut *tx)
                .await?;
        }
        // Aucune cochette encore en bande : la facture reste non affectée.
        if parts.is_empty() {
            sqlx::query("UPDATE achatgenetique SET bande_code=NULL WHERE id=?").bind(id).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        changed += u64::from(!parts.is_empty());
    }
    Ok(changed)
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
    hors_bande: &[i64],
) -> anyhow::Result<(Vec<Option<f64>>, Option<f64>)> {
    let Some(day) = date.and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()) else {
        return Ok((vec![None; bands.len()], None));
    };
    let espece = match stage {
        "gestation" | "lactation" | "sous_mere" | "truies" => Some("truie"),
        "ps" | "croissance" | "finition" => Some("porc"),
        _ => None,
    };
    let jour = day.format("%Y-%m-%d").to_string();
    // Aliment porcs sur le site de la machine à soupe : la soupe mélange les
    // aliments et sert toutes les cases, la part suit la soupe réellement
    // servie aux cases de chaque bande plutôt que son âge.
    if espece == Some("porc") {
        if let Some(parts) = parts_soupe(pool, bands, day, stage, sites).await? {
            return Ok((parts.into_iter().map(Some).collect(), None));
        }
    }
    // Bandes au stade de l'aliment (âge depuis la mise-bas, quelques jours
    // de consommation compris) : si au moins une des bandes choisies y est,
    // les autres ne mangent pas cet aliment et ont une part nulle.
    let schedule = crate::routes::load_band_schedule(pool).await?;
    let mut au_stade = Vec::new();
    let mut ages = Vec::new();
    for band in bands {
        let mb: Option<String> = sqlx::query_scalar("SELECT date_mb FROM bande WHERE id=?")
            .bind(band)
            .fetch_optional(pool)
            .await?
            .flatten();
        let age = mb
            .and_then(|d| chrono::NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok())
            .map(|d| (day - d).num_days());
        au_stade.push(mange_aliment(pool, stage, age, day, sites, schedule).await?);
        ages.push(age);
    }
    let filtre_stade = au_stade.iter().any(|x| *x);
    let sur_site = effectifs_sur_sites(pool, &jour, sites, espece).await?;
    let json = serde_json::to_string(sites)?;
    let mut poids = Vec::new();
    for (index, band) in bands.iter().enumerate() {
        if filtre_stade && !au_stade[index] {
            poids.push(0.0);
            continue;
        }
        // Bande suivie par ses entrées/sorties : ses animaux sur les sites
        // livrés. Sinon (mouvements non saisis) : truies rattachées à la bande,
        // ou effectif calculé d'après le cycle.
        let suivie: i64 = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM transfert t WHERE t.bande_id=?1 AND date(t.date)<=date(?2) AND (?3 IS NULL OR COALESCE(t.espece,'porc')=?3))",
        )
        .bind(band)
        .bind(&jour)
        .bind(espece)
        .fetch_one(pool)
        .await?;
        let n = if suivie == 1 {
            *sur_site.get(band).unwrap_or(&0)
        } else if espece == Some("truie") {
            sqlx::query_scalar(
                "SELECT COUNT(*) FROM truie t JOIN bande b ON b.code=t.bande_code WHERE b.id=?1 \
                 AND (t.reformee=0 OR (t.date_reforme IS NOT NULL AND date(t.date_reforme)>date(?2))) \
                 AND (t.date_entree IS NULL OR date(t.date_entree)<=date(?2)) \
                 AND (json_array_length(?3)=0 OR t.salle_id IS NULL \
                      OR (SELECT s.site_id FROM salle s WHERE s.id=t.salle_id) IN (SELECT value FROM json_each(?3))) \
                 AND t.id NOT IN (SELECT value FROM json_each(?4))",
            )
            .bind(band)
            .bind(&jour)
            .bind(&json)
            .bind(serde_json::to_string(hors_bande)?)
            .fetch_one(pool)
            .await?
        } else {
            let (truies, porcs) = match crate::routes::charger_presence(pool, *band).await.map_err(|e| anyhow::anyhow!("{e:?}"))? {
                Some(p) => p.effectifs(day),
                None => (0, 0),
            };
            match espece {
                Some(_) => porcs,
                None => truies + porcs,
            }
        };
        // Porcs : un gros porc mange plus qu'un jeune.
        poids.push(if espece == Some("porc") { n as f64 * consommation_jour(ages[index]) } else { n as f64 });
    }
    // Chaque truie hors bande compte comme une truie d'une bande.
    let total: f64 = poids.iter().sum::<f64>() + hors_bande.len() as f64;
    Ok(if total > 0.0 {
        (poids.iter().map(|p| Some(p / total)).collect(), (!hors_bande.is_empty()).then(|| 1.0 / total))
    } else if filtre_stade {
        // Effectifs inconnus : parts égales entre les bandes au stade.
        let n = au_stade.iter().filter(|x| **x).count() as f64;
        (au_stade.iter().map(|x| Some(if *x { 1.0 / n } else { 0.0 })).collect(), None)
    } else {
        (vec![None; bands.len()], None)
    })
}

/// Une truie boit à peu près comme six kilos d'aliment de porc en demanderaient :
/// les porcs sont pesés par leur ration (`consommation_jour`), les truies par ce
/// repère. Seul le rapport entre les bandes compte.
const EAU_TRUIE: f64 = 6.0;

/// Répartit une facture d'eau entre les bandes présentes sur le site pendant la
/// période consommée, selon les animaux présents relevés chaque semaine.
pub async fn repartir_eau(pool: &SqlitePool, id: i64) -> anyhow::Result<()> {
    let Some((debut, fin, site)): Option<(String, String, Option<i64>)> =
        sqlx::query_as("SELECT periode_debut,periode_fin,site_id FROM achateau WHERE id=?")
            .bind(id)
            .fetch_optional(pool)
            .await?
    else {
        return Ok(());
    };
    let debut = chrono::NaiveDate::parse_from_str(&debut, "%Y-%m-%d")?;
    let fin = chrono::NaiveDate::parse_from_str(&fin, "%Y-%m-%d")?;
    let sites: Vec<i64> = site.into_iter().collect();
    let json = serde_json::to_string(&sites)?;
    let schedule = crate::routes::load_band_schedule(pool).await?;
    // Une bande sans mouvement saisi est encore là où elle est née : sur le
    // site des maternités, quel que soit le site où elle est partie ensuite.
    let naissage: Vec<i64> = sqlx::query_scalar(
        "SELECT DISTINCT site_id FROM salle WHERE lower(COALESCE(type,'')) LIKE 'mater%' OR lower(nom) LIKE 'mater%'",
    )
    .fetch_all(pool)
    .await?;
    let nait_ici = sites.is_empty() || sites.iter().any(|s| naissage.contains(s));
    let mut poids: std::collections::BTreeMap<i64, f64> = Default::default();
    let mut day = debut;
    while day <= fin {
        let jour = day.format("%Y-%m-%d").to_string();
        let mut bands = cycle_present(pool, &jour, &sites, "tous").await?;
        if !naissage.is_empty() {
            let sans_mouvement: Vec<(i64, Option<String>)> = sqlx::query_as(
                "SELECT b.id,b.date_mb FROM bande b WHERE NOT EXISTS(SELECT 1 FROM transfert t WHERE t.bande_id=b.id AND date(t.date)<=date(?))",
            )
            .bind(&jour)
            .fetch_all(pool)
            .await?;
            for (band, mb) in sans_mouvement {
                bands.retain(|b| *b != band);
                let age = mb
                    .and_then(|d| chrono::NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok())
                    .map(|d| (day - d).num_days());
                if nait_ici && age.is_some_and(|a| (-schedule.gestation..schedule.departure).contains(&a)) {
                    bands.push(band);
                }
            }
        }
        let truies = effectifs_sur_sites(pool, &jour, &sites, Some("truie")).await?;
        let porcs = effectifs_sur_sites(pool, &jour, &sites, Some("porc")).await?;
        for band in bands {
            let (mb, suivi_truies, suivi_porcs): (Option<String>, i64, i64) = sqlx::query_as(
                "SELECT date_mb,\
                 EXISTS(SELECT 1 FROM transfert t WHERE t.bande_id=b.id AND date(t.date)<=date(?2) AND COALESCE(t.espece,'porc')='truie'),\
                 EXISTS(SELECT 1 FROM transfert t WHERE t.bande_id=b.id AND date(t.date)<=date(?2) AND COALESCE(t.espece,'porc')='porc') \
                 FROM bande b WHERE b.id=?1",
            )
            .bind(band)
            .bind(&jour)
            .fetch_one(pool)
            .await?;
            let age = mb
                .and_then(|d| chrono::NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok())
                .map(|d| (day - d).num_days());
            let nb_truies: i64 = if suivi_truies == 1 {
                *truies.get(&band).unwrap_or(&0)
            } else {
                sqlx::query_scalar(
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
                .await?
            };
            let nb_porcs: i64 = if suivi_porcs == 1 {
                *porcs.get(&band).unwrap_or(&0)
            } else if age.is_some_and(|a| (0..schedule.departure).contains(&a)) {
                match crate::routes::charger_presence(pool, band).await.map_err(|e| anyhow::anyhow!("{e:?}"))? {
                    Some(p) => p.effectifs(day).1,
                    None => 0,
                }
            } else {
                0
            };
            let p = nb_truies as f64 * EAU_TRUIE + nb_porcs as f64 * consommation_jour(age);
            if p > 0.0 {
                *poids.entry(band).or_default() += p;
            }
        }
        day += chrono::Duration::days(7);
    }
    let total: f64 = poids.values().sum();
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM affectationeau WHERE facture_id=?").bind(id).execute(&mut *tx).await?;
    for (band, p) in poids {
        sqlx::query("INSERT INTO affectationeau(facture_id,bande_id,part) VALUES(?,?,?)")
            .bind(id)
            .bind(band)
            .bind(p / total)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Toutes les factures d'eau : les mouvements saisis après coup sont repris.
pub async fn repartir_eau_toutes(pool: &SqlitePool) -> anyhow::Result<()> {
    let ids: Vec<i64> = sqlx::query_scalar("SELECT id FROM achateau").fetch_all(pool).await?;
    for id in ids {
        repartir_eau(pool, id).await?;
    }
    Ok(())
}

/// La bande mange-t-elle cet aliment ? Au stade, oui ; les porcs restés après
/// l'âge de départ mangent encore la finition. Croissance et finition : une
/// bande à l'autre de ces deux stades mange aussi celui-ci quand le sien n'est
/// pas livré sur ces sites (15 jours autour), le site n'ayant que celui-là.
async fn mange_aliment(
    pool: &SqlitePool,
    stage: &str,
    age: Option<i64>,
    day: chrono::NaiveDate,
    sites: &[i64],
    schedule: crate::routes::BandSchedule,
) -> anyhow::Result<bool> {
    let Some(a) = age.map(|a| a + JOURS_CONSOMMATION) else { return Ok(false) };
    if stage_bounds(stage, schedule).is_none() {
        return Ok(false);
    }
    if stage_matches(stage, a, schedule) || (stage == "finition" && a >= schedule.finishing_feed) {
        return Ok(true);
    }
    // Site nourri à la soupe : la machine mélange les aliments pour toutes
    // les bandes en croissance ou finition.
    if matches!(stage, "croissance" | "finition")
        && a >= schedule.transfer_finishing
        && sites.len() == 1
        && site_soupe(pool, day).await? == Some(sites[0])
    {
        return Ok(true);
    }
    let propre = match stage {
        "croissance" if a >= schedule.finishing_feed => "finition",
        "finition" if stage_matches("croissance", a, schedule) => "croissance",
        _ => return Ok(false),
    };
    Ok(!aliment_livre_autour(pool, propre, day, sites).await?)
}

/// Aliment mangé par jour et par porc selon l'âge (jours depuis la naissance),
/// courbe usuelle du sevrage à l'abattage ; sert seulement à peser les bandes
/// entre elles. Âge inconnu : valeur moyenne.
pub(crate) fn consommation_jour(age: Option<i64>) -> f64 {
    const COURBE: [(f64, f64); 7] = [(21.0, 0.2), (42.0, 0.7), (70.0, 1.5), (100.0, 2.2), (130.0, 2.6), (160.0, 2.9), (190.0, 3.0)];
    let Some(a) = age.map(|a| a as f64) else { return 2.0 };
    if a <= COURBE[0].0 {
        return COURBE[0].1;
    }
    for w in COURBE.windows(2) {
        let ((a0, c0), (a1, c1)) = (w[0], w[1]);
        if a <= a1 {
            return c0 + (c1 - c0) * (a - a0) / (a1 - a0);
        }
    }
    COURBE[COURBE.len() - 1].1
}

/// Jours autour d'une livraison où l'aliment d'un autre stade compte comme
/// disponible sur le site.
const JOURS_AUTRE_ALIMENT: i64 = 15;

/// Un aliment de ce stade a-t-il été livré sur ces sites (tous si aucun) dans
/// les 15 jours autour de cette date ?
async fn aliment_livre_autour(pool: &SqlitePool, stage: &str, day: chrono::NaiveDate, sites: &[i64]) -> anyhow::Result<bool> {
    type Livraison = (Option<String>, Option<String>, Option<String>, Option<String>);
    let lignes: Vec<Livraison> = sqlx::query_as(
        "SELECT stade_aliment,produit,sites_json,site FROM livraisonaliment \
         WHERE date(COALESCE(NULLIF(trim(date_reference),''),trim(date))) BETWEEN date(?1,?2) AND date(?1,?3)",
    )
    .bind(day.format("%Y-%m-%d").to_string())
    .bind(format!("-{JOURS_AUTRE_ALIMENT} day"))
    .bind(format!("+{JOURS_AUTRE_ALIMENT} day"))
    .fetch_all(pool)
    .await?;
    for (stade, produit, brut, site) in lignes {
        let stade = stade.unwrap_or_else(|| "auto".into());
        let s = if stade == "auto" { feed_stage(produit.as_deref().unwrap_or_default()) } else { stade.as_str() };
        if s != stage {
            continue;
        }
        let ses_sites = selected_sites(pool, brut.as_deref().unwrap_or("[]"), site.as_deref()).await?;
        if sites.is_empty() || ses_sites.iter().any(|x| sites.contains(x)) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Numéros de vanne d'une case (« 13-14-15 », « 42 »).
fn vannes_de_case(brut: &str) -> Vec<i64> {
    brut.split(|c: char| !c.is_ascii_digit()).filter_map(|v| v.parse().ok()).collect()
}

/// Cases ayant un numéro de vanne : (case, site, vannes).
async fn cases_a_vanne(pool: &SqlitePool) -> anyhow::Result<Vec<(i64, i64, String)>> {
    Ok(sqlx::query_as(
        "SELECT c.id,s.site_id,c.num_vanne FROM casesalle c JOIN salle s ON s.id=c.salle_id WHERE COALESCE(trim(c.num_vanne),'')<>''",
    )
    .fetch_all(pool)
    .await?)
}

/// Site de la machine à soupe : celui dont les cases couvrent le plus de
/// vannes servies (aucun en cas d'égalité ou sans vanne reconnue).
fn site_des_vannes(cases: &[(i64, i64, String)], vannes: &std::collections::HashSet<i64>) -> Option<i64> {
    let mut couvertes: std::collections::HashMap<i64, std::collections::HashSet<i64>> = Default::default();
    for (_, site, brut) in cases {
        for v in vannes_de_case(brut) {
            if vannes.contains(&v) {
                couvertes.entry(*site).or_default().insert(v);
            }
        }
    }
    let meilleur = couvertes.values().map(|v| v.len()).max().unwrap_or(0);
    let machine: Vec<i64> = couvertes.iter().filter(|(_, v)| v.len() == meilleur).map(|(s, _)| *s).collect();
    (meilleur > 0 && machine.len() == 1).then(|| machine[0])
}

/// Site nourri par la machine à soupe dans les 15 jours suivant cette date.
async fn site_soupe(pool: &SqlitePool, day: chrono::NaiveDate) -> anyhow::Result<Option<i64>> {
    let table: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='soupe_distribution'")
        .fetch_one(pool)
        .await?;
    if table == 0 {
        return Ok(None);
    }
    let vannes: Vec<i64> = sqlx::query_scalar(
        "SELECT DISTINCT vanne FROM soupe_distribution WHERE jour>=?1 AND jour<date(?1,?2) AND distribue>0",
    )
    .bind(day.format("%Y-%m-%d").to_string())
    .bind(format!("+{JOURS_AUTRE_ALIMENT} day"))
    .fetch_all(pool)
    .await?;
    if vannes.is_empty() {
        return Ok(None);
    }
    Ok(site_des_vannes(&cases_a_vanne(pool).await?, &vannes.into_iter().collect()))
}

/// Jours de soupe pris en compte au plus après une livraison.
const JOURS_SOUPE_MAX: i64 = 30;

/// Part de chaque bande d'après la soupe servie à ses cases, de la livraison à
/// la livraison suivante du même stade sur le site de la machine à soupe
/// (30 jours au plus). Chaque vanne est partagée entre les animaux présents
/// dans ses cases ce jour-là (toutes bandes et truies comprises) ; seules les
/// parts des bandes choisies sont gardées puis ramenées à 100 %. Aucune part
/// (None) hors du site de la machine ou sans soupe servie à ces bandes.
async fn parts_soupe(
    pool: &SqlitePool,
    bands: &[i64],
    day: chrono::NaiveDate,
    stage: &str,
    sites: &[i64],
) -> anyhow::Result<Option<Vec<f64>>> {
    if bands.is_empty() || sites.len() != 1 {
        return Ok(None);
    }
    let table: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='soupe_distribution'")
        .fetch_one(pool)
        .await?;
    if table == 0 {
        return Ok(None);
    }
    let debut = day.format("%Y-%m-%d").to_string();
    let aujourd_hui = chrono::Local::now().date_naive();
    let mut fin = (day + chrono::Duration::days(JOURS_SOUPE_MAX)).min(aujourd_hui + chrono::Duration::days(1));
    // Livraison suivante du même stade sur ce site : la soupe d'après la mange.
    type Suivante = (Option<String>, Option<String>, Option<String>, Option<String>, Option<String>);
    let suivantes: Vec<Suivante> = sqlx::query_as(
        "SELECT date(COALESCE(NULLIF(trim(date_reference),''),trim(date))) AS d,stade_aliment,produit,sites_json,site FROM livraisonaliment \
         WHERE date(COALESCE(NULLIF(trim(date_reference),''),trim(date)))>date(?1) ORDER BY d",
    )
    .bind(&debut)
    .fetch_all(pool)
    .await?;
    for (date, stade, produit, brut, site) in suivantes {
        let Some(d) = date.and_then(|d| chrono::NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok()) else { continue };
        if d >= fin {
            break;
        }
        let stade = stade.unwrap_or_else(|| "auto".into());
        let s = if stade == "auto" { feed_stage(produit.as_deref().unwrap_or_default()) } else { stade.as_str() };
        if s == stage && selected_sites(pool, brut.as_deref().unwrap_or("[]"), site.as_deref()).await?.contains(&sites[0]) {
            fin = d;
            break;
        }
    }
    let fin = fin.format("%Y-%m-%d").to_string();
    let servi: Vec<(String, i64, f64)> = sqlx::query_as(
        "SELECT jour,vanne,CAST(SUM(distribue) AS REAL) FROM soupe_distribution WHERE jour>=?1 AND jour<?2 AND distribue>0 GROUP BY jour,vanne ORDER BY jour",
    )
    .bind(&debut)
    .bind(&fin)
    .fetch_all(pool)
    .await?;
    if servi.is_empty() {
        return Ok(None);
    }
    let vannes_servies: std::collections::HashSet<i64> = servi.iter().map(|(_, v, _)| *v).collect();
    let cases = cases_a_vanne(pool).await?;
    if site_des_vannes(&cases, &vannes_servies) != Some(sites[0]) {
        return Ok(None);
    }
    let mut cases_de_vanne: std::collections::HashMap<i64, Vec<i64>> = Default::default();
    for (id, site, brut) in &cases {
        if *site == sites[0] {
            for v in vannes_de_case(brut) {
                cases_de_vanne.entry(v).or_default().push(*id);
            }
        }
    }
    // Truies en place (elles mangent aussi aux vannes partagées) : bande -1.
    let truies: Vec<(i64, i64)> = sqlx::query_as(
        "SELECT case_id,COUNT(*) FROM truie WHERE reformee=0 AND case_id IS NOT NULL GROUP BY case_id",
    )
    .fetch_all(pool)
    .await?;
    let mut poids = vec![0.0; bands.len()];
    let mut jour_charge = String::new();
    let mut presents: std::collections::HashMap<i64, Vec<(i64, i64)>> = Default::default();
    for (jour, vanne, kg) in servi {
        let Some(ids) = cases_de_vanne.get(&vanne) else { continue };
        if jour != jour_charge {
            // Porcs de chaque bande dans chaque case ce jour-là (entrées/sorties).
            let lignes: Vec<(i64, i64, i64)> = sqlx::query_as(
                r#"WITH m AS (
SELECT t.case_dest_id AS c,t.bande_id AS b,t.nombre AS n FROM transfert t WHERE COALESCE(t.espece,'porc')='porc' AND t.case_dest_id IS NOT NULL AND date(t.date)<=date(?1)
UNION ALL SELECT t.case_source_id,t.bande_id,-t.nombre FROM transfert t WHERE COALESCE(t.espece,'porc')='porc' AND t.case_source_id IS NOT NULL AND date(t.date)<=date(?1)
UNION ALL SELECT d.case_id,b.id,-d.nombre FROM declarationmort d JOIN bande b ON b.code=d.bande_code WHERE d.case_id IS NOT NULL AND date(d.date)<=date(?1)
) SELECT c,COALESCE(b,0),CAST(SUM(COALESCE(n,0)) AS INTEGER) FROM m GROUP BY c,b HAVING SUM(COALESCE(n,0))>0"#,
            )
            .bind(&jour)
            .fetch_all(pool)
            .await?;
            presents.clear();
            for (case, bande, n) in lignes {
                presents.entry(case).or_default().push((bande, n));
            }
            for (case, n) in &truies {
                presents.entry(*case).or_default().push((-1, *n));
            }
            jour_charge = jour.clone();
        }
        let animaux: Vec<(i64, i64)> = ids.iter().flat_map(|c| presents.get(c).cloned().unwrap_or_default()).collect();
        let total: i64 = animaux.iter().map(|(_, n)| n).sum();
        if total <= 0 {
            continue;
        }
        for (index, band) in bands.iter().enumerate() {
            let n: i64 = animaux.iter().filter(|(b, _)| b == band).map(|(_, n)| n).sum();
            poids[index] += kg * n as f64 / total as f64;
        }
    }
    let somme: f64 = poids.iter().sum();
    Ok((somme > 0.0).then(|| poids.iter().map(|p| p / somme).collect()))
}

/// Bandes au stade de l'aliment sur les sites livrés, et texte d'alerte quand
/// une bande choisie n'y est pas (page Économique).
pub async fn controle_stade_aliment(
    pool: &SqlitePool,
    date: &str,
    sites: &[i64],
    stade: &str,
    produit: &str,
    choisies: &[i64],
) -> anyhow::Result<(Vec<i64>, Option<String>)> {
    let stage = if stade == "auto" { feed_stage(produit) } else { stade };
    let schedule = crate::routes::load_band_schedule(pool).await?;
    if sites.is_empty() || stage_bounds(stage, schedule).is_none() {
        return Ok((vec![], None));
    }
    let au_stade = cycle_present(pool, date, sites, stage).await?;
    let hors: Vec<i64> = choisies.iter().copied().filter(|b| !au_stade.contains(b)).collect();
    if hors.is_empty() || au_stade.is_empty() {
        return Ok((au_stade, None));
    }
    let code = |id: i64| async move {
        sqlx::query_scalar::<_, String>("SELECT code FROM bande WHERE id=?").bind(id).fetch_optional(pool).await
    };
    let mut hors_codes = Vec::new();
    for b in &hors {
        hors_codes.push(code(*b).await?.unwrap_or_else(|| format!("#{b}")));
    }
    let mut bons = Vec::new();
    for b in &au_stade {
        bons.push(code(*b).await?.unwrap_or_else(|| format!("#{b}")));
    }
    let nom = match stage {
        "gestation" => "gestante",
        "lactation" => "maternité",
        "sous_mere" => "sous la mère",
        "ps" => "post-sevrage",
        other => other,
    };
    Ok((
        au_stade,
        Some(format!(
            "À vérifier : {} {} pas en {nom} à cette date (part nulle si une bande cochée l’est). Au stade sur ce site : {}.",
            hors_codes.join(", "),
            if hors_codes.len() > 1 { "ne sont" } else { "n’est" },
            bons.join(", ")
        )),
    ))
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
        let mut tx = pool.begin().await?;
        sqlx::query("DELETE FROM affectationfacturebande WHERE categorie=? AND facture_id=? AND automatique=1").bind(category).bind(id).execute(&mut *tx).await?;
        for band in bands {
            count+=sqlx::query("INSERT OR IGNORE INTO affectationfacturebande(categorie,facture_id,bande_id,automatique) VALUES(?,?,?,1)").bind(category).bind(id).bind(band).execute(&mut *tx).await?.rows_affected();
        }
        tx.commit().await?;
        if category == "aliment" {
            repartir_aliment(pool, id).await?;
        }
    }
    if category == "aliment" {
        // Factures partagées à la main entre plusieurs bandes : le choix des
        // bandes reste celui de l'éleveur, seule la part suit la présence.
        let partagees: Vec<i64> = sqlx::query_scalar(
            "SELECT x.id FROM livraisonaliment x \
             WHERE ((SELECT COUNT(*) FROM affectationfacturebande a WHERE a.categorie='aliment' AND a.facture_id=x.id)>1 \
             AND EXISTS(SELECT 1 FROM affectationfacturebande a WHERE a.categorie='aliment' AND a.facture_id=x.id AND a.automatique=0)) \
             OR EXISTS(SELECT 1 FROM partattente p WHERE p.facture_id=x.id)",
        )
        .fetch_all(pool)
        .await?;
        for id in partagees {
            repartir_aliment(pool, id).await?;
        }
    }
    Ok(count)
}

/// Jours pendant lesquels une facture d'aliment gestante peut encore prendre
/// les truies hors bande : au-delà, on ne sait plus lesquelles l'ont mangé.
const JOURS_ATTENTE: i64 = 30;

/// Recalcule la part de chaque bande d'une livraison d'aliment (bandes
/// choisies à la main ou proposées) selon les animaux présents sur les
/// sites livrés à la date de livraison. Aliment gestante : les truies hors
/// bande présentes ont aussi leur part, en attente jusqu'à leur mise en bande,
/// puis comptée dans cette bande.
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
        "SELECT bande_id FROM affectationfacturebande WHERE categorie='aliment' AND facture_id=? AND attente=0 ORDER BY id",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    let jour = date
        .as_deref()
        .and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok());
    // Truies hors bande : celles déjà retenues pour cette facture, sinon
    // celles présentes à la livraison (facture récente seulement).
    let mut hors: Vec<i64> = sqlx::query_scalar("SELECT truie_id FROM partattente WHERE facture_id=? ORDER BY truie_id")
        .bind(id)
        .fetch_all(pool)
        .await?;
    if stage != "gestation" {
        hors.clear();
    } else if hors.is_empty() {
        let recente = jour.is_some_and(|j| (chrono::Local::now().date_naive() - j).num_days() <= JOURS_ATTENTE);
        if let (true, Some(j)) = (recente, jour) {
            hors = sqlx::query_scalar(
                "SELECT t.id FROM truie t WHERE COALESCE(t.bande_code,'')='' \
                 AND (t.reformee=0 OR (t.date_reforme IS NOT NULL AND date(t.date_reforme)>date(?1))) \
                 AND (t.date_entree IS NULL OR date(t.date_entree)<=date(?1)) \
                 AND (json_array_length(?2)=0 OR t.salle_id IS NULL \
                      OR (SELECT s.site_id FROM salle s WHERE s.id=t.salle_id) IN (SELECT value FROM json_each(?2))) ORDER BY t.id",
            )
            .bind(j.format("%Y-%m-%d").to_string())
            .bind(serde_json::to_string(&sites)?)
            .fetch_all(pool)
            .await?;
        }
    }
    let (parts, part_truie) = if bands.len() > 1 || !hors.is_empty() {
        parts_presence(pool, &bands, date.as_deref(), stage, &sites, &hors).await?
    } else {
        (vec![None; bands.len()], None)
    };
    let mut tx = pool.begin().await?;
    for (band, part) in bands.iter().zip(&parts) {
        sqlx::query("UPDATE affectationfacturebande SET part=? WHERE categorie='aliment' AND facture_id=? AND bande_id=?")
            .bind(part)
            .bind(id)
            .bind(band)
            .execute(&mut *tx)
            .await?;
    }
    match part_truie {
        Some(part) => {
            sqlx::query("DELETE FROM partattente WHERE facture_id=? AND truie_id NOT IN (SELECT value FROM json_each(?))")
                .bind(id)
                .bind(serde_json::to_string(&hors)?)
                .execute(&mut *tx)
                .await?;
            for truie in &hors {
                sqlx::query("INSERT INTO partattente(facture_id,truie_id,part) VALUES(?,?,?) ON CONFLICT(facture_id,truie_id) DO UPDATE SET part=excluded.part")
                    .bind(id)
                    .bind(truie)
                    .bind(part)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        None => {
            sqlx::query("DELETE FROM partattente WHERE facture_id=?").bind(id).execute(&mut *tx).await?;
        }
    }
    // Truie mise en bande depuis : sa part va à cette bande, définitivement.
    sqlx::query(
        "UPDATE partattente SET bande_id=(SELECT b.id FROM truie t JOIN bande b ON b.code=t.bande_code WHERE t.id=partattente.truie_id ORDER BY b.active DESC,b.id DESC LIMIT 1) \
         WHERE facture_id=? AND bande_id IS NULL",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM affectationfacturebande WHERE categorie='aliment' AND facture_id=? AND attente=1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let rattachees: Vec<(i64, f64)> = sqlx::query_as(
        "SELECT bande_id,CAST(SUM(part) AS REAL) FROM partattente WHERE facture_id=? AND bande_id IS NOT NULL GROUP BY bande_id",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    for (band, part) in rattachees {
        if bands.contains(&band) {
            sqlx::query("UPDATE affectationfacturebande SET part=COALESCE(part,0)+? WHERE categorie='aliment' AND facture_id=? AND bande_id=?")
                .bind(part)
                .bind(id)
                .bind(band)
                .execute(&mut *tx)
                .await?;
        } else {
            sqlx::query("INSERT INTO affectationfacturebande(categorie,facture_id,bande_id,automatique,part,attente) VALUES('aliment',?,?,1,?,1)")
                .bind(id)
                .bind(band)
                .bind(part)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

/// Truies hors bande mises en bande depuis une facture d'aliment gestante :
/// leur part passe à leur bande.
pub async fn rattacher_attente(pool: &SqlitePool) -> anyhow::Result<()> {
    let factures: Vec<i64> = sqlx::query_scalar(
        "SELECT DISTINCT p.facture_id FROM partattente p JOIN truie t ON t.id=p.truie_id WHERE p.bande_id IS NULL AND COALESCE(t.bande_code,'')<>''",
    )
    .fetch_all(pool)
    .await?;
    for id in factures {
        repartir_aliment(pool, id).await?;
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
        sqlx::raw_sql("INSERT INTO site(id,code,nom) VALUES(1,'A','Site A'),(2,'B','Site B'); INSERT INTO bande(id,code,site,date_mb) VALUES(1,'GEST','A','2026-08-01'),(2,'LACT','A','2026-06-20'),(3,'PS','A','2026-05-15'),(4,'CROISS','A','2026-04-01'),(5,'FIN','A','2026-01-15'),(6,'AUTRESITE','B','2026-08-01'); \
            INSERT INTO livraisonaliment(id,date,sites_json,stade_aliment,produit) VALUES(90,'2026-06-25','[1]','auto','MULTI BE CROISSANCE'),(91,'2026-06-25','[1]','auto','MULTI BE FINITION');").execute(p).await?;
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
        sqlx::raw_sql(concat!(concat!(include_str!("../migrations/0041_part_attente.sql"), include_str!("../migrations/0049_facture_eau.sql")), "ALTER TABLE affectationfacturebande ADD COLUMN attente INTEGER NOT NULL DEFAULT 0;"))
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
        sqlx::raw_sql(concat!(include_str!("../migrations/0041_part_attente.sql"), include_str!("../migrations/0049_facture_eau.sql"))).execute(&p).await?;
        let _ = sqlx::raw_sql("ALTER TABLE affectationfacturebande ADD COLUMN attente INTEGER NOT NULL DEFAULT 0").execute(&p).await;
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
    async fn porcs_nes_sur_le_site_comptes_apres_sevrage() -> anyhow::Result<()> {
        let p = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await?;
        sqlx::raw_sql(include_str!("../migrations/0001_schema.sql")).execute(&p).await?;
        // Sevrage : 120 porcelets de la maternité (cases 1 et 2, nés sur place)
        // vers le post-sevrage (case 3) du même site, puis 10 vendus.
        sqlx::raw_sql("INSERT INTO site(id,code) VALUES(1,'S1'); INSERT INTO salle(id,site_id,nom) VALUES(1,1,'M'),(2,1,'PS'); \
            INSERT INTO casesalle(id,salle_id,nom) VALUES(1,1,'M1'),(2,1,'M2'),(3,2,'P1'); INSERT INTO bande(id,code) VALUES(1,'B1'); \
            INSERT INTO transfert(date,bande_id,nombre,salle_source_id,case_source_id,salle_dest_id,case_dest_id,espece) VALUES('2026-09-01',1,60,1,1,2,3,'porc'),('2026-09-01',1,60,1,2,2,3,'porc'); \
            INSERT INTO transfert(date,bande_id,nombre,salle_source_id,case_source_id,espece) VALUES('2026-10-01',1,10,2,3,'porc');").execute(&p).await?;
        let e = effectifs_sur_sites(&p, "2026-10-02", &[1], Some("porc")).await?;
        assert_eq!(e.get(&1), Some(&110));
        assert_eq!(present(&p, "2026-10-02", &[1]).await?, vec![1]);
        Ok(())
    }

    #[tokio::test]
    async fn aliment_finition_seulement_aux_bandes_en_finition() -> anyhow::Result<()> {
        let p = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await?;
        sqlx::raw_sql(include_str!("../migrations/0001_schema.sql")).execute(&p).await?;
        sqlx::raw_sql(concat!(include_str!("../migrations/0041_part_attente.sql"), include_str!("../migrations/0049_facture_eau.sql"))).execute(&p).await?;
        let _ = sqlx::raw_sql("ALTER TABLE affectationfacturebande ADD COLUMN attente INTEGER NOT NULL DEFAULT 0").execute(&p).await;
        // Livraison du 2026-10-27. B1 : 200 j (finition), 100 porcs ; B2 : 111 j (croissance), 300 porcs.
        sqlx::raw_sql("INSERT INTO site(id,code) VALUES(1,'S1'); INSERT INTO salle(id,site_id,nom) VALUES(1,1,'E'); \
            INSERT INTO bande(id,code,date_mb) VALUES(1,'B1','2026-04-10'),(2,'B2','2026-07-08'); \
            INSERT INTO transfert(date,bande_id,nombre,salle_dest_id,espece) VALUES('2026-09-01',1,100,1,'porc'),('2026-09-20',2,300,1,'porc'); \
            INSERT INTO livraisonaliment(id,date,montant_ht,sites_json,stade_aliment,produit) VALUES(9,'2026-10-27',1000,'[1]','auto','MULTI BE FINITION'); \
            INSERT INTO affectationfacturebande(categorie,facture_id,bande_id,automatique) VALUES('aliment',9,1,0),('aliment',9,2,0);").execute(&p).await?;
        // Site sans aliment croissance : B2 mange la finition livrée, chaque
        // porc pesé selon son âge (B1 200 j, B2 111 j).
        repartir_aliment(&p, 9).await?;
        let parts: Vec<f64> = sqlx::query_scalar("SELECT part FROM affectationfacturebande WHERE facture_id=9 ORDER BY bande_id").fetch_all(&p).await?;
        let (b1, b2) = (100.0 * consommation_jour(Some(200)), 300.0 * consommation_jour(Some(111)));
        assert!((parts[0] - b1 / (b1 + b2)).abs() < 1e-9 && (parts[1] - b2 / (b1 + b2)).abs() < 1e-9, "{parts:?}");
        assert!((consommation_jour(Some(200)) - 3.0).abs() < 1e-9 && (consommation_jour(Some(115)) - 2.4).abs() < 1e-9);
        // Croissance livrée au site 10 jours avant : B2 mange la sienne.
        sqlx::raw_sql("INSERT INTO livraisonaliment(id,date,montant_ht,sites_json,stade_aliment,produit) VALUES(8,'2026-10-17',500,'[1]','auto','MULTI BE CROISSANCE');").execute(&p).await?;
        repartir_aliment(&p, 9).await?;
        let parts: Vec<Option<f64>> = sqlx::query_scalar("SELECT part FROM affectationfacturebande WHERE facture_id=9 ORDER BY bande_id").fetch_all(&p).await?;
        assert_eq!(parts, vec![Some(1.0), Some(0.0)]);
        // Alerte : B2 cochée n'est pas en finition, B1 l'est.
        let (au_stade, alerte) = controle_stade_aliment(&p, "2026-10-27", &[1], "auto", "MULTI BE FINITION", &[1, 2]).await?;
        assert_eq!(au_stade, vec![1]);
        let alerte = alerte.unwrap_or_default();
        assert!(alerte.contains("B2 n’est pas en finition") && alerte.contains("Au stade sur ce site : B1"), "{alerte}");
        Ok(())
    }

    #[tokio::test]
    async fn aliment_soupe_reparti_selon_la_soupe_servie() -> anyhow::Result<()> {
        let p = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await?;
        sqlx::raw_sql(include_str!("../migrations/0001_schema.sql")).execute(&p).await?;
        sqlx::raw_sql(include_str!("../migrations/0024_soupe.sql")).execute(&p).await?;
        sqlx::raw_sql(concat!(include_str!("../migrations/0041_part_attente.sql"), include_str!("../migrations/0049_facture_eau.sql"))).execute(&p).await?;
        let _ = sqlx::raw_sql("ALTER TABLE affectationfacturebande ADD COLUMN attente INTEGER NOT NULL DEFAULT 0").execute(&p).await;
        // Site 1 (machine à soupe) : B1 200 j, 100 porcs case vannes 1-2 ;
        // B2 111 j, 300 porcs case vanne 3. Site 2 : une case vanne 3 (autre site).
        sqlx::raw_sql("INSERT INTO site(id,code) VALUES(1,'S1'),(2,'S2'); INSERT INTO salle(id,site_id,nom) VALUES(1,1,'E'),(2,2,'F'); \
            INSERT INTO casesalle(id,salle_id,nom,num_vanne) VALUES(1,1,'C1','1-2'),(2,1,'C2','3'),(3,2,'C3','3'); \
            INSERT INTO bande(id,code,date_mb) VALUES(1,'B1','2026-04-10'),(2,'B2','2026-07-08'); \
            INSERT INTO transfert(date,bande_id,nombre,salle_dest_id,case_dest_id,espece) VALUES('2026-09-01',1,100,1,1,'porc'),('2026-09-20',2,300,1,2,'porc'); \
            INSERT INTO soupe_distribution(ts,jour,formule,vanne,distribue) VALUES \
              (1,'2026-10-27',3,1,100),(1,'2026-10-27',3,2,100),(1,'2026-10-27',3,3,600), \
              (2,'2026-10-28',3,1,100),(2,'2026-10-28',3,2,100),(2,'2026-10-28',3,3,600),(2,'2026-10-28',3,3,-50), \
              (3,'2026-10-30',3,1,5000); \
            INSERT INTO livraisonaliment(id,date,montant_ht,sites_json,stade_aliment,produit) VALUES(9,'2026-10-27',1000,'[1]','auto','MULTI BE FINITION'),(10,'2026-10-30',1000,'[1]','finition','FINITION'); \
            INSERT INTO affectationfacturebande(categorie,facture_id,bande_id,automatique) VALUES('aliment',9,1,0),('aliment',9,2,0);").execute(&p).await?;
        // Site à soupe : B2 (croissance) mange aussi la finition et est proposée.
        assert_eq!(cycle_present(&p, "2026-10-27", &[1], "finition").await?, vec![1, 2]);
        // Soupe du 27 au 29 seulement (la livraison du 30 prend la suite) : 400 kg pour B1, 1 200 pour B2.
        repartir_aliment(&p, 9).await?;
        let parts: Vec<f64> = sqlx::query_scalar("SELECT part FROM affectationfacturebande WHERE facture_id=9 ORDER BY bande_id").fetch_all(&p).await?;
        assert!((parts[0] - 0.25).abs() < 1e-9 && (parts[1] - 0.75).abs() < 1e-9, "{parts:?}");
        // Livraison au site 2 (pas la machine) : présence et stade comme avant.
        sqlx::raw_sql("UPDATE livraisonaliment SET sites_json='[2]' WHERE id=9; \
            INSERT INTO transfert(date,bande_id,nombre,salle_dest_id,case_dest_id,espece) VALUES('2026-09-20',1,50,2,3,'porc'),('2026-09-20',2,50,2,3,'porc'); \
            INSERT INTO livraisonaliment(id,date,montant_ht,sites_json,stade_aliment,produit) VALUES(11,'2026-10-20',500,'[2]','croissance','CROISSANCE');").execute(&p).await?;
        repartir_aliment(&p, 9).await?;
        let parts: Vec<Option<f64>> = sqlx::query_scalar("SELECT part FROM affectationfacturebande WHERE facture_id=9 ORDER BY bande_id").fetch_all(&p).await?;
        assert_eq!(parts, vec![Some(1.0), Some(0.0)]);
        Ok(())
    }

    #[tokio::test]
    async fn cochettes_payees_par_la_bande_de_leur_premiere_ia() -> anyhow::Result<()> {
        let p = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await?;
        sqlx::raw_sql(include_str!("../migrations/0001_schema.sql")).execute(&p).await?;
        let _ = sqlx::raw_sql("ALTER TABLE affectationfacturebande ADD COLUMN attente INTEGER NOT NULL DEFAULT 0").execute(&p).await;
        let _ = sqlx::raw_sql("ALTER TABLE achatgenetique ADD COLUMN toutes_bandes INTEGER NOT NULL DEFAULT 0").execute(&p).await;
        // Facture de 4 cochettes le 2026-03-10 : entrées le 03-05 (3) et le 03-20 (1),
        // une autre truie entrée bien plus tôt. Première IA : 2 en B1, 1 en B2
        // (puis une IA en B1 ensuite, sans effet), 1 pas encore inséminée.
        sqlx::raw_sql("INSERT INTO bande(id,code) VALUES(1,'B1'),(2,'B2'); \
            INSERT INTO truie(id,num_travail,date_entree,reformee) VALUES(1,'C1','2026-03-05',0),(2,'C2','2026-03-05',0),(3,'C3','2026-03-05',0),(4,'C4','2026-03-20',0),(5,'V1','2025-01-01',0); \
            INSERT INTO evenement(type,date,truie_id,bande_id) VALUES('ia','2026-04-01',1,1),('ia','2026-04-01',2,1),('ia','2026-04-22',3,2),('ia','2026-05-13',3,1),('ia','2026-04-01',5,2); \
            INSERT INTO achatgenetique(id,date,designation,nb_animaux,montant_ht,bande_code) VALUES(1,'2026-03-10','4 cochettes',4,1600,'B2'),(2,'2026-03-10','AVOIR — 4 cochettes',-4,-1600,'B2'),(3,'2026-03-10','1 verrat',1,700,'B2');").execute(&p).await?;
        assert_eq!(repartir_cochettes(&p).await?, 2);
        let parts: Vec<(i64, i64, f64)> = sqlx::query_as("SELECT facture_id,bande_id,part FROM affectationfacturebande WHERE categorie='genetique' ORDER BY facture_id,bande_id").fetch_all(&p).await?;
        assert_eq!(parts, vec![(1, 1, 0.5), (1, 2, 0.25), (2, 1, 0.5), (2, 2, 0.25)]);
        // Deuxième passage : rien ne change. C4 inséminée en B2 : sa part y va.
        assert_eq!(repartir_cochettes(&p).await?, 0);
        sqlx::raw_sql("INSERT INTO evenement(type,date,truie_id,bande_id) VALUES('ia','2026-05-13',4,2);").execute(&p).await?;
        repartir_cochettes(&p).await?;
        let parts: Vec<f64> = sqlx::query_scalar("SELECT part FROM affectationfacturebande WHERE categorie='genetique' AND facture_id=1 ORDER BY bande_id").fetch_all(&p).await?;
        assert_eq!(parts, vec![0.5, 0.5]);
        // Vérifiée à la main : on n'y touche plus.
        sqlx::raw_sql("INSERT INTO affectationfacturecontrole(categorie,facture_id,verrou_manuel) VALUES('genetique',1,1); DELETE FROM affectationfacturebande WHERE facture_id=1 AND bande_id=1;").execute(&p).await?;
        repartir_cochettes(&p).await?;
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM affectationfacturebande WHERE categorie='genetique' AND facture_id=1").fetch_one(&p).await?;
        assert_eq!(n, 1);
        Ok(())
    }

    #[tokio::test]
    async fn truies_hors_bande_en_attente_puis_dans_leur_bande() -> anyhow::Result<()> {
        let p = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await?;
        sqlx::raw_sql(include_str!("../migrations/0001_schema.sql")).execute(&p).await?;
        sqlx::raw_sql(concat!(include_str!("../migrations/0041_part_attente.sql"), include_str!("../migrations/0049_facture_eau.sql"))).execute(&p).await?;
        let _ = sqlx::raw_sql("ALTER TABLE affectationfacturebande ADD COLUMN attente INTEGER NOT NULL DEFAULT 0").execute(&p).await;
        let j = |n: i64| (chrono::Local::now().date_naive() + chrono::Duration::days(n)).to_string();
        // B1 en gestation : 3 truies ; 1 truie hors bande sur le site ; 1 hors bande arrivée après la livraison.
        sqlx::query("INSERT INTO site(id,code) VALUES(1,'S1'); INSERT INTO salle(id,site_id,nom) VALUES(1,1,'G')").execute(&p).await?;
        sqlx::query("INSERT INTO bande(id,code,date_mb) VALUES(1,'B1',?),(2,'B2',?)").bind(j(60)).bind(j(100)).execute(&p).await?;
        sqlx::query("INSERT INTO truie(id,num_travail,statut,rang,reformee,mere_cochette,bande_code,date_entree,salle_id) VALUES \
            (1,'T1','active',2,0,0,'B1',NULL,1),(2,'T2','active',2,0,0,'B1',NULL,1),(3,'T3','active',2,0,0,'B1',NULL,1),\
            (4,'H4','active',0,0,0,NULL,?1,1),(5,'H5','active',0,0,0,NULL,?2,1)").bind(j(-20)).bind(j(-1)).execute(&p).await?;
        sqlx::query("INSERT INTO livraisonaliment(id,date,montant_ht,sites_json,stade_aliment,produit) VALUES(7,?,800,'[1]','auto','GESTA PLUS'); \
            INSERT INTO affectationfacturebande(categorie,facture_id,bande_id,automatique) VALUES('aliment',7,1,0)").bind(j(-5)).execute(&p).await?;
        repartir_aliment(&p, 7).await?;
        let parts: Vec<(i64, Option<f64>)> = sqlx::query_as("SELECT bande_id,part FROM affectationfacturebande WHERE facture_id=7 ORDER BY bande_id").fetch_all(&p).await?;
        assert_eq!(parts, vec![(1, Some(0.75))]);
        let attente: Vec<(i64, f64, Option<i64>)> = sqlx::query_as("SELECT truie_id,part,bande_id FROM partattente WHERE facture_id=7").fetch_all(&p).await?;
        assert_eq!(attente, vec![(4, 0.25, None)]);
        // H4 mise en bande B2 : sa part va à B2 ; plus tard dans B1, elle reste à B2.
        sqlx::query("UPDATE truie SET bande_code='B2' WHERE id=4").execute(&p).await?;
        rattacher_attente(&p).await?;
        let parts: Vec<(i64, Option<f64>, i64)> = sqlx::query_as("SELECT bande_id,part,attente FROM affectationfacturebande WHERE facture_id=7 ORDER BY bande_id").fetch_all(&p).await?;
        assert_eq!(parts, vec![(1, Some(0.75), 0), (2, Some(0.25), 1)]);
        sqlx::query("UPDATE truie SET bande_code='B1' WHERE id=4").execute(&p).await?;
        repartir_aliment(&p, 7).await?;
        let parts: Vec<(i64, Option<f64>)> = sqlx::query_as("SELECT bande_id,part FROM affectationfacturebande WHERE facture_id=7 ORDER BY bande_id").fetch_all(&p).await?;
        assert_eq!(parts, vec![(1, Some(0.75)), (2, Some(0.25))]);
        Ok(())
    }

    #[tokio::test]
    async fn aliment_truies_reparti_selon_les_truies_de_la_bande() -> anyhow::Result<()> {
        let p = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await?;
        sqlx::raw_sql(include_str!("../migrations/0001_schema.sql")).execute(&p).await?;
        sqlx::raw_sql(concat!(include_str!("../migrations/0041_part_attente.sql"), include_str!("../migrations/0049_facture_eau.sql"))).execute(&p).await?;
        let _ = sqlx::raw_sql("ALTER TABLE affectationfacturebande ADD COLUMN attente INTEGER NOT NULL DEFAULT 0").execute(&p).await;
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
