//! Démonstration autonome : aucune ouverture d'une base réelle n'est permise.
use sqlx::SqlitePool;

pub fn enabled() -> bool {
    std::env::var("EO_DEMO_PORTAL").as_deref() == Ok("1")
}

/// Démo publique en ligne (`EO_DEMO_PUBLIC=1`, avec `EO_DEMO_PORTAL=1`) : un
/// seul compte partagé, identifiant `admin`, mot de passe `demo`, affichés
/// au public. Il est verrouillé : mot de passe non modifiable, gestion des
/// accès fermée, jamais bloqué par les essais ratés (un visiteur ne peut pas
/// en priver les autres), et remis à `demo` à chaque démarrage.
pub fn public() -> bool {
    enabled() && std::env::var("EO_DEMO_PUBLIC").as_deref() == Ok("1")
}

pub const PUBLIC_MDP: &str = "demo";

pub async fn verify_database(pool: &SqlitePool) -> anyhow::Result<()> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
    )
    .fetch_one(pool)
    .await?;
    if count > 0 {
        let marker =
            sqlx::query_scalar::<_, String>("SELECT valeur FROM parametre WHERE cle='demo_portal'")
                .fetch_optional(pool)
                .await;
        anyhow::ensure!(matches!(marker,Ok(Some(ref s)) if s=="1"),"Refus : cette base n'est pas une démonstration. Utilisez un dossier de données vide et indépendant.");
    }
    Ok(())
}
pub async fn init(pool: &SqlitePool) -> anyhow::Result<()> {
    sqlx::raw_sql("CREATE TABLE IF NOT EXISTS demo_acces(utilisateur_id INTEGER PRIMARY KEY REFERENCES utilisateur(id),expire INTEGER NOT NULL,cree INTEGER NOT NULL); CREATE TABLE IF NOT EXISTS demo_suggestion(id INTEGER PRIMARY KEY,utilisateur_id INTEGER NOT NULL REFERENCES utilisateur(id),message TEXT NOT NULL,page TEXT,cree INTEGER NOT NULL);").execute(pool).await?;
    let marker: Option<String> =
        sqlx::query_scalar("SELECT valeur FROM parametre WHERE cle='demo_portal'")
            .fetch_optional(pool)
            .await?;
    if marker.is_none() {
        let password = if public() { PUBLIC_MDP.to_string() } else { std::env::var("EO_DEMO_ADMIN_PASSWORD").unwrap_or_default() };
        anyhow::ensure!(public() || password.len()>=16,"Définissez EO_DEMO_ADMIN_PASSWORD avec au moins 16 caractères pour initialiser la démonstration.");
        let hash = crate::auth::hash_password_async(password).await?;
        let mut tx = pool.begin().await?;
        crate::demo::activer(&mut tx).await?;
        sqlx::query("UPDATE utilisateur SET actif=0")
            .execute(&mut *tx)
            .await?;
        sqlx::query("UPDATE utilisateur SET hash_mdp=?,actif=1,doit_changer_mdp=0 WHERE identifiant='admin'").bind(hash).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO parametre(cle,valeur) VALUES('demo_portal','1'),('module_genetique','1') ON CONFLICT(cle) DO UPDATE SET valeur=excluded.valeur").execute(&mut *tx).await?;
        tx.commit().await?;
    }
    if public() {
        let hash = crate::auth::hash_password_async(PUBLIC_MDP.to_string()).await?;
        sqlx::query("UPDATE utilisateur SET hash_mdp=?,actif=1,doit_changer_mdp=0,tentatives_echec=0,bloque_jusqu=NULL WHERE identifiant='admin'")
            .bind(hash)
            .execute(pool)
            .await?;
    }
    vente_directe(pool).await?;
    comme_un_elevage_equipe(pool).await?;
    cases_et_animaux(pool).await?;
    completer_vitrine(pool).await?;
    apparence_comme_un_eleveur(pool).await?;
    plan_demo(pool).await?;
    sanitaire_demo(pool).await?;
    ambiance_fictive(pool).await?;
    soupe_fictive(pool).await?;
    completer_economie(pool).await?;
    prune(pool).await?;
    Ok(())
}

/// Salles ajoutées à la démo, sur le modèle d'un site naisseur-engraisseur
/// réel : nom, type, nombre de cases.
const SALLES_DEMO: &[(&str, &str, i64)] = &[
    ("Verraterie", "verraterie", 1),
    ("Gestante", "gestante", 1),
    ("Mater 1", "maternite", 1),
    ("Mater 2", "maternite", 1),
    ("Mater 3", "maternite", 1),
    ("Post-sevrage 1", "post_sevrage", 3),
    ("Post-sevrage 2", "post_sevrage", 3),
    ("Post-sevrage 3", "post_sevrage", 3),
    ("Engraissement 1", "engraissement", 5),
    ("Engraissement 2", "engraissement", 5),
    ("Engraissement 3", "engraissement", 5),
    ("Engraissement 4", "engraissement", 5),
    ("Engraissement 5", "engraissement", 5),
];

/// Plan de la démo : le dessin des bâtiments de l’élevage de l’auteur, prêté par
/// Emmanuel Ory (resources/demo-plan, image entière, jamais découpée), et la
/// place de chaque salle dessus comme dans son élevage : nom, centre x et y,
/// largeur et hauteur de l'encart, en % de l'image.
const PLAN_DEMO: &[u8] = include_bytes!("../resources/demo-plan/plan.png");
const REPERES_DEMO: &[(&str, &str, f64, f64, f64, f64)] = &[
    ("salle", "Mater 1", 9.93, 18.42, 2.92, 14.82),
    ("salle", "Mater 2", 21.51, 18.42, 2.92, 14.82),
    ("salle", "Verraterie", 73.63, 18.54, 4.92, 14.54),
    ("salle", "Gestante", 46.65, 33.63, 10.03, 5.46),
    ("salle", "Mater 3", 22.94, 46.76, 11.77, 4.31),
    ("salle", "Post-sevrage 1", 8.3, 80.0, 6.5, 12.0),
    ("salle", "Post-sevrage 2", 16.59, 80.0, 6.5, 12.0),
    ("salle", "Post-sevrage 3", 24.89, 80.0, 6.5, 12.0),
    ("salle", "Engraissement 1", 35.69, 80.0, 6.5, 12.0),
    ("salle", "Engraissement 2", 49.87, 80.0, 6.5, 12.0),
    ("salle", "Engraissement 3", 62.31, 80.0, 6.5, 12.0),
    ("salle", "Engraissement 4", 77.16, 80.0, 6.5, 12.0),
    ("salle", "Engraissement 5", 89.96, 80.0, 6.5, 12.0),
    ("operations", "", 92.23, 11.44, 12.87, 12.92),
    ("a_venir", "", 92.46, 29.61, 13.32, 13.66),
];

