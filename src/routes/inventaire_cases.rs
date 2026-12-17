//! Inventaire tournant des animaux (avec l'option « Inventaire tournant ») :
//! chaque jour, une ou quelques cases où le logiciel attend des animaux sont
//! à compter — celles comptées il y a le plus longtemps d'abord. On note
//! combien de truies (et cochettes), de verrats, de porcelets sous la mère et
//! de porcs on trouve. Les porcs comptés remplacent l'effectif de la case
//! (comme « Inventaire de case ») ; un écart de truies ou de porcelets se
//! vérifie sur la fiche de la salle, animal par animal.

use super::*;

pub(super) const CLE_CASES_PAR_JOUR: &str = "inventaire_tournant_cases_par_jour";

/// Nombre de cases à compter par jour (1 par défaut, 0 = aucune).
pub(super) async fn cases_par_jour(pool: &SqlitePool) -> i64 {
    sqlx::query_scalar::<_, Option<String>>("SELECT valeur FROM parametre WHERE cle=?")
        .bind(CLE_CASES_PAR_JOUR)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
        .flatten()
        .and_then(|v| v.trim().parse::<i64>().ok())
        .unwrap_or(1)
        .clamp(0, 20)
}

/// Ce que le logiciel attend dans une case le jour `date`.
#[derive(Debug, PartialEq)]
pub(super) struct Attendu {
    pub truies: i64,
    pub verrats: i64,
    pub porcelets: i64,
    /// `None` : salle de truies ou de verrats, les porcs ne s'y comptent pas.
    pub porcs: Option<i64>,
    pub stade: &'static str,
}

impl Attendu {
    fn total(&self) -> i64 {
        self.truies + self.verrats + self.porcelets + self.porcs.unwrap_or(0)
    }
}

pub(super) async fn attendu_case(pool: &SqlitePool, case_id: i64, date: &str) -> AppResult<Attendu> {
    let (salle, type_salle): (String, String) = sqlx::query_as(
        "SELECT s.nom, COALESCE(s.type,'') FROM casesalle c JOIN salle s ON s.id=c.salle_id WHERE c.id=?",
    )
    .bind(case_id)
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound)?;
    let (_, stade) = super::salles::stade(&type_salle, &salle);
    let truies: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM truie t WHERE t.case_id=?2 AND (t.date_entree IS NULL OR t.date_entree<=?1) \
         AND NOT ((t.reformee=1 OR t.statut IN ('reformee','morte')) AND COALESCE(t.date_reforme,'')<=?1)",
    )
    .bind(date)
    .bind(case_id)
    .fetch_one(pool)
    .await?;
    let verrats: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM verrat v WHERE v.case_id=?2 AND (v.actif=1 OR COALESCE(v.date_sortie,'')>?1) \
         AND (v.date_entree IS NULL OR v.date_entree<=?1)",
    )
    .bind(date)
    .bind(case_id)
    .fetch_one(pool)
    .await?;
    // Porcelets sous la mère des truies de la case (même calcul que la
    // feuille d'inventaire : nés vifs, adoptions, pertes).
    let porcelets: i64 = sqlx::query_scalar(
        "SELECT CAST(COALESCE(SUM(MAX(0, COALESCE(e.nes_vifs,0) \
           + COALESCE((SELECT SUM(a.nombre) FROM adoptionporcelet a WHERE a.destination_id=e.id AND a.date<=?1),0) \
           - COALESCE((SELECT SUM(a.nombre) FROM adoptionporcelet a WHERE a.source_id=e.id AND a.date<=?1),0) \
           - COALESCE((SELECT SUM(p.nb) FROM perteporcelet p WHERE p.date<=?1 AND (p.evenement_id=e.id \
               OR (p.evenement_id IS NULL AND p.truie_id=e.truie_id AND p.date>=e.date))),0))),0) AS INTEGER) \
         FROM evenement e JOIN truie t ON t.id=e.truie_id \
         WHERE t.case_id=?2 AND e.type='mise_bas' AND e.date<=?1 \
           AND NOT EXISTS (SELECT 1 FROM evenement x WHERE x.truie_id=e.truie_id AND x.type IN ('sevrage','mise_bas') \
                           AND x.id<>e.id AND x.date>=e.date AND x.date<=?1)",
    )
    .bind(date)
    .bind(case_id)
    .fetch_one(pool)
    .await?;
    let porcs = if matches!(stade, "Maternité" | "Gestante" | "Verraterie") {
        None
    } else {
        Some(super::inventaire::porcs_case_au(pool, case_id, date).await?)
    };
    Ok(Attendu { truies, verrats, porcelets, porcs, stade })
}

