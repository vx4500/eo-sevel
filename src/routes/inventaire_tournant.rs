//! Inventaire tournant (option « Inventaire tournant » dans Paramètres →
//! modules) : chaque jour, le logiciel choisit un ou quelques produits en
//! stock à compter (pharmacie, aliments en sac, asséchant…) — ceux comptés
//! il y a le plus longtemps, jamais comptés d'abord. Le choix du jour est gardé : compter un produit ne fait
//! pas apparaître le suivant avant le lendemain. La quantité comptée remplace
//! le stock et l'écart part en mouvement « inventaire », comme l'import CSV.

use super::*;

pub(super) const CLE_MODULE: &str = "module_inventaire_tournant";
pub(super) const CLE_PAR_JOUR: &str = "inventaire_tournant_par_jour";
pub(super) const CLE_DELAI: &str = "inventaire_tournant_delai_jours";

/// Catégories des produits en stock : code, libellé, icône.
pub(super) const CATEGORIES: [(&str, &str, &str); 4] = [
    ("pharmacie", "Pharmacie", "💊"),
    ("aliment", "Aliment en sac", "🌾"),
    ("hygiene", "Hygiène, asséchant", "🧴"),
    ("autre", "Autre", "📦"),
];

/// Icône SQL d'après `p.categorie`.
const ICONE_SQL: &str = "CASE p.categorie WHEN 'aliment' THEN '🌾' WHEN 'hygiene' THEN '🧴' WHEN 'autre' THEN '📦' ELSE '💊' END";

pub(super) fn categories_json() -> Value {
    Value::Array(CATEGORIES.iter().map(|(code, libelle, icone)| json!({"code": code, "libelle": libelle, "icone": icone})).collect())
}

/// Catégorie reçue d'un formulaire (pharmacie si inconnue).
pub(super) fn categorie_valide(code: Option<&str>) -> &'static str {
    let code = code.unwrap_or("").trim();
    CATEGORIES.iter().find(|(c, _, _)| *c == code).map(|(c, _, _)| *c).unwrap_or("pharmacie")
}

/// Poids d'un sac lu dans le nom de l'aliment : « PREM'BABY (20) » → 20 kg.
pub(super) fn kg_du_nom(nom: &str) -> Option<f64> {
    let mut reste = nom;
    while let Some(debut) = reste.find('(') {
        let apres = &reste[debut + 1..];
        if let Some(fin) = apres.find(')') {
            let dedans = apres[..fin].trim();
            if !dedans.is_empty() && dedans.len() <= 3 && dedans.chars().all(|c| c.is_ascii_digit()) {
                let kg: f64 = dedans.parse().ok()?;
                if (5.0..=100.0).contains(&kg) {
                    return Some(kg);
                }
            }
            reste = &apres[fin + 1..];
        } else {
            break;
        }
    }
    None
}

