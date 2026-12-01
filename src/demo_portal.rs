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
    plan_demo(pool).await?;
    ambiance_fictive(pool).await?;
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

/// Plan de la démo : le dessin des bâtiments de La Basse Chevrie, prêté par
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
