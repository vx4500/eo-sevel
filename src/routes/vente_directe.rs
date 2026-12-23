//! Vente directe : disponibilité des morceaux avant et après inventaire,
//! estimation du nombre de cochons à tuer, renvoi du code de modification et
//! annonce de l'ouverture des commandes aux clients.
//!
//! Règle de disponibilité : à l'ouverture d'une vente, tous les morceaux sont
//! disponibles sans limite (`quantite_disponible` NULL). Les commandes reçues
//! servent à estimer combien de cochons tuer. Quand l'éleveur déclare son
//! inventaire (quantité réellement produite par morceau), le reste disponible
//! devient « produit − déjà commandé » et les commandes sont alors limitées.

use super::*;

/// Adresse e-mail saisie par un client : forme simple, sans guillemet,
/// chevron, parenthèse ni espace (elle est réaffichée dans les pages de gestion).
pub(super) fn email_valide(adresse: &str) -> bool {
    let Some((avant, domaine)) = adresse.split_once('@') else { return false };
    adresse.len() <= 200
        && !avant.is_empty()
        && !domaine.contains('@')
        && domaine.split('.').count() >= 2
        && domaine.split('.').all(|partie| !partie.is_empty())
        && avant.chars().all(|c| c.is_alphanumeric() || "._%+-'".contains(c))
        && domaine.chars().all(|c| c.is_alphanumeric() || ".-".contains(c))
}

#[cfg(test)]
mod email_tests {
    #[test]
    fn une_adresse_ne_peut_pas_porter_de_code() {
        for bonne in ["alice@example.fr", "jean.o'neil+porc@mail.co.uk", "é@exemple.bzh"] {
            assert!(super::email_valide(bonne), "{bonne}");
        }
        for refusee in ["a');alert(1)//@x.fr", "<b>@x.fr", "a@x", "a b@x.fr", "a@@x.fr", "a@x..fr", "sansarobase"] {
            assert!(!super::email_valide(refusee), "{refusee}");
        }
    }
}

/// Adresse publique valide (http ou https, sans espace), sans barre finale.
fn adresse_valide(value: &str) -> Option<String> {
    let value = value.trim();
    let lower = value.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))?;
    if rest.is_empty() || value.chars().any(char::is_whitespace) {
        return None;
    }
    Some(value.trim_end_matches('/').to_string())
}

/// Hôte vu dans la requête (derrière le tunnel Cloudflare : X-Forwarded-*).
fn hote_requete(headers: &HeaderMap) -> Option<(String, String)> {
    let get = |name: &str| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(|v| v.split(',').next().unwrap_or("").trim().to_string())
            .filter(|v| !v.is_empty())
    };
    let host = get("x-forwarded-host").or_else(|| get("host"))?;
    if host.chars().any(|c| c.is_whitespace() || c == '/' || c == '@') {
        return None;
    }
    let proto = match get("x-forwarded-proto").as_deref() {
        Some("http") => "http",
        Some("https") => "https",
        _ if est_hote_local(&host) => "http",
        _ => "https",
    };
    Some((proto.to_string(), host))
}

fn est_hote_local(host: &str) -> bool {
    // Retire le port : « [::1]:8080 », « 192.168.1.10:8080 », « nom:8080 ».
    let name = if let Some(rest) = host.strip_prefix('[') {
        rest.split(']').next().unwrap_or(rest)
    } else if host.matches(':').count() == 1 {
        host.split(':').next().unwrap_or(host)
    } else {
        host
    };
    name.eq_ignore_ascii_case("localhost")
        || name.parse::<std::net::IpAddr>().is_ok()
        || !name.contains('.')
}

/// Adresse à mettre dans les liens envoyés aux clients.
///
/// 1. le paramètre « Adresse publique du logiciel » s'il est une vraie URL ;
/// 2. sinon l'adresse par laquelle arrive la requête. Pour un envoi groupé
///    (`exiger_publique`), une adresse locale (IP, localhost) est refusée :
///    le lien ne fonctionnerait pas chez les clients.
pub(super) async fn adresse_publique(
    pool: &SqlitePool,
    headers: Option<&HeaderMap>,
    exiger_publique: bool,
) -> AppResult<Option<String>> {
    let configured: Option<String> =
        sqlx::query_scalar("SELECT valeur FROM parametre WHERE cle='public_url'")
            .fetch_optional(pool)
            .await?;
    if let Some(url) = configured.as_deref().and_then(adresse_valide) {
        return Ok(Some(url));
    }
    let Some((proto, host)) = headers.and_then(hote_requete) else {
        return Ok(None);
    };
    if exiger_publique && est_hote_local(&host) {
        return Ok(None);
    }
    Ok(Some(format!("{proto}://{host}")))
}

/// Le paramètre « Adresse publique du logiciel » est-il une URL utilisable ?
pub(super) async fn adresse_publique_configuree(pool: &SqlitePool) -> AppResult<bool> {
    let configured: Option<String> =
        sqlx::query_scalar("SELECT valeur FROM parametre WHERE cle='public_url'")
            .fetch_optional(pool)
            .await?;
    Ok(configured.as_deref().and_then(adresse_valide).is_some())
}

pub(super) fn verifier_adresse_publique(value: &str) -> AppResult<()> {
    if value.trim().is_empty() || adresse_valide(value).is_some() {
        Ok(())
    } else {
        Err(AppError::Invalid(
            "L’adresse publique du logiciel doit être une adresse web commençant par https:// (par exemple https://elevage.mon-domaine.fr), pas l’adresse postale.".into(),
        ))
    }
}

// ---------------------------------------------------------------------------
// Renvoi du code de modification (côté éleveur)
// ---------------------------------------------------------------------------