/// Reprend en entrées de stock les livraisons d'aliment en sac arrivées
/// depuis que le produit est suivi (une seule fois par livraison).
pub(super) async fn sacs_livres(pool: &SqlitePool) -> AppResult<usize> {
    #[allow(clippy::type_complexity)]
    let livraisons: Vec<(i64, Option<String>, Option<String>, f64, i64, String, f64)> = sqlx::query_as(
        "SELECT l.id, l.date, l.fournisseur, CAST(l.tonnage AS REAL), p.id, p.produit, CAST(p.kg_par_sac AS REAL) \
         FROM livraisonaliment l JOIN produitpharmacie p \
           ON lower(trim(l.produit))=lower(trim(COALESCE(p.livraison_nom,p.produit))) \
         WHERE p.livraison_depuis_id IS NOT NULL AND l.id>p.livraison_depuis_id \
           AND p.kg_par_sac>0 AND l.tonnage>0 \
           AND NOT EXISTS(SELECT 1 FROM mouvementpharmacie m WHERE m.livraison_id=l.id) \
         ORDER BY l.id",
    )
    .fetch_all(pool)
    .await?;
    if livraisons.is_empty() {
        return Ok(0);
    }
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let mut faites = 0;
    for (livraison, date, fournisseur, tonnes, produit_id, produit, kg) in livraisons {
        let deja: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mouvementpharmacie WHERE livraison_id=?")
            .bind(livraison)
            .fetch_one(&mut *tx)
            .await?;
        if deja > 0 {
            continue;
        }
        let sacs = (tonnes * 1000.0 / kg * 10.0).round() / 10.0;
        let date = date.unwrap_or_else(today_iso);
        let note = match fournisseur.filter(|f| !f.trim().is_empty()) {
            Some(f) => format!("Livraison d’aliment {f} : {} t en sacs de {} kg", quantite(tonnes), quantite(kg)),
            None => format!("Livraison d’aliment : {} t en sacs de {} kg", quantite(tonnes), quantite(kg)),
        };
        sqlx::query("INSERT INTO mouvementpharmacie(produit,date,type,quantite,note,livraison_id) VALUES(?,?,'entree',?,?,?)")
            .bind(&produit)
            .bind(&date)
            .bind(sacs)
            .bind(note)
            .bind(livraison)
            .execute(&mut *tx)
            .await?;
        sqlx::query("UPDATE produitpharmacie SET stock_actuel=COALESCE(stock_actuel,0)+?, maj=CURRENT_TIMESTAMP WHERE id=?")
            .bind(sacs)
            .bind(produit_id)
            .execute(&mut *tx)
            .await?;
        faites += 1;
    }
    tx.commit().await?;
    Ok(faites)
}

/// Aliments livrés en sacs (12 derniers mois) dont le stock n'est pas
/// encore suivi, avec leur dernière livraison.
pub(super) async fn sacs_a_suivre(pool: &SqlitePool) -> AppResult<Vec<Value>> {
    let livraisons: Vec<(String, Option<String>, f64)> = sqlx::query_as(
        "SELECT trim(produit), date, CAST(COALESCE(tonnage,0) AS REAL) FROM livraisonaliment \
         WHERE produit IS NOT NULL AND trim(produit)<>'' AND date>=date('now','localtime','-365 days') \
         ORDER BY date DESC, id DESC",
    )
    .fetch_all(pool)
    .await?;
    let suivis: Vec<String> = sqlx::query_scalar(
        "SELECT lower(trim(COALESCE(livraison_nom,produit))) FROM produitpharmacie WHERE livraison_depuis_id IS NOT NULL \
         UNION SELECT lower(trim(produit)) FROM produitpharmacie WHERE livraison_depuis_id IS NOT NULL",
    )
    .fetch_all(pool)
    .await?;
    let mut vus: Vec<String> = Vec::new();
    let mut liste = Vec::new();
    for (nom, date, tonnes) in livraisons {
        let cle = nom.to_lowercase();
        if vus.contains(&cle) || suivis.contains(&cle) {
            continue;
        }
        vus.push(cle);
        if let Some(kg) = kg_du_nom(&nom) {
            let sacs = (tonnes * 1000.0 / kg * 10.0).round() / 10.0;
            liste.push(json!({"nom": nom, "kg": quantite(kg), "date": date, "sacs": quantite(sacs)}));
        }
    }
    Ok(liste)
}

/// Avec l'inventaire tournant, tous les aliments livrés en sacs dans
/// l'année entrent d'eux-mêmes dans les produits en stock à compter.
async fn suivre_les_sacs(pool: &SqlitePool) -> AppResult<()> {
    for sac in sacs_a_suivre(pool).await? {
        if let Some(nom) = sac["nom"].as_str() {
            suivre(pool, nom).await?;
        }
    }
    Ok(())
}