/// Complément réservé au portail fictif : pose le plan et ses repères, une
/// seule fois, seulement si la démo n'a pas déjà un plan.
async fn plan_demo(pool: &SqlitePool) -> anyhow::Result<()> {
    let mut tx = pool.begin().await?;
    let demo: Option<String> = sqlx::query_scalar("SELECT valeur FROM parametre WHERE cle='demo_portal'")
        .fetch_optional(&mut *tx)
        .await?;
    anyhow::ensure!(demo.as_deref() == Some("1"), "Plan de démonstration réservé à la démonstration");
    let inserted = sqlx::query("INSERT OR IGNORE INTO parametre(cle,valeur) VALUES('demo_plan_v1','1')")
        .execute(&mut *tx)
        .await?
        .rows_affected();
    let deja: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM plan_reglage WHERE image_data IS NOT NULL").fetch_one(&mut *tx).await?;
    if inserted == 0 || deja > 0 {
        tx.commit().await?;
        return Ok(());
    }
    sqlx::query("INSERT INTO plan_reglage(id,image_data,image_mime) VALUES(1,?,'image/png') ON CONFLICT(id) DO UPDATE SET image_data=excluded.image_data,image_mime=excluded.image_mime")
        .bind(PLAN_DEMO)
        .execute(&mut *tx)
        .await?;
    for (genre, salle, x, y, w, h) in REPERES_DEMO {
        let ref_id: Option<i64> = if *genre == "salle" {
            let id: Option<i64> = sqlx::query_scalar("SELECT id FROM salle WHERE nom=?").bind(salle).fetch_optional(&mut *tx).await?;
            if id.is_none() {
                continue;
            }
            id
        } else {
            None
        };
        sqlx::query("INSERT INTO plan_repere(type,ref_id,libelle,x,y,w,h) VALUES(?,?,NULL,?,?,?,?)")
            .bind(genre)
            .bind(ref_id)
            .bind(x)
            .bind(y)
            .bind(w)
            .bind(h)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Plan sanitaire fictif, pour que l'accueil montre des vaccins à faire : un
/// en retard, un pour aujourd'hui, les autres à venir ; le reste est pointé
/// fait. Posé une seule fois, et seulement si la démo n'a aucun acte.
async fn sanitaire_demo(pool: &SqlitePool) -> anyhow::Result<()> {
    let mut tx = pool.begin().await?;
    let demo: Option<String> = sqlx::query_scalar("SELECT valeur FROM parametre WHERE cle='demo_portal'")
        .fetch_optional(&mut *tx)
        .await?;
    anyhow::ensure!(demo.as_deref() == Some("1"), "Plan sanitaire fictif réservé à la démonstration");
    let actes: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM acteprotocole").fetch_one(&mut *tx).await?;
    if actes > 0 {
        tx.commit().await?;
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO acteprotocole(libelle,cible,reference,jour,produit,dose,unite,voie,aiguille,categorie,actif) VALUES \
         ('Vermifugation','truie','mise_bas',3,'Vermifuge (démo)','1','ml pour 33 kg','sous-cutanée','1,6 × 30 mm','traitement',1), \
         ('Grippe porcine','truie','mise_bas',14,'Vaccin grippe (démo)','2','ml','intramusculaire','1,6 × 38 mm','vaccin',1), \
         ('Parvovirose-rouget','truie','mise_bas',42,'Vaccin parvovirose-rouget (démo)','2','ml','intramusculaire','1,6 × 38 mm','vaccin',1)",
    )
    .execute(&mut *tx)
    .await?;
    // Tout ce qui est passé est fait, sauf la grippe des dix derniers jours.
    sqlx::query(
        "INSERT INTO acterealise(acte_id,bande_id,date_realise,note) \
         SELECT a.id,b.id,date(b.date_mb,printf('%+d day',a.jour)),'Fait (démo)' \
         FROM acteprotocole a JOIN bande b ON b.active=1 AND b.date_mb IS NOT NULL \
         WHERE date(b.date_mb,printf('%+d day',a.jour))<date('now','localtime') \
           AND NOT (a.libelle='Grippe porcine' AND date(b.date_mb,printf('%+d day',a.jour))>=date('now','localtime','-10 day'))",
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Tailles de `parts` lots qui se partagent `n` animaux, les premiers lots
/// prenant l'éventuel reste.
fn partager(n: i64, parts: usize) -> Vec<i64> {
    if parts == 0 {
        return Vec::new();
    }
    let p = parts as i64;
    (0..p).map(|i| n / p + i64::from(i < n % p)).collect()
}

/// Salles attribuées à chaque bande, dans l'ordre : les salles se partagent
/// entre les bandes ; s'il y a plus de bandes que de salles, des bandes
/// partagent une salle.
fn repartir(bandes: usize, salles: &[i64]) -> Vec<Vec<i64>> {
    let s = salles.len();
    if bandes == 0 || s == 0 {
        return vec![Vec::new(); bandes];
    }
    (0..bandes)
        .map(|i| {
            if bandes >= s {
                vec![salles[i * s / bandes]]
            } else {
                salles[i * s / bandes..(i + 1) * s / bandes].to_vec()
            }
        })
        .collect()
}

async fn nouvelle_case(
    c: &mut sqlx::SqliteConnection,
    salle: i64,
    nom: &str,
    truies: Option<i64>,
    porcelets: Option<i64>,
) -> anyhow::Result<i64> {
    Ok(sqlx::query("INSERT INTO casesalle(salle_id,nom,nb_max_truies,nb_max_porcelets) VALUES(?,?,?,?)")
        .bind(salle)
        .bind(nom)
        .bind(truies)
        .bind(porcelets)
        .execute(&mut *c)
        .await?
        .last_insert_rowid())
}

async fn placer_truie(c: &mut sqlx::SqliteConnection, truie: i64, bande: i64, salle: i64, case: i64, date: &str) -> anyhow::Result<()> {
    sqlx::query("UPDATE truie SET salle_id=?,case_id=? WHERE id=?").bind(salle).bind(case).bind(truie).execute(&mut *c).await?;
    sqlx::query("INSERT INTO transfert(date,espece,bande_id,salle_dest_id,case_dest_id,nombre,truie_id,note) VALUES(?,'truie',?,?,?,1,?,'Donnée de démonstration')")
        .bind(date)
        .bind(bande)
        .bind(salle)
        .bind(case)
        .bind(truie)
        .execute(&mut *c)
        .await?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn deplacer_porcs(
    c: &mut sqlx::SqliteConnection,
    bande: i64,
    date: &str,
    source: Option<(i64, i64)>,
    salle: i64,
    case: i64,
    nombre: i64,
) -> anyhow::Result<()> {
    if nombre <= 0 {
        return Ok(());
    }
    sqlx::query("INSERT INTO transfert(date,espece,bande_id,salle_source_id,case_source_id,salle_dest_id,case_dest_id,nombre,note) VALUES(?,'porc',?,?,?,?,?,?,'Donnée de démonstration')")
        .bind(date)
        .bind(bande)
        .bind(source.map(|s| s.0))
        .bind(source.map(|s| s.1))
        .bind(salle)
        .bind(case)
        .bind(nombre)
        .execute(&mut *c)
        .await?;
    Ok(())
}

/// Complément réservé au portail fictif : crée les cases des salles de la
/// démo et y range les animaux selon l'âge de chaque bande active, comme
/// dans un élevage en bandes à 3 semaines. Truies en maternité (une place
/// chacune, avec leur portée) jusqu'au sevrage à 28 jours, puis en
/// verraterie jusqu'à 63 jours, puis en gestante. Porcs en post-sevrage de
/// 28 à 77 jours, puis en engraissement (ou chez le prestataire pour les
/// bandes engraissées dehors). Chaque déplacement est un vrai transfert
/// daté, pour que les effectifs et l'historique se calculent comme chez un
/// éleveur. Une seule fois par base, seulement si ces salles n'ont pas de case.
async fn cases_et_animaux(pool: &SqlitePool) -> anyhow::Result<()> {
    let mut tx = pool.begin().await?;
    let demo: Option<String> = sqlx::query_scalar("SELECT valeur FROM parametre WHERE cle='demo_portal'")
        .fetch_optional(&mut *tx)
        .await?;
    anyhow::ensure!(demo.as_deref() == Some("1"), "Cases de démonstration réservées à la démonstration");
    let mut salle = std::collections::HashMap::new();
    for (nom, _, _) in SALLES_DEMO {
        let id: Option<i64> = sqlx::query_scalar("SELECT id FROM salle WHERE nom=?").bind(nom).fetch_optional(&mut *tx).await?;
        let Some(id) = id else {
            tx.commit().await?;
            return Ok(());
        };
        salle.insert(*nom, id);
    }
    let mut deja = 0_i64;
    for id in salle.values() {
        deja += sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM casesalle WHERE salle_id=?").bind(id).fetch_one(&mut *tx).await?;
    }
    let inserted = sqlx::query("INSERT OR IGNORE INTO parametre(cle,valeur) VALUES('demo_cases_v1','1')")
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if inserted == 0 || deja > 0 {
        tx.commit().await?;
        return Ok(());
    }
    let s = |nom: &str| salle[nom];
    let aujourdhui = chrono::Local::now().date_naive();
    let jour = |mb: chrono::NaiveDate, plus: i64| (mb + chrono::Duration::days(plus)).format("%Y-%m-%d").to_string();
    let bandes: Vec<(i64, String, Option<i64>)> = sqlx::query_as(
        "SELECT id,date_mb,engraisseur_id FROM bande WHERE active=1 AND date_mb IS NOT NULL ORDER BY date_mb DESC,id",
    )
    .fetch_all(&mut *tx)
    .await?;
    let (mut mater, mut verr, mut gest, mut ps, mut engr, mut dehors) = (vec![], vec![], vec![], vec![], vec![], vec![]);
    for (id, date_mb, engraisseur) in bandes {
        let Ok(mb) = chrono::NaiveDate::parse_from_str(date_mb.get(..10).unwrap_or(&date_mb), "%Y-%m-%d") else { continue };
        let age = (aujourdhui - mb).num_days();
        if age < 0 {
            continue;
        }
        if age < 28 {
            mater.push((id, mb));
        } else if age < 63 {
            verr.push((id, mb));
        } else {
            gest.push((id, mb));
        }
        if (28..77).contains(&age) {
            ps.push((id, mb));
        } else if (77..180).contains(&age) {
            if engraisseur.is_some() { dehors.push((id, mb)) } else { engr.push((id, mb)) }
        }
    }
    let truies_de = |bande: i64| {
        sqlx::query_scalar::<_, i64>("SELECT t.id FROM truie t JOIN bande b ON b.code=t.bande_code WHERE b.id=? AND t.reformee=0 ORDER BY t.num_travail").bind(bande)
    };

    // Maternité : une place par truie, la bande la plus jeune dans la plus
    // grande salle.
    let mut places: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
    for ((bande, mb), salles) in mater.iter().zip(repartir(mater.len(), &[s("Mater 3"), s("Mater 1"), s("Mater 2")])) {
        let truies = truies_de(*bande).fetch_all(&mut *tx).await?;
        let mut reste = truies.iter();
        for (salle_id, n) in salles.iter().zip(partager(truies.len() as i64, salles.len())) {
            for truie in reste.by_ref().take(n as usize) {
                let numero = places.entry(*salle_id).or_insert(0);
                *numero += 1;
                let case = nouvelle_case(&mut tx, *salle_id, &format!("Place {numero}"), Some(1), Some(16)).await?;
                placer_truie(&mut tx, *truie, *bande, *salle_id, case, &jour(*mb, -5)).await?;
            }
        }
    }
    // Verraterie et gestante : cases collectives de 25 truies.
    for (salle_id, lot, entree) in [(s("Verraterie"), &verr, 28), (s("Gestante"), &gest, 63)] {
        let mut numero = 0;
        for (bande, mb) in lot.iter() {
            let truies = truies_de(*bande).fetch_all(&mut *tx).await?;
            for groupe in truies.chunks(25) {
                numero += 1;
                let case = nouvelle_case(&mut tx, salle_id, &format!("Case {numero}"), Some(25), None).await?;
                for truie in groupe {
                    placer_truie(&mut tx, *truie, *bande, salle_id, case, &jour(*mb, entree)).await?;
                }
            }
        }
    }
    // Post-sevrage et engraissement : les cases prévues pour chaque salle.
    let mut cases_de: std::collections::HashMap<i64, Vec<i64>> = std::collections::HashMap::new();
    for (nom, genre, n) in SALLES_DEMO {
        if *genre == "post_sevrage" || *genre == "engraissement" {
            let mut ids = Vec::new();
            for k in 1..=*n {
                ids.push(nouvelle_case(&mut tx, s(nom), &format!("Case {k}"), None, None).await?);
            }
            cases_de.insert(s(nom), ids);
        }
    }
    let sevres = |bande: i64| {
        sqlx::query_scalar::<_, i64>("SELECT CAST(COALESCE(SUM(nb_sevres),0) AS INTEGER) FROM evenement WHERE bande_id=? AND type='sevrage'").bind(bande)
    };
    let salles_ps = [s("Post-sevrage 1"), s("Post-sevrage 2"), s("Post-sevrage 3")];
    for ((bande, mb), salles) in ps.iter().zip(repartir(ps.len(), &salles_ps)) {
        let total = sevres(*bande).fetch_one(&mut *tx).await?;
        let cases: Vec<(i64, i64)> = salles.iter().flat_map(|sa| cases_de[sa].iter().map(move |c| (*sa, *c))).collect();
        for ((salle_id, case), n) in cases.iter().zip(partager(total, cases.len())) {
            deplacer_porcs(&mut tx, *bande, &jour(*mb, 28), None, *salle_id, *case, n).await?;
        }
    }
    // Bandes plus âgées : passées par le post-sevrage 1, puis en
    // engraissement sur place ou chez le prestataire.
    let exterieure: Option<(i64, i64)> = sqlx::query_as(
        "SELECT c.salle_id,c.id FROM casesalle c JOIN salle s ON s.id=c.salle_id WHERE s.nom='Engraissement extérieur démo' ORDER BY c.id LIMIT 1",
    )
    .fetch_optional(&mut *tx)
    .await?;
    let salles_engr = [s("Engraissement 1"), s("Engraissement 2"), s("Engraissement 3"), s("Engraissement 4"), s("Engraissement 5")];
    let mut destinations: Vec<((i64, chrono::NaiveDate), Vec<(i64, i64)>)> = engr
        .iter()
        .zip(repartir(engr.len(), &salles_engr))
        .map(|(b, salles)| (*b, salles.iter().flat_map(|sa| cases_de[sa].iter().map(move |c| (*sa, *c))).collect()))
        .collect();
    if let Some(ext) = exterieure {
        destinations.extend(dehors.iter().map(|b| (*b, vec![ext])));
    }
    let ps1 = s("Post-sevrage 1");
    for ((bande, mb), cases) in destinations {
        let total = sevres(bande).fetch_one(&mut *tx).await?;
        let passage = &cases_de[&ps1];
        for (j, ((salle_id, case), n)) in cases.iter().zip(partager(total, cases.len())).enumerate() {
            let p = passage[j % passage.len()];
            deplacer_porcs(&mut tx, bande, &jour(mb, 28), None, ps1, p, n).await?;
            deplacer_porcs(&mut tx, bande, &jour(mb, 77), Some((ps1, p)), *salle_id, *case, n).await?;
        }
    }
    // L'ancienne salle unique de la démo, vidée, disparaît si plus rien ne
    // s'y rapporte (sinon elle reste, simplement vide).
    let vieille: Option<i64> = sqlx::query_scalar("SELECT id FROM salle WHERE nom='Maternité démo'").fetch_optional(&mut *tx).await?;
    if let Some(v) = vieille {
        let occupe: i64 = sqlx::query_scalar(
            "SELECT (SELECT COUNT(*) FROM truie WHERE salle_id=?1 OR case_id IN (SELECT id FROM casesalle WHERE salle_id=?1)) \
                  + (SELECT COUNT(*) FROM transfert WHERE salle_dest_id=?1 OR salle_source_id=?1 \
                       OR case_dest_id IN (SELECT id FROM casesalle WHERE salle_id=?1) OR case_source_id IN (SELECT id FROM casesalle WHERE salle_id=?1)) \
                  + (SELECT COUNT(*) FROM evenement WHERE case_id IN (SELECT id FROM casesalle WHERE salle_id=?1))",
        )
        .bind(v)
        .fetch_one(&mut *tx)
        .await?;
        if occupe == 0 {
            // Une autre table qui s'y rapporterait fait échouer la suppression :
            // la salle reste alors, sans gêner le reste.
            let _ = sqlx::query("DELETE FROM ambiance_etat WHERE salle_id=?").bind(v).execute(&mut *tx).await;
            if sqlx::query("DELETE FROM casesalle WHERE salle_id=?").bind(v).execute(&mut *tx).await.is_ok() {
                let _ = sqlx::query("DELETE FROM salle WHERE id=?").bind(v).execute(&mut *tx).await;
            }
        }
    }
    // Capacité de chaque case un peu au-dessus de son effectif.
    sqlx::query(
        "UPDATE casesalle SET nb_max_porcs=(SELECT ((SUM(CASE WHEN t.case_dest_id=casesalle.id THEN t.nombre ELSE -t.nombre END)*11/10)/10+1)*10 \
           FROM transfert t WHERE t.espece='porc' AND (t.case_dest_id=casesalle.id OR t.case_source_id=casesalle.id)) \
         WHERE salle_id IN (SELECT id FROM salle WHERE type IN ('post_sevrage','engraissement')) \
           AND EXISTS(SELECT 1 FROM transfert t WHERE t.espece='porc' AND t.case_dest_id=casesalle.id)",
    )
    .execute(&mut *tx)
    .await?;
    for id in salle.values() {
        sqlx::query("UPDATE salle SET nb_cases=(SELECT COUNT(*) FROM casesalle WHERE salle_id=?1) WHERE id=?1").bind(id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Petit nombre pseudo-aléatoire mais stable, de 0 à `n - 1`, tiré d'un
/// identifiant : la démo est la même à chaque reconstruction.
/// Repas de la machine à soupe de démonstration, sur le rythme d'un élevage
/// équipé d'une Exa-Feeder : (séquence, formule, heure, minute, vannes,
/// consigne moyenne en kg par vanne). Formule 1 : truies ; formule 3 :
/// engraissement, six repas par jour.
const REPAS_SOUPE: &[(i64, i64, u32, u32, &[i64], f64)] = &[
    (1, 1, 4, 0, &[42, 43, 44, 45, 46, 47, 48, 49, 51, 52, 53, 54, 55, 56], 62.0),
    (1, 3, 4, 25, &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15], 38.0),
    (2, 3, 10, 27, &[2, 3, 4, 5, 6, 8, 9, 13, 14, 15], 42.0),
    (3, 3, 15, 27, &[1, 3, 4, 5, 6, 8, 9, 13, 14, 15], 42.0),
    (4, 3, 17, 27, &[1, 2, 4, 5, 6, 7, 9, 13, 14, 15], 43.0),
    (5, 3, 20, 57, &[1, 2, 3, 4, 6, 7, 8, 9, 13, 14, 15], 41.0),
];
/// Durée de distribution d'une vanne.
const SECONDES_PAR_VANNE: i64 = 55;
/// Historique gardé.
const JOURS_SOUPE: i64 = 60;

/// Début d'un repas (heure locale du serveur, comme l'affichage de la page),
/// décalé de quelques secondes selon le jour.
fn debut_repas(jour: chrono::NaiveDate, k: usize) -> Option<i64> {
    use chrono::Datelike;
    let (_, _, h, m, _, _) = REPAS_SOUPE[k];
    let decalage = tirage(i64::from(jour.num_days_from_ce()) * 10 + k as i64, 3, 120);
    jour.and_hms_opt(h, m, 0)?.and_local_timezone(chrono::Local).earliest().map(|d| d.timestamp() + decalage)
}

/// Consigne (kg) d'une vanne ce jour-là : propre à la vanne, et en
/// engraissement elle monte au fil d'une bande de 60 jours.
fn consigne_vanne(jour: chrono::NaiveDate, k: usize, vanne: i64) -> f64 {
    use chrono::Datelike;
    let (_, formule, _, _, _, moyenne) = REPAS_SOUPE[k];
    let propre = 0.85 + tirage(vanne, 7, 30) as f64 / 100.0;
    let croissance = if formule == 3 { 0.8 + 0.4 * f64::from(jour.num_days_from_ce().rem_euclid(60)) / 60.0 } else { 1.0 };
    (moyenne * propre * croissance * 10.0).round() / 10.0
}

/// Machine à soupe fictive de la démo : 60 jours de repas vanne par vanne,
/// journal des étapes (avec quelques alarmes de débit acquittées) et état en
/// direct qui suit l'heure. Ajoute seulement les repas terminés qui
/// manquent : peut tourner toutes les 20 s.
pub async fn soupe_fictive(pool: &SqlitePool) -> anyhow::Result<()> {
    let demo: Option<String> = sqlx::query_scalar("SELECT valeur FROM parametre WHERE cle='demo_portal'")
        .fetch_optional(pool)
        .await?;
    anyhow::ensure!(demo.as_deref() == Some("1"), "Machine à soupe fictive réservée à la démonstration");
    let maintenant = chrono::Local::now();
    let instant = maintenant.timestamp();
    let aujourdhui = maintenant.date_naive();
    let mut tx = pool.begin().await?;
    // Produits de la machine (réponse « X ») ; synchronisation du jour à 03:45.
    let synchro = aujourdhui
        .and_hms_opt(3, 45, 0)
        .and_then(|d| d.and_local_timezone(chrono::Local).earliest())
        .map(|d| d.timestamp())
        .filter(|t| *t <= instant)
        .unwrap_or(instant - 86_400);
    sqlx::query("INSERT INTO soupe_donnee(commande,ts,contenu) VALUES('X',?,?) ON CONFLICT(commande) DO UPDATE SET ts=excluded.ts,contenu=excluded.contenu")
        .bind(synchro)
        .bind("Eau;Nc;Gestante démo;Lactation démo;Nc;Finition démo;Produit_6;Produit_7;Produit_8;Produit_9;Produit_10;Produit_11;Produit_12")
        .execute(&mut *tx)
        .await?;
    let premier = aujourdhui - chrono::Duration::days(JOURS_SOUPE);
    sqlx::query("DELETE FROM soupe_distribution WHERE jour<?").bind(premier.to_string()).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM soupe_evenement WHERE ts<?").bind(instant - (JOURS_SOUPE + 1) * 86_400).execute(&mut *tx).await?;
    let faits: std::collections::HashSet<(String, i64, i64)> =
        sqlx::query_as::<_, (String, i64, i64)>("SELECT DISTINCT jour,COALESCE(sequence,0),COALESCE(formule,0) FROM soupe_distribution WHERE jour>=?")
            .bind(premier.to_string())
            .fetch_all(&mut *tx)
            .await?
            .into_iter()
            .collect();
    let mut jour = premier;
    while jour <= aujourdhui {
        use chrono::Datelike;
        for (k, (sequence, formule, _, _, vannes, _)) in REPAS_SOUPE.iter().enumerate() {
            let Some(debut) = debut_repas(jour, k) else { continue };
            let fin = debut + vannes.len() as i64 * SECONDES_PAR_VANNE;
            if fin + 180 > instant || faits.contains(&(jour.to_string(), *sequence, *formule)) {
                continue;
            }
            let graine = i64::from(jour.num_days_from_ce()) * 10 + k as i64;
            // Une alarme de débit de temps en temps, sur une vanne.
            let alarme = (tirage(graine, 13, 25) == 0).then(|| tirage(graine, 17, vannes.len() as i64) as usize);
            let etapes = [(-600, 1), (-420, 13), (-240, 15), (-120, 23), (0, 35)];
            for (decalage, phase) in etapes {
                sqlx::query("INSERT INTO soupe_evenement(ts,phase,message) VALUES(?,?,?)")
                    .bind(debut + decalage).bind(phase).bind(crate::soupe::libelle_phase(phase))
                    .execute(&mut *tx).await?;
            }
            for (i, vanne) in vannes.iter().enumerate() {
                let ts = debut + i as i64 * SECONDES_PAR_VANNE + 40;
                let consigne = consigne_vanne(jour, k, *vanne);
                let taux = if alarme == Some(i) { 0.78 } else { 0.97 + tirage(graine * 100 + *vanne, 11, 31) as f64 / 1000.0 };
                let distribue = (consigne * taux * 10.0).round() / 10.0;
                sqlx::query("INSERT INTO soupe_distribution(ts,jour,sequence,formule,passage,vanne,consigne,distribue) VALUES(?,?,?,?,1,?,?,?)")
                    .bind(ts).bind(jour.to_string()).bind(sequence).bind(formule).bind(vanne).bind(consigne).bind(distribue)
                    .execute(&mut *tx).await?;
                if alarme == Some(i) {
                    sqlx::query("INSERT INTO soupe_evenement(ts,phase,message) VALUES(?,37,?),(?,NULL,'Alarme acquittée depuis le PC')")
                        .bind(ts - 10).bind(crate::soupe::libelle_phase(37)).bind(ts + 120)
                        .execute(&mut *tx).await?;
                }
            }
            for (decalage, phase) in [(0, 45), (60, 49), (180, 9)] {
                sqlx::query("INSERT INTO soupe_evenement(ts,phase,message) VALUES(?,?,?)")
                    .bind(fin + decalage).bind(phase).bind(crate::soupe::libelle_phase(phase))
                    .execute(&mut *tx).await?;
            }
        }
        jour += chrono::Duration::days(1);
    }
    // État en direct selon l'heure : étapes d'un repas en cours, sinon à l'arrêt.
    // À l'arrêt : la machine garde la séquence, la formule et le cumul du dernier repas.
    let dernier = (0..2)
        .flat_map(|d| (0..REPAS_SOUPE.len()).rev().map(move |k| (aujourdhui - chrono::Duration::days(d), k)))
        .find_map(|(jour, k)| {
            let debut = debut_repas(jour, k)?;
            let (sequence, formule, _, _, vannes, _) = REPAS_SOUPE[k];
            let fin = debut + vannes.len() as i64 * SECONDES_PAR_VANNE;
            let total: f64 = vannes.iter().map(|v| consigne_vanne(jour, k, *v)).sum();
            (fin + 180 <= instant).then_some((sequence, formule, total as i64))
        })
        .unwrap_or((1, 1, 0));
    let mut etat = (0_i64, 0_i64, Some(dernier.0), Some(dernier.1), 0_i64, Some(0_i64), Some(0.0_f64), Some(0.0_f64), 0_i64, Some(0_i64), None::<i64>, dernier.2);
    for (k, (sequence, formule, _, _, vannes, _)) in REPAS_SOUPE.iter().enumerate() {
        let Some(debut) = debut_repas(aujourdhui, k) else { continue };
        let fin = debut + vannes.len() as i64 * SECONDES_PAR_VANNE;
        if instant < debut - 600 || instant >= fin + 180 {
            continue;
        }
        let consignes: Vec<f64> = vannes.iter().map(|v| consigne_vanne(aujourdhui, k, *v)).collect();
        let total: f64 = consignes.iter().sum();
        let produit = if *formule == 1 { 2 } else { 5 };
        let temps = (instant - (debut - 600)) / 60;
        let t = instant - debut;
        etat = if t < -420 {
            let part = (t + 600) as f64 / 180.0;
            (1, (total * 1.15 * part) as i64, Some(*sequence), Some(*formule), temps, None, None, None, 0, Some(produit), Some((total * 1.15) as i64), 0)
        } else if t < 0 {
            let phase = if t < -240 { 13 } else if t < -120 { 15 } else { 23 };
            (phase, (total * 1.15) as i64, Some(*sequence), Some(*formule), temps, None, None, None, 80, Some(produit), Some((total * 1.15) as i64), 0)
        } else if t < fin - debut {
            let i = (t / SECONDES_PAR_VANNE) as usize;
            let fait: f64 = consignes[..i].iter().sum();
            let part = (t % SECONDES_PAR_VANNE) as f64 / SECONDES_PAR_VANNE as f64;
            let controle = (consignes[i] * part * 10.0).round() / 10.0;
            let cumul = fait + controle;
            (35, (total * 1.15 - cumul) as i64, Some(*sequence), Some(*formule), temps, Some(vannes[i]), Some(consignes[i]), Some(controle), 80, Some(produit), None, cumul as i64)
        } else {
            let phase = if t < fin - debut + 60 { 45 } else { 49 };
            (phase, (total * 0.15) as i64, Some(*sequence), Some(*formule), temps, None, None, None, 40, Some(0), None, total as i64)
        };
    }
    let (phase, poids, sequence, formule, temps, vanne, consigne, controle, rpm, produit, doit, cumul) = etat;
    sqlx::query(
        "INSERT INTO soupe_etat(id,ts,phase,poids,sequence,formule,temps_min,vanne,consigne,controle,debit,rpm,passage,produit,doit,seuil,cumul) \
         VALUES(1,?,?,?,?,?,?,?,?,?,?,?,1,?,?,?,?) ON CONFLICT(id) DO UPDATE SET ts=excluded.ts,phase=excluded.phase,poids=excluded.poids,\
         sequence=excluded.sequence,formule=excluded.formule,temps_min=excluded.temps_min,vanne=excluded.vanne,consigne=excluded.consigne,\
         controle=excluded.controle,debit=excluded.debit,rpm=excluded.rpm,passage=excluded.passage,produit=excluded.produit,doit=excluded.doit,\
         seuil=excluded.seuil,cumul=excluded.cumul",
    )
    .bind(instant).bind(phase).bind(poids).bind(sequence).bind(formule).bind(temps).bind(vanne).bind(consigne).bind(controle)
    .bind(if phase == 35 { 1.1 } else { 0.0 }).bind(rpm).bind(produit).bind(doit).bind(doit.map(|d| d - 5)).bind(cumul)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

fn tirage(id: i64, sel: i64, n: i64) -> i64 {
    let x = (id.wrapping_mul(2_654_435_761) ^ sel.wrapping_mul(40_503)).rem_euclid(1_000_003);
    x % n.max(1)
}

/// Complément réservé au portail fictif : le travail courant d'un élevage
/// pour que chaque page ait quelque chose à montrer. Lignées, verrats,
/// inséminations et échographies de chaque truie, soins, pertes, pesées,
/// silos, compteurs d'eau et d'électricité, entretiens, truies réformées et
/// tours de contrôle. Tout est daté d'après l'âge réel des bandes. Une seule
/// fois par base, seulement si la démo n'a encore aucune insémination.
async fn completer_vitrine(pool: &SqlitePool) -> anyhow::Result<()> {
    let mut tx = pool.begin().await?;
    let demo: Option<String> = sqlx::query_scalar("SELECT valeur FROM parametre WHERE cle='demo_portal'")
        .fetch_optional(&mut *tx)
        .await?;
    anyhow::ensure!(demo.as_deref() == Some("1"), "Données de vitrine réservées à la démonstration");
    let inserted = sqlx::query("INSERT OR IGNORE INTO parametre(cle,valeur) VALUES('demo_vitrine_v1','1')")
        .execute(&mut *tx)
        .await?
        .rows_affected();
    let ia: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM evenement WHERE type='ia'").fetch_one(&mut *tx).await?;
    if inserted == 0 || ia > 0 {
        tx.commit().await?;
        return Ok(());
    }
    let aujourdhui = chrono::Local::now().date_naive();
    let jour = |mb: chrono::NaiveDate, plus: i64| (mb + chrono::Duration::days(plus)).format("%Y-%m-%d").to_string();
    let passe = |mb: chrono::NaiveDate, plus: i64| mb + chrono::Duration::days(plus) <= aujourdhui;
    let note = "Donnée de démonstration";
    let site: Option<i64> = sqlx::query_scalar("SELECT id FROM site WHERE code='DEMO-SP'").fetch_optional(&mut *tx).await?;

    // Lignées et verrats.
    for (nom, fournisseur, prolificite, croissance, ic) in [
        ("Large White (démo)", "Sélectionneur démo", 112.0, 104.0, 101.0),
        ("Landrace (démo)", "Sélectionneur démo", 109.0, 102.0, 100.0),
        ("Piétrain (démo)", "Centre d'insémination démo", 98.0, 110.0, 106.0),
    ] {
        sqlx::query("INSERT INTO lignee_genetique(nom,fournisseur,index_prolificite,index_croissance,index_ic,note) VALUES(?,?,?,?,?,?)")
            .bind(nom).bind(fournisseur).bind(prolificite).bind(croissance).bind(ic).bind(note)
            .execute(&mut *tx).await?;
    }
    let loge: Option<i64> = match sqlx::query_scalar::<_, i64>("SELECT id FROM salle WHERE nom='Verraterie'").fetch_optional(&mut *tx).await? {
        Some(salle) => Some(
            sqlx::query("INSERT INTO casesalle(salle_id,nom,nb_max_truies) VALUES(?,'Loge des verrats',4)")
                .bind(salle).execute(&mut *tx).await?.last_insert_rowid(),
        ),
        None => None,
    };
    for (code, race, mois) in [("VR-01", "Piétrain", 26), ("VR-02", "Piétrain", 14), ("VR-03", "Large White", 20), ("VR-04", "Duroc", 8)] {
        sqlx::query("INSERT INTO verrat(code,race,note,actif,case_id,statut,date_entree) VALUES(?,?,'Verrat détecteur de chaleurs (démo)',1,?,'actif',?)")
            .bind(code).bind(race).bind(loge).bind(jour(aujourdhui, -30 * mois))
            .execute(&mut *tx).await?;
    }

    // Inséminations, échographies, soins et pertes de chaque truie.
    let doses = ["Piétrain LB (démo)", "Piétrain LB (démo)", "Large White (démo)", "Landrace (démo)"];
    let portees: Vec<(i64, i64, String, i64)> = sqlx::query_as(
        "SELECT e.truie_id,e.bande_id,e.date,e.nes_vifs FROM evenement e JOIN bande b ON b.id=e.bande_id \
         JOIN truie t ON t.id=e.truie_id WHERE e.type='mise_bas' AND b.active=1 AND t.reformee=0 ORDER BY e.id",
    )
    .fetch_all(&mut *tx)
    .await?;
    for (truie, bande, date, vifs) in portees {
        let Ok(mb) = chrono::NaiveDate::parse_from_str(date.get(..10).unwrap_or(&date), "%Y-%m-%d") else { continue };
        let age = (aujourdhui - mb).num_days();
        let dose = doses[tirage(truie, 1, doses.len() as i64) as usize];
        // Le cycle de la portée actuelle : IA, écho, vaccin avant mise-bas.
        sqlx::query("INSERT INTO evenement(type,date,truie_id,bande_id,produit,nb_doses,note,suivi_actif) VALUES('ia',?,?,?,?,2,?,0)")
            .bind(jour(mb, -115)).bind(truie).bind(bande).bind(dose).bind(note).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO evenement(type,date,truie_id,bande_id,resultat,note,suivi_actif) VALUES('echo',?,?,?,'pleine',?,0)")
            .bind(jour(mb, -87)).bind(truie).bind(bande).bind(note).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO evenement(type,date,truie_id,bande_id,produit,motif,delai_attente,nb_doses,note,suivi_actif) VALUES('traitement',?,?,?,'Vaccin colibacillose (démo)','Vaccination avant mise-bas',0,1,?,0)")
            .bind(jour(mb, -14)).bind(truie).bind(bande).bind(note).execute(&mut *tx).await?;
        if age < 28 {
            // Sous la mère : fer des porcelets à 3 jours, quelques pertes.
            if passe(mb, 3) {
                sqlx::query("INSERT INTO evenement(type,date,truie_id,bande_id,produit,motif,delai_attente,nb_doses,nb_animaux,note,suivi_actif) VALUES('traitement',?,?,?,'Fer injectable porcelets (démo)','Prévention de l''anémie',0,?,?,?,0)")
                    .bind(jour(mb, 3)).bind(truie).bind(bande).bind(vifs).bind(vifs).bind(note).execute(&mut *tx).await?;
            }
            let perte = tirage(truie, 2, 10);
            let age_perte = 1 + tirage(truie, 3, 6);
            if perte < 4 && passe(mb, age_perte) && vifs > 1 {
                let cause = ["Écrasement", "Écrasement", "Diarrhée", "Mort subite"][perte as usize];
                sqlx::query("INSERT INTO perteporcelet(truie_id,bande_id,age_j,nb,cause,date) VALUES(?,?,?,1,?,?)")
                    .bind(truie).bind(bande).bind(age_perte).bind(cause).bind(jour(mb, age_perte)).execute(&mut *tx).await?;
            }
        } else {
            // Sevrée : nouvelle IA 5 jours après, écho 4 semaines plus tard.
            if passe(mb, 33) {
                sqlx::query("INSERT INTO evenement(type,date,truie_id,produit,nb_doses,note,suivi_actif) VALUES('ia',?,?,?,2,?,0)")
                    .bind(jour(mb, 33)).bind(truie).bind(dose).bind(note).execute(&mut *tx).await?;
            }
            if passe(mb, 30) {
                sqlx::query("INSERT INTO evenement(type,date,truie_id,bande_id,produit,motif,delai_attente,nb_doses,note,suivi_actif) VALUES('traitement',?,?,?,'Vaccin parvovirose-rouget (démo)','Vaccination au sevrage',0,1,?,0)")
                    .bind(jour(mb, 30)).bind(truie).bind(bande).bind(note).execute(&mut *tx).await?;
            }
            if passe(mb, 61) {
                let resultat = if tirage(truie, 4, 100) < 92 { "pleine" } else { "vide" };
                sqlx::query("INSERT INTO evenement(type,date,truie_id,resultat,note,suivi_actif) VALUES('echo',?,?,?,?,0)")
                    .bind(jour(mb, 61)).bind(truie).bind(resultat).bind(note).execute(&mut *tx).await?;
            }
        }
    }

    // Porcs : vaccins au sevrage, pesées et quelques morts dans les cases.
    let bandes: Vec<(i64, String, String)> = sqlx::query_as(
        "SELECT id,code,date_mb FROM bande WHERE active=1 AND date_mb IS NOT NULL ORDER BY date_mb DESC",
    )
    .fetch_all(&mut *tx)
    .await?;
    for (bande, code, date) in bandes {
        let Ok(mb) = chrono::NaiveDate::parse_from_str(date.get(..10).unwrap_or(&date), "%Y-%m-%d") else { continue };
        let age = (aujourdhui - mb).num_days();
        if age < 28 {
            continue;
        }
        let sevres: i64 = sqlx::query_scalar("SELECT CAST(COALESCE(SUM(nb_sevres),0) AS INTEGER) FROM evenement WHERE bande_id=? AND type='sevrage'")
            .bind(bande).fetch_one(&mut *tx).await?;
        // Stock de la bande, la veille du sevrage : c'est de là que la fiche
        // bande compte ses porcs présents (les entrées en case le jour du
        // sevrage en sortent ensuite).
        sqlx::query("INSERT INTO mouvementstock(date,bande_code,nombre,poids,libelle,type_saisie,est_stock) VALUES(?,?,?,?,'Porcelets sevrés (démo)','inventaire',1)")
            .bind(jour(mb, 27)).bind(&code).bind(sevres).bind(7.2 * sevres as f64).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO evenement(type,date,bande_id,produit,motif,delai_attente,nb_doses,nb_animaux,note,suivi_actif) VALUES('traitement',?,?,'Vaccin circovirus (démo)','Vaccination au sevrage',0,?,?,?,0)")
            .bind(jour(mb, 28)).bind(bande).bind(sevres).bind(sevres).bind(note).execute(&mut *tx).await?;
        if tirage(bande, 5, 2) == 0 && passe(mb, 40) {
            sqlx::query("INSERT INTO evenement(type,date,date_fin,bande_id,produit,motif,delai_attente,nb_doses,nb_animaux,note,suivi_actif) VALUES('traitement',?,?,?,'Antidiarrhéique (démo)','Diarrhée post-sevrage',28,?,?,?,0)")
                .bind(jour(mb, 38)).bind(jour(mb, 42)).bind(bande).bind(sevres).bind(sevres).bind(note).execute(&mut *tx).await?;
        }
        // Pesées d'un échantillon : au sevrage, en sortie de post-sevrage, et récente.
        let mut pesees = vec![(28, 7.2)];
        if age >= 77 {
            pesees.push((77, 31.0));
        }
        if age >= 35 {
            let poids = if age < 77 { 7.2 + (age - 28) as f64 * 0.48 } else { 31.0 + (age - 77) as f64 * 0.82 };
            pesees.push((age - 2, (poids * 10.0).round() / 10.0));
        }
        for (plus, poids) in pesees {
            sqlx::query("INSERT INTO pesee_bande(bande_code,date,nombre,poids_moyen,declare_par,note) VALUES(?,?,30,?,'Éleveur (démo)',?)")
                .bind(&code).bind(jour(mb, plus)).bind(poids).bind(note).execute(&mut *tx).await?;
        }
        // Morts : une ou deux par case où la bande se trouve aujourd'hui.
        let cases: Vec<(i64, String)> = sqlx::query_as(
            "SELECT c.id,s.type FROM casesalle c JOIN salle s ON s.id=c.salle_id WHERE c.id IN (SELECT case_dest_id FROM transfert WHERE espece='porc' AND bande_id=?) \
             AND (SELECT COALESCE(SUM(CASE WHEN t.case_dest_id=c.id THEN t.nombre ELSE -t.nombre END),0) FROM transfert t WHERE t.espece='porc' AND t.bande_id=? AND (t.case_dest_id=c.id OR t.case_source_id=c.id))>10",
        )
        .bind(bande).bind(bande)
        .fetch_all(&mut *tx)
        .await?;
        for (case, genre) in cases {
            let stade = if genre == "post_sevrage" { "Post-sevrage" } else { "Engraissement" };
            let depuis = if genre == "post_sevrage" { 28 } else { 77 };
            for k in 0..1 + tirage(case, 6, 2) {
                let plus = depuis + 1 + tirage(case + k, 7, (age - depuis).max(1));
                if !passe(mb, plus) {
                    continue;
                }
                let cause = ["Respiratoire", "Diarrhée", "Boiterie", "Mort subite"][tirage(case + k, 8, 4) as usize];
                let poids = if genre == "post_sevrage" { 7.0 + (plus - 28) as f64 * 0.45 } else { 31.0 + (plus - 77) as f64 * 0.8 };
                sqlx::query("INSERT INTO declarationmort(bande_code,date,stade,case_id,cause,poids,nombre,declare_par,note) VALUES(?,?,?,?,?,?,1,'Éleveur (démo)',?)")
                    .bind(&code).bind(jour(mb, plus)).bind(stade).bind(case).bind(cause).bind(poids.round()).bind(note)
                    .execute(&mut *tx).await?;
            }
        }
    }

    // Truies réformées ces derniers mois.
    for (k, (motif, prix)) in [("Âge / rang élevé", 210.0), ("Boiterie", 165.0), ("Retours en chaleur répétés", 190.0), ("Mammite", 150.0), ("Prolificité faible", 205.0), ("Âge / rang élevé", 215.0)].iter().enumerate() {
        let k = k as i64;
        sqlx::query("INSERT INTO truie(num_travail,race,statut,rang,reformee,date_reforme,motif_sortie,prix_sortie,date_entree,note) VALUES(?,?,'reformee',?,1,?,?,?,?,?)")
            .bind(format!("DEMO-R-{:03}", k + 1)).bind(["Large White", "Landrace"][(k % 2) as usize]).bind(4 + k % 5)
            .bind(jour(aujourdhui, -9 - k * 17)).bind(motif).bind(prix).bind(jour(aujourdhui, -900 - k * 40)).bind(note)
            .execute(&mut *tx).await?;
    }

    // Silos, compteurs d'eau et d'électricité, relevés chaque semaine.
    for (k, (nom, capacite)) in [("Silo truies gestantes", 18.0), ("Silo truies allaitantes", 14.0), ("Silo 1er âge", 10.0), ("Silo croissance", 24.0), ("Silo finition", 24.0)].iter().enumerate() {
        let silo = sqlx::query("INSERT INTO silo_aliment(nom,site_id,capacite_tonnes,actif) VALUES(?,?,?,1)")
            .bind(nom).bind(site).bind(capacite).execute(&mut *tx).await?.last_insert_rowid();
        for semaine in 0..8_i64 {
            let niveau = capacite * (0.2 + ((semaine * 3 + k as i64) % 8) as f64 / 10.0);
            sqlx::query("INSERT INTO releve_silo(silo_id,date,niveau_tonnes,note) VALUES(?,?,?,?)")
                .bind(silo).bind(jour(aujourdhui, -7 * (7 - semaine))).bind((niveau * 10.0).round() / 10.0).bind(note)
                .execute(&mut *tx).await?;
        }
    }
    for (nom, genre, unite, par_jour, prix, depart) in [
        ("Compteur d'eau général", "eau", "m3", 13.5, 2.4, 18_400.0),
        ("Compteur électrique général", "electricite", "kWh", 380.0, 0.21, 412_000.0),
    ] {
        let compteur = sqlx::query("INSERT INTO compteur_energie(nom,type,site_id,unite,rappel_jours,actif,note) VALUES(?,?,?,?,7,1,?)")
            .bind(nom).bind(genre).bind(site).bind(unite).bind(note).execute(&mut *tx).await?.last_insert_rowid();
        let mut index = depart;
        // Un relevé par jour sur 3 mois : les graphiques jour par jour sont pleins.
        for j in 0..91_i64 {
            index += par_jour * (0.85 + tirage(compteur, j, 30) as f64 / 100.0);
            sqlx::query("INSERT INTO releve_compteur(compteur_id,date_releve,valeur_index,prix_unitaire,note) VALUES(?,?,?,?,?)")
                .bind(compteur).bind(jour(aujourdhui, j - 90)).bind((index * 10.0).round() / 10.0).bind(prix).bind(note)
                .execute(&mut *tx).await?;
        }
    }

    // Entretiens du matériel, dont un en retard.
    for (nom, genre, il_y_a, frequence) in [
        ("Contrôle des extincteurs", "sécurité", 200, 365),
        ("Nettoyage des filtres de ventilation", "ventilation", 75, 60),
        ("Vidange du groupe électrogène", "électricité", 120, 180),
        ("Étalonnage des sondes de température", "ambiance", 30, 180),
        ("Dératisation (passage prestataire)", "sanitaire", 25, 90),
        ("Contrôle du pulvérisateur de lavage", "lavage", 300, 365),
    ] {
        sqlx::query("INSERT INTO entretien(nom,type,site,derniere_date,frequence_jours,note) VALUES(?,?,'Site principal (démo)',?,?,?)")
            .bind(nom).bind(genre).bind(jour(aujourdhui, -il_y_a)).bind(frequence).bind(note)
            .execute(&mut *tx).await?;
    }

    // Tours de contrôle de la semaine.
    for (il_y_a, texte) in [
        (6, "Tour du matin : RAS"),
        (5, "Abreuvoir case 3 du post-sevrage 2 réparé"),
        (4, "Tour du matin : RAS"),
        (3, "Gestante : deux truies boitent, à surveiller"),
        (2, "Tour du matin : RAS"),
        (1, "Livraison d'aliment finition reçue"),
        (0, "Tour du matin : RAS"),
    ] {
        sqlx::query("INSERT INTO controlequotidien(date,horodatage,categorie,statut,note,utilisateur) VALUES(?,?,'note_libre','note',?,'Éleveur (démo)')")
            .bind(jour(aujourdhui, -il_y_a)).bind(format!("{} 07:30:00", jour(aujourdhui, -il_y_a))).bind(texte)
            .execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Complément réservé au portail fictif : la démo s'ouvre sur l'accueil
/// « Cockpit », avec les critères de réforme et de cochettes et
/// des seuils d'un élevage réel (celui de l’auteur), et des places par salle
/// à l'échelle des animaux de la démo. Une seule fois : ce qu'un visiteur
/// change ensuite est gardé.
async fn apparence_comme_un_eleveur(pool: &SqlitePool) -> anyhow::Result<()> {
    let mut tx = pool.begin().await?;
    let demo: Option<String> = sqlx::query_scalar("SELECT valeur FROM parametre WHERE cle='demo_portal'")
        .fetch_optional(&mut *tx)
        .await?;
    anyhow::ensure!(demo.as_deref() == Some("1"), "Apparence de démonstration réservée à la démonstration");
    let inserted = sqlx::query("INSERT OR IGNORE INTO parametre(cle,valeur) VALUES('demo_apparence_v1','1')")
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if inserted == 1 {
        for (cle, valeur) in [
            ("accueil_style", "cockpit"),
            ("reforme_criteres", "sevres,retours"),
            ("cochette_criteres", "nv,sevres,ecrases,retours,splayleg"),
            ("seuil_chetifs_max", "20"),
            ("seuil_ecrases_max", "4"),
            ("seuil_nv_min", "13"),
            ("seuil_rang_max", "7"),
            ("seuil_retours_max", "2"),
            ("seuil_sevres_min", "11"),
            ("places_verraterie", "150"),
            ("places_gestante", "520"),
            ("places_maternite", "260"),
            ("places_post_sevrage", "4500"),
            ("places_engraissement", "3300"),
            ("places_quarantaine", "30"),
        ] {
            sqlx::query("INSERT INTO parametre(cle,valeur) VALUES(?,?) ON CONFLICT(cle) DO UPDATE SET valeur=excluded.valeur")
                .bind(cle)
                .bind(valeur)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

/// Température, humidité et ventilation fictives de chaque salle de la démo,
/// recalculées à chaque appel (toutes les 5 minutes) pour que le plan et les
/// pages d'ambiance paraissent vivants. Marquées « simulation » : aucune
/// commande n'est envoyée et l'écran le dit. Réservé au portail fictif.
pub async fn ambiance_fictive(pool: &SqlitePool) -> anyhow::Result<()> {
    let demo: Option<String> = sqlx::query_scalar("SELECT valeur FROM parametre WHERE cle='demo_portal'")
        .fetch_optional(pool)
        .await?;
    anyhow::ensure!(demo.as_deref() == Some("1"), "Mesures fictives réservées à la démonstration");
    let instant = chrono::Utc::now().timestamp();
    // Heure locale approximative (UTC+1) : plus chaud l'après-midi.
    let heure = ((instant + 3600) % 86400) as f64 / 3600.0;
    let jour = ((heure - 9.0) / 24.0 * std::f64::consts::TAU).sin();
    let salles: Vec<(i64, String)> = sqlx::query_as("SELECT id, lower(COALESCE(type,'')) FROM salle").fetch_all(pool).await?;
    let mut tx = pool.begin().await?;
    for (id, genre) in salles {
        // Consigne, humidité et ventilation de base selon le type de salle.
        let (consigne, humidite, ventil) = if genre.starts_with("mat") {
            (24.0, 62.0, 30.0)
        } else if genre.starts_with("post") {
            (26.0, 58.0, 35.0)
        } else if genre.starts_with("engr") {
            (20.5, 68.0, 50.0)
        } else if genre.starts_with("gest") {
            (20.0, 66.0, 40.0)
        } else if genre.starts_with("verr") {
            (19.0, 66.0, 40.0)
        } else {
            (21.0, 65.0, 35.0)
        };
        // Petit écart propre à chaque salle et lente variation dans la journée.
        let propre = (((id * 37) % 11) as f64 - 5.0) / 10.0;
        let vague = ((instant as f64 / 1800.0) + id as f64).sin() * 0.2;
        let t = ((consigne + propre + jour * 0.6 + vague) * 10.0).round() / 10.0;
        let h = (humidite - jour * 4.0 + propre * 3.0).round();
        let v = (ventil + jour * 12.0 + propre * 6.0).clamp(10.0, 100.0).round();
        sqlx::query(
            "INSERT INTO ambiance_etat(salle_id,ts,t,h,consigne,ventil,mode,sonde_ok,message) \
             VALUES(?,?,?,?,?,?,'simulation',1,NULL) ON CONFLICT(salle_id) DO UPDATE SET \
             ts=excluded.ts,t=excluded.t,h=excluded.h,consigne=excluded.consigne,\
             ventil=excluded.ventil,mode=excluded.mode,sonde_ok=1,message=NULL",
        )
        .bind(id)
        .bind(instant)
        .bind(t)
        .bind(h)
        .bind(consigne)
        .bind(v)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Complément réservé au portail fictif : la démo montre les mêmes menus et
/// réglages qu'un élevage équipé (modules, conduite réglée, salles d'un site
/// complet). Une seule fois par base ; aucune saisie existante modifiée.
async fn comme_un_elevage_equipe(pool: &SqlitePool) -> anyhow::Result<()> {
    let mut tx = pool.begin().await?;
    let demo: Option<String> = sqlx::query_scalar("SELECT valeur FROM parametre WHERE cle='demo_portal'")
        .fetch_optional(&mut *tx)
        .await?;
    anyhow::ensure!(demo.as_deref() == Some("1"), "Complément d'équipement réservé à la démonstration");
    let inserted = sqlx::query("INSERT OR IGNORE INTO parametre(cle,valeur) VALUES('demo_environnement_v1','1')")
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if inserted == 0 {
        tx.commit().await?;
        return Ok(());
    }
    let bandes: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM bande WHERE active=1").fetch_one(&mut *tx).await?;
    let reglages = [
        ("module_equipements", "1".to_string()),
        ("module_machine_soupe", "1".to_string()),
        ("module_prestataires", "1".to_string()),
        ("module_charcutiers_rfid", "1".to_string()),
        ("module_genetique", "1".to_string()),
        ("module_vente_directe", "1".to_string()),
        ("module_inventaire_tournant", "1".to_string()),
        ("type_elevage", "naisseur_engraisseur".to_string()),
        ("equipements_masques", "laezh,treizh,kren".to_string()),
        ("nombre_bandes", bandes.max(1).to_string()),
    ];
    for (cle, valeur) in reglages {
        sqlx::query("INSERT INTO parametre(cle,valeur) VALUES(?,?) ON CONFLICT(cle) DO NOTHING")
            .bind(cle)
            .bind(valeur)
            .execute(&mut *tx)
            .await?;
    }
    // Les salles vont sur le site principal (celui de la maternité de démo).
    let site: Option<i64> = sqlx::query_scalar(
        "SELECT COALESCE((SELECT site_id FROM salle WHERE nom='Maternité démo' LIMIT 1),(SELECT MIN(id) FROM site))",
    )
    .fetch_one(&mut *tx)
    .await?;
    if let Some(site) = site {
        for (ordre, (nom, genre, cases)) in SALLES_DEMO.iter().enumerate() {
            let existe: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM salle WHERE nom=?").bind(nom).fetch_one(&mut *tx).await?;
            if existe == 0 {
                sqlx::query("INSERT INTO salle(site_id,nom,type,nb_cases,ordre) VALUES(?,?,?,?,?)")
                    .bind(site)
                    .bind(nom)
                    .bind(genre)
                    .bind(cases)
                    .bind(ordre as i64 + 2)
                    .execute(&mut *tx)
                    .await?;
            }
        }
    }
    tx.commit().await?;
    Ok(())
}

/// Complément versionné réservé au portail fictif. Ne modifie aucune saisie
/// existante et ignore les bandes dont l'économie a déjà été renseignée.
async fn completer_economie(pool: &SqlitePool) -> anyhow::Result<()> {
    let mut tx = pool.begin().await?;
    let demo: Option<String> =
        sqlx::query_scalar("SELECT valeur FROM parametre WHERE cle='demo_portal'")
            .fetch_optional(&mut *tx)
            .await?;
    anyhow::ensure!(
        demo.as_deref() == Some("1"),
        "Complément économique réservé à la démonstration"
    );
    // L'écriture acquiert le verrou avant toute lecture du jeu à compléter.
    let inserted =
        sqlx::query("INSERT OR IGNORE INTO parametre(cle,valeur) VALUES('demo_economie_v1','1')")
            .execute(&mut *tx)
            .await?
            .rows_affected();
    if inserted == 0 {
        tx.commit().await?;
        return Ok(());
    }
    // Remonter plus loin que cinq ans de naissances : les ventes arrivent
    // six mois plus tard. Les sept bandes actives restent inchangées.
    loop {
        let ancienne: Option<(i64, String)> = sqlx::query_as(
            "SELECT b.id,b.date_mb FROM bande b JOIN demoobjet d ON d.table_name='bande' AND d.row_id=b.id
             WHERE b.code LIKE 'DEMO-%' AND date(b.date_mb) IS NOT NULL ORDER BY b.date_mb LIMIT 1"
        ).fetch_optional(&mut *tx).await?;
        let Some((id, date)) = ancienne else { break };
        let suffisant: bool = sqlx::query_scalar(
            "SELECT date(?) <= date('now','localtime','start of month','-5 years','-180 days')",
        )
        .bind(&date)
        .fetch_one(&mut *tx)
        .await?;
        if suffisant {
            break;
        }
        let archive = sqlx::query("INSERT INTO bande(code,date_mb,site,note,active,cs_truies_saillies,cs_pleines,cs_truies_mb,cs_nt_portee,cs_nv_portee,cs_mn_portee,cs_sevres_portee,cs_total_sevres,cs_tx_pertes_nv,cs_poids_sevrage,cs_gmq_ps,cs_gmq_engr,cs_gmq_nv)
            SELECT 'DEMO-HIST-'||date(date_mb,'-21 days'),date(date_mb,'-21 days'),site,'Historique fictif — conduite en 7 bandes, cycle tous les 21 jours',0,cs_truies_saillies,cs_pleines,cs_truies_mb,cs_nt_portee,cs_nv_portee,cs_mn_portee,cs_sevres_portee,cs_total_sevres,cs_tx_pertes_nv,cs_poids_sevrage,cs_gmq_ps,cs_gmq_engr,cs_gmq_nv FROM bande WHERE id=?")
            .bind(id).execute(&mut *tx).await?.last_insert_rowid();
        sqlx::query("INSERT INTO demoobjet(table_name,row_id) VALUES('bande',?)")
            .bind(archive)
            .execute(&mut *tx)
            .await?;
    }
    let bandes: Vec<(i64, String, String, i64, i64)> = sqlx::query_as(
        "SELECT b.id,b.code,b.date_mb,CAST(ROUND(b.cs_total_sevres*0.96) AS INTEGER),CAST(julianday(date('now','localtime'))-julianday(b.date_mb) AS INTEGER) FROM bande b
         WHERE b.id IN(SELECT row_id FROM demoobjet WHERE table_name='bande')
         AND b.code LIKE 'DEMO-%' AND date(b.date_mb)<=date('now','localtime') AND b.cs_total_sevres>0
         AND NOT EXISTS(SELECT 1 FROM ventelot v WHERE v.bande_id=b.id)
         AND NOT EXISTS(SELECT 1 FROM affectationfacturebande a WHERE a.bande_id=b.id)
         AND NOT EXISTS(SELECT 1 FROM livraisonaliment a WHERE a.bande_id=b.id)
         AND NOT EXISTS(SELECT 1 FROM achatveto a WHERE a.bande_id=b.id)
         AND NOT EXISTS(SELECT 1 FROM achatsemence a WHERE a.bande_id=b.id)
         AND NOT EXISTS(SELECT 1 FROM achatgenetique a WHERE a.bande_code=b.code) ORDER BY b.id"
    ).fetch_all(&mut *tx).await?;
    for (id, code, date, porcs, age) in bandes {
        // Hypothèses illustratives uniquement, pas des références de marché.
        let prix = 1.85 + (id % 7) as f64 * 0.05;
        let poids = porcs as f64 * 95.0;
        let recette = (poids * prix * 100.0).round() / 100.0;
        let mut objets = Vec::new();
        let mut factures = Vec::new();
        if age >= 180 {
            let vente = sqlx::query("INSERT INTO venteapport(date,num_apport,bande_id,frappe,nb_porcs,poids_total,poids_moyen,prix_moyen,montant_ht,montant_net,tmp,lots_json) VALUES(date(?,'+180 days'),?,?,?, ?,?,95,?,?,?,61,'[]')")
            .bind(&date).bind(format!("FICTIF-{code}")).bind(id).bind(&code).bind(porcs).bind(poids).bind(prix).bind(recette).bind(recette)
            .execute(&mut *tx).await?.last_insert_rowid();
            objets.push(("venteapport", vente));
        }
        for (stade, decalage, ration, tarif) in [
            ("gestation", -60, 0.035, 290.0),
            ("lactation", 7, 0.025, 340.0),
            ("ps", 35, 0.025, 450.0),
            ("croissance", 75, 0.09, 320.0),
            ("finition", 130, 0.14, 295.0),
        ] {
            if age < decalage {
                continue;
            }
            let tonnes = (porcs as f64 * ration * 1000.0).round() / 1000.0;
            let aliment = sqlx::query("INSERT INTO livraisonaliment(date,fournisseur,produit,stade_aliment,tonnage,pu_ht,montant_ht,num_facture,bande_id) VALUES(date(?,?),'Fournisseur fictif',?,?, ?,?,?,?,?)")
                .bind(&date).bind(format!("{decalage:+} days")).bind(format!("Aliment {stade} fictif")).bind(stade).bind(tonnes).bind(tarif).bind((tonnes*tarif*100.0).round()/100.0).bind(format!("FICTIF-AL-{stade}-{code}")).bind(id)
                .execute(&mut *tx).await?.last_insert_rowid();
            objets.push(("livraisonaliment", aliment));
            factures.push(("aliment", aliment));
        }
        if age >= 30 {
            let veto = sqlx::query("INSERT INTO achatveto(date,fournisseur,produit,quantite,pu_ht,montant_ht,num_facture,bande_id) VALUES(date(?,'+30 days'),'Fournisseur fictif','Frais sanitaires fictifs',1,?,?,?,?)")
            .bind(&date).bind(porcs as f64*4.0).bind(porcs as f64*4.0).bind(format!("FICTIF-VE-{code}")).bind(id)
            .execute(&mut *tx).await?.last_insert_rowid();
            objets.push(("achatveto", veto));
            factures.push(("veto", veto));
        }
        let semence = sqlx::query("INSERT INTO achatsemence(date,num_facture,fournisseur,designation,nb_doses,montant_ht,bande_id,note) VALUES(date(?),?,'Fournisseur fictif','Semence démonstration',250,1750,?,'Données fictives, sans valeur comptable')")
            .bind(&date).bind(format!("FICTIF-SE-{code}")).bind(id)
            .execute(&mut *tx).await?.last_insert_rowid();
        let genetique = sqlx::query("INSERT INTO achatgenetique(date,num_facture,fournisseur,designation,nb_animaux,poids_total,prix_moyen,montant_ht,montant_net,bande_code,note) VALUES(date(?),?,'Fournisseur fictif','Cochettes de renouvellement fictives',20,2600,4,10400,10400,?,'Données fictives, sans valeur comptable')")
            .bind(&date).bind(format!("FICTIF-GE-{code}")).bind(&code).execute(&mut *tx).await?.last_insert_rowid();
        objets.extend([("achatsemence", semence), ("achatgenetique", genetique)]);
        factures.extend([("semence", semence), ("genetique", genetique)]);
        for (table, row) in objets {
            sqlx::query("INSERT INTO demoobjet(table_name,row_id) VALUES(?,?)")
                .bind(table)
                .bind(row)
                .execute(&mut *tx)
                .await?;
        }
        for (categorie, facture) in factures {
            let lien = sqlx::query(
                "INSERT INTO affectationfacturebande(categorie,facture_id,bande_id) VALUES(?,?,?)",
            )
            .bind(categorie)
            .bind(facture)
            .bind(id)
            .execute(&mut *tx)
            .await?
            .last_insert_rowid();
            sqlx::query(
                "INSERT INTO demoobjet(table_name,row_id) VALUES('affectationfacturebande',?)",
            )
            .bind(lien)
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    Ok(())
}
pub async fn valid(pool: &SqlitePool, id: i64, now: i64) -> bool {
    sqlx::query_scalar::<_,i64>("SELECT COUNT(*) FROM utilisateur u LEFT JOIN demo_acces d ON d.utilisateur_id=u.id WHERE u.id=? AND u.actif=1 AND ((u.identifiant='admin' AND u.role='admin') OR d.expire>?)").bind(id).bind(now).fetch_one(pool).await.unwrap_or(0)==1
}
pub fn blocked(path: &str) -> bool {
    if public() && (path.starts_with("/mon-compte/mdp") || path.starts_with("/demo/acces")) {
        return true;
    }
    [
        "/maj",
        "/sauvegarde",
        "/restaurer",
        "/reglages/maj",
        "/parametres",
        "/utilisateurs",
        "/import",
        "/economique/import",
        "/contact/envoyer",
        "/notifications",
        "/vente-directe/notifier",
        "/vente-directe/communications",
    ]
    .iter()
    .any(|prefix| path.starts_with(prefix))
}
pub async fn prune(pool: &SqlitePool) -> anyhow::Result<()> {
    let cutoff = chrono::Utc::now().timestamp() - 90 * 86400;
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM demo_suggestion WHERE cree<?")
        .bind(cutoff)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE controlequotidien SET utilisateur='Ancien testeur' WHERE utilisateur IN (SELECT u.nom FROM utilisateur u JOIN demo_acces d ON d.utilisateur_id=u.id WHERE d.cree<?)").bind(cutoff).execute(&mut *tx).await?;
    sqlx::query("UPDATE utilisateur SET actif=0,nom='Ancien testeur',prenom=NULL,identifiant='expire-'||id,hash_mdp='' WHERE id IN(SELECT utilisateur_id FROM demo_acces WHERE cree<?)").bind(cutoff).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM session_web WHERE uid IN(SELECT utilisateur_id FROM demo_acces WHERE cree<?)")
        .bind(cutoff)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM demo_acces WHERE cree<?")
        .bind(cutoff)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}


/// Catalogue de vente directe de la démo (produits, prix, photos de
/// l'élevage), une session de vente ouverte et quelques commandes de clients
/// fictifs. Réservé au portail de démonstration, dont la base est dédiée :
/// rien n'est créé si des produits existent déjà.
const PRODUITS_DEMO: &[(&str, f64, &str, Option<&[u8]>)] = &[
    ("Côte échine", 6.5, "kg", Some(include_bytes!("../resources/demo-vente-directe/01.jpg"))),
    ("Côte première", 6.5, "kg", Some(include_bytes!("../resources/demo-vente-directe/02.jpg"))),
    ("Rôti échine avec os", 6.5, "kg", Some(include_bytes!("../resources/demo-vente-directe/03.jpg"))),
    ("Rôti filet avec os", 6.5, "kg", Some(include_bytes!("../resources/demo-vente-directe/04.jpg"))),
    ("Palette", 6.5, "kg", Some(include_bytes!("../resources/demo-vente-directe/05.jpg"))),
    ("Sauté", 6.5, "kg", Some(include_bytes!("../resources/demo-vente-directe/06.jpg"))),
    ("Poitrine à griller", 6.5, "kg", Some(include_bytes!("../resources/demo-vente-directe/07.jpg"))),
    ("Ribs", 6.5, "kg", Some(include_bytes!("../resources/demo-vente-directe/08.jpg"))),
    ("Poitrine morceaux", 6.5, "kg", Some(include_bytes!("../resources/demo-vente-directe/09.jpg"))),
    ("Jarret", 6.5, "kg", Some(include_bytes!("../resources/demo-vente-directe/10.jpg"))),
    ("Rôti dans le jambon", 6.5, "kg", Some(include_bytes!("../resources/demo-vente-directe/11.jpg"))),
    ("Rouelle de jambon", 6.5, "kg", Some(include_bytes!("../resources/demo-vente-directe/12.jpg"))),
    ("Saucisse nature", 6.5, "kg", Some(include_bytes!("../resources/demo-vente-directe/13.jpg"))),
    ("Saucisse herbe", 6.5, "kg", Some(include_bytes!("../resources/demo-vente-directe/14.jpg"))),
    ("Chipolatas nature", 7.0, "kg", Some(include_bytes!("../resources/demo-vente-directe/15.jpg"))),
    ("Chipolatas herbe", 7.0, "kg", Some(include_bytes!("../resources/demo-vente-directe/16.jpg"))),
    ("Filet mignon", 8.0, "kg", Some(include_bytes!("../resources/demo-vente-directe/17.jpg"))),
    ("tranche pâté campagne (100g)", 2.0, "pièce", Some(include_bytes!("../resources/demo-vente-directe/18.jpg"))),
    ("tranche pâté campagne (200g)", 2.5, "pièce", Some(include_bytes!("../resources/demo-vente-directe/19.jpg"))),
    ("Tête", 5.0, "pièce", Some(include_bytes!("../resources/demo-vente-directe/20.jpg"))),
    ("Oreille", 0.5, "pièce", Some(include_bytes!("../resources/demo-vente-directe/21.jpg"))),
    ("Langue", 2.0, "pièce", Some(include_bytes!("../resources/demo-vente-directe/22.jpg"))),
    ("Joue", 1.5, "pièce", Some(include_bytes!("../resources/demo-vente-directe/23.jpg"))),
    ("Pieds", 1.0, "pièce", Some(include_bytes!("../resources/demo-vente-directe/24.jpg"))),
    ("Cochon entier (env. 90kg)", 350.0, "pièce", Some(include_bytes!("../resources/demo-vente-directe/25.jpg"))),
    ("Demi Porc (env. 45kg)", 180.0, "pièce", Some(include_bytes!("../resources/demo-vente-directe/26.jpg"))),
];

async fn vente_directe(pool: &SqlitePool) -> anyhow::Result<()> {
    let existants: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM produitventedirecte")
        .fetch_one(pool)
        .await?;
    if existants > 0 {
        return Ok(());
    }
    let today = chrono::Local::now().date_naive();
    let jour = |d: i64| (today + chrono::Duration::days(d)).format("%Y-%m-%d").to_string();
    let mut tx = pool.begin().await?;
    let mut ids = Vec::new();
    for (ordre, (nom, prix, unite, image)) in PRODUITS_DEMO.iter().enumerate() {
        let stock = if *unite == "kg" { 12.0 } else { 4.0 };
        let id = sqlx::query("INSERT INTO produitventedirecte(nom,prix,unite,actif,ordre,quantite_disponible,image_data,image_mime) VALUES(?,?,?,1,?,?,?,?)")
            .bind(nom)
            .bind(prix)
            .bind(unite)
            .bind(ordre as i64 + 1)
            .bind(stock)
            .bind(image.map(|b| b.to_vec()))
            .bind(image.map(|_| "image/jpeg"))
            .execute(&mut *tx)
            .await?
            .last_insert_rowid();
        ids.push((id, *nom, *prix, *unite));
    }
    let session = sqlx::query("INSERT INTO sessionventedirecte(nom,date_creation,date_livraison,nb_porcs,bande_reference,active,notes,date_limite_commandes) VALUES('Colis du mois (démo)',?,?,3,'Démo',1,'Session de démonstration',?)")
        .bind(jour(-5))
        .bind(jour(9))
        .bind(jour(6))
        .execute(&mut *tx)
        .await?
        .last_insert_rowid();
    let commandes: [(&str, &str, &[(usize, f64)]); 6] = [
        ("Martin Claire", "validee", &[(0, 1.5), (12, 2.0), (16, 1.0)]),
        ("Dubois Patrick", "validee", &[(24, 1.0)]),
        ("Lefèvre Anne", "prete", &[(3, 2.0), (14, 1.0), (17, 2.0)]),
        ("Moreau Julien", "validee", &[(7, 1.2), (8, 1.0), (13, 1.5)]),
        ("Bernard Sophie", "livree", &[(5, 2.0), (6, 1.0), (21, 2.0)]),
        ("Petit Laurent", "validee", &[(25, 1.0), (15, 1.0)]),
    ];
    for (n, (client, statut, lignes)) in commandes.iter().enumerate() {
        let lignes: Vec<_> = lignes.iter().filter_map(|(i, q)| ids.get(*i).map(|p| (p, *q))).collect();
        let total: f64 = lignes.iter().map(|((_, _, prix, _), q)| prix * q).sum();
        let commande = sqlx::query("INSERT INTO commandeventedirecte(cree_le,nom_client,telephone,email,statut,total,session_vente_id) VALUES(?,?,?,NULL,?,?,?)")
            .bind(format!("{} 1{}:{}0:00", jour(-4 + n as i64 / 2), n, n))
            .bind(client)
            .bind(format!("06 00 00 00 0{n}"))
            .bind(statut)
            .bind((total * 100.0).round() / 100.0)
            .bind(session)
            .execute(&mut *tx)
            .await?
            .last_insert_rowid();
        for ((id, nom, prix, unite), q) in lignes {
            sqlx::query("INSERT INTO lignecommandeventedirecte(commande_id,produit_id,nom_produit,prix_unitaire,unite,quantite,total_ligne) VALUES(?,?,?,?,?,?,?)")
                .bind(commande)
                .bind(id)
                .bind(nom)
                .bind(prix)
                .bind(unite)
                .bind(q)
                .bind(((prix * q) * 100.0).round() / 100.0)
                .execute(&mut *tx)
                .await?;
        }
    }
    sqlx::query("INSERT INTO parametre(cle,valeur) VALUES('module_vente_directe','1') ON CONFLICT(cle) DO UPDATE SET valeur='1'")
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn la_demo_a_les_menus_et_les_salles_d_un_elevage_equipe() -> anyhow::Result<()> {
        let p = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await?;
        sqlx::raw_sql(include_str!("../migrations/0001_schema.sql")).execute(&p).await?;
        assert!(comme_un_elevage_equipe(&p).await.is_err(), "jamais sur une vraie base");
        sqlx::raw_sql("INSERT INTO parametre(cle,valeur) VALUES('demo_portal','1'),('module_genetique','0');
          INSERT INTO site(id,code,nom) VALUES(1,'P','Site principal (démo)');
          INSERT INTO salle(site_id,nom,type,nb_cases,ordre) VALUES(1,'Maternité démo','maternité',1,1);
          INSERT INTO bande(code,active) VALUES('DEMO-B1',1),('DEMO-B2',1),('DEMO-B3',1);").execute(&p).await?;
        comme_un_elevage_equipe(&p).await?;
        comme_un_elevage_equipe(&p).await?;
        let lire = |cle: &'static str| {
            let p = p.clone();
            async move { sqlx::query_scalar::<_, String>("SELECT valeur FROM parametre WHERE cle=?").bind(cle).fetch_one(&p).await }
        };
        assert_eq!(lire("module_equipements").await?, "1");
        assert_eq!(lire("nombre_bandes").await?, "3");
        assert_eq!(lire("module_genetique").await?, "0", "un réglage déjà fait est gardé");
        let salles: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM salle").fetch_one(&p).await?;
        assert_eq!(salles, 1 + SALLES_DEMO.len() as i64, "ajoutées une seule fois");
        // Plan : image et repères posés une seule fois.
        sqlx::raw_sql(include_str!("../migrations/0015_plan.sql")).execute(&p).await?;
        sqlx::raw_sql(include_str!("../migrations/0029_plan_repere.sql")).execute(&p).await?;
        sqlx::raw_sql("ALTER TABLE plan_repere ADD COLUMN w REAL; ALTER TABLE plan_repere ADD COLUMN h REAL;").execute(&p).await?;
        plan_demo(&p).await?;
        plan_demo(&p).await?;
        let image: Vec<u8> = sqlx::query_scalar("SELECT image_data FROM plan_reglage WHERE id=1").fetch_one(&p).await?;
        assert!(image.starts_with(b"\x89PNG"));
        let reperes: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM plan_repere").fetch_one(&p).await?;
        assert_eq!(reperes, REPERES_DEMO.len() as i64);
        let orphelins: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM plan_repere WHERE type='salle' AND ref_id NOT IN (SELECT id FROM salle)").fetch_one(&p).await?;
        assert_eq!(orphelins, 0);
        // Mesures fictives : une par salle, réelles en apparence, rafraîchies.
        sqlx::raw_sql(include_str!("../migrations/0005_ambiance.sql")).execute(&p).await?;
        ambiance_fictive(&p).await?;
        ambiance_fictive(&p).await?;
        let mesures: Vec<(String, f64, f64, f64, String)> = sqlx::query_as(
            "SELECT s.nom, e.t, e.h, e.ventil, e.mode FROM ambiance_etat e JOIN salle s ON s.id=e.salle_id",
        )
        .fetch_all(&p)
        .await?;
        assert_eq!(mesures.len() as i64, salles);
        for (nom, t, h, v, mode) in &mesures {
            assert!((17.0..28.0).contains(t), "{nom} : {t} °C");
            assert!((45.0..80.0).contains(h), "{nom} : {h} %");
            assert!((10.0..=100.0).contains(v), "{nom} : ventil {v} %");
            assert_eq!(mode, "simulation");
        }
        sqlx::query("UPDATE parametre SET valeur='0' WHERE cle='demo_portal'").execute(&p).await?;
        assert!(ambiance_fictive(&p).await.is_err(), "jamais sur une vraie base");
        Ok(())
    }
    #[tokio::test]
    async fn les_vaccins_de_la_demo_ont_un_retard_et_un_du_jour() -> anyhow::Result<()> {
        let p = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await?;
        sqlx::raw_sql("CREATE TABLE parametre(cle TEXT PRIMARY KEY,valeur TEXT); INSERT INTO parametre VALUES('demo_portal','1');
          CREATE TABLE bande(id INTEGER PRIMARY KEY,code TEXT,date_mb TEXT,active INTEGER);
          CREATE TABLE acteprotocole(id INTEGER PRIMARY KEY,libelle TEXT,cible TEXT,reference TEXT,jour INTEGER,produit TEXT,dose TEXT,unite TEXT,voie TEXT,aiguille TEXT,categorie TEXT,actif INTEGER);
          CREATE TABLE acterealise(id INTEGER PRIMARY KEY,acte_id INTEGER,bande_id INTEGER,date_realise TEXT,note TEXT);
          INSERT INTO bande VALUES(1,'B1',date('now','localtime'),1),(2,'B2',date('now','localtime','-21 days'),1),(3,'B3',date('now','localtime','-42 days'),1);").execute(&p).await?;
        super::sanitaire_demo(&p).await?;
        super::sanitaire_demo(&p).await?;
        let actes: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM acteprotocole").fetch_one(&p).await?;
        assert_eq!(actes, 3);
        let faits: Vec<(String, i64)> = sqlx::query_as(
            "SELECT a.libelle,r.bande_id FROM acterealise r JOIN acteprotocole a ON a.id=r.acte_id ORDER BY 1,2",
        )
        .fetch_all(&p)
        .await?;
        // Grippe de B2 (il y a 7 j) en retard, rappel de B3 pour aujourd'hui.
        assert_eq!(
            faits,
            vec![("Grippe porcine".into(), 3), ("Vermifugation".into(), 2), ("Vermifugation".into(), 3)]
        );
        Ok(())
    }

    #[test]
    fn partage_des_animaux_et_des_salles() {
        assert_eq!(partager(10, 3), vec![4, 3, 3]);
        assert_eq!(partager(5, 0), Vec::<i64>::new());
        assert_eq!(repartir(2, &[1, 2, 3]), vec![vec![1], vec![2, 3]]);
        assert_eq!(repartir(3, &[1, 2]), vec![vec![1], vec![1], vec![2]]);
        assert_eq!(repartir(2, &[1, 2, 3, 4, 5]), vec![vec![1, 2], vec![3, 4, 5]]);
    }

    #[tokio::test]
    async fn la_soupe_fictive_a_son_historique_sans_doublon() -> anyhow::Result<()> {
        let chemin = std::env::temp_dir().join(format!("eo-demo-soupe-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&chemin);
        let options = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(&chemin)
            .create_if_missing(true)
            .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal);
        let p = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect_with(options).await?;
        crate::db::etablir_schema(&p).await?;
        assert!(soupe_fictive(&p).await.is_err(), "jamais sur une vraie base");
        sqlx::query("INSERT OR REPLACE INTO parametre(cle,valeur) VALUES('demo_portal','1')").execute(&p).await?;
        soupe_fictive(&p).await?;
        let lignes: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM soupe_distribution").fetch_one(&p).await?;
        let jours: i64 = sqlx::query_scalar("SELECT COUNT(DISTINCT jour) FROM soupe_distribution").fetch_one(&p).await?;
        assert!(lignes > 3_500 && jours >= 60, "{lignes} lignes sur {jours} jours");
        soupe_fictive(&p).await?;
        let encore: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM soupe_distribution").fetch_one(&p).await?;
        assert_eq!(encore, lignes, "pas de doublon au deuxième passage");
        let doublons: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM (SELECT jour,sequence,formule,vanne FROM soupe_distribution GROUP BY 1,2,3,4 HAVING COUNT(*)>1)").fetch_one(&p).await?;
        assert_eq!(doublons, 0);
        let futur: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM soupe_distribution WHERE ts>strftime('%s','now')").fetch_one(&p).await?;
        assert_eq!(futur, 0, "rien dans le futur");
        let alarmes: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM soupe_evenement WHERE phase=37").fetch_one(&p).await?;
        assert!(alarmes > 0, "quelques alarmes de débit");
        let etat: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM soupe_etat WHERE ts>=strftime('%s','now')-5").fetch_one(&p).await?;
        assert_eq!(etat, 1, "état en direct à jour");
        assert_eq!(crate::soupe::produits(&p).await.get(5).map(String::as_str), Some("Finition démo"));
        p.close().await;
        for fin in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{fin}", chemin.display()));
        }
        Ok(())
    }

    #[tokio::test]
    async fn la_demo_range_chaque_animal_dans_une_case() -> anyhow::Result<()> {
        // Le schéma complet exige le mode WAL : base dans un fichier temporaire.
        let chemin = std::env::temp_dir().join(format!("eo-demo-cases-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&chemin);
        let options = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(&chemin)
            .create_if_missing(true)
            .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal);
        let p = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect_with(options).await?;
        crate::db::etablir_schema(&p).await?;
        sqlx::query("INSERT OR REPLACE INTO parametre(cle,valeur) VALUES('demo_portal','1')").execute(&p).await?;
        let mut tx = p.begin().await?;
        crate::demo::activer(&mut tx).await?;
        tx.commit().await?;
        comme_un_elevage_equipe(&p).await?;
        cases_et_animaux(&p).await?;
        cases_et_animaux(&p).await?;
        let hors_salles: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM truie t LEFT JOIN salle s ON s.id=t.salle_id LEFT JOIN casesalle c ON c.id=t.case_id \
             WHERE t.reformee=0 AND (c.salle_id IS NOT t.salle_id OR s.nom NOT IN ('Verraterie','Gestante','Mater 1','Mater 2','Mater 3'))",
        )
        .fetch_one(&p)
        .await?;
        assert_eq!(hors_salles, 0, "chaque truie dans une case de verraterie, gestante ou maternité");
        let vieille: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM salle WHERE nom='Maternité démo'").fetch_one(&p).await?;
        assert_eq!(vieille, 0, "l'ancienne salle vide disparaît");
        let places_partagees: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM (SELECT case_id FROM truie t JOIN salle s ON s.id=t.salle_id WHERE s.type='maternite' GROUP BY case_id HAVING COUNT(*)>1)",
        )
        .fetch_one(&p)
        .await?;
        assert_eq!(places_partagees, 0, "une truie par place en maternité");
        for nom in ["Mater 1", "Mater 2", "Mater 3", "Verraterie", "Gestante"] {
            let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM truie t JOIN salle s ON s.id=t.salle_id WHERE s.nom=?").bind(nom).fetch_one(&p).await?;
            assert!(n > 0, "{nom} vide");
        }
        // Porcs : chaque case de post-sevrage et d'engraissement est occupée,
        // et les porcs sevrés de chaque bande se retrouvent tous quelque part.
        let vides: Vec<String> = sqlx::query_scalar(
            "SELECT s.nom||' '||c.nom FROM casesalle c JOIN salle s ON s.id=c.salle_id WHERE s.type IN ('post_sevrage','engraissement') \
             AND COALESCE((SELECT SUM(CASE WHEN t.case_dest_id=c.id THEN t.nombre ELSE -t.nombre END) FROM transfert t \
               WHERE t.espece='porc' AND (t.case_dest_id=c.id OR t.case_source_id=c.id)),0)<=0",
        )
        .fetch_all(&p)
        .await?;
        assert!(vides.is_empty(), "cases vides : {vides:?}");
        let ecart: i64 = sqlx::query_scalar(
            "SELECT COALESCE(SUM(ABS(s.n - COALESCE(x.n,0))),0) FROM \
               (SELECT bande_id, SUM(nb_sevres) n FROM evenement WHERE type='sevrage' GROUP BY bande_id) s \
             LEFT JOIN (SELECT bande_id, SUM(CASE WHEN case_source_id IS NULL THEN nombre ELSE 0 END) n FROM transfert WHERE espece='porc' GROUP BY bande_id) x \
               ON x.bande_id=s.bande_id",
        )
        .fetch_one(&p)
        .await?;
        assert_eq!(ecart, 0, "tous les porcs sevrés sont placés");
        let truies_transferts: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM transfert WHERE espece='truie'").fetch_one(&p).await?;
        let truies: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM truie WHERE reformee=0").fetch_one(&p).await?;
        assert_eq!(truies_transferts, truies, "rangées une seule fois");
        // Vitrine : chaque page a ses données, posées une seule fois.
        completer_vitrine(&p).await?;
        completer_vitrine(&p).await?;
        let compter = |sql: &'static str| {
            let p = p.clone();
            async move { sqlx::query_scalar::<_, i64>(sql).fetch_one(&p).await }
        };
        let truies_ia = compter("SELECT COUNT(DISTINCT truie_id) FROM evenement WHERE type='ia'").await?;
        assert_eq!(truies_ia, truies, "chaque truie a son insémination");
        assert!(compter("SELECT COUNT(*) FROM evenement WHERE type='echo' AND resultat='pleine'").await? > truies);
        assert!(compter("SELECT COUNT(*) FROM evenement WHERE type='traitement'").await? > truies);
        assert_eq!(compter("SELECT COUNT(*) FROM verrat").await?, 4);
        assert_eq!(compter("SELECT COUNT(*) FROM lignee_genetique").await?, 3);
        assert!(compter("SELECT COUNT(*) FROM declarationmort").await? > 10);
        assert!(compter("SELECT COUNT(*) FROM pesee_bande").await? > 5);
        assert_eq!(compter("SELECT COUNT(*) FROM truie WHERE reformee=1").await?, 6);
        assert_eq!(compter("SELECT COUNT(*) FROM releve_compteur").await?, 182);
        assert_eq!(compter("SELECT COUNT(*) FROM silo_aliment").await?, 5);
        assert_eq!(compter("SELECT COUNT(*) FROM entretien").await?, 6);
        assert_eq!(compter("SELECT COUNT(*) FROM controlequotidien").await?, 7);
        let futur = compter("SELECT COUNT(*) FROM evenement WHERE date>date('now','localtime','+1 day')").await?
            + compter("SELECT COUNT(*) FROM declarationmort WHERE date>date('now','localtime','+1 day')").await?;
        assert_eq!(futur, 0, "rien dans le futur");
        // Les morts laissent des porcs dans chaque case.
        let negatives = compter(
            "SELECT COUNT(*) FROM casesalle c WHERE COALESCE((SELECT SUM(CASE WHEN t.case_dest_id=c.id THEN t.nombre ELSE -t.nombre END) FROM transfert t \
               WHERE t.espece='porc' AND (t.case_dest_id=c.id OR t.case_source_id=c.id)),0) - COALESCE((SELECT SUM(nombre) FROM declarationmort d WHERE d.case_id=c.id),0) < 0",
        )
        .await?;
        assert_eq!(negatives, 0);
        // Accueil et réglages comme chez un éleveur, gardés ensuite.
        apparence_comme_un_eleveur(&p).await?;
        sqlx::query("UPDATE parametre SET valeur='flux' WHERE cle='accueil_style'").execute(&p).await?;
        apparence_comme_un_eleveur(&p).await?;
        let style: String = sqlx::query_scalar("SELECT valeur FROM parametre WHERE cle='accueil_style'").fetch_one(&p).await?;
        assert_eq!(style, "flux", "le choix d'un visiteur est gardé");
        // Fiche bande : les porcs présents se comptent depuis le stock.
        let stocks = compter("SELECT COUNT(*) FROM mouvementstock WHERE est_stock=1").await?;
        let sevrees = compter("SELECT COUNT(DISTINCT bande_id) FROM evenement WHERE type='sevrage'").await?;
        assert_eq!(stocks, sevrees);
        p.close().await;
        for fin in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{fin}", chemin.display()));
        }
        Ok(())
    }

    #[tokio::test]
    async fn economie_additive_idempotente_et_reservee_a_la_demo() -> anyhow::Result<()> {
        let p = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await?;
        sqlx::raw_sql(include_str!("../migrations/0001_schema.sql"))
            .execute(&p)
            .await?;
        sqlx::raw_sql(include_str!("../migrations/0002_ventelot.sql"))
            .execute(&p)
            .await?;
        assert!(completer_economie(&p).await.is_err());
        sqlx::raw_sql("INSERT INTO parametre(cle,valeur) VALUES('demo_portal','1');
          INSERT INTO utilisateur(identifiant,nom,hash_mdp,role) VALUES('testeur','Testeur','hash-conserve','eleveur');
          INSERT INTO bande(id,code,date_mb,cs_total_sevres) VALUES
          (1,'DEMO-B1',date('now','localtime','-5 years','-210 days'),1200),
          (2,'DEMO-B2',date('now','localtime','-10 days'),1200),
          (3,'DEMO-B3',date('now','localtime','-250 days'),1200),
          (4,'AUTRE',date('now','localtime','-300 days'),1200);
          INSERT INTO demoobjet(table_name,row_id) VALUES('bande',1),('bande',2),('bande',3);
          INSERT INTO achatsemence(bande_id,montant_ht,note) VALUES(3,42,'Saisie à conserver');").execute(&p).await?;
        completer_economie(&p).await?;
        completer_economie(&p).await?;
        let ventes: (i64, i64, f64) =
            sqlx::query_as("SELECT COUNT(*),SUM(nb_porcs),SUM(montant_ht) FROM ventelot")
                .fetch_one(&p)
                .await?;
        assert_eq!(ventes.0, 1);
        assert_eq!(ventes.1, 1152);
        assert!(ventes.2 > 0.0);
        let liens: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM affectationfacturebande WHERE bande_id=1")
                .fetch_one(&p)
                .await?;
        assert_eq!(liens, 8);
        let depenses: f64 = sqlx::query_scalar("SELECT (SELECT SUM(montant_ht) FROM livraisonaliment WHERE bande_id=1)+(SELECT SUM(montant_ht) FROM achatveto WHERE bande_id=1)+(SELECT SUM(montant_ht) FROM achatsemence WHERE bande_id=1)+(SELECT SUM(montant_ht) FROM achatgenetique WHERE bande_code='DEMO-B1')").fetch_one(&p).await?;
        assert!(depenses > 0.0 && depenses < ventes.2);
        let conserve: (f64, String) =
            sqlx::query_as("SELECT montant_ht,note FROM achatsemence WHERE bande_id=3")
                .fetch_one(&p)
                .await?;
        assert_eq!(conserve, (42.0, "Saisie à conserver".into()));
        let hash: String =
            sqlx::query_scalar("SELECT hash_mdp FROM utilisateur WHERE identifiant='testeur'")
                .fetch_one(&p)
                .await?;
        assert_eq!(hash, "hash-conserve");
        let erreurs = sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(&p)
            .await?;
        assert!(erreurs.is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn cinq_ans_economiques_sept_bandes_et_aucune_date_future() -> anyhow::Result<()> {
        let p = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await?;
        sqlx::raw_sql(include_str!("../migrations/0001_schema.sql"))
            .execute(&p)
            .await?;
        sqlx::raw_sql(include_str!("../migrations/0002_ventelot.sql"))
            .execute(&p)
            .await?;
        let mut tx = p.begin().await?;
        crate::demo::activer(&mut tx).await?;
        sqlx::query("INSERT INTO parametre(cle,valeur) VALUES('demo_portal','1')")
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        completer_economie(&p).await?;
        let active: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM bande WHERE active=1")
            .fetch_one(&p)
            .await?;
        assert_eq!(active, 7);
        let cycles: Vec<String> = sqlx::query_scalar("SELECT date_mb FROM bande ORDER BY date_mb")
            .fetch_all(&p)
            .await?;
        for pair in cycles.windows(2) {
            let a = chrono::NaiveDate::parse_from_str(&pair[0], "%Y-%m-%d")?;
            let b = chrono::NaiveDate::parse_from_str(&pair[1], "%Y-%m-%d")?;
            assert_eq!((b - a).num_days(), 21);
        }
        for table in [
            "venteapport",
            "livraisonaliment",
            "achatveto",
            "achatsemence",
            "achatgenetique",
        ] {
            let sql = format!("SELECT MIN(date)<=date('now','localtime','start of month','-5 years'),SUM(CASE WHEN date>date('now','localtime') THEN 1 ELSE 0 END) FROM {table}");
            let (cinq_ans, futur): (bool, i64) = sqlx::query_as(&sql).fetch_one(&p).await?;
            assert!(cinq_ans, "historique insuffisant : {table}");
            assert_eq!(futur, 0, "date future : {table}");
        }
        for table in [
            "venteapport",
            "livraisonaliment",
            "achatveto",
            "achatsemence",
            "achatgenetique",
        ] {
            let query = format!("SELECT COUNT(DISTINCT substr(date,1,7)) FROM {table} WHERE date>=date('now','localtime','start of month','-5 years') AND date<date('now','localtime','start of month')");
            let mois: i64 = sqlx::query_scalar(&query).fetch_one(&p).await?;
            assert_eq!(mois, 60, "mois manquant : {table}");
        }
        let sans_lien: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM livraisonaliment a WHERE NOT EXISTS(SELECT 1 FROM affectationfacturebande f WHERE f.categorie='aliment' AND f.facture_id=a.id AND f.bande_id=a.bande_id)").fetch_one(&p).await?;
        assert_eq!(sans_lien, 0);
        let avant: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM demoobjet")
            .fetch_one(&p)
            .await?;
        completer_economie(&p).await?;
        let apres: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM demoobjet")
            .fetch_one(&p)
            .await?;
        assert_eq!(avant, apres);
        assert!(sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(&p)
            .await?
            .is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn economie_annule_tout_si_insertion_echoue() -> anyhow::Result<()> {
        let p = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await?;
        sqlx::raw_sql(include_str!("../migrations/0001_schema.sql"))
            .execute(&p)
            .await?;
        sqlx::raw_sql(include_str!("../migrations/0002_ventelot.sql"))
            .execute(&p)
            .await?;
        sqlx::raw_sql("INSERT INTO parametre(cle,valeur) VALUES('demo_portal','1');
          INSERT INTO bande(id,code,date_mb,cs_total_sevres) VALUES(1,'DEMO-B1',date('now','localtime','-200 days'),1200);
          INSERT INTO demoobjet(table_name,row_id) VALUES('bande',1);
          CREATE TRIGGER panne BEFORE INSERT ON achatveto BEGIN SELECT RAISE(ABORT,'panne simulée'); END;").execute(&p).await?;
        assert!(completer_economie(&p).await.is_err());
        let n: i64 = sqlx::query_scalar("SELECT (SELECT COUNT(*) FROM venteapport)+(SELECT COUNT(*) FROM livraisonaliment)+(SELECT COUNT(*) FROM parametre WHERE cle='demo_economie_v1')").fetch_one(&p).await?;
        assert_eq!(n, 0);
        sqlx::query("DROP TRIGGER panne").execute(&p).await?;
        completer_economie(&p).await?;
        Ok(())
    }
    #[tokio::test]
    async fn refuse_base_reelle() {
        let p = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        verify_database(&p).await.unwrap();
        sqlx::raw_sql(include_str!("../migrations/0001_schema.sql"))
            .execute(&p)
            .await
            .unwrap();
        assert!(verify_database(&p).await.is_err());
        sqlx::query("INSERT INTO parametre(cle,valeur) VALUES('demo_portal','1')")
            .execute(&p)
            .await
            .unwrap();
        verify_database(&p).await.unwrap();
    }
    #[tokio::test]
    async fn expiration_exacte_et_revocation() {
        let p = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::raw_sql(include_str!("../migrations/0001_schema.sql"))
            .execute(&p)
            .await
            .unwrap();
        sqlx::raw_sql("CREATE TABLE demo_acces(utilisateur_id INTEGER,expire INTEGER,cree INTEGER); INSERT INTO utilisateur(id,identifiant,nom,hash_mdp,role,actif) VALUES(1,'test','Test','unused','eleveur',1); INSERT INTO demo_acces VALUES(1,172800,0)").execute(&p).await.unwrap();
        assert!(valid(&p, 1, 172799).await);
        assert!(!valid(&p, 1, 172800).await);
        sqlx::query("UPDATE utilisateur SET actif=0 WHERE id=1")
            .execute(&p)
            .await
            .unwrap();
        assert!(!valid(&p, 1, 1).await);
        assert!(!valid(&p, 99, 1).await);
    }
    #[test]
    fn catalogue_fidele_et_operations_protegees() {
        let data: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../resources/danbred-2026-08.json")).unwrap();
        assert_eq!(data.len(), 40);
        assert_eq!(data.iter().filter(|v| v["statut"] == "Actif").count(), 27);
        assert_eq!(
            data.iter().filter(|v| v["index_actuel"].is_null()).count(),
            5
        );
        assert!(blocked("/sauvegarde/restaurer"));
        assert!(blocked("/vente-directe/communications/test-email"));
        assert!(!blocked("/quotidien/note"));
    }
}