/// Cases à compter le jour `date` (vide si l'option est coupée).
pub(super) async fn du_jour(pool: &SqlitePool, date: &str) -> AppResult<Vec<Value>> {
    if !module_actif(pool, super::inventaire_tournant::CLE_MODULE, false).await? {
        return Ok(Vec::new());
    }
    let voulu = cases_par_jour(pool).await;
    let deja: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM inventairetournantcase WHERE date=?")
        .bind(date)
        .fetch_one(pool)
        .await?;
    if deja < voulu {
        choisir(pool, date, voulu - deja).await?;
    }
    lignes(pool, date).await
}

/// Ajoute jusqu'à `n` cases où des animaux sont attendus, comptées il y a
/// le plus longtemps d'abord (jamais comptées en premier, dans l'ordre des
/// salles). Renvoie le nombre ajouté.
async fn choisir(pool: &SqlitePool, date: &str, n: i64) -> AppResult<usize> {
    let cases: Vec<(i64, String, String)> = sqlx::query_as(
        "SELECT c.id, \
           COALESCE((SELECT MAX(substr(i.fait_le,1,10)) FROM inventairetournantcase i WHERE i.case_id=c.id AND i.fait_le IS NOT NULL),''), \
           COALESCE((SELECT MAX(i.date) FROM inventairetournantcase i WHERE i.case_id=c.id),'') \
         FROM casesalle c JOIN salle s ON s.id=c.salle_id \
         WHERE c.id NOT IN (SELECT case_id FROM inventairetournantcase WHERE date=?1) \
           AND COALESCE((SELECT MAX(substr(i.fait_le,1,10)) FROM inventairetournantcase i WHERE i.case_id=c.id AND i.fait_le IS NOT NULL),'') \
               <= date(?1, printf('-%d days', ?2)) \
         ORDER BY 2, 3, s.site_id, s.ordre, s.nom, c.id",
    )
    .bind(date)
    .bind(super::inventaire_tournant::delai_jours(pool).await)
    .fetch_all(pool)
    .await?;
    let mut ajoutes = 0usize;
    for (case_id, _, _) in cases {
        if ajoutes as i64 >= n {
            break;
        }
        if attendu_case(pool, case_id, date).await?.total() <= 0 {
            continue;
        }
        sqlx::query("INSERT OR IGNORE INTO inventairetournantcase(date,case_id) VALUES(?,?)")
            .bind(date)
            .bind(case_id)
            .execute(pool)
            .await?;
        ajoutes += 1;
    }
    Ok(ajoutes)
}

fn ecart(attendu: Option<i64>, compte: Option<i64>) -> Option<String> {
    match (attendu, compte) {
        (Some(a), Some(c)) if a != c => Some(if c > a { format!("+{}", c - a) } else { format!("{}", c - a) }),
        _ => None,
    }
}