/// Commence à suivre le stock d'un aliment livré en sacs : produit
/// « Aliment en sac » compté en sacs ; les livraisons suivantes s'ajoutent
/// toutes seules.
pub(super) async fn suivre(pool: &SqlitePool, nom: &str) -> AppResult<()> {
    let nom = nom.split_whitespace().collect::<Vec<_>>().join(" ");
    let kg = kg_du_nom(&nom).ok_or_else(|| AppError::Invalid("Poids du sac introuvable dans le nom de l’aliment".into()))?;
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let depuis: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(id),0) FROM livraisonaliment").fetch_one(&mut *tx).await?;
    let existe: Option<i64> = sqlx::query_scalar("SELECT id FROM produitpharmacie WHERE lower(trim(produit))=lower(?) OR lower(trim(livraison_nom))=lower(?) LIMIT 1")
        .bind(&nom)
        .bind(&nom)
        .fetch_optional(&mut *tx)
        .await?;
    match existe {
        Some(id) => {
            sqlx::query("UPDATE produitpharmacie SET categorie=CASE WHEN categorie='pharmacie' THEN 'aliment' ELSE categorie END, kg_par_sac=COALESCE(kg_par_sac,?), livraison_nom=COALESCE(livraison_nom,?), livraison_depuis_id=COALESCE(livraison_depuis_id,?), maj=CURRENT_TIMESTAMP WHERE id=?")
                .bind(kg)
                .bind(&nom)
                .bind(depuis)
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        None => {
            sqlx::query("INSERT INTO produitpharmacie(produit,stock_actuel,unite,categorie,kg_par_sac,livraison_nom,livraison_depuis_id,maj) VALUES(?,0,'sacs','aliment',?,?,?,CURRENT_TIMESTAMP)")
                .bind(&nom)
                .bind(kg)
                .bind(&nom)
                .bind(depuis)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

/// Jours minimum entre deux comptages d'un même produit ou d'une même case
/// (30 par défaut, 0 à 365).
pub(super) async fn delai_jours(pool: &SqlitePool) -> i64 {
    sqlx::query_scalar::<_, Option<String>>("SELECT valeur FROM parametre WHERE cle=?")
        .bind(CLE_DELAI)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
        .flatten()
        .and_then(|v| v.trim().parse::<i64>().ok())
        .unwrap_or(30)
        .clamp(0, 365)
}

/// Nombre de produits à compter par jour (1 par défaut, 1 à 20).
pub(super) async fn par_jour(pool: &SqlitePool) -> i64 {
    sqlx::query_scalar::<_, Option<String>>("SELECT valeur FROM parametre WHERE cle=?")
        .bind(CLE_PAR_JOUR)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
        .flatten()
        .and_then(|v| v.trim().parse::<i64>().ok())
        .unwrap_or(1)
        .clamp(1, 20)
}

/// Quantité lisible : « 55 », « 2,5 ».
fn quantite(n: f64) -> String {
    let arrondi = (n * 1000.0).round() / 1000.0;
    let texte = format!("{arrondi}");
    texte.replace('.', ",")
}

/// Produits à compter le jour `date` (vide si l'option est coupée).
pub(super) async fn du_jour(pool: &SqlitePool, date: &str) -> AppResult<Vec<Value>> {
    if !module_actif(pool, CLE_MODULE, false).await? {
        return Ok(Vec::new());
    }
    suivre_les_sacs(pool).await?;
    sacs_livres(pool).await?;
    let voulu = par_jour(pool).await;
    let deja: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM inventairetournant WHERE date=?")
        .bind(date)
        .fetch_one(pool)
        .await?;
    if deja < voulu {
        choisir(pool, date, voulu - deja).await?;
    }
    lignes_du_jour(pool, date).await
}

/// Ajoute au jour `date` jusqu'à `n` produits pas encore prévus ce jour-là,
/// comptés il y a le plus longtemps d'abord. Renvoie le nombre ajouté.
async fn choisir(pool: &SqlitePool, date: &str, n: i64) -> AppResult<usize> {
        // Dernier comptage connu : inventaire tournant, ou mouvement
        // « inventaire » (import CSV, saisie pharmacie).
        // Un produit compté il y a moins de `delai` jours attend son tour.
        let delai = delai_jours(pool).await;
        let choisis: Vec<i64> = sqlx::query_scalar(
            "SELECT id FROM (SELECT p.id, p.produit, \
               max(COALESCE((SELECT MAX(substr(i.fait_le,1,10)) FROM inventairetournant i WHERE i.produit_id=p.id AND i.fait_le IS NOT NULL),''), \
                   COALESCE((SELECT MAX(substr(m.date,1,10)) FROM mouvementpharmacie m WHERE m.produit=p.produit AND m.type='inventaire'),'')) AS dernier, \
               COALESCE((SELECT MAX(i.date) FROM inventairetournant i WHERE i.produit_id=p.id),'') AS prevu \
             FROM produitpharmacie p \
             WHERE p.id NOT IN (SELECT produit_id FROM inventairetournant WHERE date=?1)) \
             WHERE dernier <= date(?1, printf('-%d days', ?3)) \
             ORDER BY dernier, prevu, produit, id \
             LIMIT ?2",
        )
        .bind(date)
        .bind(n)
        .bind(delai)
        .fetch_all(pool)
        .await?;
        for id in &choisis {
            sqlx::query("INSERT OR IGNORE INTO inventairetournant(date,produit_id) VALUES(?,?)")
                .bind(date)
                .bind(id)
                .execute(pool)
                .await?;
        }
        Ok(choisis.len())
}

async fn lignes_du_jour(pool: &SqlitePool, date: &str) -> AppResult<Vec<Value>> {
    #[allow(clippy::type_complexity)]
    let lignes: Vec<(i64, i64, String, f64, Option<String>, Option<f64>, Option<f64>, String)> = sqlx::query_as(&format!(
        "SELECT i.id, p.id, p.produit, CAST(COALESCE(p.stock_actuel,0) AS REAL), p.unite, i.attendu, i.compte, {ICONE_SQL} \
         FROM inventairetournant i JOIN produitpharmacie p ON p.id=i.produit_id \
         WHERE i.date=? ORDER BY i.id"
    ))
    .bind(date)
    .fetch_all(pool)
    .await?;
    Ok(lignes
        .into_iter()
        .map(|(id, produit_id, produit, stock, unite, attendu, compte, icone)| {
            let ecart = match (attendu, compte) {
                (Some(a), Some(c)) => Some(c - a),
                _ => None,
            };
            json!({
                "id": id, "produit_id": produit_id, "produit": produit, "unite": unite.unwrap_or_default(), "icone": icone,
                "stock": quantite(stock), "fait": compte.is_some(), "attendu": attendu.map(quantite),
                "compte": compte.map(quantite),
                "ecart": ecart.map(|e| if e > 0.0 { format!("+{}", quantite(e)) } else { quantite(e) }),
                "juste": ecart.map(|e| e.abs() < 0.0005),
            })
        })
        .collect())
}

/// Enregistre le comptage d'une ligne : nouveau stock, mouvement d'écart.
pub(super) async fn compter(pool: &SqlitePool, ligne: i64, compte: f64, qui: &str) -> AppResult<()> {
    if !compte.is_finite() || compte < 0.0 {
        return Err(AppError::Invalid("Quantité comptée invalide".into()));
    }
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let (produit_id, produit, avant): (i64, String, f64) = sqlx::query_as(
        "SELECT p.id, p.produit, CAST(COALESCE(p.stock_actuel,0) AS REAL) \
         FROM inventairetournant i JOIN produitpharmacie p ON p.id=i.produit_id WHERE i.id=?",
    )
    .bind(ligne)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::NotFound)?;
    let maintenant = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    sqlx::query("UPDATE produitpharmacie SET stock_actuel=?, maj=? WHERE id=?")
        .bind(compte)
        .bind(&maintenant)
        .bind(produit_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO mouvementpharmacie(produit,date,type,quantite,note) VALUES(?,?,'inventaire',?,?)")
        .bind(&produit)
        .bind(today_iso())
        .bind(compte - avant)
        .bind(format!("Inventaire tournant par {qui} : {} → {}", quantite(avant), quantite(compte)))
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE inventairetournant SET attendu=?, compte=?, fait_le=?, par=? WHERE id=?")
        .bind(avant)
        .bind(compte)
        .bind(&maintenant)
        .bind(qui)
        .bind(ligne)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// « Compter un autre produit » : un produit de plus pour aujourd'hui.
pub(super) async fn encore(pool: &SqlitePool, date: &str) -> AppResult<()> {
    suivre_les_sacs(pool).await?;
    if choisir(pool, date, 1).await? == 0 {
        let delai = delai_jours(pool).await;
        return Err(AppError::Invalid(format!("Tous les produits en stock ont été comptés il y a moins de {delai} jours ou sont déjà prévus aujourd’hui. Le délai entre deux comptages se règle dans Paramètres ; pour compter d’autres produits, ajoutez-les sur la page Pharmacie (catégorie Aliment en sac, Hygiène ou Autre).")));
    }
    Ok(())
}

/// Renomme un produit de pharmacie partout où il est cité par son nom
/// (mouvements, soins liés au stock, codes-barres, plan sanitaire), pour que
/// les prochains soins sortent bien du même stock.
pub(super) async fn renommer(pool: &SqlitePool, produit_id: i64, nouveau: &str) -> AppResult<String> {
    let nouveau = nouveau.split_whitespace().collect::<Vec<_>>().join(" ");
    if nouveau.is_empty() || nouveau.chars().count() > 120 {
        return Err(AppError::Invalid("Nom de produit vide ou trop long".into()));
    }
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let ancien: String = sqlx::query_scalar("SELECT produit FROM produitpharmacie WHERE id=?")
        .bind(produit_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(AppError::NotFound)?;
    let pris: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM produitpharmacie WHERE lower(produit)=lower(?) AND id<>?")
        .bind(&nouveau)
        .bind(produit_id)
        .fetch_one(&mut *tx)
        .await?;
    if pris > 0 {
        return Err(AppError::Invalid(format!("Un autre produit s’appelle déjà « {nouveau} »")));
    }
    sqlx::query("UPDATE produitpharmacie SET produit=? WHERE id=?").bind(&nouveau).bind(produit_id).execute(&mut *tx).await?;
    for table in ["mouvementpharmacie", "traitementstock", "code_produit", "acteprotocole"] {
        sqlx::query(&format!("UPDATE {table} SET produit=?1 WHERE lower(produit)=lower(?2)"))
            .bind(&nouveau)
            .bind(&ancien)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(ancien)
}

fn retour(form: &HashMap<String, String>) -> &'static str {
    if form.get("retour").map(String::as_str) == Some("accueil") { "/" } else { "/stock#inventaire-du-jour" }
}

pub(super) async fn suivre_route(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let nom = form_text(&form, "nom").unwrap_or_default();
    suivre(&state.pool, &nom).await?;
    db::journal(&state.pool, &session.nom, "suivre", "stock aliment en sac", &nom, "/stock").await;
    Ok(Redirect::to("/stock#produits-en-stock").into_response())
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

pub(super) async fn renommer_route(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let nom = form_text(&form, "nom").unwrap_or_default();
    let ancien = renommer(&state.pool, id, &nom).await?;
    db::journal(&state.pool, &session.nom, "renommer", "produit pharmacie", &format!("{ancien} → {nom}"), "/stock").await;
    Ok(Redirect::to(retour(&form)).into_response())
}

pub(super) async fn enregistrer(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let compte = form_f64(&form, "quantite")
        .ok_or_else(|| AppError::Invalid("Indiquez la quantité comptée (0 si plus rien)".into()))?;
    compter(&state.pool, id, compte, &session.nom).await?;
    db::journal(&state.pool, &session.nom, "compter", "inventaire tournant", &id.to_string(), "/stock").await;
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
            "CREATE TABLE parametre(cle TEXT PRIMARY KEY, valeur TEXT);",
            "CREATE TABLE produitpharmacie(id INTEGER PRIMARY KEY, produit TEXT NOT NULL, stock_actuel REAL, unite TEXT, seuil_alerte REAL, note TEXT, maj TEXT, categorie TEXT NOT NULL DEFAULT 'pharmacie', kg_par_sac REAL, livraison_nom TEXT, livraison_depuis_id INTEGER);",
            "CREATE TABLE mouvementpharmacie(id INTEGER PRIMARY KEY, produit TEXT NOT NULL, date TEXT, type TEXT, quantite REAL, note TEXT, bande_code TEXT, lot TEXT, peremption TEXT, code_scanne TEXT, livraison_id INTEGER);",
            "CREATE TABLE livraisonaliment(id INTEGER PRIMARY KEY, date DATE, fournisseur VARCHAR, produit VARCHAR, tonnage FLOAT);",
            "CREATE TABLE traitementstock(evenement_id INTEGER PRIMARY KEY, produit TEXT NOT NULL, quantite_reelle REAL NOT NULL, mouvement_id INTEGER NOT NULL);",
            "CREATE TABLE code_produit(id INTEGER PRIMARY KEY, cle TEXT NOT NULL UNIQUE, domaine TEXT NOT NULL DEFAULT 'pharmacie', produit TEXT NOT NULL);",
            "CREATE TABLE acteprotocole(id INTEGER PRIMARY KEY, libelle TEXT NOT NULL, produit TEXT);",
            include_str!("../../migrations/0042_inventaire_tournant.sql"),
            "INSERT INTO produitpharmacie(id,produit,stock_actuel,unite) VALUES(1,'Vaccin A',50,'doses'),(2,'Vaccin B',10,'doses'),(3,'Désinfectant',4,'L');",
            "INSERT INTO mouvementpharmacie(produit,date,type,quantite) VALUES('Vaccin A','2026-12-01','inventaire',0);",
        ))
        .execute(&pool)
        .await
        .unwrap();
        pool
    }

    #[tokio::test]
    async fn un_produit_par_jour_le_plus_ancien_d_abord() {
        let pool = base().await;
        // Option coupée : rien à compter.
        assert!(du_jour(&pool, "2026-12-15").await.unwrap().is_empty());
        sqlx::query("INSERT INTO parametre VALUES('module_inventaire_tournant','1'),('inventaire_tournant_delai_jours','0')").execute(&pool).await.unwrap();

        // Jamais comptés d'abord (ordre alphabétique) : Désinfectant.
        let jour = du_jour(&pool, "2026-12-15").await.unwrap();
        assert_eq!(jour.len(), 1);
        assert_eq!(jour[0]["produit"], "Désinfectant");
        assert_eq!(jour[0]["stock"], "4");
        let ligne = jour[0]["id"].as_i64().unwrap();
        compter(&pool, ligne, 3.5, "Test").await.unwrap();
        let stock: f64 = sqlx::query_scalar("SELECT stock_actuel FROM produitpharmacie WHERE id=3").fetch_one(&pool).await.unwrap();
        assert_eq!(stock, 3.5);
        let ecart: f64 = sqlx::query_scalar("SELECT quantite FROM mouvementpharmacie WHERE produit='Désinfectant' AND type='inventaire'").fetch_one(&pool).await.unwrap();
        assert_eq!(ecart, -0.5);
        // Le comptage est daté du jour réel : on le ramène au 15/12 du test.
        sqlx::query("UPDATE inventairetournant SET fait_le='2026-12-15 08:00:00' WHERE fait_le IS NOT NULL").execute(&pool).await.unwrap();
        sqlx::query("UPDATE mouvementpharmacie SET date='2026-12-15' WHERE produit='Désinfectant'").execute(&pool).await.unwrap();

        // Même jour : le produit compté reste affiché, pas de nouveau.
        let jour = du_jour(&pool, "2026-12-15").await.unwrap();
        assert_eq!(jour.len(), 1);
        assert_eq!(jour[0]["fait"], true);
        assert_eq!(jour[0]["ecart"], "-0,5");

        // Lendemain : Vaccin B (jamais compté) avant Vaccin A (compté le 01/12).
        let jour = du_jour(&pool, "2026-12-16").await.unwrap();
        assert_eq!(jour[0]["produit"], "Vaccin B");
        // Deux par jour : on complète avec Vaccin A.
        sqlx::query("INSERT INTO parametre VALUES('inventaire_tournant_par_jour','2')").execute(&pool).await.unwrap();
        let jour = du_jour(&pool, "2026-12-16").await.unwrap();
        assert_eq!(jour.len(), 2);
        assert_eq!(jour[1]["produit"], "Vaccin A");

        // Un autre produit si on a le temps : le dernier restant, puis plus rien.
        encore(&pool, "2026-12-16").await.unwrap();
        let jour = du_jour(&pool, "2026-12-16").await.unwrap();
        assert_eq!(jour.len(), 3);
        assert_eq!(jour[2]["produit"], "Désinfectant");
        assert!(encore(&pool, "2026-12-16").await.is_err());
    }

    #[tokio::test]
    async fn un_mois_entre_deux_comptages() {
        let pool = base().await;
        sqlx::query("INSERT INTO parametre VALUES('module_inventaire_tournant','1'),('inventaire_tournant_par_jour','3')").execute(&pool).await.unwrap();
        assert_eq!(delai_jours(&pool).await, 30);
        // Vaccin A compté le 01/12 : pas avant le 31/12.
        let jour = du_jour(&pool, "2026-12-15").await.unwrap();
        let noms: Vec<&str> = jour.iter().filter_map(|l| l["produit"].as_str()).collect();
        assert_eq!(noms, vec!["Désinfectant", "Vaccin B"]);
        assert!(encore(&pool, "2026-12-15").await.unwrap_err().to_string().contains("moins de 30 jours"));
        sqlx::query("UPDATE inventairetournant SET compte=1, fait_le='2026-12-15 08:00:00' WHERE date='2026-12-15'").execute(&pool).await.unwrap();
        // Le 30/12 : rien. Le 31/12 : Vaccin A seulement.
        assert!(du_jour(&pool, "2026-12-30").await.unwrap().is_empty());
        let jour = du_jour(&pool, "2026-12-31").await.unwrap();
        let noms: Vec<&str> = jour.iter().filter_map(|l| l["produit"].as_str()).collect();
        assert_eq!(noms, vec!["Vaccin A"]);
        // Le 14/01 : les deux comptés le 15/12 reviennent.
        assert_eq!(du_jour(&pool, "2027-01-14").await.unwrap().len(), 3);
    }

    #[test]
    fn poids_du_sac_lu_dans_le_nom() {
        assert_eq!(kg_du_nom("PREM'BABY (20)"), Some(20.0));
        assert_eq!(kg_du_nom("FARMASEC (25) FM"), Some(25.0));
        assert_eq!(kg_du_nom("MULTI BE FINITION C FE"), None);
        assert_eq!(kg_du_nom("ALIMENT (BIO) (25)"), Some(25.0));
        assert_eq!(kg_du_nom("SILO (1000)"), None);
    }

    #[tokio::test]
    async fn aliments_en_sac_suivis_et_comptes() {
        let pool = base().await;
        let aujourd_hui = today_iso();
        sqlx::query("INSERT INTO livraisonaliment(id,date,fournisseur,produit,tonnage) VALUES(1,?1,'Coop','PREM''BABY (20)',0.04),(2,?1,'Coop','FARMASEC (25) FM',0.1),(3,?1,'Coop','MULTI FINITION',8)")
            .bind(&aujourd_hui).execute(&pool).await.unwrap();
        // Les deux aliments en sac sont proposés, pas l'aliment en vrac.
        let a_suivre = sacs_a_suivre(&pool).await.unwrap();
        let noms: Vec<&str> = a_suivre.iter().filter_map(|s| s["nom"].as_str()).collect();
        assert_eq!(noms, vec!["FARMASEC (25) FM", "PREM'BABY (20)"]);
        assert_eq!(a_suivre[1]["sacs"], "2");

        // Suivre le Prem'Baby : produit « Aliment en sac » en sacs, sans
        // reprendre la livraison déjà là (elle sera comptée).
        suivre(&pool, "PREM'BABY (20)").await.unwrap();
        let (categorie, unite, stock): (String, String, f64) = sqlx::query_as("SELECT categorie,unite,stock_actuel FROM produitpharmacie WHERE produit='PREM''BABY (20)'").fetch_one(&pool).await.unwrap();
        assert_eq!((categorie.as_str(), unite.as_str(), stock), ("aliment", "sacs", 0.0));
        assert_eq!(sacs_livres(&pool).await.unwrap(), 0);
        assert_eq!(sacs_a_suivre(&pool).await.unwrap().len(), 1);

        // Nouvelle livraison de 0,1 t en sacs de 20 kg : +5 sacs, une seule fois,
        // même après un changement de nom du produit.
        renommer(&pool, 4, "Prem Baby").await.unwrap();
        sqlx::query("INSERT INTO livraisonaliment(id,date,fournisseur,produit,tonnage) VALUES(4,?,'Coop','PREM''BABY (20)',0.1)").bind(&aujourd_hui).execute(&pool).await.unwrap();
        assert_eq!(sacs_livres(&pool).await.unwrap(), 1);
        assert_eq!(sacs_livres(&pool).await.unwrap(), 0);
        let stock: f64 = sqlx::query_scalar("SELECT stock_actuel FROM produitpharmacie WHERE id=4").fetch_one(&pool).await.unwrap();
        assert_eq!(stock, 5.0);

        // L'inventaire tournant le propose avec les produits de pharmacie.
        sqlx::query("INSERT INTO parametre VALUES('module_inventaire_tournant','1'),('inventaire_tournant_par_jour','5')").execute(&pool).await.unwrap();
        let jour = du_jour(&pool, "2026-12-20").await.unwrap();
        let sac = jour.iter().find(|l| l["produit"] == "Prem Baby").expect("aliment en sac à compter");
        assert_eq!(sac["icone"], "🌾");
        assert_eq!(sac["unite"], "sacs");
        // Le Farmasec, livré en sacs, est suivi tout seul et proposé aussi.
        assert!(jour.iter().any(|l| l["produit"] == "FARMASEC (25) FM"), "{jour:?}");
        assert!(sacs_a_suivre(&pool).await.unwrap().is_empty());
        assert_eq!(categorie_valide(Some("hygiene")), "hygiene");
        assert_eq!(categorie_valide(Some("n'importe")), "pharmacie");
    }

    #[tokio::test]
    async fn renommer_un_produit_partout() {
        let pool = base().await;
        sqlx::raw_sql(concat!(
            "INSERT INTO acteprotocole(libelle,produit) VALUES('Parvo','VACCIN A');",
            "INSERT INTO code_produit(cle,produit) VALUES('123','Vaccin A');",
            "INSERT INTO traitementstock VALUES(1,'Vaccin A',1,1);",
        ))
        .execute(&pool)
        .await
        .unwrap();
        // Nom déjà pris par un autre produit : refusé.
        assert!(renommer(&pool, 1, " vaccin  b ").await.is_err());
        assert_eq!(renommer(&pool, 1, "  Parvo  Ery ").await.unwrap(), "Vaccin A");
        for table in ["produitpharmacie", "mouvementpharmacie", "acteprotocole", "code_produit", "traitementstock"] {
            let n: i64 = sqlx::query_scalar(&format!("SELECT COUNT(*) FROM {table} WHERE produit='Parvo Ery'")).fetch_one(&pool).await.unwrap();
            assert_eq!(n, 1, "{table}");
        }
        assert!(renommer(&pool, 1, "  ").await.is_err());
    }
}