pub(super) async fn renvoyer_code(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let order: Option<(Option<i64>, String, Option<String>, Option<String>, Option<String>, f64)> =
        sqlx::query_as("SELECT client_id,nom_client,email,token_modification,code_modification,total FROM commandeventedirecte WHERE id=?")
            .bind(id)
            .fetch_optional(&state.pool)
            .await?;
    let Some((client_id, name, email, token, code, total)) = order else {
        return Err(AppError::NotFound);
    };
    let Some(email) = email.filter(|v| v.contains('@')) else {
        return Err(AppError::Invalid(
            "Cette commande n’a pas d’adresse e-mail : donnez le code au client par téléphone.".into(),
        ));
    };
    let (Some(token), Some(code)) = (token, code) else {
        return Err(AppError::Invalid(
            "Cette commande a été saisie sans code de modification.".into(),
        ));
    };
    let lines: Vec<(String, Option<String>, f64, f64, String, f64)> = sqlx::query_as(
        "SELECT nom_produit,options,COALESCE(supplement_options,0),quantite,unite,total_ligne FROM lignecommandeventedirecte WHERE commande_id=? ORDER BY id",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await?;
    let lines: Vec<(String, f64, String, f64)> = lines
        .into_iter()
        .map(|(nom, options, supplement, quantite, unite, total)| {
            (libelle_ligne(&nom, options.as_deref(), supplement), quantite, unite, total)
        })
        .collect();
    let base = adresse_publique(&state.pool, Some(&headers), true).await?;
    let recap = parity::RecapCommande {
        order_id: id,
        client_id,
        destinataire: &email,
        nom_client: &name,
        token: &token,
        code: &code,
        total,
        lignes: &lines,
        adresse: base.as_deref(),
    };
    let result = parity::envoyer_recap_commande(&state.pool, recap).await;
    db::journal(
        &state.pool,
        &session.nom,
        "renvoyer_code",
        "commande_vente_directe",
        &format!("commande {id} : {}", if result.is_ok() { "envoyé" } else { "échec" }),
        "/vente-directe/commandes",
    )
    .await;
    let flash = match result {
        Ok(()) => format!("code=envoye&cmd={id}"),
        Err(AppError::Invalid(message)) => format!("cmd={id}&code_erreur={}", encode_query(&message)),
        Err(error) => return Err(error),
    };
    Ok(Redirect::to(&format!("/vente-directe/commandes?{flash}#cmd-{id}")).into_response())
}

// ---------------------------------------------------------------------------
// Disponibilité : ouverture sans limite, inventaire, estimation des cochons
// ---------------------------------------------------------------------------

/// À l'ouverture d'une vente : tous les morceaux redeviennent disponibles sans
/// limite et l'inventaire de la vente est « non déclaré ».
pub(super) async fn ouvrir_sans_limite(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    session_id: i64,
) -> AppResult<()> {
    sqlx::query("UPDATE produitventedirecte SET quantite_disponible=NULL")
        .execute(&mut **tx)
        .await?;
    sqlx::query("UPDATE sessionventedirecte SET inventaire_declare_le=NULL WHERE id=?")
        .bind(session_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Nombre de cochons nécessaires pour une quantité commandée, d'après ce
/// qu'un cochon donne de ce morceau. `None` si le rendement n'est pas connu.
pub(super) fn cochons_pour(commande: f64, par_porc: Option<f64>) -> Option<f64> {
    let par_porc = par_porc.filter(|v| *v > 0.0)?;
    Some(commande.max(0.0) / par_porc)
}

/// Arrondi au cochon supérieur, sans compter les erreurs d'arrondi (2,0000001).
pub(super) fn arrondi_cochons(value: f64) -> i64 {
    if value <= 0.0 {
        0
    } else {
        (value - 1e-6).ceil().max(1.0) as i64
    }
}

type LigneEstimation = (i64, String, String, bool, Option<f64>, Option<f64>, f64, Option<i64>, Option<f64>);

/// Lignes « produit / commandé / rendement / cochons » de la vente active.
/// Les produits rangés dans une même pièce du cochon additionnent leurs
/// commandes (en kg) face à ce qu'un cochon donne de cette pièce.
pub(super) async fn estimation_vente(pool: &SqlitePool, session_id: i64) -> AppResult<Value> {
    let rows: Vec<LigneEstimation> = sqlx::query_as(
        "SELECT p.id,p.nom,p.unite,p.actif,p.quantite_disponible,p.quantite_par_porc,
                CAST(COALESCE((SELECT SUM(l.quantite) FROM lignecommandeventedirecte l JOIN commandeventedirecte c ON c.id=l.commande_id
                  WHERE l.produit_id=p.id AND c.session_vente_id=? AND c.statut<>'annulee'),0) AS REAL),
                p.piece_id,p.poids_piece_kg
         FROM produitventedirecte p ORDER BY p.ordre,p.nom",
    )
    .bind(session_id)
    .fetch_all(pool)
    .await?;
    let pieces: Vec<(i64, String, Option<f64>)> =
        sqlx::query_as("SELECT id,nom,kg_par_porc FROM piececochonventedirecte ORDER BY ordre,nom,id")
            .fetch_all(pool)
            .await?;
    // Par pièce : kg commandés et noms des produits qui en sont tirés.
    let mut par_piece: HashMap<i64, (f64, Vec<String>)> = HashMap::new();
    let kg_par_porc: Option<f64> =
        sqlx::query_scalar("SELECT kg_par_porc FROM reglageventedirecte WHERE id=1")
            .fetch_optional(pool)
            .await?
            .flatten();
    let mut lignes = Vec::new();
    let mut max_cochons: f64 = 0.0;
    let mut produit_limitant: Option<String> = None;
    let mut total_kg = 0.0;
    let mut sans_rendement = 0;
    for (id, nom, unite, actif, dispo, par_porc, commande, piece_id, poids_piece) in rows {
        if unite == "kg" {
            total_kg += commande;
        }
        if let Some(piece) = piece_id.filter(|p| pieces.iter().any(|(id, _, _)| id == p)) {
            let poids = poids_piece.filter(|v| *v > 0.0);
            let kg = if unite == "kg" { Some(commande) } else { poids.map(|w| commande * w) };
            let entree = par_piece.entry(piece).or_default();
            entree.1.push(nom.clone());
            match kg {
                Some(kg) => entree.0 += kg.max(0.0),
                None if commande > 0.0 => sans_rendement += 1,
                None => {}
            }
            lignes.push(json!({
                "id": id, "nom": nom, "unite": unite, "actif": actif,
                "quantite_disponible": dispo, "quantite_par_porc": par_porc,
                "commande": (commande * 100.0).round() / 100.0,
                "cochons": Value::Null, "piece_id": piece, "poids_piece_kg": poids_piece,
            }));
            continue;
        }
        let cochons = cochons_pour(commande, par_porc);
        if let Some(value) = cochons {
            if value > max_cochons {
                max_cochons = value;
                produit_limitant = Some(nom.clone());
            }
        } else if commande > 0.0 {
            sans_rendement += 1;
        }
        lignes.push(json!({
            "id": id, "nom": nom, "unite": unite, "actif": actif,
            "quantite_disponible": dispo, "quantite_par_porc": par_porc,
            "commande": (commande * 100.0).round() / 100.0,
            "cochons": cochons.map(|v| (v * 10.0).round() / 10.0),
            "piece_id": Value::Null, "poids_piece_kg": poids_piece,
        }));
    }
    let mut pieces_json = Vec::new();
    for (id, nom, kg_piece) in pieces {
        let (kg, produits) = par_piece.remove(&id).unwrap_or_default();
        let cochons = cochons_pour(kg, kg_piece);
        if let Some(value) = cochons {
            if value > max_cochons {
                max_cochons = value;
                produit_limitant = Some(if produits.is_empty() { nom.clone() } else { format!("{nom} ({})", produits.join(", ")) });
            }
        } else if kg > 0.0 {
            sans_rendement += 1;
        }
        pieces_json.push(json!({
            "id": id, "nom": nom, "kg_par_porc": kg_piece, "produits": produits,
            "commande_kg": (kg * 100.0).round() / 100.0,
            "cochons": cochons.map(|v| (v * 10.0).round() / 10.0),
        }));
    }
    let par_poids = cochons_pour(total_kg, kg_par_porc);
    let estimation = max_cochons.max(par_poids.unwrap_or(0.0));
    Ok(json!({
        "lignes": lignes,
        "pieces": pieces_json,
        "total_kg": (total_kg * 100.0).round() / 100.0,
        "kg_par_porc": kg_par_porc,
        "cochons_par_poids": par_poids.map(|v| (v * 10.0).round() / 10.0),
        "cochons_par_morceau": (max_cochons > 0.0).then(|| (max_cochons * 10.0).round() / 10.0),
        "produit_limitant": produit_limitant,
        "cochons_a_tuer": arrondi_cochons(estimation),
        "sans_rendement": sans_rendement,
    }))
}

async fn vente_active(pool: &SqlitePool) -> AppResult<Option<i64>> {
    Ok(sqlx::query_scalar("SELECT id FROM sessionventedirecte WHERE active=1 ORDER BY id DESC LIMIT 1")
        .fetch_optional(pool)
        .await?)
}

/// Enregistre ce qu'un cochon donne de chaque morceau (et le poids vendable
/// moyen par cochon), pour l'estimation.
pub(super) async fn rendements(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let ids: Vec<i64> = sqlx::query_scalar("SELECT id FROM produitventedirecte")
        .fetch_all(&state.pool)
        .await?;
    let pieces: Vec<i64> = sqlx::query_scalar("SELECT id FROM piececochonventedirecte")
        .fetch_all(&state.pool)
        .await?;
    let mut tx = state.pool.begin().await?;
    // Pièces du cochon : nom vidé = pièce supprimée (ses produits redeviennent seuls).
    for &piece in &pieces {
        let Some(nom) = form.get(&format!("piece_nom_{piece}")) else { continue };
        let nom = nom.trim();
        if nom.is_empty() {
            sqlx::query("UPDATE produitventedirecte SET piece_id=NULL WHERE piece_id=?").bind(piece).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM piececochonventedirecte WHERE id=?").bind(piece).execute(&mut *tx).await?;
            continue;
        }
        let kg = form_f64(&form, &format!("piece_kg_{piece}")).filter(|v| *v > 0.0 && *v < 1_000.0);
        sqlx::query("UPDATE piececochonventedirecte SET nom=?, kg_par_porc=? WHERE id=?")
            .bind(nom)
            .bind(kg)
            .bind(piece)
            .execute(&mut *tx)
            .await?;
    }
    let nouvelle = form.get("nouvelle_piece_nom").map(|n| n.trim()).unwrap_or("");
    if !nouvelle.is_empty() {
        let kg = form_f64(&form, "nouvelle_piece_kg").filter(|v| *v > 0.0 && *v < 1_000.0);
        sqlx::query("INSERT INTO piececochonventedirecte(nom,kg_par_porc,ordre) VALUES(?,?,(SELECT COALESCE(MAX(ordre),0)+1 FROM piececochonventedirecte))")
            .bind(nouvelle)
            .bind(kg)
            .execute(&mut *tx)
            .await?;
    }
    for id in ids {
        let key = format!("par_porc_{id}");
        if form.contains_key(&key) {
            let value = form_f64(&form, &key).filter(|v| *v > 0.0 && *v < 10_000.0);
            sqlx::query("UPDATE produitventedirecte SET quantite_par_porc=? WHERE id=?")
                .bind(value)
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        if let Some(choix) = form.get(&format!("piece_de_{id}")) {
            let piece = choix.trim().parse::<i64>().ok().filter(|p| pieces.contains(p));
            sqlx::query("UPDATE produitventedirecte SET piece_id=? WHERE id=?")
                .bind(piece)
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        let key = format!("poids_piece_{id}");
        if form.contains_key(&key) {
            let value = form_f64(&form, &key).filter(|v| *v > 0.0 && *v < 1_000.0);
            sqlx::query("UPDATE produitventedirecte SET poids_piece_kg=? WHERE id=?")
                .bind(value)
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
    }
    if form.contains_key("kg_par_porc") {
        let value = form_f64(&form, "kg_par_porc").filter(|v| *v > 0.0 && *v < 1_000.0);
        sqlx::query("INSERT INTO reglageventedirecte(id,kg_par_porc) VALUES(1,?) ON CONFLICT(id) DO UPDATE SET kg_par_porc=excluded.kg_par_porc")
            .bind(value)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(Redirect::to("/vente-directe#cette-vente").into_response())
}

/// Déclare l'inventaire de la vente active : pour chaque morceau, la quantité
/// réellement produite. Le reste disponible = produit − déjà commandé.
/// Un champ vide laisse le morceau sans limite.
pub(super) async fn inventaire_declarer(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let Some(session_id) = vente_active(&state.pool).await? else {
        return Err(AppError::Invalid(
            "Aucune vente active : créez ou activez d’abord une vente.".into(),
        ));
    };
    let mut tx = state.pool.begin().await?;
    let rows: Vec<(i64, String, f64)> = sqlx::query_as(
        "SELECT p.id,p.nom,CAST(COALESCE((SELECT SUM(l.quantite) FROM lignecommandeventedirecte l JOIN commandeventedirecte c ON c.id=l.commande_id
            WHERE l.produit_id=p.id AND c.session_vente_id=? AND c.statut<>'annulee'),0) AS REAL) FROM produitventedirecte p",
    )
    .bind(session_id)
    .fetch_all(&mut *tx)
    .await?;
    let mut resume = Vec::new();
    for (id, nom, commande) in rows {
        let key = format!("inventaire_{id}");
        let Some(raw) = form.get(&key) else { continue };
        let stock = if raw.trim().is_empty() {
            None
        } else {
            let produit = form_f64(&form, &key)
                .filter(|v| *v >= 0.0 && *v < 100_000.0)
                .ok_or_else(|| AppError::Invalid(format!("Quantité invalide pour {nom}")))?;
            Some(((produit - commande).max(0.0) * 1000.0).round() / 1000.0)
        };
        sqlx::query("UPDATE produitventedirecte SET quantite_disponible=? WHERE id=?")
            .bind(stock)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        resume.push(format!(
            "{nom}: {}",
            stock.map(|v| format!("reste {v}")).unwrap_or_else(|| "sans limite".into())
        ));
    }
    sqlx::query("UPDATE sessionventedirecte SET inventaire_declare_le=CURRENT_TIMESTAMP WHERE id=?")
        .bind(session_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    db::journal(
        &state.pool,
        &session.nom,
        "inventaire",
        "vente_directe",
        &resume.join(" ; "),
        "/vente-directe",
    )
    .await;
    Ok(Redirect::to("/vente-directe?inventaire=ok#cette-vente").into_response())
}

/// Revient à « tout disponible » (annule l'inventaire déclaré).
pub(super) async fn tout_disponible(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let mut tx = state.pool.begin().await?;
    if let Some(session_id) = sqlx::query_scalar::<_, i64>(
        "SELECT id FROM sessionventedirecte WHERE active=1 ORDER BY id DESC LIMIT 1",
    )
    .fetch_optional(&mut *tx)
    .await?
    {
        ouvrir_sans_limite(&mut tx, session_id).await?;
    } else {
        sqlx::query("UPDATE produitventedirecte SET quantite_disponible=NULL")
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    db::journal(
        &state.pool,
        &session.nom,
        "inventaire",
        "vente_directe",
        "tous les morceaux disponibles sans limite",
        "/vente-directe",
    )
    .await;
    Ok(Redirect::to("/vente-directe#cette-vente").into_response())
}

// ---------------------------------------------------------------------------
// Annonce de l'ouverture des commandes
// ---------------------------------------------------------------------------

/// Clients à qui l'annonce peut partir. `anciens` ajoute les clients ayant
/// déjà commandé, sans accord enregistré mais jamais désinscrits.
async fn destinataires_annonce(
    pool: &SqlitePool,
    anciens: bool,
) -> AppResult<Vec<(i64, String, String, bool)>> {
    let rows: Vec<(i64, String, String, bool)> = sqlx::query_as(
        "SELECT id,nom,trim(email),newsletter_email=1 FROM clientventedirecte k
         WHERE trim(COALESCE(email,'')) LIKE '%_@_%' AND desinscrit_le IS NULL
           AND (newsletter_email=1 OR (? AND EXISTS(SELECT 1 FROM commandeventedirecte c WHERE c.client_id=k.id)))
         ORDER BY nom COLLATE NOCASE,id",
    )
    .bind(anciens)
    .fetch_all(pool)
    .await?;
    // Un même e-mail ne reçoit l'annonce qu'une fois.
    let mut seen = HashSet::new();
    Ok(rows
        .into_iter()
        .filter(|(_, _, email, _)| seen.insert(email.to_lowercase()))
        .collect())
}

/// Clients qui ont accepté les SMS (une fois par numéro), avec leur numéro
/// au format international attendu par Brevo (33…). Numéro illisible : `None`.
async fn destinataires_sms(pool: &SqlitePool) -> AppResult<Vec<(i64, String, String, Option<String>)>> {
    let rows: Vec<(i64, String, String)> = sqlx::query_as(
        "SELECT id,nom,trim(telephone) FROM clientventedirecte
         WHERE newsletter_sms=1 AND trim(COALESCE(telephone,''))<>'' AND desinscrit_le IS NULL
         ORDER BY nom COLLATE NOCASE,id",
    )
    .fetch_all(pool)
    .await?;
    let mut seen = HashSet::new();
    Ok(rows
        .into_iter()
        .map(|(id, nom, tel)| {
            let inter = telephone_international(&tel);
            (id, nom, tel, inter)
        })
        .filter(|(_, _, tel, inter)| seen.insert(inter.clone().unwrap_or_else(|| tel.clone())))
        .collect())
}

/// « 06 12 34 56 78 », « +33 6… », « 0033 6… » → « 33612345678 ».
pub(super) fn telephone_international(tel: &str) -> Option<String> {
    let plus = tel.trim_start().starts_with('+');
    let chiffres: String = tel.chars().filter(|c| c.is_ascii_digit()).collect();
    let inter = if plus {
        chiffres
    } else if let Some(reste) = chiffres.strip_prefix("00") {
        reste.to_string()
    } else if chiffres.len() == 10 && chiffres.starts_with('0') {
        format!("33{}", &chiffres[1..])
    } else {
        return None;
    };
    (inter.len() >= 10 && inter.len() <= 15 && !inter.starts_with('0')).then_some(inter)
}

fn texte_sms_defaut(nom_vente: &str, limite: Option<&str>, lien: &str) -> String {
    let mut text = format!("Commandes de porc ouvertes : {nom_vente}.");
    if let Some(d) = limite.and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()) {
        text.push_str(&format!(" Jusqu’au {}.", d.format("%d/%m")));
    }
    text.push_str(&format!(" Commandez ici : {lien} Stop SMS : dites-le-nous."));
    text
}

fn texte_annonce_defaut(nom_vente: &str, limite: Option<&str>, livraison: Option<&str>) -> String {
    let fr = |d: &str| {
        NaiveDate::parse_from_str(d, "%Y-%m-%d")
            .map(|d| d.format("%d/%m/%Y").to_string())
            .unwrap_or_else(|_| d.to_string())
    };
    let mut text = format!(
        "Bonjour,\n\nLes commandes de viande de porc sont ouvertes pour « {nom_vente} »."
    );
    if let Some(d) = limite {
        text.push_str(&format!("\nVous pouvez commander jusqu’au {}.", fr(d)));
    }
    if let Some(d) = livraison {
        text.push_str(&format!("\nLivraison prévue le {}.", fr(d)));
    }
    text.push_str("\n\nÀ bientôt !");
    text
}

pub(super) fn contenu_annonce(message: &str, lien_commande: &str, lien_desinscription: Option<&str>) -> String {
    let corps = parity::escape_html(message).replace('\n', "<br>");
    let mut html = format!(
        "<div style=\"font-family:Arial,sans-serif;font-size:16px;line-height:1.5\"><p>{corps}</p><p style=\"margin:24px 0\"><a href=\"{lien}\" style=\"background:#1a7f37;color:#fff;padding:12px 20px;border-radius:8px;text-decoration:none;font-weight:bold\">Passer ma commande</a></p><p style=\"font-size:13px;color:#555\">Lien direct : {lien}</p>",
        lien = parity::escape_html(lien_commande)
    );
    if let Some(lien) = lien_desinscription {
        html.push_str(&format!(
            "<p style=\"font-size:12px;color:#777\">Vous recevez ce message parce que vous avez déjà commandé chez nous. <a href=\"{}\">Ne plus recevoir ces messages</a>.</p>",
            parity::escape_html(lien)
        ));
    }
    html.push_str("</div>");
    html
}

pub(super) async fn annonce_page(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> AppResult<Html<String>> {
    require_writer(&session)?;
    let active: Option<(i64, String, Option<String>, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT id,nom,date_limite_commandes,date_livraison,annonce_envoyee_le FROM sessionventedirecte WHERE active=1 ORDER BY id DESC LIMIT 1",
    )
    .fetch_optional(&state.pool)
    .await?;
    let enregistre: Option<(Option<String>, Option<String>)> = match &active {
        Some((id, ..)) => sqlx::query_as("SELECT annonce_sujet,annonce_message FROM sessionventedirecte WHERE id=?")
            .bind(id)
            .fetch_optional(&state.pool)
            .await?,
        None => None,
    };
    let (sujet_enregistre, message_enregistre) = enregistre.unwrap_or((None, None));
    let texte_enregistre = sujet_enregistre.is_some() || message_enregistre.is_some();
    let ouvertes: i64 = sqlx::query_scalar("SELECT COALESCE((SELECT commandes_ouvertes FROM reglageventedirecte WHERE id=1),1)")
        .fetch_one(&state.pool)
        .await?;
    let anciens = query.get("anciens").map(String::as_str) == Some("1");
    let destinataires = destinataires_annonce(&state.pool, anciens).await?;
    let avec_accord = destinataires.iter().filter(|d| d.3).count();
    let sans_accord: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM clientventedirecte k WHERE trim(COALESCE(email,'')) LIKE '%_@_%' AND desinscrit_le IS NULL AND newsletter_email=0 AND EXISTS(SELECT 1 FROM commandeventedirecte c WHERE c.client_id=k.id)",
    )
    .fetch_one(&state.pool)
    .await?;
    let base = adresse_publique(&state.pool, Some(&headers), true).await?;
    let brevo_pret = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM reglagecommunicationventedirecte WHERE id=1 AND trim(COALESCE(brevo_api_key,''))<>'' AND sender_email LIKE '%@%'",
    )
    .fetch_one(&state.pool)
    .await?
        > 0;
    let expediteur: Option<String> =
        sqlx::query_scalar("SELECT sender_email FROM reglagecommunicationventedirecte WHERE id=1")
            .fetch_optional(&state.pool)
            .await?
            .flatten();
    let (sujet_defaut, message_defaut) = match &active {
        Some((_, nom, limite, livraison, _)) => (
            format!("Les commandes sont ouvertes : {nom}"),
            texte_annonce_defaut(nom, limite.as_deref(), livraison.as_deref()),
        ),
        None => (String::new(), String::new()),
    };
    let sujet = sujet_enregistre.filter(|v| !v.trim().is_empty()).unwrap_or(sujet_defaut);
    let message = message_enregistre.filter(|v| !v.trim().is_empty()).unwrap_or(message_defaut);
    let lien = base.as_ref().map(|b| format!("{b}/commande"));
    let apercu = lien
        .as_deref()
        .map(|l| contenu_annonce(&message, l, Some(&format!("{}/desinscription/…", base.as_deref().unwrap_or("")))));
    let mut ctx = context(&session);
    ctx.insert(
        "vente".into(),
        active
            .as_ref()
            .map(|(id, nom, limite, livraison, envoyee)| json!({"id":id,"nom":nom,"date_limite_commandes":limite,"date_livraison":livraison,"annonce_envoyee_le":envoyee}))
            .unwrap_or(Value::Null),
    );
    ctx.insert("commandes_ouvertes".into(), json!(ouvertes == 1));
    ctx.insert(
        "destinataires".into(),
        json!(destinataires.iter().map(|(id, nom, email, accord)| json!({"id":id,"nom":nom,"email":email,"accord":accord})).collect::<Vec<_>>()),
    );
    ctx.insert("avec_accord".into(), json!(avec_accord));
    ctx.insert("sans_accord".into(), json!(sans_accord));
    ctx.insert("anciens".into(), json!(anciens));
    ctx.insert("adresse".into(), json!(base));
    ctx.insert("lien_commande".into(), json!(lien));
    ctx.insert("brevo_pret".into(), json!(brevo_pret));
    ctx.insert("expediteur".into(), json!(expediteur));
    ctx.insert("sujet".into(), json!(sujet));
    ctx.insert("message".into(), json!(message));
    ctx.insert("apercu".into(), json!(apercu));
    ctx.insert("envoyes".into(), json!(query.get("envoyes")));
    ctx.insert("echecs".into(), json!(query.get("echecs")));
    ctx.insert("essai".into(), json!(query.get("essai")));
    ctx.insert("texte_enregistre".into(), json!(texte_enregistre));
    ctx.insert("flash_annonce".into(), json!(query.get("fait")));
    let sms = destinataires_sms(&state.pool).await?;
    let sms_pret = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM reglagecommunicationventedirecte WHERE id=1 AND trim(COALESCE(sms_sender,''))<>''",
    )
    .fetch_one(&state.pool)
    .await?
        > 0;
    ctx.insert(
        "destinataires_sms".into(),
        json!(sms.iter().map(|(_, nom, tel, inter)| json!({"nom":nom,"telephone":tel,"valide":inter.is_some()})).collect::<Vec<_>>()),
    );
    ctx.insert("sms_pret".into(), json!(sms_pret));
    ctx.insert(
        "texte_sms".into(),
        json!(match (&active, &lien) {
            (Some((_, nom, limite, ..)), Some(l)) => texte_sms_defaut(nom, limite.as_deref(), &format!("{l}?v=sms")),
            _ => String::new(),
        }),
    );
    ctx.insert("sms_envoyes".into(), json!(query.get("sms_envoyes")));
    ctx.insert("sms_echecs".into(), json!(query.get("sms_echecs")));
    ctx.insert("ajoutees".into(), json!(query.get("ajoutees")));
    render(&state, "vente_directe_annonce.html", Value::Object(ctx))
}

struct Annonce {
    sujet: String,
    message: String,
    lien_commande: String,
    base: String,
    session_id: i64,
}

async fn preparer_annonce(
    state: &AppState,
    session: &SessionData,
    form: &HashMap<String, String>,
    headers: &HeaderMap,
) -> AppResult<Annonce> {
    require_writer(session)?;
    verify_csrf(session, form)?;
    let Some(session_id) = vente_active(&state.pool).await? else {
        return Err(AppError::Invalid("Aucune vente active.".into()));
    };
    let sujet = form_text(form, "sujet")
        .filter(|v| v.chars().count() <= 200)
        .ok_or_else(|| AppError::Invalid("Sujet obligatoire (200 caractères maximum).".into()))?;
    let message = form_text(form, "message")
        .filter(|v| v.chars().count() <= 5000)
        .ok_or_else(|| AppError::Invalid("Message obligatoire.".into()))?;
    enregistrer_texte(&state.pool, session_id, &sujet, &message).await?;
    let base = adresse_publique(&state.pool, Some(headers), true)
        .await?
        .ok_or_else(|| AppError::Invalid("Adresse publique du logiciel inconnue : renseignez-la dans Paramètres (https://…) pour que le lien de commande fonctionne chez les clients.".into()))?;
    Ok(Annonce {
        lien_commande: format!("{base}/commande"),
        base,
        sujet,
        message,
        session_id,
    })
}

async fn enregistrer_texte(pool: &SqlitePool, session_id: i64, sujet: &str, message: &str) -> AppResult<()> {
    sqlx::query("UPDATE sessionventedirecte SET annonce_sujet=?,annonce_message=? WHERE id=?")
        .bind(sujet)
        .bind(message)
        .bind(session_id)
        .execute(pool)
        .await?;
    Ok(())
}

fn retour_annonce(form: &HashMap<String, String>, suite: &str) -> Response {
    let anciens = if form.get("anciens").map(String::as_str) == Some("1") { "anciens=1&" } else { "" };
    Redirect::to(&format!("/vente-directe/annonce?{anciens}{suite}")).into_response()
}

/// « Enregistrer le texte » : garde le sujet et le message modifiés pour la
/// vente active, sans rien envoyer. Vide = retour au texte proposé.
pub(super) async fn annonce_enregistrer(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let Some(session_id) = vente_active(&state.pool).await? else {
        return Err(AppError::Invalid("Aucune vente active.".into()));
    };
    if form.get("reinitialiser").map(String::as_str) == Some("1") {
        sqlx::query("UPDATE sessionventedirecte SET annonce_sujet=NULL,annonce_message=NULL WHERE id=?")
            .bind(session_id)
            .execute(&state.pool)
            .await?;
        return Ok(retour_annonce(&form, "fait=reinitialise"));
    }
    let sujet = form_text(&form, "sujet").unwrap_or_default();
    let message = form_text(&form, "message").unwrap_or_default();
    if sujet.chars().count() > 200 || message.chars().count() > 5000 {
        return Err(AppError::Invalid("Texte trop long (sujet 200 caractères, message 5000).".into()));
    }
    enregistrer_texte(&state.pool, session_id, &sujet, &message).await?;
    Ok(retour_annonce(&form, "fait=enregistre"))
}

/// Adresses saisies à la main : une par ligne (ou séparées par des virgules,
/// points-virgules, espaces), avec un nom facultatif « Nom <adresse> ».
fn lire_adresses(texte: &str) -> (Vec<(String, String)>, Vec<String>) {
    let mut bonnes: Vec<(String, String)> = Vec::new();
    let mut mauvaises = Vec::new();
    for ligne in texte.split(['\n', ';', ',']) {
        let ligne = ligne.trim();
        if ligne.is_empty() {
            continue;
        }
        let (nom, reste) = match (ligne.find('<'), ligne.rfind('>')) {
            (Some(a), Some(b)) if a < b => (ligne[..a].trim().trim_matches('"').trim().to_string(), ligne[a + 1..b].to_string()),
            _ => (String::new(), ligne.to_string()),
        };
        let mots: Vec<&str> = reste.split_whitespace().collect();
        let (nom, emails): (String, Vec<&str>) = if nom.is_empty() {
            let emails: Vec<&str> = mots.iter().copied().filter(|m| m.contains('@')).collect();
            let nom = mots.iter().copied().filter(|m| !m.contains('@')).collect::<Vec<_>>().join(" ");
            (nom, emails)
        } else {
            (nom, mots)
        };
        if emails.is_empty() {
            mauvaises.push(ligne.to_string());
        }
        for email in emails {
            let email = email.trim_matches(|c: char| matches!(c, '<' | '>' | '"' | '\'' | '(' | ')')).to_lowercase();
            let valide = email.len() <= 200
                && email.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.') && !b.starts_with('.') && !b.ends_with('.') && !b.contains('@'));
            if !valide {
                mauvaises.push(email);
            } else if !bonnes.iter().any(|(_, e)| *e == email) {
                bonnes.push((nom.clone(), email));
            }
        }
    }
    (bonnes, mauvaises)
}

/// Ajoute des destinataires à la main : client existant → son accord est
/// enregistré ; sinon une fiche client est créée (sans commande).
pub(super) async fn annonce_ajouter_adresses(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let (adresses, mauvaises) = lire_adresses(form.get("adresses").map(String::as_str).unwrap_or(""));
    if !mauvaises.is_empty() {
        return Err(AppError::Invalid(format!(
            "Adresse(s) non reconnue(s), rien n’a été ajouté : {}. Corrigez et réessayez.",
            mauvaises.join(", ")
        )));
    }
    if adresses.is_empty() {
        return Err(AppError::Invalid("Saisissez au moins une adresse e-mail.".into()));
    }
    let mut tx = state.pool.begin().await?;
    for (nom, email) in &adresses {
        let existants: Vec<i64> = sqlx::query_scalar("SELECT id FROM clientventedirecte WHERE lower(trim(email))=?")
            .bind(email)
            .fetch_all(&mut *tx)
            .await?;
        if existants.is_empty() {
            let nom = if nom.is_empty() { email.split('@').next().unwrap_or(email).to_string() } else { nom.clone() };
            sqlx::query("INSERT INTO clientventedirecte(nom,email,telephone,newsletter_email,newsletter_sms,cree_le,token_desinscription) VALUES(?,?,NULL,1,0,CURRENT_TIMESTAMP,?)")
                .bind(nom)
                .bind(email)
                .bind(uuid::Uuid::new_v4().simple().to_string())
                .execute(&mut *tx)
                .await?;
        } else {
            sqlx::query("UPDATE clientventedirecte SET newsletter_email=1,desinscrit_le=NULL WHERE lower(trim(email))=?")
                .bind(email)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;
    db::journal(&state.pool, &session.nom, "ajouter", "annonce_vente_directe", &format!("{} adresse(s)", adresses.len()), "/vente-directe/annonce").await;
    Ok(retour_annonce(&form, &format!("ajoutees={}", adresses.len())))
}

/// Retire une adresse de la liste d'annonce (le client reste dans le fichier).
pub(super) async fn annonce_retirer(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    sqlx::query("UPDATE clientventedirecte SET newsletter_email=0,desinscrit_le=COALESCE(desinscrit_le,CURRENT_TIMESTAMP) WHERE id=?")
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(retour_annonce(&form, "fait=retire"))
}

/// Essai : un seul e-mail, à l'adresse expéditrice (celle de l'éleveur).
pub(super) async fn annonce_essai(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    headers: HeaderMap,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    let annonce = preparer_annonce(&state, &session, &form, &headers).await?;
    let settings = parity::comm_settings(&state.pool).await?;
    let contenu = contenu_annonce(
        &annonce.message,
        &annonce.lien_commande,
        Some(&format!("{}/desinscription/essai", annonce.base)),
    );
    let to = settings.sender_email.clone();
    let result = parity::brevo_send(&settings, "email", &to, "Essai", &format!("[Essai] {}", annonce.sujet), &contenu).await;
    parity::log_message(&state.pool, None, "email", "annonce_essai", &to, &contenu, &result).await?;
    if let Err(error) = result {
        return Err(AppError::Invalid(format!("Échec de l’envoi d’essai : {error}")));
    }
    Ok(Redirect::to("/vente-directe/annonce?essai=ok").into_response())
}

/// Envoi réel de l'annonce. Exige la case de confirmation et le nombre de
/// destinataires vu à l'écran (si la liste a changé entre-temps, rien ne part).
pub(super) async fn annonce_envoyer(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    headers: HeaderMap,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    let annonce = preparer_annonce(&state, &session, &form, &headers).await?;
    if form.get("confirmer").map(String::as_str) != Some("1") {
        return Err(AppError::Invalid(
            "Cochez la case de confirmation avant l’envoi.".into(),
        ));
    }
    let anciens = form.get("anciens").map(String::as_str) == Some("1");
    // « SMS seulement » : l'e-mail est déjà parti, on ne le renvoie pas.
    let sms_seuls = form.get("sms_seuls").map(String::as_str) == Some("1");
    if sms_seuls && form.get("sms").map(String::as_str) != Some("1") {
        return Err(AppError::Invalid(
            "« SMS seulement » : cochez aussi « Envoyer par SMS ».".into(),
        ));
    }
    let destinataires = if sms_seuls { Vec::new() } else { destinataires_annonce(&state.pool, anciens).await? };
    if !sms_seuls && form_i64(&form, "nb_attendu") != Some(destinataires.len() as i64) {
        return Err(AppError::Invalid(
            "La liste des destinataires a changé : rechargez la page et vérifiez avant d’envoyer.".into(),
        ));
    }
    // SMS en plus de l'e-mail : case cochée, texte, et liste identique à
    // celle vue à l'écran.
    let avec_sms = form.get("sms").map(String::as_str) == Some("1");
    let sms = if avec_sms { destinataires_sms(&state.pool).await? } else { Vec::new() };
    let texte_sms = if avec_sms {
        let texte = form_text(&form, "texte_sms")
            .filter(|v| v.chars().count() <= 480)
            .ok_or_else(|| AppError::Invalid("Texte du SMS obligatoire (480 caractères maximum).".into()))?;
        if form_i64(&form, "nb_sms_attendu") != Some(sms.len() as i64) {
            return Err(AppError::Invalid(
                "La liste des SMS a changé : rechargez la page et vérifiez avant d’envoyer.".into(),
            ));
        }
        texte
    } else {
        String::new()
    };
    if destinataires.is_empty() && sms.is_empty() {
        return Err(AppError::Invalid("Aucun destinataire.".into()));
    }
    let settings = parity::comm_settings(&state.pool).await?;
    let (mut envoyes, mut echecs) = (0, 0);
    for (client_id, nom, email, _) in destinataires {
        let token: String = sqlx::query_scalar("SELECT token_desinscription FROM clientventedirecte WHERE id=?")
            .bind(client_id)
            .fetch_one(&state.pool)
            .await?;
        let token = if token.trim().is_empty() {
            let token = uuid::Uuid::new_v4().simple().to_string();
            sqlx::query("UPDATE clientventedirecte SET token_desinscription=? WHERE id=?")
                .bind(&token)
                .bind(client_id)
                .execute(&state.pool)
                .await?;
            token
        } else {
            token
        };
        let contenu = contenu_annonce(
            &annonce.message,
            &format!("{}?v=mail", annonce.lien_commande),
            Some(&format!("{}/desinscription/{token}", annonce.base)),
        );
        let result = parity::brevo_send(&settings, "email", &email, &nom, &annonce.sujet, &contenu).await;
        parity::log_message(&state.pool, Some(client_id), "email", "annonce_ouverture", &email, &contenu, &result).await?;
        if result.is_ok() {
            envoyes += 1;
        } else {
            echecs += 1;
        }
    }
    let (mut sms_envoyes, mut sms_echecs) = (0, 0);
    for (client_id, nom, tel, inter) in sms {
        let result = match inter {
            Some(numero) => parity::brevo_send(&settings, "sms", &numero, &nom, "", &texte_sms).await,
            None => Err(format!("Numéro de téléphone illisible : {tel}")),
        };
        parity::log_message(&state.pool, Some(client_id), "sms", "annonce_ouverture", &tel, &texte_sms, &result).await?;
        if result.is_ok() {
            sms_envoyes += 1;
        } else {
            sms_echecs += 1;
        }
    }
    sqlx::query("UPDATE sessionventedirecte SET annonce_envoyee_le=CURRENT_TIMESTAMP WHERE id=?")
        .bind(annonce.session_id)
        .execute(&state.pool)
        .await?;
    db::journal(
        &state.pool,
        &session.nom,
        "annonce",
        "vente_directe",
        &format!("{envoyes} e-mail(s) envoyé(s), {echecs} échec(s) ; {sms_envoyes} SMS envoyé(s), {sms_echecs} échec(s)"),
        "/vente-directe/annonce",
    )
    .await;
    Ok(Redirect::to(&format!(
        "/vente-directe/annonce?envoyes={envoyes}&echecs={echecs}&sms_envoyes={sms_envoyes}&sms_echecs={sms_echecs}"
    ))
    .into_response())
}

/// Robots, aperçus de liens (WhatsApp, Facebook, messageries) et outils :
/// ce ne sont pas des visites de clients.
fn est_robot(ua: &str) -> bool {
    let ua = ua.to_ascii_lowercase();
    ua.is_empty()
        || [
            "bot", "crawl", "spider", "preview", "facebookexternalhit", "whatsapp", "curl", "wget",
            "python", "headless", "slurp", "go-http", "okhttp", "java/", "monitor",
        ]
        .iter()
        .any(|m| ua.contains(m))
}

/// (2.107) Note un passage sur la page de commande publique. Le visiteur
/// n'est gardé que sous forme d'empreinte (adresse IP + navigateur hachés).
/// Une page rechargée dans la demi-heure ne compte pas deux fois.
pub(super) async fn noter_visite(
    pool: &SqlitePool,
    headers: &HeaderMap,
    query: &HashMap<String, String>,
) -> AppResult<bool> {
    use sha2::Digest as _;
    // Retour après une commande ou une erreur : même visite.
    if query.contains_key("ok") || query.contains_key("err") {
        return Ok(false);
    }
    let get = |name: &str| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let ua = get("user-agent");
    if est_robot(&ua) || get("purpose").contains("prefetch") || get("sec-purpose").contains("prefetch") {
        return Ok(false);
    }
    let ip = [
        get("cf-connecting-ip"),
        get("x-forwarded-for").split(',').next().unwrap_or("").trim().to_string(),
        get("x-real-ip"),
    ]
    .into_iter()
    .find(|v| !v.is_empty())
    .unwrap_or_default();
    let visiteur = hex::encode(sha2::Sha256::digest(format!("eo-visite|{ip}|{ua}").as_bytes()))[..16].to_string();
    let l = ua.to_ascii_lowercase();
    let appareil = if l.contains("ipad") || l.contains("tablet") {
        "tablette"
    } else if l.contains("mobile") || l.contains("android") || l.contains("iphone") {
        "téléphone"
    } else {
        "ordinateur"
    };
    let source = match query.get("v").map(String::as_str) {
        Some("mail") => "e-mail",
        Some("sms") => "SMS",
        _ => "direct",
    };
    let recent: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM visitecommande WHERE visiteur=? AND vu_le>=datetime('now','localtime','-30 minutes')",
    )
    .bind(&visiteur)
    .fetch_one(pool)
    .await?;
    if recent > 0 {
        return Ok(false);
    }
    sqlx::query(
        "INSERT INTO visitecommande(vu_le,visiteur,source,appareil,session_vente_id) VALUES(datetime('now','localtime'),?,?,?,(SELECT id FROM sessionventedirecte WHERE active=1 ORDER BY id DESC LIMIT 1))",
    )
    .bind(&visiteur)
    .bind(source)
    .bind(appareil)
    .execute(pool)
    .await?;
    sqlx::query("DELETE FROM visitecommande WHERE vu_le<datetime('now','localtime','-400 days')")
        .execute(pool)
        .await?;
    Ok(true)
}

/// Chiffres courts pour l'accueil de la vente directe.
pub(super) async fn resume_visites(pool: &SqlitePool) -> AppResult<Value> {
    let (aujourdhui, semaine, personnes): (i64, i64, i64) = sqlx::query_as(
        "SELECT COALESCE(SUM(date(vu_le)=date('now','localtime')),0),\
         COALESCE(SUM(vu_le>=datetime('now','localtime','-7 days')),0),\
         COUNT(DISTINCT CASE WHEN vu_le>=datetime('now','localtime','-7 days') THEN visiteur END) FROM visitecommande",
    )
    .fetch_one(pool)
    .await?;
    Ok(json!({"aujourdhui":aujourdhui,"semaine":semaine,"personnes_semaine":personnes}))
}

pub(super) async fn visites_page(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
) -> AppResult<Html<String>> {
    require_writer(&session)?;
    let pool = &state.pool;
    let jours = generic_rows(
        pool,
        "WITH RECURSIVE j(d) AS (SELECT date('now','localtime') UNION ALL SELECT date(d,'-1 day') FROM j WHERE d>date('now','localtime','-29 days')) \
         SELECT j.d AS jour,(SELECT COUNT(*) FROM visitecommande v WHERE date(v.vu_le)=j.d) AS passages,\
         (SELECT COUNT(DISTINCT v.visiteur) FROM visitecommande v WHERE date(v.vu_le)=j.d) AS personnes,\
         (SELECT COUNT(*) FROM commandeventedirecte c WHERE date(c.cree_le)=j.d AND c.statut<>'annulee') AS commandes FROM j ORDER BY j.d DESC",
    )
    .await?;
    let sources = generic_rows(
        pool,
        "SELECT source,COUNT(*) AS passages,COUNT(DISTINCT visiteur) AS personnes FROM visitecommande WHERE vu_le>=datetime('now','localtime','-30 days') GROUP BY source ORDER BY passages DESC",
    )
    .await?;
    let appareils = generic_rows(
        pool,
        "SELECT appareil,COUNT(*) AS passages FROM visitecommande WHERE vu_le>=datetime('now','localtime','-30 days') GROUP BY appareil ORDER BY passages DESC",
    )
    .await?;
    let derniers = generic_rows(
        pool,
        "SELECT v.vu_le,v.source,v.appareil,(SELECT COUNT(*) FROM visitecommande w WHERE w.visiteur=v.visiteur AND w.id<=v.id) AS numero FROM visitecommande v ORDER BY v.id DESC LIMIT 100",
    )
    .await?;
    let vente = generic_rows(
        pool,
        "SELECT s.id,s.nom,(SELECT COUNT(*) FROM visitecommande v WHERE v.session_vente_id=s.id) AS passages,\
         (SELECT COUNT(DISTINCT v.visiteur) FROM visitecommande v WHERE v.session_vente_id=s.id) AS personnes,\
         (SELECT COUNT(*) FROM commandeventedirecte c WHERE c.session_vente_id=s.id AND c.statut<>'annulee') AS commandes \
         FROM sessionventedirecte s WHERE s.active=1 ORDER BY s.id DESC LIMIT 1",
    )
    .await?
    .into_iter()
    .next()
    .unwrap_or(Value::Null);
    let mut ctx = context(&session);
    ctx.insert("resume".into(), resume_visites(pool).await?);
    ctx.insert("jours".into(), Value::Array(jours));
    ctx.insert("sources".into(), Value::Array(sources));
    ctx.insert("appareils".into(), Value::Array(appareils));
    ctx.insert("derniers".into(), Value::Array(derniers));
    ctx.insert("vente".into(), vente);
    render(&state, "vente_directe_visites.html", Value::Object(ctx))
}

// ---------------------------------------------------------------------------
// Options par produit (mise sous vide…) : un prix au kg qui s'ajoute
// ---------------------------------------------------------------------------

/// Option proposée sur un produit : `prix_kg` s'ajoute par kg commandé (par
/// pièce pour un produit vendu à la pièce).
#[derive(Clone, Debug)]
pub(super) struct OptionProduit {
    pub id: i64,
    pub nom: String,
    pub prix_kg: f64,
}

/// Options choisies sur une ligne de commande, prêtes à enregistrer.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct OptionsLigne {
    /// Identifiants séparés par des virgules (pour recocher à la modification).
    pub ids: Option<String>,
    /// Noms lisibles : « Mise sous vide, Tranché ».
    pub libelle: Option<String>,
    /// Supplément en euros, déjà arrondi au centime.
    pub supplement: f64,
}

pub(super) fn arrondi_centimes(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// Toutes les options, rangées par produit.
pub(super) async fn options_produits<'e, E>(executor: E) -> AppResult<HashMap<i64, Vec<OptionProduit>>>
where
    E: sqlx::SqliteExecutor<'e>,
{
    let rows: Vec<(i64, i64, String, f64)> = sqlx::query_as(
        "SELECT id,produit_id,nom,prix_kg FROM optionproduitventedirecte ORDER BY produit_id,ordre,id",
    )
    .fetch_all(executor)
    .await?;
    let mut map: HashMap<i64, Vec<OptionProduit>> = HashMap::new();
    for (id, produit_id, nom, prix_kg) in rows {
        map.entry(produit_id).or_default().push(OptionProduit { id, nom, prix_kg });
    }
    Ok(map)
}

/// Options cochées pour un produit (champ `opt_{produit}_{option}`) et
/// supplément correspondant : somme des prix au kg × quantité commandée.
pub(super) fn options_choisies(
    form: &HashMap<String, String>,
    produit_id: i64,
    options: Option<&Vec<OptionProduit>>,
    quantite: f64,
) -> OptionsLigne {
    let choisies: Vec<&OptionProduit> = options
        .into_iter()
        .flatten()
        .filter(|o| {
            form.get(&format!("opt_{produit_id}_{}", o.id))
                .is_some_and(|v| !v.trim().is_empty() && v != "0")
        })
        .collect();
    if choisies.is_empty() {
        return OptionsLigne::default();
    }
    let prix: f64 = choisies.iter().map(|o| o.prix_kg).sum();
    OptionsLigne {
        ids: Some(choisies.iter().map(|o| o.id.to_string()).collect::<Vec<_>>().join(",")),
        libelle: Some(choisies.iter().map(|o| o.nom.as_str()).collect::<Vec<_>>().join(", ")),
        supplement: arrondi_centimes(prix * quantite.max(0.0)),
    }
}

/// Total d'une ligne : prix du produit × quantité, plus le supplément des options.
pub(super) fn total_ligne(prix: f64, quantite: f64, options: &OptionsLigne) -> f64 {
    arrondi_centimes(arrondi_centimes(quantite * prix) + options.supplement)
}

/// Nom de ligne pour l'e-mail : « Saucisse — Mise sous vide (+1,00 €) ».
pub(super) fn libelle_ligne(nom: &str, options: Option<&str>, supplement: f64) -> String {
    match options.filter(|v| !v.trim().is_empty()) {
        Some(options) => format!("{nom} — {options} (+{} €)", format!("{supplement:.2}").replace('.', ",")),
        None => nom.to_string(),
    }
}

/// Ajoute à chaque produit (JSON) ses options, cochées d'après `choisies`
/// (identifiants d'options par produit, pour une commande existante).
pub(super) async fn joindre_options(
    pool: &SqlitePool,
    produits: Vec<Value>,
    choisies: &HashMap<i64, Vec<i64>>,
) -> AppResult<Vec<Value>> {
    let options = options_produits(pool).await?;
    Ok(produits
        .into_iter()
        .map(|mut p| {
            let id = p.get("id").and_then(Value::as_i64).unwrap_or(0);
            let cochees = choisies.get(&id);
            let liste: Vec<Value> = options
                .get(&id)
                .map(|v| {
                    v.iter()
                        .map(|o| json!({"id": o.id, "nom": o.nom, "prix_kg": o.prix_kg, "choisie": cochees.is_some_and(|c| c.contains(&o.id))}))
                        .collect()
                })
                .unwrap_or_default();
            if let Some(obj) = p.as_object_mut() {
                obj.insert("options".into(), Value::Array(liste));
            }
            p
        })
        .collect())
}

/// Options cochées sur les lignes d'une commande, par produit.
pub(super) async fn options_de_commande(pool: &SqlitePool, commande_id: i64) -> AppResult<HashMap<i64, Vec<i64>>> {
    let rows: Vec<(Option<i64>, Option<String>)> = sqlx::query_as(
        "SELECT produit_id,options_ids FROM lignecommandeventedirecte WHERE commande_id=?",
    )
    .bind(commande_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(produit, ids)| {
            let ids = ids?
                .split(',')
                .filter_map(|v| v.trim().parse().ok())
                .collect::<Vec<i64>>();
            Some((produit?, ids))
        })
        .collect())
}

/// Réglage des options d'un produit dans l'admin : les lignes existantes
/// (`nom_{id}`, `prix_{id}`, `retirer_{id}`) et une nouvelle option
/// (`nouveau_nom`, `nouveau_prix`).
pub(super) async fn produit_options(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(produit_id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let existe: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM produitventedirecte WHERE id=?")
        .bind(produit_id)
        .fetch_one(&state.pool)
        .await?;
    if existe == 0 {
        return Err(AppError::NotFound);
    }
    let prix_valide = |key: &str, nom: &str| -> AppResult<f64> {
        form_f64(&form, key)
            .filter(|v| *v >= 0.0 && *v < 1_000.0)
            .ok_or_else(|| AppError::Invalid(format!("Prix au kg invalide pour l’option « {nom} »")))
    };
    let actuelles: Vec<i64> = sqlx::query_scalar("SELECT id FROM optionproduitventedirecte WHERE produit_id=? ORDER BY ordre,id")
        .bind(produit_id)
        .fetch_all(&state.pool)
        .await?;
    let mut tx = state.pool.begin().await?;
    for id in actuelles {
        if form.contains_key(&format!("retirer_{id}")) {
            sqlx::query("DELETE FROM optionproduitventedirecte WHERE id=? AND produit_id=?")
                .bind(id)
                .bind(produit_id)
                .execute(&mut *tx)
                .await?;
            continue;
        }
        let Some(nom) = form_text(&form, &format!("nom_{id}")) else { continue };
        if nom.chars().count() > 80 {
            return Err(AppError::Invalid("Nom d’option trop long (80 caractères maximum).".into()));
        }
        let prix = prix_valide(&format!("prix_{id}"), &nom)?;
        sqlx::query("UPDATE optionproduitventedirecte SET nom=?,prix_kg=? WHERE id=? AND produit_id=?")
            .bind(&nom)
            .bind(prix)
            .bind(id)
            .bind(produit_id)
            .execute(&mut *tx)
            .await?;
    }
    if let Some(nom) = form_text(&form, "nouveau_nom") {
        if nom.chars().count() > 80 {
            return Err(AppError::Invalid("Nom d’option trop long (80 caractères maximum).".into()));
        }
        let prix = prix_valide("nouveau_prix", &nom)?;
        sqlx::query("INSERT INTO optionproduitventedirecte(produit_id,nom,prix_kg,ordre) VALUES(?,?,?,(SELECT COALESCE(MAX(ordre),0)+1 FROM optionproduitventedirecte WHERE produit_id=?))")
            .bind(produit_id)
            .bind(&nom)
            .bind(prix)
            .bind(produit_id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    db::journal(
        &state.pool,
        &session.nom,
        "modifier",
        "options_produit_vente_directe",
        &format!("produit {produit_id}"),
        "/vente-directe#produits",
    )
    .await;
    Ok(Redirect::to("/vente-directe#produits").into_response())
}

#[cfg(test)]
mod tests {
    use super::super::documents::tests::{session, state};
    use super::*;

    fn form(fields: &[(&str, &str)]) -> HashMap<String, String> {
        let mut result = HashMap::from([("csrf_token".into(), "test".into())]);
        result.extend(fields.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        result
    }

    async fn vente() -> AppState {
        let state = state().await;
        sqlx::raw_sql(
            "ALTER TABLE produitventedirecte ADD COLUMN quantite_par_porc REAL;
             ALTER TABLE sessionventedirecte ADD COLUMN inventaire_declare_le TEXT;
             ALTER TABLE sessionventedirecte ADD COLUMN annonce_envoyee_le TEXT;
             ALTER TABLE sessionventedirecte ADD COLUMN annonce_sujet TEXT;
             ALTER TABLE sessionventedirecte ADD COLUMN annonce_message TEXT;
             ALTER TABLE reglageventedirecte ADD COLUMN kg_par_porc REAL;
             ALTER TABLE produitventedirecte ADD COLUMN piece_id INTEGER;
             ALTER TABLE produitventedirecte ADD COLUMN poids_piece_kg REAL;
             ALTER TABLE clientventedirecte ADD COLUMN desinscrit_le TEXT;
             ALTER TABLE lignecommandeventedirecte ADD COLUMN options_ids TEXT;
             ALTER TABLE lignecommandeventedirecte ADD COLUMN options TEXT;
             ALTER TABLE lignecommandeventedirecte ADD COLUMN supplement_options REAL NOT NULL DEFAULT 0;
             INSERT INTO produitventedirecte(id,nom,prix,unite,actif,ordre,quantite_disponible) VALUES
               (1,'Côte échine',12,'kg',1,1,0),(2,'Filet mignon',25,'kg',1,2,0),(3,'Tête',5,'pièce',1,3,2);
             INSERT INTO reglagecommunicationventedirecte(id,brevo_api_key,sender_email,sender_name) VALUES(1,'cle-de-test','ferme@example.fr','Ferme');
             INSERT INTO parametre(cle,valeur) VALUES('public_url','12 LD LES PINS');",
        )
        .execute(&state.pool)
        .await
        .unwrap();
        sqlx::raw_sql(include_str!("../../migrations/0043_pieces_cochon.sql")).execute(&state.pool).await.unwrap();
        sqlx::raw_sql(include_str!("../../migrations/0038_options_vente_directe.sql"))
            .execute(&state.pool)
            .await
            .unwrap();
        sqlx::raw_sql(include_str!("../../migrations/0039_visite_commande.sql"))
            .execute(&state.pool)
            .await
            .unwrap();
        state
    }

    fn navigateur(ip: &'static str, ua: &'static str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert("cf-connecting-ip", HeaderValue::from_static(ip));
        headers.insert("user-agent", HeaderValue::from_static(ua));
        headers
    }

    #[tokio::test]
    async fn passages_sur_la_page_de_commande_comptes() {
        let state = vente().await;
        ouvrir_vente(&state).await;
        let iphone = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) Mobile/15E148 Safari/604.1";
        let pc = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/120.0 Safari/537.36";
        let q = |v: &[(&str, &str)]| v.iter().map(|(k, x)| (k.to_string(), x.to_string())).collect::<HashMap<_, _>>();
        // Client arrivé par le SMS, puis qui recharge : un seul passage.
        let _ = commande_page(State(state.clone()), navigateur("1.2.3.4", iphone), Query(q(&[("v", "sms")]))).await.unwrap();
        let _ = commande_page(State(state.clone()), navigateur("1.2.3.4", iphone), Query(q(&[("v", "sms")]))).await.unwrap();
        // Retour après la commande : pas un nouveau passage.
        let _ = commande_page(State(state.clone()), navigateur("5.6.7.8", pc), Query(q(&[("ok", "1")]))).await.unwrap();
        // Un autre client sur ordinateur, par l'e-mail.
        let _ = commande_page(State(state.clone()), navigateur("5.6.7.8", pc), Query(q(&[("v", "mail")]))).await.unwrap();
        // Aperçu WhatsApp et robot : ignorés.
        let _ = commande_page(State(state.clone()), navigateur("9.9.9.9", "WhatsApp/2.23.20.0"), Query(HashMap::new())).await.unwrap();
        let _ = commande_page(State(state.clone()), navigateur("9.9.9.8", "Mozilla/5.0 (compatible; Googlebot/2.1)"), Query(HashMap::new())).await.unwrap();
        let lignes: Vec<(String, String, Option<i64>)> =
            sqlx::query_as("SELECT source,appareil,session_vente_id FROM visitecommande ORDER BY id").fetch_all(&state.pool).await.unwrap();
        assert_eq!(lignes.len(), 2);
        assert_eq!((lignes[0].0.as_str(), lignes[0].1.as_str()), ("SMS", "téléphone"));
        assert_eq!((lignes[1].0.as_str(), lignes[1].1.as_str()), ("e-mail", "ordinateur"));
        assert!(lignes.iter().all(|l| l.2.is_some()), "rattaché à la vente en cours");
        let ip_gardee: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM visitecommande WHERE visiteur LIKE '%1.2.3.4%'").fetch_one(&state.pool).await.unwrap();
        assert_eq!(ip_gardee, 0, "l’adresse IP n’est pas gardée en clair");
        let resume = resume_visites(&state.pool).await.unwrap();
        assert_eq!(resume["aujourdhui"], 2);
        assert_eq!(resume["personnes_semaine"], 2);
        let page = visites_page(State(state.clone()), Extension(session())).await.unwrap().0;
        assert!(page.contains("lien du SMS") && page.contains("lien de l’e-mail"));
        assert!(page.contains("téléphone"));
    }

    fn headers_publics() -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert("host", HeaderValue::from_static("elevage.example.fr"));
        headers.insert("x-forwarded-proto", HeaderValue::from_static("https"));
        headers
    }

    async fn ouvrir_vente(state: &AppState) {
        vente_session_creer(
            State(state.clone()),
            Extension(session()),
            Form(form(&[("nom", "Vente décembre"), ("date_limite_commandes", "2099-12-17"), ("date_livraison", "2099-12-20")])),
        )
        .await
        .unwrap();
    }

    async fn commander(state: &AppState, fields: &[(&str, &str)]) -> Response {
        let mut f = HashMap::new();
        f.extend(fields.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        commande_post(State(state.clone()), headers_publics(), Form(f)).await.unwrap()
    }

    fn location(response: &Response) -> String {
        response.headers().get("location").unwrap().to_str().unwrap().to_string()
    }

    #[test]
    fn adresse_publique_refuse_l_adresse_postale() {
        assert_eq!(adresse_valide("12 LD LES PINS"), None);
        assert_eq!(adresse_valide("https://elevage.example.fr/"), Some("https://elevage.example.fr".into()));
        assert!(verifier_adresse_publique("12 LD LES PINS").is_err());
        assert!(verifier_adresse_publique("").is_ok());
        assert!(est_hote_local("192.168.1.10:8080"));
        assert!(est_hote_local("localhost:8080"));
        assert!(est_hote_local("[::1]:8080"));
        assert!(!est_hote_local("elevage.example.fr"));
    }

    #[test]
    fn estimation_cochons_arrondie_au_superieur() {
        assert_eq!(cochons_pour(30.0, Some(15.0)), Some(2.0));
        assert_eq!(cochons_pour(3.0, None), None);
        assert_eq!(arrondi_cochons(2.0000001), 2);
        assert_eq!(arrondi_cochons(2.1), 3);
        assert_eq!(arrondi_cochons(0.2), 1);
        assert_eq!(arrondi_cochons(0.0), 0);
    }

    #[tokio::test]
    async fn statut_change_pour_toutes_les_commandes_cochees() {
        let state = vente().await;
        ouvrir_vente(&state).await;
        for nom in ["Alice", "Bruno", "Chloé"] {
            let r = commander(&state, &[("nom_client", nom), ("telephone", "0600000000"), ("q_1", "1")]).await;
            assert!(location(&r).starts_with("/commande/confirmation/"), "{}", location(&r));
        }
        let ids: Vec<i64> = sqlx::query_scalar("SELECT id FROM commandeventedirecte ORDER BY id").fetch_all(&state.pool).await.unwrap();
        let (a, b) = (format!("cmd_{}", ids[0]), format!("cmd_{}", ids[1]));
        commandes_statut_groupe(State(state.clone()), Extension(session()), Form(form(&[(a.as_str(), "1"), (b.as_str(), "1"), ("statut", "preparation")]))).await.unwrap();
        let statuts: Vec<String> = sqlx::query_scalar("SELECT statut FROM commandeventedirecte ORDER BY id").fetch_all(&state.pool).await.unwrap();
        assert_eq!(statuts, ["preparation", "preparation", "nouvelle"]);
        // Statut inconnu : rien ne change.
        assert!(commandes_statut_groupe(State(state.clone()), Extension(session()), Form(form(&[(a.as_str(), "1"), ("statut", "n_importe")]))).await.is_err());
        let statut: String = sqlx::query_scalar("SELECT statut FROM commandeventedirecte WHERE id=?").bind(ids[0]).fetch_one(&state.pool).await.unwrap();
        assert_eq!(statut, "preparation");
    }

    #[tokio::test]
    async fn produits_d_une_meme_piece_additionnent_leurs_commandes() {
        let state = vente().await;
        ouvrir_vente(&state).await;
        let r = commander(&state, &[("nom_client", "Alice"), ("telephone", "0600000000"), ("email", "alice@example.fr"), ("q_1", "6"), ("q_2", "6"), ("q_3", "1")]).await;
        assert!(location(&r).starts_with("/commande/confirmation/"), "{}", location(&r));
        // Chaque produit seul : 6 kg pour 10 kg par cochon = moins d'un cochon.
        rendements(State(state.clone()), Extension(session()), Form(form(&[("par_porc_1", "10"), ("par_porc_2", "10"), ("nouvelle_piece_nom", "Échine"), ("nouvelle_piece_kg", "10")]))).await.unwrap();
        let sid: i64 = sqlx::query_scalar("SELECT id FROM sessionventedirecte WHERE active=1").fetch_one(&state.pool).await.unwrap();
        assert_eq!(estimation_vente(&state.pool, sid).await.unwrap()["cochons_a_tuer"], json!(1));
        // Rangés dans la même pièce, avec la tête comptée 2 kg : 6 + 6 + 2 = 14 kg → 2 cochons.
        let piece: i64 = sqlx::query_scalar("SELECT id FROM piececochonventedirecte").fetch_one(&state.pool).await.unwrap();
        let p = piece.to_string();
        rendements(State(state.clone()), Extension(session()), Form(form(&[("piece_de_1", p.as_str()), ("piece_de_2", p.as_str()), ("piece_de_3", p.as_str()), ("poids_piece_3", "2")]))).await.unwrap();
        let est = estimation_vente(&state.pool, sid).await.unwrap();
        assert_eq!(est["cochons_a_tuer"], json!(2));
        assert_eq!(est["pieces"][0]["commande_kg"], json!(14.0));
        assert_eq!(est["produit_limitant"], json!("Échine (Côte échine, Filet mignon, Tête)"));
        assert_eq!(est["lignes"][0]["piece_id"], json!(piece));
        // Nom vidé : la pièce disparaît, les produits redeviennent seuls.
        let cle = format!("piece_nom_{piece}");
        rendements(State(state.clone()), Extension(session()), Form(form(&[(cle.as_str(), "")]))).await.unwrap();
        let est = estimation_vente(&state.pool, sid).await.unwrap();
        assert_eq!(est["pieces"], json!([]));
        assert_eq!(est["cochons_a_tuer"], json!(1));
        let ranges: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM produitventedirecte WHERE piece_id IS NOT NULL").fetch_one(&state.pool).await.unwrap();
        assert_eq!(ranges, 0);
    }

    #[tokio::test]
    async fn ouverture_tout_disponible_puis_inventaire_limite() {
        let state = vente().await;
        ouvrir_vente(&state).await;
        // À l'ouverture : plus aucune limite, même pour les produits à 0.
        let limites: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM produitventedirecte WHERE quantite_disponible IS NOT NULL")
            .fetch_one(&state.pool).await.unwrap();
        assert_eq!(limites, 0);
        let page = commande_page(State(state.clone()), HeaderMap::new(), Query(HashMap::new())).await.unwrap().0;
        assert!(page.contains("Filet mignon"), "un produit à 0 doit être proposé avant l’inventaire");

        // Grosse commande acceptée sans limite.
        let r = commander(&state, &[("nom_client", "Alice"), ("telephone", "0600000000"), ("email", "alice@example.fr"), ("q_1", "40"), ("q_2", "3")]).await;
        assert!(location(&r).starts_with("/commande/confirmation/"), "{}", location(&r));

        // Estimation : 40 kg d'échine à 10 kg/cochon = 4 ; 3 kg de filet à 1 kg = 3.
        rendements(State(state.clone()), Extension(session()), Form(form(&[("par_porc_1", "10"), ("par_porc_2", "1"), ("kg_par_porc", "60")]))).await.unwrap();
        let sid: i64 = sqlx::query_scalar("SELECT id FROM sessionventedirecte WHERE active=1").fetch_one(&state.pool).await.unwrap();
        let est = estimation_vente(&state.pool, sid).await.unwrap();
        assert_eq!(est["cochons_a_tuer"], json!(4));
        assert_eq!(est["produit_limitant"], json!("Côte échine"));
        assert_eq!(est["total_kg"], json!(43.0));

        // Inventaire : 45 kg d'échine produits → reste 5 ; filet 3 → reste 0 ; tête vide → sans limite.
        inventaire_declarer(State(state.clone()), Extension(session()), Form(form(&[("inventaire_1", "45"), ("inventaire_2", "3"), ("inventaire_3", "")]))).await.unwrap();
        let stocks: Vec<(i64, Option<f64>)> = sqlx::query_as("SELECT id,quantite_disponible FROM produitventedirecte ORDER BY id").fetch_all(&state.pool).await.unwrap();
        assert_eq!(stocks, vec![(1, Some(5.0)), (2, Some(0.0)), (3, None)]);
        let declare: Option<String> = sqlx::query_scalar("SELECT inventaire_declare_le FROM sessionventedirecte WHERE id=?").bind(sid).fetch_one(&state.pool).await.unwrap();
        assert!(declare.is_some());

        // Après l'inventaire : la limite s'applique.
        let r = commander(&state, &[("nom_client", "Bob"), ("telephone", "0611111111"), ("q_1", "6")]).await;
        assert_eq!(location(&r), "/commande?err=stock-insuffisant");
        let r = commander(&state, &[("nom_client", "Bob"), ("telephone", "0611111111"), ("q_1", "5")]).await;
        assert!(location(&r).starts_with("/commande/confirmation/"));
        let page = commande_page(State(state.clone()), HeaderMap::new(), Query(HashMap::new())).await.unwrap().0;
        assert!(!page.contains("Filet mignon"), "un produit épuisé après inventaire n’est plus proposé");

        // Retour à « tout disponible ».
        tout_disponible(State(state.clone()), Extension(session()), Form(form(&[]))).await.unwrap();
        let limites: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM produitventedirecte WHERE quantite_disponible IS NOT NULL")
            .fetch_one(&state.pool).await.unwrap();
        assert_eq!(limites, 0);
    }

    #[tokio::test]
    async fn code_de_modification_envoye_avec_un_lien_qui_marche() {
        let state = vente().await;
        ouvrir_vente(&state).await;
        parity::vider_envois_de_test();
        let r = commander(&state, &[("nom_client", "Alice <b>"), ("telephone", "0600000000"), ("email", "alice@example.fr"), ("q_1", "2")]).await;
        let token = location(&r).trim_start_matches("/commande/confirmation/").to_string();
        let (code, envoye): (String, Option<String>) = sqlx::query_as("SELECT code_modification,recap_envoye_le FROM commandeventedirecte WHERE token_modification=?")
            .bind(&token).fetch_one(&state.pool).await.unwrap();
        assert!(envoye.is_some(), "le récapitulatif doit être marqué envoyé");
        let envois = parity::envois_de_test();
        let mail = envois.iter().find(|e| e.0 == "alice@example.fr").expect("e-mail au client");
        assert!(mail.2.contains(&code), "le code doit être dans l’e-mail");
        // L'adresse postale du paramètre est ignorée : le lien vient de l'hôte public.
        assert!(mail.2.contains(&format!("https://elevage.example.fr/commande/modifier/{token}")), "{}", mail.2);
        assert!(!mail.2.contains("12 LD LES PINS"));
        assert!(!mail.2.contains("<b>"), "le nom du client est échappé");
        assert!(!mail.2.contains("cle-de-test"), "jamais de clé API dans le contenu");

        // La page de confirmation dit au client que l'e-mail est parti.
        let page = commande_confirmation(State(state.clone()), Path(token.clone())).await.unwrap().0;
        assert!(page.contains(&code));
        assert!(page.contains("alice@example.fr"));

        // Le bon code ouvre la modification, un mauvais non.
        let r = commande_client_modifier(State(state.clone()), Path(token.clone()), headers_publics(), Form(HashMap::from([("code_modification".into(), "FAUX".into())]))).await.unwrap();
        let body = axum::body::to_bytes(r.into_body(), usize::MAX).await.unwrap();
        assert!(String::from_utf8_lossy(&body).contains("Code incorrect"));

        // Renvoi par l'éleveur : nouvel e-mail avec le même code.
        let id: i64 = sqlx::query_scalar("SELECT id FROM commandeventedirecte WHERE token_modification=?").bind(&token).fetch_one(&state.pool).await.unwrap();
        parity::vider_envois_de_test();
        let r = renvoyer_code(State(state.clone()), Extension(session()), Path(id), headers_publics(), Form(form(&[]))).await.unwrap();
        assert!(location(&r).contains("code=envoye"));
        let envois = parity::envois_de_test();
        assert_eq!(envois.len(), 1);
        assert!(envois[0].2.contains(&code));
    }

    #[tokio::test]
    async fn renvoi_du_code_refuse_un_lien_local() {
        let state = vente().await;
        ouvrir_vente(&state).await;
        let r = commander(&state, &[("nom_client", "Alice"), ("telephone", "06"), ("email", "alice@example.fr"), ("q_1", "1")]).await;
        let token = location(&r).trim_start_matches("/commande/confirmation/").to_string();
        let id: i64 = sqlx::query_scalar("SELECT id FROM commandeventedirecte WHERE token_modification=?").bind(&token).fetch_one(&state.pool).await.unwrap();
        parity::vider_envois_de_test();
        let mut local = HeaderMap::new();
        local.insert("host", HeaderValue::from_static("192.168.1.10:8080"));
        renvoyer_code(State(state.clone()), Extension(session()), Path(id), local, Form(form(&[]))).await.unwrap();
        let envois = parity::envois_de_test();
        // Le code part quand même, mais sans lien local inutilisable chez le client.
        assert!(envois.iter().all(|e| !e.2.contains("192.168.1.10")));
        assert!(envois.iter().any(|e| e.2.contains("Code") || e.2.contains("code")));
    }

    #[tokio::test]
    async fn annonce_exige_confirmation_et_respecte_les_desinscrits() {
        let state = vente().await;
        ouvrir_vente(&state).await;
        sqlx::raw_sql(
            "INSERT INTO clientventedirecte(id,nom,email,newsletter_email,token_desinscription) VALUES
               (10,'Accord','accord@example.fr',1,'t10'),(11,'Ancien','ancien@example.fr',0,'t11'),(12,'Parti','parti@example.fr',0,'t12');
             UPDATE clientventedirecte SET desinscrit_le=CURRENT_TIMESTAMP WHERE id=12;
             INSERT INTO commandeventedirecte(client_id,nom_client,telephone,statut) VALUES(11,'Ancien','06','livree'),(12,'Parti','06','livree');",
        )
        .execute(&state.pool)
        .await
        .unwrap();
        assert_eq!(destinataires_annonce(&state.pool, false).await.unwrap().len(), 1);
        assert_eq!(destinataires_annonce(&state.pool, true).await.unwrap().len(), 2);

        parity::vider_envois_de_test();
        let base = [("sujet", "Commandes ouvertes"), ("message", "Bonjour"), ("anciens", "1"), ("nb_attendu", "2")];
        // Sans la case cochée : rien ne part.
        assert!(annonce_envoyer(State(state.clone()), Extension(session()), headers_publics(), Form(form(&base))).await.is_err());
        // Nombre affiché différent : rien ne part.
        let mut faux = base.to_vec();
        faux[3] = ("nb_attendu", "5");
        faux.push(("confirmer", "1"));
        assert!(annonce_envoyer(State(state.clone()), Extension(session()), headers_publics(), Form(form(&faux))).await.is_err());
        assert!(parity::envois_de_test().is_empty());

        let mut ok = base.to_vec();
        ok.push(("confirmer", "1"));
        annonce_envoyer(State(state.clone()), Extension(session()), headers_publics(), Form(form(&ok))).await.unwrap();
        let envois = parity::envois_de_test();
        let mut to: Vec<_> = envois.iter().map(|e| e.0.clone()).collect();
        to.sort();
        assert_eq!(to, vec!["accord@example.fr", "ancien@example.fr"]);
        assert!(envois.iter().all(|e| e.2.contains("https://elevage.example.fr/commande")));
        assert!(envois.iter().any(|e| e.2.contains("/desinscription/t11")));

        // Désinscription : le client ne reçoit plus rien.
        let _ = parity::desinscription(State(state.clone()), Path("t11".into())).await.unwrap();
        assert_eq!(destinataires_annonce(&state.pool, true).await.unwrap().len(), 1);
    }

    #[test]
    fn numeros_mis_au_format_international() {
        assert_eq!(telephone_international("06 12 34 56 78").as_deref(), Some("33612345678"));
        assert_eq!(telephone_international("+33 6 12 34 56 78").as_deref(), Some("33612345678"));
        assert_eq!(telephone_international("0033612345678").as_deref(), Some("33612345678"));
        assert_eq!(telephone_international("06"), None);
    }

    #[tokio::test]
    async fn annonce_part_aussi_par_sms_aux_clients_d_accord() {
        let state = vente().await;
        ouvrir_vente(&state).await;
        sqlx::raw_sql(
            "INSERT INTO clientventedirecte(id,nom,email,telephone,newsletter_email,newsletter_sms,token_desinscription) VALUES
               (10,'Accord','accord@example.fr','06 11 22 33 44',1,1,'t10'),
               (11,'SansSms','sanssms@example.fr','0655667788',1,0,'t11'),
               (12,'Doublon',NULL,'+33 6 11 22 33 44',0,1,'t12');",
        )
        .execute(&state.pool)
        .await
        .unwrap();
        let sms = destinataires_sms(&state.pool).await.unwrap();
        assert_eq!(sms.len(), 1, "un seul numéro ayant accepté, doublon compris");
        parity::vider_envois_de_test();
        let base = [("sujet", "Commandes ouvertes"), ("message", "Bonjour"), ("nb_attendu", "2"), ("confirmer", "1"), ("sms", "1"), ("texte_sms", "Commandes ouvertes")];
        // Liste SMS différente de celle affichée : rien ne part.
        let mut faux = base.to_vec();
        faux.push(("nb_sms_attendu", "3"));
        assert!(annonce_envoyer(State(state.clone()), Extension(session()), headers_publics(), Form(form(&faux))).await.is_err());
        assert!(parity::envois_de_test().is_empty());
        let mut ok = base.to_vec();
        ok.push(("nb_sms_attendu", "1"));
        annonce_envoyer(State(state.clone()), Extension(session()), headers_publics(), Form(form(&ok))).await.unwrap();
        let mut to: Vec<_> = parity::envois_de_test().iter().map(|e| e.0.clone()).collect();
        to.sort();
        assert_eq!(to, vec!["33611223344", "accord@example.fr", "sanssms@example.fr"]);
        // Sans la case SMS : e-mails seulement.
        parity::vider_envois_de_test();
        let sans = [("sujet", "Rappel"), ("message", "Bonjour"), ("nb_attendu", "2"), ("confirmer", "1")];
        annonce_envoyer(State(state.clone()), Extension(session()), headers_publics(), Form(form(&sans))).await.unwrap();
        assert!(parity::envois_de_test().iter().all(|e| e.0.contains('@')));
        // SMS seulement : aucun e-mail renvoyé.
        parity::vider_envois_de_test();
        let mut seuls = ok.clone();
        seuls.push(("sms_seuls", "1"));
        annonce_envoyer(State(state.clone()), Extension(session()), headers_publics(), Form(form(&seuls))).await.unwrap();
        let to: Vec<_> = parity::envois_de_test().iter().map(|e| e.0.clone()).collect();
        assert_eq!(to, vec!["33611223344"]);
        // « SMS seulement » sans la case SMS : refusé, rien ne part.
        parity::vider_envois_de_test();
        let mut incoherent = sans.to_vec();
        incoherent.push(("sms_seuls", "1"));
        assert!(annonce_envoyer(State(state.clone()), Extension(session()), headers_publics(), Form(form(&incoherent))).await.is_err());
        assert!(parity::envois_de_test().is_empty());
        assert!(texte_sms_defaut("Vente", None, "https://x").contains("Stop SMS"));
    }

    #[tokio::test]
    async fn case_prevenez_moi_enregistre_l_accord() {
        let state = vente().await;
        ouvrir_vente(&state).await;
        commander(&state, &[("nom_client", "Alice"), ("telephone", "06"), ("email", "alice@example.fr"), ("q_1", "1"), ("prevenir", "1")]).await;
        commander(&state, &[("nom_client", "Bob"), ("telephone", "06"), ("email", "bob@example.fr"), ("q_1", "1")]).await;
        let accords: Vec<(String, i64)> = sqlx::query_as("SELECT email,newsletter_email FROM clientventedirecte ORDER BY email").fetch_all(&state.pool).await.unwrap();
        assert_eq!(accords, vec![("alice@example.fr".into(), 1), ("bob@example.fr".into(), 0)]);
    }

    async fn ordre(state: &AppState) -> Vec<i64> {
        sqlx::query_scalar("SELECT id FROM produitventedirecte ORDER BY ordre, id").fetch_all(&state.pool).await.unwrap()
    }

    #[tokio::test]
    async fn produit_deplace_a_la_place_choisie() {
        let state = vente().await;
        let deplacer = |id: i64, champs: &'static [(&'static str, &'static str)]| {
            let state = state.clone();
            async move { produit_deplacer(State(state), Extension(session()), Path(id), Form(form(champs))).await.unwrap() }
        };
        deplacer(3, &[("position", "1")]).await;
        assert_eq!(ordre(&state).await, vec![3, 1, 2]);
        deplacer(3, &[("direction", "dernier")]).await;
        assert_eq!(ordre(&state).await, vec![1, 2, 3]);
        deplacer(2, &[("direction", "haut")]).await;
        assert_eq!(ordre(&state).await, vec![2, 1, 3]);
        deplacer(1, &[("position", "99")]).await;
        assert_eq!(ordre(&state).await, vec![2, 3, 1]);
        // Glisser-déposer : ordre complet, identifiants inconnus ignorés, oubliés remis à la fin.
        produits_ordonner(State(state.clone()), Extension(session()), Form(form(&[("ordre", "1,42,3")]))).await.unwrap();
        assert_eq!(ordre(&state).await, vec![1, 3, 2]);
    }

    #[test]
    fn adresses_saisies_a_la_main() {
        let (bonnes, mauvaises) = lire_adresses("Marie@Exemple.fr\nJean Martin <jean@exemple.fr>; paul@exemple.fr, marie@exemple.fr\n\npas-une-adresse");
        assert_eq!(
            bonnes,
            vec![
                (String::new(), "marie@exemple.fr".to_string()),
                ("Jean Martin".to_string(), "jean@exemple.fr".to_string()),
                (String::new(), "paul@exemple.fr".to_string()),
            ]
        );
        assert_eq!(mauvaises, vec!["pas-une-adresse".to_string()]);
        assert_eq!(lire_adresses("a@b").1, vec!["a@b".to_string()]);
    }

    #[tokio::test]
    async fn annonce_ajout_d_adresses_et_texte_enregistre() {
        let state = vente().await;
        ouvrir_vente(&state).await;
        sqlx::raw_sql("INSERT INTO clientventedirecte(id,nom,email,newsletter_email,newsletter_sms,cree_le,token_desinscription,desinscrit_le) VALUES(10,'Ancien','ancien@example.fr',0,0,CURRENT_TIMESTAMP,'t10',CURRENT_TIMESTAMP)")
            .execute(&state.pool)
            .await
            .unwrap();
        // Une adresse invalide : rien n'est ajouté.
        assert!(annonce_ajouter_adresses(State(state.clone()), Extension(session()), Form(form(&[("adresses", "neuf@example.fr\nfaux")]))).await.is_err());
        assert!(destinataires_annonce(&state.pool, false).await.unwrap().is_empty());
        annonce_ajouter_adresses(State(state.clone()), Extension(session()), Form(form(&[("adresses", "Nouveau Client <neuf@example.fr>\nANCIEN@example.fr")]))).await.unwrap();
        let liste = destinataires_annonce(&state.pool, false).await.unwrap();
        let emails: Vec<_> = liste.iter().map(|d| (d.1.as_str(), d.2.as_str())).collect();
        assert_eq!(emails, vec![("Ancien", "ancien@example.fr"), ("Nouveau Client", "neuf@example.fr")]);
        // Retirer : sort de la liste, même avec les anciens clients.
        annonce_retirer(State(state.clone()), Extension(session()), Path(10), Form(form(&[]))).await.unwrap();
        assert_eq!(destinataires_annonce(&state.pool, true).await.unwrap().len(), 1);

        // Texte modifié enregistré puis repris sur la page.
        annonce_enregistrer(State(state.clone()), Extension(session()), Form(form(&[("sujet", "Porc fermier dispo"), ("message", "Mon texte à moi")]))).await.unwrap();
        let page = annonce_page(State(state.clone()), Extension(session()), Query(HashMap::new()), headers_publics()).await.unwrap().0;
        assert!(page.contains("Porc fermier dispo") && page.contains("Mon texte à moi"));
        annonce_enregistrer(State(state.clone()), Extension(session()), Form(form(&[("reinitialiser", "1")]))).await.unwrap();
        let page = annonce_page(State(state.clone()), Extension(session()), Query(HashMap::new()), headers_publics()).await.unwrap().0;
        assert!(!page.contains("Mon texte à moi") && page.contains("Les commandes sont ouvertes"));
    }

    #[test]
    fn supplement_des_options_au_kg() {
        let options = HashMap::from([(1, vec![
            OptionProduit { id: 7, nom: "Mise sous vide".into(), prix_kg: 0.10 },
            OptionProduit { id: 8, nom: "Tranché".into(), prix_kg: 0.25 },
        ])]);
        let f = form(&[("opt_1_7", "1")]);
        let opts = options_choisies(&f, 1, options.get(&1), 10.0);
        assert_eq!(opts.supplement, 1.0, "10 kg à 0,10 €/kg = 1,00 €");
        assert_eq!(opts.libelle.as_deref(), Some("Mise sous vide"));
        assert_eq!(opts.ids.as_deref(), Some("7"));
        assert_eq!(total_ligne(8.5, 10.0, &opts), 86.0);
        // Deux options : les prix au kg s'additionnent.
        let deux = options_choisies(&form(&[("opt_1_7", "1"), ("opt_1_8", "on")]), 1, options.get(&1), 2.5);
        assert_eq!(deux.supplement, 0.88);
        assert_eq!(deux.libelle.as_deref(), Some("Mise sous vide, Tranché"));
        // Une case d'un autre produit ou rien de coché : pas de supplément.
        assert_eq!(options_choisies(&form(&[("opt_2_7", "1")]), 1, options.get(&1), 10.0), OptionsLigne::default());
        assert_eq!(libelle_ligne("Saucisse", Some("Mise sous vide"), 1.0), "Saucisse — Mise sous vide (+1,00 €)");
        assert_eq!(libelle_ligne("Saucisse", None, 0.0), "Saucisse");
    }

    #[tokio::test]
    async fn option_mise_sous_vide_ajoutee_au_total_et_partout() {
        let state = vente().await;
        // Réglage dans l'admin : nom et prix au kg.
        produit_options(State(state.clone()), Extension(session()), Path(1), Form(form(&[("nouveau_nom", "Mise sous vide"), ("nouveau_prix", "0,10")]))).await.unwrap();
        produit_options(State(state.clone()), Extension(session()), Path(1), Form(form(&[("nouveau_nom", "À retirer"), ("nouveau_prix", "1")]))).await.unwrap();
        let ids: Vec<i64> = sqlx::query_scalar("SELECT id FROM optionproduitventedirecte WHERE produit_id=1 ORDER BY ordre").fetch_all(&state.pool).await.unwrap();
        assert_eq!(ids.len(), 2);
        let (vide, autre) = (ids[0], ids[1]);
        // Prix invalide : refusé.
        assert!(produit_options(State(state.clone()), Extension(session()), Path(1), Form(form(&[("nouveau_nom", "Fausse"), ("nouveau_prix", "-1")]))).await.is_err());
        produit_options(
            State(state.clone()),
            Extension(session()),
            Path(1),
            Form(form(&[(format!("nom_{vide}").as_str(), "Mise sous vide"), (format!("prix_{vide}").as_str(), "0.10"), (format!("nom_{autre}").as_str(), "À retirer"), (format!("prix_{autre}").as_str(), "1"), (format!("retirer_{autre}").as_str(), "on")])),
        )
        .await
        .unwrap();
        let options: Vec<(String, f64)> = sqlx::query_as("SELECT nom,prix_kg FROM optionproduitventedirecte").fetch_all(&state.pool).await.unwrap();
        assert_eq!(options, vec![("Mise sous vide".to_string(), 0.10)]);
        let admin = crate::routes::vente_directe(State(state.clone()), Extension(session()), Query(HashMap::new())).await.unwrap().0;
        assert!(admin.contains(&format!("name=\"nom_{vide}\"")));

        ouvrir_vente(&state).await;
        let page = commande_page(State(state.clone()), HeaderMap::new(), Query(HashMap::new())).await.unwrap().0;
        assert!(page.contains(&format!("name=\"opt_1_{vide}\"")) && page.contains("Mise sous vide"), "le client voit l’option");

        // 10 kg de côte échine à 12 €/kg avec la mise sous vide : 120 + 1 = 121 €.
        parity::vider_envois_de_test();
        let opt = format!("opt_1_{vide}");
        let r = commander(&state, &[("nom_client", "Alice"), ("telephone", "06"), ("email", "alice@example.fr"), ("q_1", "10"), (opt.as_str(), "1"), ("q_2", "1")]).await;
        let token = location(&r).trim_start_matches("/commande/confirmation/").to_string();
        let (id, total, code): (i64, f64, String) = sqlx::query_as("SELECT id,total,code_modification FROM commandeventedirecte WHERE token_modification=?").bind(&token).fetch_one(&state.pool).await.unwrap();
        assert_eq!(total, 146.0, "120 + 1 de mise sous vide + 25 de filet");
        let ligne: (f64, Option<String>, f64) = sqlx::query_as("SELECT total_ligne,options,supplement_options FROM lignecommandeventedirecte WHERE commande_id=? AND produit_id=1").bind(id).fetch_one(&state.pool).await.unwrap();
        assert_eq!(ligne, (121.0, Some("Mise sous vide".into()), 1.0));
        let sans: (f64, Option<String>, f64) = sqlx::query_as("SELECT total_ligne,options,supplement_options FROM lignecommandeventedirecte WHERE commande_id=? AND produit_id=2").bind(id).fetch_one(&state.pool).await.unwrap();
        assert_eq!(sans, (25.0, None, 0.0));

        // E-mail de confirmation.
        let envois = parity::envois_de_test();
        let mail = envois.iter().find(|e| e.0 == "alice@example.fr").expect("e-mail au client");
        assert!(mail.2.contains("Mise sous vide (+1,00 €)"), "{}", mail.2);
        assert!(mail.2.contains("146.00"));

        // Récapitulatif, liste des commandes, préparation, bon imprimé.
        let page = commande_confirmation(State(state.clone()), Path(token.clone())).await.unwrap().0;
        assert!(page.contains("Mise sous vide") && page.contains("1,00 €"));
        let page = crate::routes::vente_directe_commandes(State(state.clone()), Extension(session()), Query(HashMap::new())).await.unwrap().0;
        assert!(page.contains("+ Mise sous vide (+1,00 €)"), "liste des commandes");
        let page = crate::routes::vente_preparation_imprimer(State(state.clone()), Extension(session()), Query(HashMap::new())).await.unwrap().0;
        assert!(page.contains("+ Mise sous vide"), "feuille de préparation");
        let page = crate::routes::vente_commande_imprimer(State(state.clone()), Extension(session()), Path(id)).await.unwrap().0;
        assert!(page.contains("Mise sous vide"));
        let page = crate::routes::vente_commande_modifier_page(State(state.clone()), Extension(session()), Path(id)).await.unwrap().0;
        assert!(page.contains(&format!("name=\"opt_1_{vide}\" value=\"1\" checked")), "l’option reste cochée dans l’admin");

        // Le client modifie : 5 kg, toujours sous vide → 60,50 €.
        let champs = HashMap::from([
            ("code_modification".to_string(), code.clone()),
            ("action".to_string(), "enregistrer".to_string()),
            ("nom_client".to_string(), "Alice".to_string()),
            ("telephone".to_string(), "06".to_string()),
            ("q_1".to_string(), "5".to_string()),
            (opt.clone(), "1".to_string()),
        ]);
        commande_client_modifier(State(state.clone()), Path(token.clone()), headers_publics(), Form(champs)).await.unwrap();
        let total: f64 = sqlx::query_scalar("SELECT total FROM commandeventedirecte WHERE id=?").bind(id).fetch_one(&state.pool).await.unwrap();
        assert_eq!(total, 60.5);

        // L'éleveur retire l'option dans la modification : 60 €.
        crate::routes::vente_commande_modifier(State(state.clone()), Extension(session()), Path(id), Form(form(&[("nom_client", "Alice"), ("telephone", "06"), ("statut", "nouvelle"), ("q_1", "5")]))).await.unwrap();
        let (total, options): (f64, Option<String>) = sqlx::query_as("SELECT c.total,l.options FROM commandeventedirecte c JOIN lignecommandeventedirecte l ON l.commande_id=c.id WHERE c.id=?").bind(id).fetch_one(&state.pool).await.unwrap();
        assert_eq!((total, options), (60.0, None));
    }
}