async fn lignes(pool: &SqlitePool, date: &str) -> AppResult<Vec<Value>> {
    #[allow(clippy::type_complexity)]
    let rangs: Vec<(i64, i64, String, i64, String, [Option<i64>; 8], i64, Option<String>)> = sqlx::query_as::<_, (i64, i64, String, i64, String, Option<i64>, Option<i64>, Option<i64>, Option<i64>, Option<i64>, Option<i64>, Option<i64>, Option<i64>, i64, Option<String>)>(
        "SELECT i.id, c.id, c.nom, s.id, s.nom, i.truies_attendu, i.truies, i.verrats_attendu, i.verrats, \
           i.porcelets_attendu, i.porcelets, i.porcs_attendu, i.porcs, i.porcs_corriges, i.fait_le \
         FROM inventairetournantcase i JOIN casesalle c ON c.id=i.case_id JOIN salle s ON s.id=c.salle_id \
         WHERE i.date=? ORDER BY i.id",
    )
    .bind(date)
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|r| (r.0, r.1, r.2, r.3, r.4, [r.5, r.6, r.7, r.8, r.9, r.10, r.11, r.12], r.13, r.14))
    .collect();
    let mut sortie = Vec::new();
    for (id, case_id, case, salle_id, salle, v, corriges, fait_le) in rangs {
        let lieu = if case.trim().eq_ignore_ascii_case(salle.trim()) {
            salle.clone()
        } else if case.trim().starts_with(|c: char| c.is_ascii_digit()) {
            format!("{salle} · case {}", case.trim())
        } else {
            format!("{salle} · {case}")
        };
        let fait = fait_le.is_some();
        let mut champs = Vec::new();
        let mut a_verifier = false;
        if fait {
            for (cle, libelle, att, cpt) in [
                ("truies", "truies", v[0], v[1]),
                ("verrats", "verrats", v[2], v[3]),
                ("porcelets", "porcelets", v[4], v[5]),
                ("porcs", "porcs", v[6], v[7]),
            ] {
                if cpt.is_none() {
                    continue;
                }
                let e = ecart(att, cpt);
                if e.is_some() && cle != "porcs" {
                    a_verifier = true;
                }
                champs.push(json!({"cle": cle, "libelle": libelle, "attendu": att, "compte": cpt, "ecart": e}));
            }
        } else {
            let a = attendu_case(pool, case_id, date).await?;
            if a.truies > 0 || matches!(a.stade, "Gestante" | "Maternité") {
                champs.push(json!({"cle": "truies", "libelle": "truies", "attendu": a.truies}));
            }
            if a.verrats > 0 || a.stade == "Verraterie" {
                champs.push(json!({"cle": "verrats", "libelle": "verrats", "attendu": a.verrats}));
            }
            if a.porcelets > 0 || a.stade == "Maternité" {
                champs.push(json!({"cle": "porcelets", "libelle": "porcelets", "attendu": a.porcelets}));
            }
            if let Some(p) = a.porcs {
                champs.push(json!({"cle": "porcs", "libelle": "porcs", "attendu": p}));
            }
        }
        sortie.push(json!({
            "id": id, "case_id": case_id, "salle_id": salle_id, "lieu": lieu, "fait": fait,
            "champs": champs, "porcs_corriges": corriges == 1, "a_verifier": a_verifier,
        }));
    }
    Ok(sortie)
}

/// Comptage d'une case : `None` = pas compté. Les porcs comptés différents
/// de l'attendu remplacent l'effectif de la case.
#[allow(clippy::too_many_arguments)]
pub(super) async fn compter(
    pool: &SqlitePool,
    ligne: i64,
    truies: Option<i64>,
    verrats: Option<i64>,
    porcelets: Option<i64>,
    porcs: Option<i64>,
    qui: &str,
    identifiant: &str,
) -> AppResult<()> {
    let valeurs = [truies, verrats, porcelets, porcs];
    if valeurs.iter().all(Option::is_none) {
        return Err(AppError::Invalid("Indiquez au moins un nombre d’animaux comptés (0 si la case est vide)".into()));
    }
    if valeurs.iter().flatten().any(|n| *n < 0) {
        return Err(AppError::Invalid("Nombre d’animaux invalide".into()));
    }
    let case_id: i64 = sqlx::query_scalar("SELECT case_id FROM inventairetournantcase WHERE id=?")
        .bind(ligne)
        .fetch_optional(pool)
        .await?
        .ok_or(AppError::NotFound)?;
    let aujourd_hui = today_iso();
    let a = attendu_case(pool, case_id, &aujourd_hui).await?;
    let corriger = matches!((a.porcs, porcs), (Some(att), Some(cpt)) if att != cpt);
    let maintenant = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    if corriger {
        sqlx::query("DELETE FROM inventairecase WHERE case_id=? AND date=?")
            .bind(case_id)
            .bind(&aujourd_hui)
            .execute(&mut *tx)
            .await?;
        sqlx::query("INSERT INTO inventairecase(case_id,date,nombre,note,cree_par,dernier_transfert_id) VALUES(?,?,?,?,?,(SELECT MAX(id) FROM transfert))")
            .bind(case_id)
            .bind(&aujourd_hui)
            .bind(porcs)
            .bind(format!("Inventaire tournant par {qui} : {} → {}", a.porcs.unwrap_or(0), porcs.unwrap_or(0)))
            .bind(identifiant)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query(
        "UPDATE inventairetournantcase SET truies_attendu=?, truies=?, verrats_attendu=?, verrats=?, porcelets_attendu=?, porcelets=?, \
         porcs_attendu=?, porcs=?, porcs_corriges=?, fait_le=?, par=? WHERE id=?",
    )
    .bind(truies.map(|_| a.truies))
    .bind(truies)
    .bind(verrats.map(|_| a.verrats))
    .bind(verrats)
    .bind(porcelets.map(|_| a.porcelets))
    .bind(porcelets)
    .bind(porcs.and(a.porcs))
    .bind(porcs.filter(|_| a.porcs.is_some()))
    .bind(corriger as i64)
    .bind(&maintenant)
    .bind(qui)
    .bind(ligne)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// « Compter une autre case » : une case de plus pour aujourd'hui.
pub(super) async fn encore(pool: &SqlitePool, date: &str) -> AppResult<()> {
    if choisir(pool, date, 1).await? == 0 {
        let delai = super::inventaire_tournant::delai_jours(pool).await;
        return Err(AppError::Invalid(format!("Toutes les cases avec des animaux ont été comptées il y a moins de {delai} jours ou sont déjà prévues aujourd’hui (délai réglable dans Paramètres)")));
    }
    Ok(())
}

fn retour(form: &HashMap<String, String>) -> &'static str {
    if form.get("retour").map(String::as_str) == Some("accueil") { "/" } else { "/stock#inventaire-du-jour" }
}

fn nombre(form: &HashMap<String, String>, cle: &str) -> AppResult<Option<i64>> {
    match form.get(cle).map(|v| v.trim()).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(texte) => texte
            .parse::<i64>()
            .ok()
            .filter(|n| *n >= 0)
            .map(Some)
            .ok_or_else(|| AppError::Invalid(format!("Nombre d’animaux invalide : « {texte} »"))),
    }
}

pub(super) async fn enregistrer(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    compter(
        &state.pool,
        id,
        nombre(&form, "truies")?,
        nombre(&form, "verrats")?,
        nombre(&form, "porcelets")?,
        nombre(&form, "porcs")?,
        &session.nom,
        &session.identifiant,
    )
    .await?;
    db::journal(&state.pool, &session.nom, "compter", "inventaire tournant case", &id.to_string(), "/stock").await;
    Ok(Redirect::to(retour(&form)).into_response())
}

pub(super) async fn encore_route(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    encore(&state.pool, &today_iso()).await?;
    Ok(Redirect::to(retour(&form)).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn base() -> SqlitePool {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::raw_sql(concat!(
            "CREATE TABLE parametre(cle TEXT PRIMARY KEY, valeur TEXT);
             CREATE TABLE salle(id INTEGER PRIMARY KEY, site_id INTEGER, nom TEXT, type TEXT, ordre INTEGER);
             CREATE TABLE casesalle(id INTEGER PRIMARY KEY, salle_id INTEGER, nom TEXT);
             CREATE TABLE truie(id INTEGER PRIMARY KEY, num_travail TEXT, rang INTEGER, statut TEXT,
               reformee INTEGER DEFAULT 0, date_reforme TEXT, date_entree TEXT, salle_id INTEGER, case_id INTEGER);
             CREATE TABLE verrat(id INTEGER PRIMARY KEY, code TEXT, actif INTEGER, case_id INTEGER, date_entree TEXT, date_sortie TEXT);
             CREATE TABLE evenement(id INTEGER PRIMARY KEY, type TEXT, date TEXT, truie_id INTEGER, bande_id INTEGER, nes_vifs INTEGER);
             CREATE TABLE adoptionporcelet(id INTEGER PRIMARY KEY, date TEXT, source_id INTEGER, destination_id INTEGER, nombre INTEGER);
             CREATE TABLE perteporcelet(id INTEGER PRIMARY KEY, truie_id INTEGER, bande_id INTEGER, nb INTEGER, date TEXT, evenement_id INTEGER);
             CREATE TABLE inventairecase(id INTEGER PRIMARY KEY, case_id INTEGER, date TEXT, nombre INTEGER, note TEXT, cree_par TEXT, dernier_transfert_id INTEGER);
             CREATE TABLE transfert(id INTEGER PRIMARY KEY, date TEXT, espece TEXT, bande_id INTEGER, case_source_id INTEGER, case_dest_id INTEGER, nombre INTEGER);
             CREATE TABLE sortienourrice(transfert_id INTEGER);
             CREATE TABLE declarationmort(id INTEGER PRIMARY KEY, case_id INTEGER, date TEXT, nombre INTEGER);
             INSERT INTO salle VALUES(1,1,'Verraterie','verraterie',0),(2,1,'Mater 1','maternite',1),(3,1,'Engraissement 1','engraissement',2);
             INSERT INTO casesalle VALUES(10,1,'Case V'),(20,2,'20'),(21,2,'21'),(30,3,'Engraissement 1');
             INSERT INTO truie VALUES(1,'500711',3,'active',0,NULL,'2025-01-01',2,20);
             INSERT INTO verrat VALUES(1,'PIE',1,10,NULL,NULL);
             INSERT INTO evenement VALUES(1,'mise_bas','2026-10-01',1,7,12);
             INSERT INTO perteporcelet VALUES(1,1,7,1,'2026-10-03',1);
             INSERT INTO transfert VALUES(1,'2026-08-01','porc',7,NULL,30,100);
             INSERT INTO declarationmort VALUES(1,30,'2026-09-01',4);",
            include_str!("../../migrations/0044_inventaire_cases.sql"),
        ))
        .execute(&pool)
        .await
        .unwrap();
        pool
    }

    #[tokio::test]
    async fn une_case_par_jour_truies_porcelets_et_porcs() {
        let pool = base().await;
        let jour = today_iso();
        // Ce que le logiciel attend dans la case 20 : 1 truie, 11 porcelets.
        let a = attendu_case(&pool, 20, &jour).await.unwrap();
        assert_eq!((a.truies, a.verrats, a.porcelets, a.porcs), (1, 0, 11, None));
        assert_eq!(attendu_case(&pool, 30, &jour).await.unwrap().porcs, Some(96));

        // Option coupée : rien. Coupée → allumée : une case (la verraterie,
        // première salle), la case 21 vide n'est jamais proposée.
        assert!(du_jour(&pool, &jour).await.unwrap().is_empty());
        sqlx::query("INSERT INTO parametre VALUES('module_inventaire_tournant','1'),('inventaire_tournant_cases_par_jour','5')").execute(&pool).await.unwrap();
        let liste = du_jour(&pool, &jour).await.unwrap();
        let lieux: Vec<&str> = liste.iter().filter_map(|l| l["lieu"].as_str()).collect();
        assert_eq!(lieux, vec!["Verraterie · Case V", "Mater 1 · case 20", "Engraissement 1"]);
        assert!(encore(&pool, &jour).await.is_err());

        // Case 20 : 1 truie, 10 porcelets trouvés → écart −1 à vérifier.
        let c20 = &liste[1];
        let cles: Vec<&str> = c20["champs"].as_array().unwrap().iter().filter_map(|c| c["cle"].as_str()).collect();
        assert_eq!(cles, vec!["truies", "porcelets"]);
        compter(&pool, c20["id"].as_i64().unwrap(), Some(1), None, Some(10), None, "Test", "test").await.unwrap();
        // Engraissement : 90 porcs au lieu de 96 → effectif de la case corrigé.
        compter(&pool, liste[2]["id"].as_i64().unwrap(), None, None, None, Some(90), "Test", "test").await.unwrap();
        assert_eq!(attendu_case(&pool, 30, &jour).await.unwrap().porcs, Some(90));
        let liste = du_jour(&pool, &jour).await.unwrap();
        assert_eq!(liste[1]["fait"], true);
        assert_eq!(liste[1]["a_verifier"], true);
        assert_eq!(liste[1]["champs"][1]["ecart"], "-1");
        assert_eq!(liste[1]["champs"][0]["ecart"], Value::Null);
        assert_eq!(liste[2]["porcs_corriges"], true);
        assert_eq!(liste[2]["champs"][0]["ecart"], "-6");
        // Rien de saisi : refusé.
        assert!(compter(&pool, liste[0]["id"].as_i64().unwrap(), None, None, None, None, "Test", "test").await.is_err());

        // Délai de 30 jours : les cases comptées ne reviennent pas avant.
        sqlx::query("UPDATE inventairetournantcase SET fait_le=date||' 09:00:00' WHERE fait_le IS NOT NULL").execute(&pool).await.unwrap();
        let j = chrono::NaiveDate::parse_from_str(&jour, "%Y-%m-%d").unwrap();
        let plus = |n: i64| (j + chrono::Duration::days(n)).format("%Y-%m-%d").to_string();
        let lieux = |l: &Vec<Value>| l.iter().filter_map(|x| x["lieu"].as_str().map(str::to_string)).collect::<Vec<_>>();
        // Le lendemain : seule la verraterie (pas comptée) revient.
        assert_eq!(lieux(&du_jour(&pool, &plus(1)).await.unwrap()), vec!["Verraterie · Case V"]);
        assert_eq!(lieux(&du_jour(&pool, &plus(30)).await.unwrap()).len(), 3);
    }
}
