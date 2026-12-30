//! Mes équipements → Caméras : caméras IP rattachées aux salles.
//!
//! Beaucoup de caméras génériques (serveur « LSWebServer » de la maternité)
//! n'ont pas d'adresse de photo : l'image est donc tirée du flux RTSP par
//! ffmpeg, seulement quand quelqu'un regarde. Une capture à la fois par
//! caméra, image réutilisée quelques secondes, rien sur le disque. Le mot de
//! passe reste sur le serveur : le navigateur ne voit que /salles/camera/{id}/image.
//!
//! Exception choisie caméra par caméra : la détection de personnes (plus
//! bas), qui garde une photo à chaque passage.

use super::*;
use chrono::Datelike;
use std::sync::LazyLock;
use std::time::{Duration as StdDuration, Instant};
use tokio::sync::Mutex;

/// Durée pendant laquelle une image est resservie sans réinterroger la caméra.
const FRAICHEUR: StdDuration = StdDuration::from_secs(2);
/// Au-delà, la caméra est considérée injoignable.
const DELAI_CAPTURE: StdDuration = StdDuration::from_secs(10);

/// Après un échec, la caméra n'est pas réinterrogée pendant ce délai.
const PAUSE_PANNE: StdDuration = StdDuration::from_secs(60);

type Capture = Arc<Mutex<Option<(Instant, Vec<u8>)>>>;
static CAPTURES: LazyLock<DashMap<i64, Capture>> = LazyLock::new(DashMap::new);
/// Dernière panne connue par caméra (coupe-circuit, en mémoire seulement).
static PANNES: LazyLock<DashMap<i64, Panne>> = LazyLock::new(DashMap::new);

/// Épisode de panne d'une caméra.
#[derive(Clone, Debug, PartialEq)]
struct Panne {
    /// Heure locale (HH:MM) du premier échec de l'épisode.
    depuis: String,
    /// Moment du dernier échec : la pause de 60 s part de là.
    dernier_echec: Instant,
}

impl Panne {
    /// Vrai tant qu'on ne doit pas réinterroger la caméra.
    fn en_pause(&self, maintenant: Instant) -> bool {
        maintenant.saturating_duration_since(self.dernier_echec) < PAUSE_PANNE
    }
}

/// Note un échec. Renvoie la panne à mémoriser et `true` s'il s'agit du
/// premier échec de l'épisode (seul cas où l'on écrit un WARN).
fn noter_echec(avant: Option<&Panne>, maintenant: Instant, heure: &str) -> (Panne, bool) {
    match avant {
        Some(p) => (Panne { depuis: p.depuis.clone(), dernier_echec: maintenant }, false),
        None => (Panne { depuis: heure.to_string(), dernier_echec: maintenant }, true),
    }
}

/// Heure de début de panne à afficher sur la page, si la caméra est en pause.
fn hors_ligne_depuis(id: i64) -> Option<String> {
    PANNES.get(&id).filter(|p| p.en_pause(Instant::now())).map(|p| p.depuis.clone())
}

/// Petite image SVG « caméra hors ligne », générée à la volée.
fn image_hors_ligne(depuis: &str) -> Response {
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"640\" height=\"360\" viewBox=\"0 0 640 360\">\
<rect width=\"640\" height=\"360\" fill=\"#2b2f36\"/>\
<text x=\"320\" y=\"170\" fill=\"#e6e8eb\" font-family=\"sans-serif\" font-size=\"28\" text-anchor=\"middle\">Caméra hors ligne</text>\
<text x=\"320\" y=\"210\" fill=\"#aab0b8\" font-family=\"sans-serif\" font-size=\"18\" text-anchor=\"middle\">depuis {depuis}</text></svg>"
    );
    ([(header::CONTENT_TYPE, "image/svg+xml"), (header::CACHE_CONTROL, "no-store")], svg).into_response()
}

/// Retire d'une adresse `rtsp://user:pass@hote/...` les identifiants qu'on y
/// aurait collés, pour les ranger à part.
fn separer(url: &str) -> (String, Option<String>, Option<String>) {
    let url = url.trim();
    let Some((schema, reste)) = url.split_once("://") else {
        return (url.to_string(), None, None);
    };
    let fin_hote = reste.find('/').unwrap_or(reste.len());
    let Some(arobase) = reste[..fin_hote].rfind('@') else {
        return (url.to_string(), None, None);
    };
    let (user, pass) = match reste[..arobase].split_once(':') {
        Some((u, p)) => (u.to_string(), Some(p.to_string())),
        None => (reste[..arobase].to_string(), None),
    };
    (format!("{schema}://{}", &reste[arobase + 1..]), Some(user).filter(|u| !u.is_empty()), pass)
}

fn encoder(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Adresse complète passée à ffmpeg, identifiants inclus.
fn url_complete(url: &str, user: Option<&str>, pass: Option<&str>) -> String {
    let Some(user) = user.filter(|u| !u.is_empty()) else {
        return url.to_string();
    };
    let Some((schema, reste)) = url.split_once("://") else {
        return url.to_string();
    };
    let identifiants = match pass.filter(|p| !p.is_empty()) {
        Some(p) => format!("{}:{}", encoder(user), encoder(p)),
        None => encoder(user),
    };
    format!("{schema}://{identifiants}@{reste}")
}

async fn capturer(url: &str, secret: Option<&str>) -> Result<Vec<u8>, String> {
    let mut commande = tokio::process::Command::new("ffmpeg");
    commande.kill_on_drop(true);
    if url.starts_with("rtsp") {
        commande.args(["-rtsp_transport", "tcp"]);
    }
    commande
        .args(["-loglevel", "error", "-nostdin", "-i", url, "-frames:v", "1", "-f", "image2", "-c:v", "mjpeg", "-q:v", "5", "pipe:1"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let enfant = commande.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            "ffmpeg n'est pas installé sur le serveur (apt install ffmpeg)".to_string()
        } else {
            format!("ffmpeg ne démarre pas : {e}")
        }
    })?;
    let sortie = tokio::time::timeout(DELAI_CAPTURE, enfant.wait_with_output())
        .await
        .map_err(|_| "la caméra ne répond pas".to_string())?
        .map_err(|e| format!("ffmpeg : {e}"))?;
    if sortie.status.success() && !sortie.stdout.is_empty() {
        return Ok(sortie.stdout);
    }
    let mut message = String::from_utf8_lossy(&sortie.stderr).lines().last().unwrap_or("aucune image reçue").to_string();
    // ffmpeg recopie l'adresse dans ses erreurs : ne jamais y laisser le mot de passe.
    if let Some(secret) = secret.filter(|s| !s.is_empty()) {
        message = message.replace(&encoder(secret), "***").replace(secret, "***");
    }
    Err(message)
}

pub(super) async fn image(State(state): State<AppState>, Path(id): Path<i64>) -> AppResult<Response> {
    let camera: Option<(String, Option<String>, Option<String>)> =
        sqlx::query_as("SELECT url, identifiant, mot_de_passe FROM camera WHERE id=? AND actif=1")
            .bind(id)
            .fetch_optional(&state.pool)
            .await?;
    let (url, user, pass) = camera.ok_or(AppError::NotFound)?;
    if let Some(depuis) = hors_ligne_depuis(id) {
        return Ok(image_hors_ligne(&depuis));
    }
    let verrou = CAPTURES.entry(id).or_default().clone();
    let mut derniere = verrou.lock().await;
    // Une autre requête a pu constater la panne pendant qu'on attendait le verrou.
    if let Some(depuis) = hors_ligne_depuis(id) {
        return Ok(image_hors_ligne(&depuis));
    }
    let jpeg = match derniere.as_ref() {
        Some((prise, jpeg)) if prise.elapsed() < FRAICHEUR => jpeg.clone(),
        _ => match capturer(&url_complete(&url, user.as_deref(), pass.as_deref()), pass.as_deref()).await {
            Ok(jpeg) => {
                if PANNES.remove(&id).is_some() {
                    tracing::info!(camera = id, "caméra de nouveau joignable");
                }
                *derniere = Some((Instant::now(), jpeg.clone()));
                jpeg
            }
            Err(message) => {
                let heure = Local::now().format("%H:%M").to_string();
                let avant = PANNES.get(&id).map(|p| p.clone());
                let (panne, premiere) = noter_echec(avant.as_ref(), Instant::now(), &heure);
                let depuis = panne.depuis.clone();
                PANNES.insert(id, panne);
                if premiere {
                    tracing::warn!(camera = id, %message, "image de caméra indisponible (nouvelle panne, silence pendant 60 s entre deux essais)");
                } else {
                    tracing::debug!(camera = id, %message, "image de caméra toujours indisponible");
                }
                return Ok(image_hors_ligne(&depuis));
            }
        },
    };
    Ok(([(header::CONTENT_TYPE, "image/jpeg"), (header::CACHE_CONTROL, "no-store")], jpeg).into_response())
}

/// Boîtes d'un passage lues en base (les premiers passages n'avaient que
/// des personnes, sans genre ni nom) et leur résumé : « 1 personne · 2 camions ».
fn boites_et_resume(brut: Option<&str>) -> (Value, String) {
    let mut boites: Vec<Value> = brut.and_then(|b| serde_json::from_str(b).ok()).unwrap_or_default();
    let mut comptes: Vec<(String, usize)> = Vec::new();
    for b in &mut boites {
        if b.get("genre").is_none() {
            b["genre"] = json!("personne");
            b["nom"] = json!("personne");
        }
        let nom = b["nom"].as_str().unwrap_or("objet").to_string();
        match comptes.iter_mut().find(|(n, _)| *n == nom) {
            Some((_, c)) => *c += 1,
            None => comptes.push((nom, 1)),
        }
    }
    let resume = comptes
        .iter()
        .map(|(nom, n)| {
            let pluriel = match (nom.as_str(), *n > 1) {
                (_, false) | ("bus", true) => nom.clone(),
                ("oiseau", true) => "oiseaux".into(),
                ("cheval", true) => "chevaux".into(),
                (_, true) => format!("{nom}s"),
            };
            format!("{n} {pluriel}")
        })
        .collect::<Vec<_>>()
        .join(" · ");
    (Value::Array(boites), resume)
}

/// « aujourd'hui 14:32 », « hier 14:32 », sinon « lun. 30/11 14:32 ».
fn quand_court(quand: &str, aujourdhui: &str) -> String {
    let heure = quand.get(11..16).unwrap_or("");
    let jour = NaiveDate::parse_from_str(quand.get(..10).unwrap_or(""), "%Y-%m-%d").ok();
    let ref_jour = NaiveDate::parse_from_str(aujourdhui, "%Y-%m-%d").ok();
    match (jour, ref_jour) {
        (Some(j), Some(r)) if j == r => format!("aujourd’hui {heure}"),
        (Some(j), Some(r)) if j.succ_opt() == Some(r) => format!("hier {heure}"),
        (Some(j), _) => format!("{} {} {heure}", jour_semaine(j), j.format("%d/%m")),
        _ => heure.to_string(),
    }
}

/// Réglage qui coupe toutes les détections (« 1 ») tant qu'on ne les reprend pas.
const CLE_PAUSE: &str = "cameras_detection_pause";

async fn pause_generale(pool: &SqlitePool) -> bool {
    sqlx::query_scalar::<_, Option<String>>("SELECT valeur FROM parametre WHERE cle=?")
        .bind(CLE_PAUSE)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
        .flatten()
        .is_some_and(|v| v.trim() == "1")
}

fn heure_valide(texte: Option<&str>) -> Option<chrono::NaiveTime> {
    chrono::NaiveTime::parse_from_str(texte?.trim(), "%H:%M").ok()
}

/// Plage où la détection est coupée, certains jours de la semaine
/// (`jours[0]` = lundi). La plage peut passer minuit (22:00 → 06:00) : elle
/// appartient alors au jour où elle commence.
#[derive(Clone, Debug, PartialEq)]
struct Plage {
    jours: [bool; 7],
    debut: chrono::NaiveTime,
    fin: chrono::NaiveTime,
}

const NOMS_JOURS: [&str; 7] = ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."];
/// Nombre de lignes de plage proposées dans le formulaire.
const PLAGES_MAX: usize = 4;

/// Lit « 12345 08:30-20:00;67 10:00-12:00 » (1 = lundi … 7 = dimanche).
fn plages_de(texte: Option<&str>) -> Vec<Plage> {
    texte
        .unwrap_or("")
        .split(';')
        .filter_map(|morceau| {
            let (jours_txt, heures) = morceau.trim().split_once(' ')?;
            let (debut, fin) = heures.trim().split_once('-')?;
            let mut jours = [false; 7];
            for c in jours_txt.chars() {
                let n = c.to_digit(10)? as usize;
                if (1..=7).contains(&n) {
                    jours[n - 1] = true;
                }
            }
            let plage = Plage { jours, debut: heure_valide(Some(debut))?, fin: heure_valide(Some(fin))? };
            (plage.jours.iter().any(|j| *j) && plage.debut != plage.fin).then_some(plage)
        })
        .collect()
}

fn plages_texte(plages: &[Plage]) -> Option<String> {
    let textes: Vec<String> = plages
        .iter()
        .map(|p| {
            let jours: String = (0..7).filter(|i| p.jours[*i]).map(|i| char::from(b'1' + i as u8)).collect();
            format!("{jours} {}-{}", p.debut.format("%H:%M"), p.fin.format("%H:%M"))
        })
        .collect();
    (!textes.is_empty()).then(|| textes.join(";"))
}

/// « tous les jours », « lun. à ven. », « sam., dim. »…
fn jours_texte(jours: &[bool; 7]) -> String {
    let choisis: Vec<usize> = (0..7).filter(|i| jours[*i]).collect();
    match choisis.as_slice() {
        [] => String::new(),
        [_, _, _, _, _, _, _] => "tous les jours".into(),
        [a, .., b] if choisis.len() >= 3 && b - a + 1 == choisis.len() => format!("{} à {}", NOMS_JOURS[*a], NOMS_JOURS[*b]),
        _ => choisis.iter().map(|i| NOMS_JOURS[*i]).collect::<Vec<_>>().join(", "),
    }
}

/// La plage qui coupe la détection à ce moment (jour et heure locaux), s'il y en a une.
fn coupure_en_cours(plages: &[Plage], quand: chrono::NaiveDateTime) -> Option<&Plage> {
    let jour = quand.weekday().num_days_from_monday() as usize;
    let veille = (jour + 6) % 7;
    let t = quand.time();
    plages.iter().find(|p| {
        if p.debut < p.fin {
            p.jours[jour] && t >= p.debut && t < p.fin
        } else {
            (p.jours[jour] && t >= p.debut) || (p.jours[veille] && t < p.fin)
        }
    })
}

/// Plages envoyées par le formulaire : `coupure_N_debut`, `coupure_N_fin` et
/// une case `coupure_N_jour_K` par jour coché (K = 1 pour lundi).
fn plages_du_formulaire(form: &HashMap<String, String>) -> Vec<Plage> {
    (0..PLAGES_MAX)
        .filter_map(|n| {
            let debut = heure_valide(form.get(&format!("coupure_{n}_debut")).map(String::as_str))?;
            let fin = heure_valide(form.get(&format!("coupure_{n}_fin")).map(String::as_str))?;
            let mut jours = [false; 7];
            for (k, jour) in jours.iter_mut().enumerate() {
                *jour = form.contains_key(&format!("coupure_{n}_jour_{}", k + 1));
            }
            (jours.iter().any(|j| *j) && debut != fin).then_some(Plage { jours, debut, fin })
        })
        .collect()
}

/// Lignes du formulaire : les plages enregistrées puis une ligne vide
/// (au moins deux lignes, au plus `PLAGES_MAX`).
fn plages_pour_la_page(plages: &[Plage]) -> Value {
    let mut lignes: Vec<Value> = plages
        .iter()
        .map(|p| {
            json!({
                "debut": p.debut.format("%H:%M").to_string(),
                "fin": p.fin.format("%H:%M").to_string(),
                "jours": p.jours,
                "jours_texte": jours_texte(&p.jours),
                "vide": false,
            })
        })
        .collect();
    while lignes.len() < (plages.len() + 1).clamp(2, PLAGES_MAX) {
        lignes.push(json!({"debut": "", "fin": "", "jours": [true, true, true, true, true, true, true], "jours_texte": "", "vide": true}));
    }
    json!(lignes)
}

/// Coupe ou reprend toutes les détections.
pub(super) async fn pause(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let couper = form.get("couper").map(String::as_str) == Some("1");
    sqlx::query("INSERT INTO parametre(cle,valeur) VALUES(?,?) ON CONFLICT(cle) DO UPDATE SET valeur=excluded.valeur")
        .bind(CLE_PAUSE)
        .bind(if couper { "1" } else { "0" })
        .execute(&state.pool)
        .await?;
    Ok(Redirect::to(if couper { "/equipements/cameras?resultat=coupees" } else { "/equipements/cameras?resultat=reprises" }).into_response())
}

fn jour_semaine(jour: NaiveDate) -> &'static str {
    ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."][jour.weekday().num_days_from_monday() as usize]
}

/// « mer. 02/12/2026 » et « 11:41:47 » pour un passage enregistré « 2026-12-02 11:41:47 ».
fn jour_et_heure(quand: &str) -> (String, String) {
    let heure = quand.get(11..19).unwrap_or("").to_string();
    let jour = NaiveDate::parse_from_str(quand.get(..10).unwrap_or(""), "%Y-%m-%d")
        .map(|j| format!("{} {}", jour_semaine(j), j.format("%d/%m/%Y")))
        .unwrap_or_default();
    (jour, heure)
}

pub(super) async fn page(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Query(query): Query<HashMap<String, String>>,
) -> AppResult<Html<String>> {
    let pool = &state.pool;
    let mut ctx = context(&session);
    let mut cameras = generic_rows(
        pool,
        "SELECT c.id, c.nom, c.url, c.identifiant, \
         (c.mot_de_passe IS NOT NULL AND c.mot_de_passe<>'') AS mdp, c.salle_id, c.actif, s.nom AS salle, \
         c.detection, c.detection_sms, c.detection_vehicules, c.detection_animaux, c.coupure_plages, c.sms_debut, c.sms_fin, c.masque, \
         (SELECT COUNT(*) FROM camera_passage p WHERE p.camera_id=c.id AND p.importee=0 AND p.quand >= date('now','localtime')) AS passages_jour, \
         (SELECT MAX(p.quand) FROM camera_passage p WHERE p.camera_id=c.id AND p.importee=0) AS dernier_passage \
         FROM camera c LEFT JOIN salle s ON s.id=c.salle_id ORDER BY s.ordre, s.nom, c.nom",
    )
    .await?;
    let aujourdhui = Local::now().format("%Y-%m-%d").to_string();
    let maintenant = Local::now().naive_local();
    for camera in &mut cameras {
        let plages = plages_de(camera["coupure_plages"].as_str());
        let en_cours = coupure_en_cours(&plages, maintenant);
        camera["en_coupure"] = json!(en_cours.is_some());
        camera["coupure_jusqua"] = json!(en_cours.map(|p| p.fin.format("%H:%M").to_string()));
        camera["plages"] = plages_pour_la_page(&plages);
        camera["a_des_plages"] = json!(!plages.is_empty());
        let depuis = camera.get("id").and_then(Value::as_i64).and_then(hors_ligne_depuis);
        let dernier = camera.get("dernier_passage").and_then(Value::as_str).map(|q| quand_court(q, &aujourdhui));
        if let Some(objet) = camera.as_object_mut() {
            if let Some(depuis) = depuis {
                objet.insert("hors_ligne_depuis".into(), json!(depuis));
            }
            objet.insert("dernier_passage_texte".into(), json!(dernier));
        }
    }
    let mut recents = generic_rows(
        pool,
        "SELECT p.id, p.quand, p.personnes, p.boites, c.nom AS camera FROM camera_passage p \
         LEFT JOIN camera c ON c.id=p.camera_id WHERE p.importee=0 ORDER BY p.quand DESC LIMIT 6",
    )
    .await?;
    for passage in &mut recents {
        let texte = passage["quand"].as_str().map(|q| quand_court(q, &aujourdhui));
        passage["quand_texte"] = json!(texte);
        let (jour, heure) = jour_et_heure(passage["quand"].as_str().unwrap_or(""));
        passage["jour_texte"] = json!(jour);
        passage["heure"] = json!(heure);
        let (boites, resume) = boites_et_resume(passage["boites"].as_str());
        passage["boites"] = boites;
        passage["resume"] = json!(resume);
    }
    ctx.insert("stats".into(), json!({
        "actives": cameras.iter().filter(|c| c["actif"].as_i64() == Some(1)).count(),
        "hors_ligne": cameras.iter().filter(|c| c.get("hors_ligne_depuis").is_some()).count(),
        "detection": cameras.iter().filter(|c| c["actif"].as_i64() == Some(1) && ["detection", "detection_vehicules", "detection_animaux"].iter().any(|k| c[*k].as_i64() == Some(1))).count(),
        "passages_jour": cameras.iter().filter_map(|c| c["passages_jour"].as_i64()).sum::<i64>(),
    }));
    ctx.insert("recents".into(), Value::Array(recents));
    ctx.insert("pause_generale".into(), json!(pause_generale(pool).await));
    ctx.insert("cameras".into(), Value::Array(cameras));
    ctx.insert("salles".into(), Value::Array(generic_rows(pool, "SELECT id, nom FROM salle ORDER BY ordre, nom").await?));
    ctx.insert("resultat".into(), json!(query.get("resultat")));
    render(&state, "cameras.html", Value::Object(ctx))
}

pub(super) async fn enregistrer(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    if !session.est_admin() {
        return Err(AppError::Forbidden);
    }
    verify_csrf(&session, &form)?;
    let pool = &state.pool;
    let nom = form_text(&form, "nom").ok_or_else(|| AppError::Invalid("Donnez un nom à la caméra".into()))?;
    let (url, user_url, pass_url) = separer(&form_text(&form, "url").unwrap_or_default());
    if !["rtsp://", "rtsps://", "http://", "https://"].iter().any(|s| url.starts_with(s)) {
        return Err(AppError::Invalid("L'adresse du flux commence par rtsp:// (ou http://)".into()));
    }
    let user = form_text(&form, "identifiant").or(user_url);
    // Mot de passe laissé vide : on garde celui déjà enregistré.
    let pass = form_text(&form, "mot_de_passe").or(pass_url);
    let salle_id = form.get("salle_id").and_then(|v| v.parse::<i64>().ok());
    let actif = i64::from(form.contains_key("actif"));
    let detection = i64::from(form.contains_key("detection"));
    let detection_sms = i64::from(form.contains_key("detection_sms"));
    let detection_vehicules = i64::from(form.contains_key("detection_vehicules"));
    let detection_animaux = i64::from(form.contains_key("detection_animaux"));
    let coupure_plages = plages_texte(&plages_du_formulaire(&form));
    let heure_sms = |cle: &str| heure_valide(form.get(cle).map(String::as_str)).map(|h| h.format("%H:%M").to_string());
    // Les deux heures ou aucune : une seule ne dit pas quand prévenir.
    let (sms_debut, sms_fin) = heure_sms("sms_debut").zip(heure_sms("sms_fin")).unzip();
    // Absent (formulaire d'ajout) : le masque enregistré n'est pas touché.
    let masque = form.get("masque").map(|m| masque_texte(&masque_de(m)));
    let id = form.get("id").and_then(|v| v.parse::<i64>().ok());
    let id = match id {
        Some(id) => {
            sqlx::query("UPDATE camera SET nom=?, url=?, identifiant=?, mot_de_passe=COALESCE(?, mot_de_passe), salle_id=?, actif=?, detection=?, detection_sms=?, detection_vehicules=?, detection_animaux=?, coupure_plages=?, sms_debut=?, sms_fin=?, masque=COALESCE(?, masque) WHERE id=?")
                .bind(&nom)
                .bind(&url)
                .bind(&user)
                .bind(&pass)
                .bind(salle_id)
                .bind(actif)
                .bind(detection)
                .bind(detection_sms)
                .bind(detection_vehicules)
                .bind(detection_animaux)
                .bind(&coupure_plages)
                .bind(&sms_debut)
                .bind(&sms_fin)
                .bind(&masque)
                .bind(id)
                .execute(pool)
                .await?;
            id
        }
        None => sqlx::query("INSERT INTO camera (nom, url, identifiant, mot_de_passe, salle_id, actif, detection, detection_sms, detection_vehicules, detection_animaux, coupure_plages, sms_debut, sms_fin) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?)")
            .bind(&nom)
            .bind(&url)
            .bind(&user)
            .bind(&pass)
            .bind(salle_id)
            .bind(actif)
            .bind(detection)
            .bind(detection_sms)
            .bind(detection_vehicules)
            .bind(detection_animaux)
            .bind(&coupure_plages)
            .bind(&sms_debut)
            .bind(&sms_fin)
            .execute(pool)
            .await?
            .last_insert_rowid(),
    };
    CAPTURES.remove(&id);
    PANNES.remove(&id);
    Ok(Redirect::to(&format!("/equipements/cameras?resultat=enregistre#camera-{id}")).into_response())
}

pub(super) async fn supprimer(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    if !session.est_admin() {
        return Err(AppError::Forbidden);
    }
    verify_csrf(&session, &form)?;
    // Les photos de passage de la caméra partent avec elle.
    let fichiers: Vec<String> = sqlx::query_scalar("SELECT fichier FROM camera_passage WHERE camera_id=?").bind(id).fetch_all(&state.pool).await?;
    let dossier = dossier_passages(state.config.db_path.parent().unwrap_or(std::path::Path::new(".")));
    for fichier in fichiers {
        if let Some(chemin) = chemin_photo(&dossier, &fichier) {
            let _ = tokio::fs::remove_file(chemin).await;
        }
    }
    sqlx::query("DELETE FROM camera_passage WHERE camera_id=?").bind(id).execute(&state.pool).await?;
    sqlx::query("DELETE FROM camera WHERE id=?").bind(id).execute(&state.pool).await?;
    CAPTURES.remove(&id);
    PANNES.remove(&id);
    Ok(Redirect::to("/equipements/cameras?resultat=supprimee").into_response())
}

// ---------------------------------------------------------------------------
// Détection de personnes, véhicules et animaux : photo des passages (voir
// crate::detection).
//
// Seulement pour les caméras où au moins une famille est cochée. Une caméra Reolink est interrogée chaque seconde sur son
// détecteur de mouvement (requête minuscule) ; il n'y a d'analyse que
// pendant un mouvement, au plus une toutes les 2 s. Une autre caméra n'a
// pas de détecteur lisible : une image de son flux est analysée toutes les
// 5 s. Les caméras sont traitées l'une après l'autre, jamais en parallèle.
// Une photo est gardée quand une personne est vue, ou un véhicule ou un
// animal qui n'était pas déjà là (un véhicule garé ne fait qu'une photo, à
// son arrivée, même si la nuit le détecteur le perd une analyse sur deux et
// même s'il ne se passe rien pendant des heures) ; au plus une toutes les 30 s par
// caméra, pendant 30 jours. Le SMS ne part que pour une personne.

/// Analyse au plus toutes les 2 s pendant un mouvement (Reolink).
const PAUSE_ANALYSE_MOUVEMENT: StdDuration = StdDuration::from_secs(2);
/// Analyse toutes les 5 s pour une caméra sans détecteur de mouvement.
const PAUSE_ANALYSE_FLUX: StdDuration = StdDuration::from_secs(5);
/// Une photo gardée au plus toutes les 30 s par caméra.
const PAUSE_PHOTO: StdDuration = StdDuration::from_secs(30);
/// Un SMS au plus toutes les 30 min par caméra.
const PAUSE_SMS: StdDuration = StdDuration::from_secs(1800);
/// Confiance demandée pour envoyer un SMS. La photo, elle, est gardée dès
/// `detection::SEUIL` : les formes douteuses restent visibles sans déranger.
const SEUIL_SMS: f32 = 0.65;

/// Rectangles masqués au plus par caméra.
const MASQUES_MAX: usize = 12;
/// Part d'une boîte dans le masque à partir de laquelle l'objet est ignoré.
const PART_MASQUEE: f32 = 0.6;

/// Masque d'une caméra, écrit « x,y,l,h;x,y,l,h » en fractions de l'image
/// (cases à animaux, route voisine…). Les rectangles illisibles sont écartés.
fn masque_de(texte: &str) -> Vec<[f32; 4]> {
    texte
        .split(';')
        .filter_map(|rect| {
            let v: Vec<f32> = rect.split(',').filter_map(|n| n.trim().parse().ok()).collect();
            let [x, y, l, h] = <[f32; 4]>::try_from(v).ok()?;
            let dans = |n: f32| (0.0..=1.0).contains(&n);
            (dans(x) && dans(y) && dans(l) && dans(h) && l > 0.0 && h > 0.0).then_some([x, y, l, h])
        })
        .take(MASQUES_MAX)
        .collect()
}

fn masque_texte(masque: &[[f32; 4]]) -> String {
    masque.iter().map(|[x, y, l, h]| format!("{x:.3},{y:.3},{l:.3},{h:.3}")).collect::<Vec<_>>().join(";")
}

/// Retire les objets en grande partie dans le masque (compté sur 10 × 10
/// points de la boîte : des rectangles qui se chevauchent ne comptent qu'une
/// fois). Une personne debout devant les cases dépasse du masque et reste.
fn sans_masque(objets: &mut Vec<crate::detection::Boite>, masque: &[[f32; 4]]) {
    if masque.is_empty() {
        return;
    }
    objets.retain(|o| {
        let dedans = (0..100)
            .filter(|i| {
                let px = o.x + o.l * ((i % 10) as f32 + 0.5) / 10.0;
                let py = o.y + o.h * ((i / 10) as f32 + 0.5) / 10.0;
                masque.iter().any(|[x, y, l, h]| px >= *x && px <= x + l && py >= *y && py <= y + h)
            })
            .count();
        (dedans as f32) < PART_MASQUEE * 100.0
    });
}

/// Vrai si un SMS peut partir à cette heure. Sans les deux heures (ou avec
/// deux heures égales) : à toute heure. La plage peut passer minuit.
fn sms_permis(heures: Option<(chrono::NaiveTime, chrono::NaiveTime)>, heure: chrono::NaiveTime) -> bool {
    match heures {
        None => true,
        Some((debut, fin)) if debut == fin => true,
        Some((debut, fin)) if debut < fin => heure >= debut && heure < fin,
        Some((debut, fin)) => heure >= debut || heure < fin,
    }
}
/// Au-delà de ce recouvrement, un véhicule ou un animal est « le même,
/// toujours au même endroit » que celui de l'analyse précédente.
const MEME_PLACE: f32 = 0.6;
/// Un véhicule ou un animal absent de sa place sur ce nombre d'analyses de
/// suite est parti : s'il revient, il refait une photo. Le temps passé sans
/// analyse (rien ne bouge devant la caméra) ne compte pas : une voiture garée
/// toute la matinée ne refait pas de photo à chaque passage devant elle.
const ANALYSES_AVANT_OUBLI: u32 = 8;
/// Au-delà de ce délai sans être revu, un véhicule ou un animal est oublié
/// quoi qu'il arrive.
const OUBLI_DEJA_LA: StdDuration = StdDuration::from_secs(12 * 3600);
/// Taches sur l'objectif : à partir de 3 en 2 heures, on demande de nettoyer.
const REFLETS_AVANT_ALERTE: usize = 3;
const FENETRE_REFLETS: StdDuration = StdDuration::from_secs(2 * 3600);
/// Type des tâches « nettoyer l'objectif » (compté par la cloche d'alertes).
pub(crate) const TYPE_TACHE_OBJECTIF: &str = "Caméra";

/// Note les taches retirées de cette analyse et dit s'il faut demander de
/// nettoyer l'objectif (3 taches en 2 heures). Le compte repart de zéro
/// après une demande.
fn objectif_a_nettoyer(reflets: &mut Vec<Instant>, retires: usize, maintenant: Instant) -> bool {
    reflets.extend(std::iter::repeat_n(maintenant, retires));
    reflets.retain(|t| maintenant.saturating_duration_since(*t) < FENETRE_REFLETS);
    if reflets.len() >= REFLETS_AVANT_ALERTE {
        reflets.clear();
        return true;
    }
    false
}

/// Crée la tâche « Nettoyer l'objectif de la caméra … » pour aujourd'hui,
/// sauf si la même est déjà ouverte.
async fn demander_nettoyage(pool: &SqlitePool, camera: &Surveillee) -> Result<(), sqlx::Error> {
    let titre = format!("Nettoyer l’objectif de la caméra {} (n° {})", camera.nom, camera.id);
    sqlx::query(
        "INSERT INTO tache(titre, type, echeance, fait, note, cree_le) \
         SELECT ?, ?, date('now','localtime'), 0, ?, datetime('now','localtime') \
         WHERE NOT EXISTS (SELECT 1 FROM tache WHERE fait=0 AND titre=?)",
    )
    .bind(&titre)
    .bind(TYPE_TACHE_OBJECTIF)
    .bind("Toile d’araignée ou insecte sur l’objectif : la nuit, l’infrarouge l’éclaire et la détection voit de fausses personnes ou voitures. Cochez la tâche une fois nettoyé.")
    .bind(&titre)
    .execute(pool)
    .await?;
    Ok(())
}
/// Durée de conservation des photos.
const JOURS_GARDES: i64 = 30;
/// Les photos gardées sont réduites à cette largeur.
const LARGEUR_PHOTO: u32 = 1280;

/// Dossier des photos de passage, à côté de la base.
pub(crate) fn dossier_passages(dossier_donnees: &std::path::Path) -> std::path::PathBuf {
    dossier_donnees.join("cameras")
}

/// Caméra Reolink jointe par son interface HTTP (connexion par jeton :
/// le mot de passe ne part que dans le corps de la requête de connexion).
struct Reolink {
    base: String,
    identifiant: String,
    mot_de_passe: String,
    jeton: Option<(String, Instant)>,
}

/// Le jeton Reolink dure une heure : on le renouvelle avant.
const DUREE_JETON: StdDuration = StdDuration::from_secs(3000);

fn client_http() -> reqwest::Client {
    reqwest::Client::builder().timeout(StdDuration::from_secs(8)).build().unwrap_or_default()
}

/// Hôte (et port HTTP éventuel absent : 80) tiré de l'adresse du flux.
fn hote(url: &str) -> Option<String> {
    let reste = url.split_once("://")?.1;
    let hote_port = reste.split('/').next()?;
    let hote_port = hote_port.rsplit('@').next()?;
    let hote = if hote_port.starts_with('[') {
        hote_port.split(']').next()?.to_string() + "]"
    } else {
        hote_port.split(':').next()?.to_string()
    };
    (!hote.is_empty()).then_some(hote)
}

impl Reolink {
    /// Se connecte ; `None` si la caméra n'a pas l'interface Reolink.
    async fn connecter(client: &reqwest::Client, url: &str, user: &str, pass: &str) -> Option<Reolink> {
        let mut r = Reolink {
            base: format!("http://{}", hote(url)?),
            identifiant: user.to_string(),
            mot_de_passe: pass.to_string(),
            jeton: None,
        };
        r.jeton(client).await.ok()?;
        Some(r)
    }

    async fn jeton(&mut self, client: &reqwest::Client) -> Result<String, String> {
        if let Some((jeton, depuis)) = &self.jeton {
            if depuis.elapsed() < DUREE_JETON {
                return Ok(jeton.clone());
            }
        }
        let corps = json!([{"cmd":"Login","action":0,"param":{"User":{"userName":self.identifiant,"password":self.mot_de_passe}}}]);
        let reponse: Value = client
            .post(format!("{}/api.cgi?cmd=Login", self.base))
            .json(&corps)
            .send()
            .await
            .map_err(|e| format!("caméra injoignable : {}", e.without_url()))?
            .json()
            .await
            .map_err(|_| "réponse de connexion illisible".to_string())?;
        let jeton = reponse[0]["value"]["Token"]["name"]
            .as_str()
            .ok_or_else(|| "connexion refusée (identifiant ou mot de passe ?)".to_string())?
            .to_string();
        self.jeton = Some((jeton.clone(), Instant::now()));
        Ok(jeton)
    }

    /// Vrai si la caméra voit un mouvement en ce moment.
    async fn mouvement(&mut self, client: &reqwest::Client) -> Result<bool, String> {
        for essai in 0..2 {
            let jeton = self.jeton(client).await?;
            let reponse: Value = client
                .post(format!("{}/api.cgi?cmd=GetMdState&token={jeton}", self.base))
                .json(&json!([{"cmd":"GetMdState","action":0,"param":{"channel":0}}]))
                .send()
                .await
                .map_err(|e| format!("caméra injoignable : {}", e.without_url()))?
                .json()
                .await
                .map_err(|_| "réponse de mouvement illisible".to_string())?;
            if let Some(etat) = reponse[0]["value"]["state"].as_i64() {
                return Ok(etat != 0);
            }
            // Jeton expiré ou refusé : on se reconnecte une fois.
            self.jeton = None;
            if essai == 1 {
                return Err(format!("détecteur de mouvement illisible : {}", reponse[0]["error"]["detail"]));
            }
        }
        unreachable!()
    }

    /// Photo pleine définition prise par la caméra.
    async fn photo(&mut self, client: &reqwest::Client) -> Result<Vec<u8>, String> {
        let jeton = self.jeton(client).await?;
        let octets = client
            .get(format!("{}/cgi-bin/api.cgi?cmd=Snap&channel=0&rs=eosevel{}&token={jeton}", self.base, rand::random::<u32>()))
            .timeout(StdDuration::from_secs(15))
            .send()
            .await
            .map_err(|e| format!("photo impossible : {}", e.without_url()))?
            .bytes()
            .await
            .map_err(|e| format!("photo interrompue : {}", e.without_url()))?;
        if octets.starts_with(&[0xFF, 0xD8]) {
            Ok(octets.to_vec())
        } else {
            self.jeton = None;
            Err("la caméra n'a pas renvoyé de photo".into())
        }
    }
}

/// Caméra surveillée par la boucle.
#[derive(Clone, PartialEq)]
struct Surveillee {
    id: i64,
    nom: String,
    url: String,
    identifiant: Option<String>,
    mot_de_passe: Option<String>,
    sms: bool,
    /// Plage où le SMS est permis ; `None` : à toute heure.
    sms_heures: Option<(chrono::NaiveTime, chrono::NaiveTime)>,
    genres: Vec<crate::detection::Genre>,
    coupures: Vec<Plage>,
    /// Endroits « À ignorer » de cette caméra (voir ignorer_endroit).
    zones: Vec<crate::detection::Boite>,
    /// Rectangles où rien n'est détecté, dessinés sur la page Caméras.
    masque: Vec<[f32; 4]>,
}

enum Source {
    /// Pas encore essayé (ou à réessayer après `prochain_essai`).
    Inconnue,
    Reolink(Reolink),
    Flux,
}

struct Suivi {
    camera: Surveillee,
    source: Source,
    prochain_essai: Instant,
    derniere_analyse: Option<Instant>,
    derniere_photo: Option<Instant>,
    dernier_sms: Option<Instant>,
    en_panne: bool,
    /// Véhicules et animaux en place : (boîte, dernière fois revu, analyses
    /// de suite où il manquait).
    deja_la: Vec<(crate::detection::Boite, Instant, u32)>,
    /// Taches collées à l'objectif vues la nuit (toile d'araignée).
    reflets: Vec<Instant>,
    /// « Personnes » vues à la même place : (boîte, première fois, dernière fois).
    personnes_fixes: Vec<(crate::detection::Boite, Instant, Instant)>,
}

impl Suivi {
    fn nouveau(camera: Surveillee) -> Self {
        Suivi {
            camera,
            source: Source::Inconnue,
            prochain_essai: Instant::now(),
            derniere_analyse: None,
            derniere_photo: None,
            dernier_sms: None,
            en_panne: false,
            deja_la: Vec::new(),
            reflets: Vec::new(),
            personnes_fixes: Vec::new(),
        }
    }
}

type LigneSurveillee = (i64, String, String, Option<String>, Option<String>, i64, i64, i64, i64, Option<String>, Option<String>, Option<String>, Option<String>);

async fn cameras_surveillees(pool: &SqlitePool) -> Vec<Surveillee> {
    use crate::detection::Genre;
    let lignes: Vec<LigneSurveillee> = sqlx::query_as(
        "SELECT id, nom, url, identifiant, mot_de_passe, detection_sms, detection, detection_vehicules, detection_animaux, coupure_plages, sms_debut, sms_fin, masque \
         FROM camera WHERE actif=1 AND (detection=1 OR detection_vehicules=1 OR detection_animaux=1) ORDER BY id",
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    let zones = zones_ignorees(pool).await;
    lignes
        .into_iter()
        .map(|(id, nom, url, identifiant, mot_de_passe, sms, personnes, vehicules, animaux, plages, sms_debut, sms_fin, masque)| {
            let genres = [(personnes, Genre::Personne), (vehicules, Genre::Vehicule), (animaux, Genre::Animal)]
                .into_iter()
                .filter(|(coche, _)| *coche == 1)
                .map(|(_, g)| g)
                .collect();
            let coupures = plages_de(plages.as_deref());
            let zones = zones.iter().filter(|(c, _)| *c == id).map(|(_, b)| *b).collect();
            let sms_heures = heure_valide(sms_debut.as_deref()).zip(heure_valide(sms_fin.as_deref()));
            let masque = masque_de(masque.as_deref().unwrap_or(""));
            Surveillee { id, nom, url, identifiant, mot_de_passe, sms: sms == 1, sms_heures, genres, coupures, zones, masque }
        })
        .collect()
}

/// Au-delà de ce recouvrement avec un endroit « À ignorer », l'objet est
/// celui qui a été classé ainsi (relevé sur un vrai cas : le même objet
/// immobile recouvre sa boîte de départ à 75 % ou plus d'une image à l'autre,
/// un vrai véhicule passé juste devant à 55 % au plus).
const ZONE_MEME_PLACE: f32 = 0.65;

fn genre_de(code: &str) -> crate::detection::Genre {
    use crate::detection::Genre;
    match code {
        "vehicule" => Genre::Vehicule,
        "animal" => Genre::Animal,
        _ => Genre::Personne,
    }
}

/// Boîte enregistrée dans camera_passage.boites (les premières, sans genre,
/// étaient des personnes).
fn boite_de(v: &Value) -> Option<crate::detection::Boite> {
    let f = |k: &str| v.get(k).and_then(Value::as_f64).map(|n| n as f32);
    Some(crate::detection::Boite {
        x: f("x")?,
        y: f("y")?,
        l: f("l")?,
        h: f("h")?,
        score: f("score").unwrap_or(1.0),
        genre: genre_de(v.get("genre").and_then(Value::as_str).unwrap_or("personne")),
        nom: "",
    })
}

/// Endroits « À ignorer » de toutes les caméras : (caméra, boîte).
async fn zones_ignorees(pool: &SqlitePool) -> Vec<(i64, crate::detection::Boite)> {
    let lignes: Vec<(i64, String, f64, f64, f64, f64)> = sqlx::query_as("SELECT camera_id, genre, x, y, l, h FROM camera_zone_ignoree ORDER BY id")
        .fetch_all(pool)
        .await
        .unwrap_or_default();
    lignes
        .into_iter()
        .map(|(camera, genre, x, y, l, h)| {
            let boite = crate::detection::Boite { x: x as f32, y: y as f32, l: l as f32, h: h as f32, score: 1.0, genre: genre_de(&genre), nom: "" };
            (camera, boite)
        })
        .collect()
}

/// L'objet est-il à un endroit « À ignorer » (même famille, même place) ?
fn dans_une_zone(objet: &crate::detection::Boite, zones: &[crate::detection::Boite]) -> bool {
    zones.iter().any(|z| z.genre == objet.genre && crate::detection::recouvrement(z, objet) > ZONE_MEME_PLACE)
}

/// Retire les objets vus à un endroit « À ignorer » et dit combien.
fn sans_zones_ignorees(objets: &mut Vec<crate::detection::Boite>, zones: &[crate::detection::Boite]) -> usize {
    let avant = objets.len();
    objets.retain(|o| !dans_une_zone(o, zones));
    avant - objets.len()
}

/// L'objet n° `indice` de la photo d'un passage a été classé « À ignorer » :
/// son endroit est retenu pour sa caméra, la détection n'y prendra plus de
/// photo. Rien pour une photo d'exemple déposée à la main, ni si l'endroit
/// est déjà retenu. Dit si un endroit a été ajouté.
pub(crate) async fn ignorer_endroit(pool: &SqlitePool, passage_id: i64, indice: i64) -> Result<bool, sqlx::Error> {
    let ligne: Option<(i64, String, i64)> = sqlx::query_as("SELECT camera_id, COALESCE(boites,'[]'), importee FROM camera_passage WHERE id=?")
        .bind(passage_id)
        .fetch_optional(pool)
        .await?;
    let Some((camera_id, boites, 0)) = ligne else {
        return Ok(false);
    };
    let boites: Vec<Value> = serde_json::from_str(&boites).unwrap_or_default();
    let Some(boite) = usize::try_from(indice).ok().and_then(|i| boites.get(i)).and_then(boite_de) else {
        return Ok(false);
    };
    let deja: Vec<_> = zones_ignorees(pool).await.into_iter().filter(|(c, _)| *c == camera_id).map(|(_, b)| b).collect();
    if dans_une_zone(&boite, &deja) {
        return Ok(false);
    }
    sqlx::query("INSERT INTO camera_zone_ignoree(camera_id, genre, x, y, l, h, passage_id, indice) VALUES (?,?,?,?,?,?,?,?)")
        .bind(camera_id)
        .bind(boite.genre.code())
        .bind(f64::from(boite.x))
        .bind(f64::from(boite.y))
        .bind(f64::from(boite.l))
        .bind(f64::from(boite.h))
        .bind(passage_id)
        .bind(indice)
        .execute(pool)
        .await?;
    Ok(true)
}

/// Avant 2.122, « À ignorer » ne coupait pas les photos : à l'installation,
/// seul un objet classé ainsi au moins ce nombre de fois au même endroit
/// devient un endroit ignoré (un classement isolé ne suffit pas).
const CLASSEMENTS_POUR_REPRISE: usize = 3;

/// Reprend les objets déjà classés « À ignorer » (voir CLASSEMENTS_POUR_REPRISE).
pub(crate) async fn reprendre_endroits_classes(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    let classes: Vec<(i64, i64, i64, String)> = sqlx::query_as(
        "SELECT v.passage_id, v.indice, p.camera_id, COALESCE(p.boites,'[]') FROM vehicule_vu v JOIN camera_passage p ON p.id=v.passage_id \
         WHERE v.type='ignorer' AND p.importee=0 ORDER BY v.passage_id, v.indice",
    )
    .fetch_all(pool)
    .await?;
    let classes: Vec<(i64, i64, i64, crate::detection::Boite)> = classes
        .into_iter()
        .filter_map(|(passage, indice, camera, boites)| {
            let boites: Vec<Value> = serde_json::from_str(&boites).ok()?;
            let boite = boites.get(usize::try_from(indice).ok()?).and_then(boite_de)?;
            Some((passage, indice, camera, boite))
        })
        .collect();
    for (passage, indice, camera, boite) in &classes {
        let fois = classes.iter().filter(|(_, _, c, b)| c == camera && dans_une_zone(b, std::slice::from_ref(boite))).count();
        if fois >= CLASSEMENTS_POUR_REPRISE {
            ignorer_endroit(pool, *passage, *indice).await?;
        }
    }
    Ok(())
}

/// Efface les passages d'une caméra où il n'y avait que des objets « À
/// ignorer » (photo comprise). Un passage avec aussi autre chose (une
/// personne, un vrai véhicule) est gardé. Dit combien ont été effacés.
async fn effacer_passages_ignores(pool: &SqlitePool, dossier: &std::path::Path, camera_id: i64) -> Result<usize, sqlx::Error> {
    let zones: Vec<_> = zones_ignorees(pool).await.into_iter().filter(|(c, _)| *c == camera_id).map(|(_, b)| b).collect();
    if zones.is_empty() {
        return Ok(0);
    }
    let passages: Vec<(i64, String, String)> =
        sqlx::query_as("SELECT id, fichier, COALESCE(boites,'[]') FROM camera_passage WHERE camera_id=? AND importee=0")
            .bind(camera_id)
            .fetch_all(pool)
            .await?;
    let mut effaces = 0;
    for (id, fichier, boites) in passages {
        let boites: Vec<Value> = serde_json::from_str(&boites).unwrap_or_default();
        let objets: Vec<_> = boites.iter().filter_map(boite_de).collect();
        if objets.is_empty() || objets.len() != boites.len() || !objets.iter().all(|o| dans_une_zone(o, &zones)) {
            continue;
        }
        if let Some(chemin) = chemin_photo(dossier, &fichier) {
            let _ = tokio::fs::remove_file(chemin).await;
        }
        // Les véhicules nommés restent des exemples (voir 0037_vehicule_vu.sql).
        sqlx::query("DELETE FROM camera_passage WHERE id=?").bind(id).execute(pool).await?;
        effaces += 1;
    }
    Ok(effaces)
}

/// « Ne plus ignorer » un endroit : la détection y reprend des photos.
pub(super) async fn oublier_zone(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let zone: Option<(Option<i64>, Option<i64>)> = sqlx::query_as("SELECT passage_id, indice FROM camera_zone_ignoree WHERE id=?")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?;
    let (passage, indice) = zone.ok_or(AppError::NotFound)?;
    // Le véhicule de la photo n'est plus « À ignorer ».
    sqlx::query("UPDATE vehicule_vu SET type=NULL, par=NULL WHERE passage_id=? AND indice=? AND type='ignorer'")
        .bind(passage)
        .bind(indice)
        .execute(&state.pool)
        .await?;
    sqlx::query("DELETE FROM camera_zone_ignoree WHERE id=?").bind(id).execute(&state.pool).await?;
    Ok(Redirect::to("/equipements/cameras/passages").into_response())
}

/// Ce qui mérite une photo : les personnes, et les véhicules ou animaux qui
/// n'étaient pas déjà en place.
fn nouveautes(objets: &[crate::detection::Boite], deja_la: &[(crate::detection::Boite, Instant, u32)]) -> bool {
    use crate::detection::{recouvrement, Genre};
    objets.iter().any(|o| {
        o.genre == Genre::Personne
            || !deja_la.iter().any(|(d, _, _)| d.genre == o.genre && recouvrement(d, o) > MEME_PLACE)
    })
}

/// Note les véhicules et animaux de cette analyse comme « déjà là » et oublie
/// ceux qui ont manqué ANALYSES_AVANT_OUBLI analyses de suite (ou plus revus
/// depuis OUBLI_DEJA_LA). Un camion garé que le détecteur perd sur une image
/// (la nuit) reste donc connu, et le temps sans analyse ne l'efface pas.
fn retenir(deja_la: &mut Vec<(crate::detection::Boite, Instant, u32)>, objets: &[crate::detection::Boite], maintenant: Instant) {
    use crate::detection::{recouvrement, Genre};
    for (_, _, manques) in deja_la.iter_mut() {
        *manques += 1;
    }
    for o in objets.iter().filter(|o| o.genre != Genre::Personne) {
        deja_la.retain(|(d, _, _)| !(d.genre == o.genre && recouvrement(d, o) > MEME_PLACE));
        deja_la.push((*o, maintenant, 0));
    }
    deja_la.retain(|(_, vu, manques)| *manques < ANALYSES_AVANT_OUBLI && maintenant.saturating_duration_since(*vu) < OUBLI_DEJA_LA);
}

/// Une « personne » qui reste exactement à la même place plus de 5 minutes,
/// avec un score moyen, est un objet (poteau, sac, outil, ombre) que le
/// détecteur prend pour quelqu'un : on l'ignore tant qu'elle ne bouge pas.
/// Une vraie personne bouge, ou est reconnue avec un score d'au moins 70 %.
const PERSONNE_FIXE_APRES: StdDuration = StdDuration::from_secs(300);
/// Une place pas encore reconnue comme fixe, non revue depuis une heure, est
/// oubliée.
const OUBLI_PERSONNE_FIXE: StdDuration = StdDuration::from_secs(3600);
/// Une place reconnue comme fixe est gardée 7 jours après la dernière fois où
/// elle a été revue : l'objet qui réapparaît la nuit suivante (le détecteur
/// le perd et le retrouve) est ignoré tout de suite.
const OUBLI_PERSONNE_FIXE_CONFIRMEE: StdDuration = StdDuration::from_secs(7 * 24 * 3600);
const SCORE_PERSONNE_SURE: f32 = 0.7;
const MEME_PLACE_PERSONNE: f32 = 0.7;

/// Retire les « personnes » immobiles (voir PERSONNE_FIXE_APRES) et dit
/// combien ont été retirées.
fn sans_personnes_immobiles(
    objets: &mut Vec<crate::detection::Boite>,
    fixes: &mut Vec<(crate::detection::Boite, Instant, Instant)>,
    maintenant: Instant,
) -> usize {
    use crate::detection::{recouvrement, Genre};
    fixes.retain(|(_, depuis, vu)| {
        let absente = maintenant.saturating_duration_since(*vu);
        let confirmee = vu.saturating_duration_since(*depuis) >= PERSONNE_FIXE_APRES;
        absente < OUBLI_PERSONNE_FIXE || (confirmee && absente < OUBLI_PERSONNE_FIXE_CONFIRMEE)
    });
    let avant = objets.len();
    objets.retain(|o| {
        if o.genre != Genre::Personne || o.score >= SCORE_PERSONNE_SURE {
            return true;
        }
        match fixes.iter_mut().find(|(f, _, _)| recouvrement(f, o) > MEME_PLACE_PERSONNE) {
            Some((_, depuis, vu)) => {
                *vu = maintenant;
                maintenant.saturating_duration_since(*depuis) < PERSONNE_FIXE_APRES
            }
            None => {
                fixes.push((*o, maintenant, maintenant));
                true
            }
        }
    });
    avant - objets.len()
}

/// Boucle de détection, lancée au démarrage du serveur.
pub(crate) async fn boucle(pool: SqlitePool, dossier_donnees: std::path::PathBuf) {
    let client = client_http();
    let dossier = dossier_passages(&dossier_donnees);
    let mut suivis: Vec<Suivi> = Vec::new();
    let mut liste_lue: Option<Instant> = None;
    let mut purge: Option<Instant> = None;
    let mut en_pause = false;
    loop {
        tokio::time::sleep(StdDuration::from_secs(1)).await;
        if liste_lue.is_none_or(|t| t.elapsed() > StdDuration::from_secs(30)) {
            let cameras = cameras_surveillees(&pool).await;
            suivis.retain(|s| cameras.contains(&s.camera));
            for camera in cameras {
                if !suivis.iter().any(|s| s.camera == camera) {
                    suivis.push(Suivi::nouveau(camera));
                }
            }
            en_pause = pause_generale(&pool).await;
            liste_lue = Some(Instant::now());
        }
        if purge.is_none_or(|t| t.elapsed() > StdDuration::from_secs(3600)) {
            if let Err(e) = purger(&pool, &dossier).await {
                tracing::warn!(erreur=%e, "purge des photos de passage impossible");
            }
            purge = Some(Instant::now());
        }
        if en_pause {
            continue;
        }
        let maintenant = Local::now().naive_local();
        for suivi in &mut suivis {
            if coupure_en_cours(&suivi.camera.coupures, maintenant).is_some() {
                suivi.deja_la.clear();
                continue;
            }
            match surveiller(&pool, &client, &dossier, suivi).await {
                Ok(()) => {
                    if suivi.en_panne {
                        tracing::info!(camera = suivi.camera.id, "détection de personnes : caméra de nouveau joignable");
                        suivi.en_panne = false;
                    }
                }
                Err(message) => {
                    let message = match suivi.camera.mot_de_passe.as_deref().filter(|p| !p.is_empty()) {
                        Some(p) => message.replace(&encoder(p), "***").replace(p, "***"),
                        None => message,
                    };
                    if !suivi.en_panne {
                        tracing::warn!(camera = suivi.camera.id, %message, "détection de personnes : caméra indisponible (nouvel essai dans 60 s)");
                        suivi.en_panne = true;
                    }
                    suivi.source = Source::Inconnue;
                    suivi.prochain_essai = Instant::now() + PAUSE_PANNE;
                }
            }
        }
    }
}

async fn surveiller(pool: &SqlitePool, client: &reqwest::Client, dossier: &std::path::Path, suivi: &mut Suivi) -> Result<(), String> {
    if matches!(suivi.source, Source::Inconnue) {
        if Instant::now() < suivi.prochain_essai {
            return Ok(());
        }
        let camera = &suivi.camera;
        suivi.source = match (camera.identifiant.as_deref(), camera.mot_de_passe.as_deref()) {
            (Some(u), Some(p)) => match Reolink::connecter(client, &camera.url, u, p).await {
                Some(r) => Source::Reolink(r),
                None => Source::Flux,
            },
            _ => Source::Flux,
        };
    }
    let recente = |pause: StdDuration| suivi.derniere_analyse.is_some_and(|t| t.elapsed() < pause);
    let (recente_mouvement, recente_flux) = (recente(PAUSE_ANALYSE_MOUVEMENT), recente(PAUSE_ANALYSE_FLUX));
    let jpeg = match &mut suivi.source {
        Source::Inconnue => return Ok(()),
        Source::Reolink(reolink) => {
            if recente_mouvement || !reolink.mouvement(client).await? {
                return Ok(());
            }
            reolink.photo(client).await?
        }
        Source::Flux => {
            if recente_flux {
                return Ok(());
            }
            let c = &suivi.camera;
            capturer(&url_complete(&c.url, c.identifiant.as_deref(), c.mot_de_passe.as_deref()), c.mot_de_passe.as_deref()).await?
        }
    };
    suivi.derniere_analyse = Some(Instant::now());
    let (mut objets, nuit) = crate::detection::objets_et_nuit(&jpeg).await?;
    objets.retain(|o| suivi.camera.genres.contains(&o.genre));
    sans_zones_ignorees(&mut objets, &suivi.camera.zones);
    sans_masque(&mut objets, &suivi.camera.masque);
    sans_personnes_immobiles(&mut objets, &mut suivi.personnes_fixes, Instant::now());
    // Caméra extérieure (qui surveille les véhicules) : la nuit, les taches
    // collées à l'objectif ne comptent pas.
    if suivi.camera.genres.contains(&crate::detection::Genre::Vehicule) {
        let avant = objets.len();
        crate::detection::sans_reflets_de_nuit(&mut objets, nuit);
        if objectif_a_nettoyer(&mut suivi.reflets, avant - objets.len(), Instant::now()) {
            if let Err(e) = demander_nettoyage(pool, &suivi.camera).await {
                tracing::warn!(camera = suivi.camera.id, erreur = %e, "tâche « nettoyer l'objectif » non créée");
            }
        }
    }
    let a_garder = nouveautes(&objets, &suivi.deja_la);
    let en_pause = suivi.derniere_photo.is_some_and(|t| t.elapsed() < PAUSE_PHOTO);
    if !a_garder || en_pause {
        // Ce qui est nouveau pendant la pause reste « nouveau » jusqu'à la
        // prochaine photo ; sinon on note ce qui est en place.
        if !a_garder {
            retenir(&mut suivi.deja_la, &objets, Instant::now());
        }
        return Ok(());
    }
    retenir(&mut suivi.deja_la, &objets, Instant::now());
    suivi.derniere_photo = Some(Instant::now());
    let maintenant = Local::now();
    enregistrer_passage(pool, dossier, suivi.camera.id, &maintenant, jpeg, &objets).await?;
    let personnes: Vec<_> = objets.iter().filter(|o| o.genre == crate::detection::Genre::Personne).collect();
    if personnes.iter().any(|o| o.score >= SEUIL_SMS)
        && suivi.camera.sms
        && sms_permis(suivi.camera.sms_heures, maintenant.time())
        && suivi.dernier_sms.is_none_or(|t| t.elapsed() > PAUSE_SMS)
    {
        suivi.dernier_sms = Some(Instant::now());
        let texte = format!(
            "EO_Sevel : {} vue{} par la caméra {} le {} à {}.",
            if personnes.len() > 1 { format!("{} personnes", personnes.len()) } else { "personne".to_string() },
            if personnes.len() > 1 { "s" } else { "" },
            suivi.camera.nom,
            maintenant.format("%d/%m"),
            maintenant.format("%H:%M")
        );
        let _ = crate::sms_free::envoyer(pool, &texte, "camera").await;
    }
    Ok(())
}

/// Garde la photo (réduite) et la ligne du passage.
async fn enregistrer_passage(
    pool: &SqlitePool,
    dossier: &std::path::Path,
    camera_id: i64,
    quand: &chrono::DateTime<Local>,
    jpeg: Vec<u8>,
    objets: &[crate::detection::Boite],
) -> Result<(), String> {
    let largeur = crate::detection::taille_jpeg(&jpeg).map(|(l, _)| l).unwrap_or(0);
    let photo = if largeur > LARGEUR_PHOTO {
        let filtre = format!("scale={LARGEUR_PHOTO}:-2");
        crate::detection::ffmpeg(&["-f", "image2pipe", "-c:v", "mjpeg", "-i", "pipe:0", "-vf", &filtre, "-frames:v", "1", "-q:v", "4", "-f", "image2", "-c:v", "mjpeg", "pipe:1"], jpeg.clone())
            .await
            .unwrap_or(jpeg)
    } else {
        jpeg
    };
    let jour = quand.format("%Y-%m-%d").to_string();
    let relatif = format!("{jour}/{}-{camera_id}.jpg", quand.format("%H%M%S"));
    let chemin = dossier.join(&relatif);
    tokio::fs::create_dir_all(dossier.join(&jour)).await.map_err(|e| format!("dossier des photos : {e}"))?;
    tokio::fs::write(&chemin, &photo).await.map_err(|e| format!("photo non enregistrée : {e}"))?;
    let boites: Vec<Value> = objets
        .iter()
        .map(|b| json!({"x": arrondi(b.x), "y": arrondi(b.y), "l": arrondi(b.l), "h": arrondi(b.h), "score": arrondi(b.score), "genre": b.genre.code(), "nom": b.nom}))
        .collect();
    let score = objets.iter().map(|b| b.score).fold(0f32, f32::max);
    let personnes = objets.iter().filter(|b| b.genre == crate::detection::Genre::Personne).count();
    let mut genres: Vec<&str> = objets.iter().map(|b| b.genre.code()).collect();
    genres.sort();
    genres.dedup();
    let boites = Value::Array(boites).to_string();
    let passage_id = sqlx::query("INSERT INTO camera_passage(camera_id, quand, fichier, personnes, score, boites, genres) VALUES (?,?,?,?,?,?,?)")
        .bind(camera_id)
        .bind(quand.format("%Y-%m-%d %H:%M:%S").to_string())
        .bind(&relatif)
        .bind(personnes as i64)
        .bind(f64::from(arrondi(score)))
        .bind(&boites)
        .bind(genres.join(","))
        .execute(pool)
        .await
        .map_err(|e| format!("passage non enregistré : {e}"))?
        .last_insert_rowid();
    // Empreinte des véhicules pour les reconnaître (équarrissage, aliment…).
    if let Err(e) = crate::vehicules::completer_passage(pool, passage_id, camera_id, &photo, &boites).await {
        tracing::debug!(erreur=%e, "empreinte des véhicules non calculée");
    }
    Ok(())
}

fn arrondi(v: f32) -> f32 {
    (v * 10000.0).round() / 10000.0
}

/// Chemin d'une photo enregistrée, refusé s'il sortait du dossier.
fn chemin_photo(dossier: &std::path::Path, relatif: &str) -> Option<std::path::PathBuf> {
    let sur = relatif.split('/').all(|p| !p.is_empty() && p != ".." && p != "." && !p.contains('\\'));
    sur.then(|| dossier.join(relatif))
}

/// Retire les passages de plus de 30 jours et leurs photos.
async fn purger(pool: &SqlitePool, dossier: &std::path::Path) -> Result<(), String> {
    let limite = (Local::now() - Duration::days(JOURS_GARDES)).format("%Y-%m-%d").to_string();
    let anciens: Vec<(i64, String)> = sqlx::query_as("SELECT id, fichier FROM camera_passage WHERE quand < ? AND importee=0")
        .bind(&limite)
        .fetch_all(pool)
        .await
        .map_err(|e| e.to_string())?;
    for (id, fichier) in anciens {
        if let Some(chemin) = chemin_photo(dossier, &fichier) {
            let _ = tokio::fs::remove_file(chemin).await;
        }
        let _ = sqlx::query("DELETE FROM camera_passage WHERE id=?").bind(id).execute(pool).await;
    }
    // Dossiers de jours anciens restés vides.
    if let Ok(mut jours) = tokio::fs::read_dir(dossier).await {
        while let Ok(Some(jour)) = jours.next_entry().await {
            let nom = jour.file_name().to_string_lossy().to_string();
            if nom.len() == 10 && nom < limite {
                let _ = tokio::fs::remove_dir(jour.path()).await;
            }
        }
    }
    Ok(())
}

/// Page des passages : les jours qui ont des photos, puis les photos du jour choisi.
pub(super) async fn passages(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Query(query): Query<HashMap<String, String>>,
) -> AppResult<Html<String>> {
    let pool = &state.pool;
    let mut ctx = context(&session);
    let camera = query.get("camera").and_then(|v| v.parse::<i64>().ok());
    let genre = query.get("genre").map(String::as_str).filter(|g| ["personne", "vehicule", "animal"].contains(g));
    let mut filtre = camera.map(|c| format!(" AND p.camera_id={c}")).unwrap_or_default();
    filtre.push_str(" AND p.importee=0");
    match genre {
        // Les premiers passages, sans colonne genres, n'avaient que des personnes.
        Some("personne") => filtre.push_str(" AND (p.genres IS NULL OR p.genres LIKE '%personne%')"),
        Some(g) => filtre.push_str(&format!(" AND p.genres LIKE '%{g}%'")),
        None => {}
    }
    let jours = generic_rows(
        pool,
        &format!("SELECT substr(p.quand,1,10) AS jour, COUNT(*) AS nb FROM camera_passage p WHERE 1=1{filtre} GROUP BY jour ORDER BY jour DESC"),
    )
    .await?;
    let jour = query
        .get("jour")
        .filter(|j| NaiveDate::parse_from_str(j, "%Y-%m-%d").is_ok())
        .cloned()
        .or_else(|| jours.first().and_then(|j| j["jour"].as_str()).map(str::to_string));
    let mut photos = match &jour {
        Some(j) => generic_rows(
            pool,
            &format!(
                "SELECT p.id, p.camera_id, p.fichier, p.quand, p.personnes, p.score, p.boites, c.nom AS camera \
                 FROM camera_passage p LEFT JOIN camera c ON c.id=p.camera_id \
                 WHERE substr(p.quand,1,10)='{j}'{filtre} ORDER BY p.quand DESC"
            ),
        )
        .await?,
        None => vec![],
    };
    let dossier = dossier_passages(state.config.db_path.parent().unwrap_or(std::path::Path::new(".")));
    let visites = reconnaitre_vehicules(pool, &dossier, &mut photos).await;
    for photo in &mut photos {
        let (jour, heure) = jour_et_heure(photo["quand"].as_str().unwrap_or(""));
        photo["jour_texte"] = json!(jour);
        photo["heure"] = json!(heure);
        let types = photo["types_vehicules"].take();
        let (mut boites, resume) = boites_et_resume(photo["boites"].as_str());
        if let (Some(boites), Some(types)) = (boites.as_array_mut(), types.as_object()) {
            for (indice, t) in types {
                if let Some(b) = indice.parse::<usize>().ok().and_then(|i| boites.get_mut(i)) {
                    for (k, v) in t.as_object().into_iter().flatten() {
                        b[k] = v.clone();
                    }
                }
            }
        }
        photo["boites"] = boites;
        photo["resume"] = json!(resume);
    }
    ctx.insert("visites".into(), Value::Array(visites));
    ctx.insert(
        "types_vehicules".into(),
        Value::Array(crate::vehicules::TYPES.iter().map(|(code, nom)| json!({"code": code, "nom": nom})).collect()),
    );
    let jours: Vec<Value> = jours
        .into_iter()
        .map(|mut j| {
            let texte = j["jour"].as_str().and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()).map(|d| d.format("%d/%m").to_string());
            j["texte"] = json!(texte);
            j
        })
        .collect();
    ctx.insert("jours".into(), Value::Array(jours));
    ctx.insert("jour".into(), json!(jour));
    ctx.insert(
        "jour_texte".into(),
        json!(jour.as_deref().and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()).map(|d| d.format("%d/%m/%Y").to_string())),
    );
    ctx.insert("photos".into(), Value::Array(photos));
    ctx.insert("camera".into(), json!(camera));
    ctx.insert("genre".into(), json!(genre));
    ctx.insert(
        "cameras".into(),
        Value::Array(generic_rows(pool, "SELECT id, nom FROM camera WHERE detection=1 OR detection_vehicules=1 OR detection_animaux=1 OR id IN (SELECT camera_id FROM camera_passage) ORDER BY nom").await?),
    );
    ctx.insert("jours_gardes".into(), json!(JOURS_GARDES));
    let filtre_zones = camera.map(|c| format!(" WHERE z.camera_id={c}")).unwrap_or_default();
    let zones: Vec<Value> = generic_rows(
        pool,
        &format!(
            "SELECT z.id, z.genre, z.cree_le, c.nom AS camera FROM camera_zone_ignoree z \
             LEFT JOIN camera c ON c.id=z.camera_id{filtre_zones} ORDER BY c.nom, z.id"
        ),
    )
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|mut z| {
        let (jour, _) = jour_et_heure(z["cree_le"].as_str().unwrap_or(""));
        z["depuis"] = json!(jour);
        z["quoi"] = json!(match z["genre"].as_str() {
            Some("vehicule") => "véhicule",
            Some("animal") => "animal",
            _ => "objet",
        });
        z
    })
    .collect();
    ctx.insert("zones".into(), Value::Array(zones));
    render(&state, "camera_passages.html", Value::Object(ctx))
}

/// Empreintes encore à calculer à l'affichage d'une page (anciens passages).
const EMPREINTES_PAR_PAGE: usize = 60;

/// Type de chaque véhicule des photos (nommé par l'éleveur, ou proposé
/// d'après ses exemples) rangé dans photo["types_vehicules"][indice], et
/// visites de la journée, de la plus récente à la plus ancienne.
async fn reconnaitre_vehicules(pool: &SqlitePool, dossier: &std::path::Path, photos: &mut [Value]) -> Vec<Value> {
    let mut a_calculer = EMPREINTES_PAR_PAGE;
    for photo in photos.iter() {
        let (Some(id), Some(camera), Some(boites)) = (photo["id"].as_i64(), photo["camera_id"].as_i64(), photo["boites"].as_str()) else { continue };
        if a_calculer == 0 || crate::vehicules::vehicules_des_boites(boites).is_empty() {
            continue;
        }
        let faits: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM vehicule_vu WHERE passage_id=?").bind(id).fetch_one(pool).await.unwrap_or(0);
        if faits as usize >= crate::vehicules::vehicules_des_boites(boites).len() {
            continue;
        }
        let Some(jpeg) = photo["fichier"].as_str().and_then(|f| chemin_photo(dossier, f)).and_then(|c| std::fs::read(c).ok()) else { continue };
        a_calculer -= 1;
        if let Err(e) = crate::vehicules::completer_passage(pool, id, camera, &jpeg, boites).await {
            tracing::debug!(erreur=%e, passage=id, "empreinte des véhicules non calculée");
        }
    }
    let exemples = crate::vehicules::exemples(pool).await;
    let mut vus: Vec<(String, Option<String>, bool)> = Vec::new();
    for photo in photos.iter_mut() {
        let (Some(id), Some(camera)) = (photo["id"].as_i64(), photo["camera_id"].as_i64()) else { continue };
        let lignes: Vec<(i64, String, Option<String>)> =
            sqlx::query_as("SELECT indice, empreinte, type FROM vehicule_vu WHERE passage_id=? ORDER BY indice")
                .bind(id)
                .fetch_all(pool)
                .await
                .unwrap_or_default();
        let mut types = serde_json::Map::new();
        for (numero, (indice, empreinte, nomme)) in lignes.into_iter().enumerate() {
            let (type_code, propose, ecart) = match nomme {
                Some(t) => (Some(t), false, None),
                None => {
                    let e: Vec<f32> = serde_json::from_str(&empreinte).unwrap_or_default();
                    match crate::vehicules::proposer(&exemples, camera, &e) {
                        Some((t, d)) => (Some(t), true, Some(d)),
                        None => (None, false, None),
                    }
                }
            };
            vus.push((photo["quand"].as_str().unwrap_or("").to_string(), type_code.clone(), !propose && type_code.is_some()));
            types.insert(
                indice.to_string(),
                json!({
                    "indice": indice,
                    "numero": numero + 1,
                    "type": type_code,
                    "type_nom": type_code.as_deref().and_then(crate::vehicules::nom_type),
                    "propose": propose,
                    "ressemblance": ecart.map(|d| ((1.0 - d / crate::vehicules::SEUIL) * 100.0).round().max(0.0)),
                }),
            );
        }
        photo["types_vehicules"] = Value::Object(types);
    }
    vus.sort_by(|a, b| a.0.cmp(&b.0));
    let heure = |q: &str| q.get(11..16).unwrap_or("").replace(':', "h");
    crate::vehicules::visites(&vus)
        .into_iter()
        .rev()
        .map(|v| {
            json!({
                "debut": heure(&v.debut),
                "fin": heure(&v.fin),
                "type_nom": v.type_code.as_deref().and_then(crate::vehicules::nom_type),
                "photos": v.photos,
                "confirmee": v.confirmee,
            })
        })
        .collect()
}

/// Nomme un véhicule d'une photo (ou retire son nom) : il devient un exemple
/// pour reconnaître les suivants.
pub(super) async fn nommer_vehicule(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path((id, indice)): Path<(i64, i64)>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let type_code = form.get("type").map(|t| t.trim()).filter(|t| !t.is_empty());
    if let Some(t) = type_code {
        if crate::vehicules::nom_type(t).is_none() {
            return Err(AppError::Invalid(format!("type de véhicule inconnu : {t}")));
        }
    }
    let (camera_id, fichier, boites, jour, importee): (i64, String, String, String, i64) =
        sqlx::query_as("SELECT camera_id, fichier, COALESCE(boites,'[]'), substr(quand,1,10), importee FROM camera_passage WHERE id=?")
            .bind(id)
            .fetch_optional(&state.pool)
            .await?
            .ok_or(AppError::NotFound)?;
    let dossier = dossier_passages(state.config.db_path.parent().unwrap_or(std::path::Path::new(".")));
    let deja: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM vehicule_vu WHERE passage_id=? AND indice=?")
        .bind(id)
        .bind(indice)
        .fetch_one(&state.pool)
        .await?;
    if deja == 0 {
        let jpeg = chemin_photo(&dossier, &fichier).and_then(|c| std::fs::read(c).ok()).ok_or(AppError::NotFound)?;
        crate::vehicules::completer_passage(&state.pool, id, camera_id, &jpeg, &boites)
            .await
            .map_err(AppError::Invalid)?;
    }
    let fait = sqlx::query("UPDATE vehicule_vu SET type=?, par=? WHERE passage_id=? AND indice=?")
        .bind(type_code)
        .bind(type_code.map(|_| session.nom.clone()))
        .bind(id)
        .bind(indice)
        .execute(&state.pool)
        .await?
        .rows_affected();
    if fait == 0 {
        return Err(AppError::NotFound);
    }
    if importee == 1 {
        return Ok(Redirect::to(&format!("/equipements/cameras/exemples#passage-{id}")).into_response());
    }
    // « À ignorer » : plus de photo à cet endroit, et les photos où il était
    // seul sont effacées. Un autre type le fait sortir des endroits ignorés.
    if type_code == Some("ignorer") {
        ignorer_endroit(&state.pool, id, indice).await?;
        effacer_passages_ignores(&state.pool, &dossier, camera_id).await?;
    } else {
        sqlx::query("DELETE FROM camera_zone_ignoree WHERE passage_id=? AND indice=?")
            .bind(id)
            .bind(indice)
            .execute(&state.pool)
            .await?;
    }
    let mut retour = format!("/equipements/cameras/passages?jour={jour}");
    for cle in ["camera", "genre"] {
        if let Some(v) = form.get(cle).filter(|v| v.chars().all(|c| c.is_ascii_alphanumeric())  && !v.is_empty()) {
            retour.push_str(&format!("&{cle}={v}"));
        }
    }
    retour.push_str(&format!("#passage-{id}"));
    Ok(Redirect::to(&retour).into_response())
}

/// Photos déposées à la main pour apprendre les véhicules : 10 au plus par envoi.
const EXEMPLES_PAR_ENVOI: usize = 10;

/// Page « Exemples » : photos déposées par l'éleveur, véhicules à nommer, et
/// nombre d'exemples appris par type.
pub(super) async fn exemples(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
) -> AppResult<Html<String>> {
    let pool = &state.pool;
    let mut ctx = context(&session);
    let mut photos = generic_rows(
        pool,
        "SELECT p.id, p.camera_id, p.fichier, p.quand, p.personnes, p.score, p.boites, c.nom AS camera \
         FROM camera_passage p LEFT JOIN camera c ON c.id=p.camera_id \
         WHERE p.importee=1 ORDER BY p.quand DESC, p.id DESC LIMIT 60",
    )
    .await?;
    let dossier = dossier_passages(state.config.db_path.parent().unwrap_or(std::path::Path::new(".")));
    reconnaitre_vehicules(pool, &dossier, &mut photos).await;
    for photo in &mut photos {
        let (jour, heure) = jour_et_heure(photo["quand"].as_str().unwrap_or(""));
        photo["jour_texte"] = json!(jour);
        photo["heure"] = json!(heure);
        let types = photo["types_vehicules"].take();
        let (mut boites, resume) = boites_et_resume(photo["boites"].as_str());
        if let (Some(boites), Some(types)) = (boites.as_array_mut(), types.as_object()) {
            for (indice, t) in types {
                if let Some(b) = indice.parse::<usize>().ok().and_then(|i| boites.get_mut(i)) {
                    for (k, v) in t.as_object().into_iter().flatten() {
                        b[k] = v.clone();
                    }
                }
            }
        }
        photo["boites"] = boites;
        photo["resume"] = json!(resume);
    }
    let comptes: Vec<(String, i64)> =
        sqlx::query_as("SELECT type, COUNT(*) FROM vehicule_vu WHERE type IS NOT NULL GROUP BY type")
            .fetch_all(pool)
            .await
            .unwrap_or_default();
    let appris: Vec<Value> = crate::vehicules::TYPES
        .iter()
        .filter_map(|(code, nom)| {
            comptes.iter().find(|(t, _)| t == code).map(|(_, n)| json!({"nom": nom, "nombre": n}))
        })
        .collect();
    ctx.insert("photos".into(), Value::Array(photos));
    ctx.insert("appris".into(), Value::Array(appris));
    ctx.insert(
        "types_vehicules".into(),
        Value::Array(crate::vehicules::TYPES.iter().map(|(code, nom)| json!({"code": code, "nom": nom})).collect()),
    );
    ctx.insert("cameras".into(), Value::Array(generic_rows(pool, "SELECT id, nom FROM camera ORDER BY nom").await?));
    ctx.insert("ok".into(), json!(false));
    render(&state, "camera_exemples.html", Value::Object(ctx))
}

/// Dépôt de photos d'exemple : chaque photo est mise au format des passages,
/// ses véhicules sont cherchés (toute la photo si aucun n'est trouvé) et,
/// si un type est choisi, ils sont nommés d'un coup.
pub(super) async fn deposer_exemples(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    mut multipart: Multipart,
) -> AppResult<Response> {
    require_writer(&session)?;
    let mut form: HashMap<String, String> = HashMap::new();
    let mut fichiers: Vec<Vec<u8>> = Vec::new();
    while let Some(champ) = multipart.next_field().await.map_err(|e| AppError::Invalid(format!("Formulaire invalide : {e}")))? {
        let nom = champ.name().unwrap_or_default().to_string();
        let octets = champ.bytes().await.map_err(|e| AppError::Invalid(format!("Envoi interrompu : {e}")))?;
        if nom == "photos" {
            if !octets.is_empty() && fichiers.len() < EXEMPLES_PAR_ENVOI {
                fichiers.push(octets.to_vec());
            }
        } else if let Ok(v) = String::from_utf8(octets.to_vec()) {
            form.insert(nom, v);
        }
    }
    verify_csrf(&session, &form)?;
    if fichiers.is_empty() {
        return Err(AppError::Invalid("Choisissez au moins une photo".into()));
    }
    let camera_id = form_i64(&form, "camera_id").ok_or_else(|| AppError::Invalid("Choisissez la caméra qui a pris la photo".into()))?;
    let existe: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM camera WHERE id=?").bind(camera_id).fetch_one(&state.pool).await?;
    if existe == 0 {
        return Err(AppError::Invalid("Caméra inconnue".into()));
    }
    let type_code = form.get("type").map(|t| t.trim()).filter(|t| !t.is_empty());
    if let Some(t) = type_code {
        if crate::vehicules::nom_type(t).is_none() {
            return Err(AppError::Invalid(format!("type de véhicule inconnu : {t}")));
        }
    }
    let dossier = dossier_passages(state.config.db_path.parent().unwrap_or(std::path::Path::new(".")));
    tokio::fs::create_dir_all(dossier.join("exemples")).await.map_err(|e| AppError::Invalid(format!("dossier des photos : {e}")))?;
    let maintenant = Local::now();
    let filtre = format!("scale='min({LARGEUR_PHOTO},iw)':-2");
    let mut refusees = 0;
    for (n, brut) in fichiers.into_iter().enumerate() {
        // JPEG, PNG ou photo de téléphone : tout est remis en JPEG par ffmpeg.
        let jpeg = match crate::detection::ffmpeg(&["-i", "pipe:0", "-vf", &filtre, "-frames:v", "1", "-q:v", "4", "-f", "image2", "-c:v", "mjpeg", "pipe:1"], brut).await {
            Ok(j) if crate::detection::taille_jpeg(&j).is_some() => j,
            _ => {
                refusees += 1;
                continue;
            }
        };
        let mut objets = crate::detection::objets(&jpeg).await.unwrap_or_default();
        objets.retain(|o| o.genre == crate::detection::Genre::Vehicule);
        let mut boites: Vec<Value> = objets
            .iter()
            .map(|b| json!({"x": arrondi(b.x), "y": arrondi(b.y), "l": arrondi(b.l), "h": arrondi(b.h), "score": arrondi(b.score), "genre": "vehicule", "nom": b.nom}))
            .collect();
        if boites.is_empty() {
            boites.push(json!({"x": 0.02, "y": 0.02, "l": 0.96, "h": 0.96, "score": 1.0, "genre": "vehicule", "nom": "photo entière"}));
        }
        let boites = Value::Array(boites).to_string();
        let relatif = format!("exemples/{}-{}.jpg", maintenant.format("%Y%m%d-%H%M%S"), n + 1);
        let chemin = chemin_photo(&dossier, &relatif).ok_or(AppError::NotFound)?;
        tokio::fs::write(&chemin, &jpeg).await.map_err(|e| AppError::Invalid(format!("photo non enregistrée : {e}")))?;
        let id = sqlx::query("INSERT INTO camera_passage(camera_id, quand, fichier, personnes, score, boites, genres, importee) VALUES (?,?,?,0,1.0,?,'vehicule',1)")
            .bind(camera_id)
            .bind(maintenant.format("%Y-%m-%d %H:%M:%S").to_string())
            .bind(&relatif)
            .bind(&boites)
            .execute(&state.pool)
            .await?
            .last_insert_rowid();
        crate::vehicules::completer_passage(&state.pool, id, camera_id, &jpeg, &boites).await.map_err(AppError::Invalid)?;
        if let Some(t) = type_code {
            sqlx::query("UPDATE vehicule_vu SET type=?, par=? WHERE passage_id=?")
                .bind(t)
                .bind(&session.nom)
                .bind(id)
                .execute(&state.pool)
                .await?;
        }
    }
    if refusees > 0 {
        return Err(AppError::Invalid(format!("{refusees} photo(s) illisible(s) : envoyez des photos JPEG ou PNG")));
    }
    Ok(Redirect::to("/equipements/cameras/exemples").into_response())
}

/// Photo d'un passage.
pub(super) async fn photo_passage(State(state): State<AppState>, Path(id): Path<i64>) -> AppResult<Response> {
    let fichier: Option<String> = sqlx::query_scalar("SELECT fichier FROM camera_passage WHERE id=?").bind(id).fetch_optional(&state.pool).await?;
    let dossier = dossier_passages(state.config.db_path.parent().unwrap_or(std::path::Path::new(".")));
    let chemin = fichier.and_then(|f| chemin_photo(&dossier, &f)).ok_or(AppError::NotFound)?;
    let octets = tokio::fs::read(chemin).await.map_err(|_| AppError::NotFound)?;
    Ok(([(header::CONTENT_TYPE, "image/jpeg"), (header::CACHE_CONTROL, "private, max-age=86400")], octets).into_response())
}

/// Supprime la photo d'un passage.
pub(super) async fn supprimer_passage(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let ligne: Option<(String, String, i64)> = sqlx::query_as("SELECT fichier, substr(quand,1,10), importee FROM camera_passage WHERE id=?")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?;
    let (fichier, jour, importee) = ligne.ok_or(AppError::NotFound)?;
    let dossier = dossier_passages(state.config.db_path.parent().unwrap_or(std::path::Path::new(".")));
    if let Some(chemin) = chemin_photo(&dossier, &fichier) {
        let _ = tokio::fs::remove_file(chemin).await;
    }
    sqlx::query("DELETE FROM camera_passage WHERE id=?").bind(id).execute(&state.pool).await?;
    // Supprimée à la main : ses véhicules nommés ne servent plus d'exemples.
    sqlx::query("DELETE FROM vehicule_vu WHERE passage_id=?").bind(id).execute(&state.pool).await?;
    if importee == 1 {
        return Ok(Redirect::to("/equipements/cameras/exemples").into_response());
    }
    Ok(Redirect::to(&format!("/equipements/cameras/passages?jour={jour}")).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_identifiants_colles_dans_l_adresse_sont_mis_a_part() {
        let (url, user, pass) = separer(" rtsp://admin:Mot@passe@192.168.1.2:554/Streaming/Channels/102 ");
        assert_eq!(url, "rtsp://192.168.1.2:554/Streaming/Channels/102");
        assert_eq!(user.as_deref(), Some("admin"));
        assert_eq!(pass.as_deref(), Some("Mot@passe"));
        let (url, user, pass) = separer("rtsp://192.168.1.2/flux?a=b@c");
        assert_eq!((url.as_str(), user, pass), ("rtsp://192.168.1.2/flux?a=b@c", None, None));
    }

    #[test]
    fn le_coupe_circuit_garde_la_premiere_heure_et_ne_previent_qu_une_fois() {
        let t0 = Instant::now();
        let (p1, premiere) = noter_echec(None, t0, "08:15");
        assert!(premiere);
        assert_eq!(p1.depuis, "08:15");
        // Pendant 60 s : pas de nouvel essai.
        assert!(p1.en_pause(t0));
        assert!(p1.en_pause(t0 + StdDuration::from_secs(59)));
        // Après 60 s : on peut réessayer.
        assert!(!p1.en_pause(t0 + PAUSE_PANNE));
        // Nouvel échec du même épisode : heure d'origine gardée, pas de WARN, pause relancée.
        let t1 = t0 + StdDuration::from_secs(61);
        let (p2, premiere) = noter_echec(Some(&p1), t1, "08:16");
        assert!(!premiere);
        assert_eq!(p2.depuis, "08:15");
        assert!(p2.en_pause(t1 + StdDuration::from_secs(30)));
    }

    #[test]
    fn l_image_hors_ligne_repond_200_en_svg() {
        let r = image_hors_ligne("08:15");
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(r.headers()[header::CONTENT_TYPE], "image/svg+xml");
    }

    #[test]
    fn une_personne_immobile_toute_la_nuit_est_ignoree() {
        use crate::detection::{Boite, Genre};
        let poteau = Boite { x: 0.1, y: 0.49, l: 0.06, h: 0.21, score: 0.58, genre: Genre::Personne, nom: "personne" };
        let t0 = Instant::now();
        let a = |m: u64| t0 + StdDuration::from_secs(m * 60);
        let mut fixes = Vec::new();
        let mut objets = vec![poteau];
        assert_eq!(sans_personnes_immobiles(&mut objets, &mut fixes, t0), 0, "première fois : gardée");
        let mut objets = vec![Boite { x: 0.102, score: 0.61, ..poteau }];
        assert_eq!(sans_personnes_immobiles(&mut objets, &mut fixes, a(3)), 0, "3 min : encore gardée");
        let mut objets = vec![Boite { y: 0.485, ..poteau }];
        assert_eq!(sans_personnes_immobiles(&mut objets, &mut fixes, a(6)), 1, "6 min sans bouger : ignorée");
        assert!(objets.is_empty());
        // Même place mais bien reconnue (85 %) : c'est quelqu'un.
        let mut objets = vec![Boite { score: 0.85, ..poteau }];
        assert_eq!(sans_personnes_immobiles(&mut objets, &mut fixes, a(7)), 0);
        // Quelqu'un ailleurs dans l'image : gardé.
        let mut objets = vec![Boite { x: 0.6, ..poteau }];
        assert_eq!(sans_personnes_immobiles(&mut objets, &mut fixes, a(8)), 0);
        // Toujours là au matin (revue au moins une fois par heure) : ignorée.
        let mut objets = vec![poteau];
        assert_eq!(sans_personnes_immobiles(&mut objets, &mut fixes, a(50)), 1);
        // Revue la nuit suivante après des heures sans la voir : la place est
        // reconnue comme fixe, ignorée tout de suite.
        let mut objets = vec![poteau];
        assert_eq!(sans_personnes_immobiles(&mut objets, &mut fixes, a(200)), 1);
        // La personne vue une seule fois ailleurs (pas fixe) est oubliée après
        // une heure : si quelqu'un revient là, il est gardé.
        let mut objets = vec![Boite { x: 0.6, ..poteau }];
        assert_eq!(sans_personnes_immobiles(&mut objets, &mut fixes, a(200)), 0);
        // Plus revue depuis plus de 7 jours : la place fixe est oubliée aussi.
        let mut objets = vec![poteau];
        assert_eq!(sans_personnes_immobiles(&mut objets, &mut fixes, a(200 + 8 * 24 * 60)), 0);
    }

    #[test]
    fn un_objet_classe_a_ignorer_ne_fait_plus_de_photo() {
        use crate::detection::{Boite, Genre};
        // Boîtes relevées sur un vrai cas : un bac pris pour une voiture,
        // toujours au même endroit, retrouvé d'une analyse à l'autre avec une
        // boîte un peu différente et un score de 50 à 72 %.
        let bac = Boite { x: 0.3856, y: 0.1749, l: 0.0734, h: 0.0574, score: 0.53, genre: Genre::Vehicule, nom: "voiture" };
        let zones = vec![Boite { score: 1.0, nom: "", ..bac }];
        let mut objets = vec![
            Boite { x: 0.3929, y: 0.1736, l: 0.0662, h: 0.0525, score: 0.50, ..bac },
            Boite { x: 0.3811, y: 0.1752, l: 0.0785, h: 0.0576, score: 0.62, ..bac },
            // Un vrai véhicule passé juste devant le bac (79 %) : gardé.
            Boite { x: 0.369, y: 0.163, l: 0.089, h: 0.085, score: 0.79, ..bac },
            // Un camion ailleurs dans l'image : gardé.
            Boite { x: 0.0118, y: 0.2846, l: 0.4869, h: 0.7099, score: 0.54, nom: "camion", ..bac },
            // Quelqu'un au même endroit : une personne compte toujours.
            Boite { genre: Genre::Personne, nom: "personne", ..bac },
        ];
        assert_eq!(sans_zones_ignorees(&mut objets, &zones), 2);
        assert_eq!(objets.len(), 3);
        assert!(objets.iter().all(|o| o.score > 0.7 || o.nom != "voiture"), "{objets:?}");
        // Sans endroit ignoré, rien n'est retiré.
        let mut objets = vec![bac];
        assert_eq!(sans_zones_ignorees(&mut objets, &[]), 0);
    }

    #[tokio::test]
    async fn classer_a_ignorer_efface_ses_photos_et_coupe_la_detection_a_cet_endroit() {
        let state = crate::routes::documents::tests::state().await;
        sqlx::raw_sql(include_str!("../../migrations/0023_camera.sql")).execute(&state.pool).await.unwrap();
        crate::db::colonnes_detection_camera(&state.pool).await.unwrap();
        sqlx::raw_sql(include_str!("../../migrations/0035_camera_passage.sql")).execute(&state.pool).await.unwrap();
        sqlx::raw_sql(include_str!("../../migrations/0037_vehicule_vu.sql")).execute(&state.pool).await.unwrap();
        sqlx::raw_sql("ALTER TABLE camera_passage ADD COLUMN importee INTEGER NOT NULL DEFAULT 0").execute(&state.pool).await.unwrap();
        crate::db::colonne_genres_passage(&state.pool).await.unwrap();
        crate::db::zones_ignorees_camera(&state.pool).await.unwrap();
        sqlx::query("INSERT INTO camera(id, nom, url, detection, detection_vehicules) VALUES (5, 'Cour', 'rtsp://192.168.1.105/x', 1, 1)").execute(&state.pool).await.unwrap();
        let bac = r#"{"x":0.3856,"y":0.1749,"l":0.0734,"h":0.0574,"score":0.53,"genre":"vehicule","nom":"voiture"}"#;
        let bac2 = r#"{"x":0.3887,"y":0.1785,"l":0.064,"h":0.0518,"score":0.54,"genre":"vehicule","nom":"voiture"}"#;
        let personne = r#"{"x":0.6,"y":0.4,"l":0.05,"h":0.2,"score":0.9,"genre":"personne","nom":"personne"}"#;
        let vrai = r#"{"x":0.369,"y":0.163,"l":0.089,"h":0.085,"score":0.79,"genre":"vehicule","nom":"voiture"}"#;
        for (id, boites) in [(1, format!("[{bac}]")), (2, format!("[{bac2}]")), (3, format!("[{bac},{personne}]")), (4, format!("[{vrai}]"))] {
            sqlx::query("INSERT INTO camera_passage(id, camera_id, quand, fichier, personnes, score, boites, genres) VALUES (?, 5, '2026-12-16 12:00:00', ?, 0, 0.5, ?, 'vehicule')")
                .bind(id)
                .bind(format!("2026-12-16/12000{id}-5.jpg"))
                .bind(boites)
                .execute(&state.pool)
                .await
                .unwrap();
        }
        for passage in [1, 3] {
            sqlx::query("INSERT INTO vehicule_vu(passage_id, indice, camera_id, empreinte) VALUES (?, 0, 5, '[]')").bind(passage).execute(&state.pool).await.unwrap();
        }
        let session = SessionData {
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
            module_equipements: true,
        };
        let formulaire = |t: &str| -> Form<HashMap<String, String>> { Form([("csrf_token".to_string(), "test".to_string()), ("type".to_string(), t.to_string())].into_iter().collect()) };
        nommer_vehicule(State(state.clone()), Extension(session.clone()), Path((1, 0)), formulaire("ignorer")).await.unwrap();
        let zones: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM camera_zone_ignoree").fetch_one(&state.pool).await.unwrap();
        assert_eq!(zones, 1);
        let restants: Vec<i64> = sqlx::query_scalar("SELECT id FROM camera_passage ORDER BY id").fetch_all(&state.pool).await.unwrap();
        assert_eq!(restants, vec![3, 4], "photos du bac seul effacées ; bac + personne et vrai véhicule gardés");
        let nomme: Option<String> = sqlx::query_scalar("SELECT type FROM vehicule_vu WHERE passage_id=1").fetch_one(&state.pool).await.unwrap();
        assert_eq!(nomme.as_deref(), Some("ignorer"), "l'exemple nommé survit à sa photo");
        let surveillees = cameras_surveillees(&state.pool).await;
        assert_eq!(surveillees[0].zones.len(), 1, "la détection connaît l'endroit");
        // Le même bac classé encore une fois : pas de deuxième endroit.
        nommer_vehicule(State(state.clone()), Extension(session.clone()), Path((3, 0)), formulaire("ignorer")).await.unwrap();
        let zones: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM camera_zone_ignoree").fetch_one(&state.pool).await.unwrap();
        assert_eq!(zones, 1);
        let Html(html) = passages(State(state.clone()), Extension(session.clone()), Query(HashMap::new())).await.unwrap();
        assert!(html.contains("Endroits ignorés") && html.contains("Ne plus ignorer"), "{html}");
        // « Ne plus ignorer » : la détection y reprend des photos.
        let id: i64 = sqlx::query_scalar("SELECT id FROM camera_zone_ignoree").fetch_one(&state.pool).await.unwrap();
        oublier_zone(State(state.clone()), Extension(session.clone()), Path(id), Form([("csrf_token".to_string(), "test".to_string())].into_iter().collect())).await.unwrap();
        assert!(cameras_surveillees(&state.pool).await[0].zones.is_empty());
        let nomme: Option<String> = sqlx::query_scalar("SELECT type FROM vehicule_vu WHERE passage_id=1").fetch_one(&state.pool).await.unwrap();
        assert_eq!(nomme, None);
        // À l'installation de la mise à jour, un objet déjà classé « À
        // ignorer » 3 fois au même endroit devient un endroit ignoré ; un
        // classement isolé, non.
        let ailleurs = r#"{"x":0.1,"y":0.1,"l":0.1,"h":0.1,"score":0.6,"genre":"vehicule","nom":"camion"}"#;
        for (id, boite) in [(5, bac2), (6, bac), (7, ailleurs)] {
            sqlx::query("INSERT INTO camera_passage(id, camera_id, quand, fichier, personnes, score, boites, genres) VALUES (?, 5, '2026-12-16 13:00:00', 'x.jpg', 0, 0.5, ?, 'vehicule')")
                .bind(id)
                .bind(format!("[{boite}]"))
                .execute(&state.pool)
                .await
                .unwrap();
            sqlx::query("INSERT INTO vehicule_vu(passage_id, indice, camera_id, empreinte, type) VALUES (?, 0, 5, '[]', 'ignorer')").bind(id).execute(&state.pool).await.unwrap();
        }
        sqlx::raw_sql("DROP TABLE camera_zone_ignoree").execute(&state.pool).await.unwrap();
        crate::db::zones_ignorees_camera(&state.pool).await.unwrap();
        let zones: Vec<(i64, i64)> = sqlx::query_as("SELECT passage_id, indice FROM camera_zone_ignoree").fetch_all(&state.pool).await.unwrap();
        assert_eq!(zones, vec![(3, 0)]);
    }

    #[test]
    fn un_vehicule_gare_ne_fait_pas_de_nouvelle_photo() {
        use crate::detection::{Boite, Genre};
        let camion = Boite { x: 0.5, y: 0.4, l: 0.3, h: 0.3, score: 0.9, genre: Genre::Vehicule, nom: "camion" };
        let bouge = Boite { x: 0.1, ..camion };
        let personne = Boite { genre: Genre::Personne, nom: "personne", ..camion };
        let t0 = Instant::now();
        let mut deja_la = Vec::new();
        assert!(nouveautes(&[camion], &deja_la), "arrivée du camion");
        retenir(&mut deja_la, &[camion], t0);
        assert!(!nouveautes(&[camion], &deja_la), "toujours garé au même endroit");
        assert!(nouveautes(&[bouge], &deja_la), "il a bougé");
        assert!(nouveautes(&[camion, personne], &deja_la), "une personne compte toujours");
        assert!(!nouveautes(&[], &deja_la));
        // La nuit, le détecteur perd le camion sur une image puis le retrouve :
        // pas de nouvelle photo.
        retenir(&mut deja_la, &[], t0 + StdDuration::from_secs(60));
        assert!(!nouveautes(&[camion], &deja_la), "camion perdu une fois, toujours connu");
        retenir(&mut deja_la, &[camion], t0 + StdDuration::from_secs(120));
        assert_eq!(deja_la.len(), 1, "pas de doublon");
        // Rien ne bouge pendant 3 heures (aucune analyse), puis quelqu'un
        // passe : le camion toujours garé ne refait pas de photo.
        let t3h = t0 + StdDuration::from_secs(3 * 3600);
        retenir(&mut deja_la, &[camion, personne], t3h);
        assert!(!nouveautes(&[camion], &deja_la), "garé depuis 3 h, toujours connu");
        // Il part : absent sur 8 analyses de suite, il est oublié et son
        // retour refait une photo.
        for i in 1..ANALYSES_AVANT_OUBLI {
            retenir(&mut deja_la, &[], t3h + StdDuration::from_secs(2 * u64::from(i)));
            assert_eq!(deja_la.len(), 1, "encore connu après {i} analyses sans lui");
        }
        retenir(&mut deja_la, &[], t3h + StdDuration::from_secs(20));
        assert!(deja_la.is_empty());
        assert!(nouveautes(&[camion], &deja_la), "retour après son départ");
        // Plus revu depuis 12 h : oublié quoi qu'il arrive.
        retenir(&mut deja_la, &[camion], t0);
        retenir(&mut deja_la, &[], t0 + OUBLI_DEJA_LA);
        assert!(deja_la.is_empty());
        let (_, resume) = boites_et_resume(Some(r#"[{"x":0,"y":0,"l":0.1,"h":0.1},{"x":0.5,"y":0,"l":0.1,"h":0.1}]"#));
        assert_eq!(resume, "2 personnes", "anciens passages sans genre");
    }

    #[test]
    fn hote_et_chemins_des_photos() {
        assert_eq!(hote("rtsp://192.168.1.104:554/h264Preview_01_sub").as_deref(), Some("192.168.1.104"));
        assert_eq!(hote("rtsp://admin:x@cam.local/flux").as_deref(), Some("cam.local"));
        assert_eq!(hote("pas une adresse"), None);
        let d = std::path::Path::new("/data/cameras");
        assert_eq!(chemin_photo(d, "2026-12-01/143200-4.jpg"), Some(d.join("2026-12-01/143200-4.jpg")));
        assert_eq!(chemin_photo(d, "../elevage.db"), None);
        assert_eq!(chemin_photo(d, "/etc/passwd"), None);
    }

    #[test]
    fn le_masque_retire_ce_qui_est_dans_les_cases() {
        use crate::detection::{Boite, Genre};
        let boite = |x, y, l, h| Boite { x, y, l, h, score: 0.7, genre: Genre::Personne, nom: "personne" };
        // Deux rectangles qui se chevauchent couvrent la moitié basse.
        let masque = masque_de("0,0.5,0.7,0.5;0.5,0.5,0.5,0.5");
        let dans_les_cases = boite(0.55, 0.6, 0.15, 0.3);
        let debout_devant = boite(0.2, 0.1, 0.15, 0.6);
        let mut objets = vec![dans_les_cases, debout_devant];
        sans_masque(&mut objets, &masque);
        assert_eq!(objets, vec![debout_devant], "un tiers dans le masque : gardée");
        sans_masque(&mut objets, &[]);
        assert_eq!(objets.len(), 1, "sans masque, rien n'est retiré");
    }

    #[test]
    fn heures_des_sms_avec_ou_sans_minuit() {
        let h = |h, m| chrono::NaiveTime::from_hms_opt(h, m, 0).unwrap();
        assert!(sms_permis(None, h(10, 0)), "sans heures : à toute heure");
        let nuit = Some((h(21, 0), h(6, 0)));
        assert!(sms_permis(nuit, h(21, 0)));
        assert!(sms_permis(nuit, h(2, 30)));
        assert!(!sms_permis(nuit, h(6, 0)));
        assert!(!sms_permis(nuit, h(10, 0)));
        let jour = Some((h(8, 0), h(18, 0)));
        assert!(sms_permis(jour, h(12, 0)));
        assert!(!sms_permis(jour, h(19, 0)));
        assert!(sms_permis(Some((h(0, 0), h(0, 0))), h(12, 0)));
    }

    #[test]
    fn trois_toiles_en_deux_heures_demandent_un_nettoyage() {
        let t0 = Instant::now();
        let mut reflets = Vec::new();
        assert!(!objectif_a_nettoyer(&mut reflets, 0, t0));
        assert!(!objectif_a_nettoyer(&mut reflets, 1, t0));
        assert!(!objectif_a_nettoyer(&mut reflets, 1, t0 + StdDuration::from_secs(600)));
        assert!(objectif_a_nettoyer(&mut reflets, 1, t0 + StdDuration::from_secs(1200)), "3e tache en 20 min");
        assert!(reflets.is_empty(), "le compte repart de zéro");
        // Taches trop espacées : pas d'alerte.
        assert!(!objectif_a_nettoyer(&mut reflets, 1, t0));
        assert!(!objectif_a_nettoyer(&mut reflets, 1, t0 + FENETRE_REFLETS));
        assert!(!objectif_a_nettoyer(&mut reflets, 1, t0 + FENETRE_REFLETS * 2));
    }

    #[tokio::test]
    async fn une_seule_tache_nettoyer_l_objectif_et_la_cloche_la_montre() {
        let state = crate::routes::documents::tests::state().await;
        let camera = Surveillee {
            id: 5,
            nom: "Hangar".into(),
            url: String::new(),
            identifiant: None,
            mot_de_passe: None,
            sms: false,
            sms_heures: None,
            genres: vec![],
            coupures: vec![],
            zones: vec![],
            masque: vec![],
        };
        demander_nettoyage(&state.pool, &camera).await.unwrap();
        demander_nettoyage(&state.pool, &camera).await.unwrap();
        let (n, titre, type_t): (i64, String, String) =
            sqlx::query_as("SELECT COUNT(*), MAX(titre), MAX(type) FROM tache WHERE fait=0").fetch_one(&state.pool).await.unwrap();
        assert_eq!(n, 1, "pas de doublon tant qu'elle n'est pas faite");
        assert_eq!(titre, "Nettoyer l’objectif de la caméra Hangar (n° 5)");
        assert_eq!(type_t, TYPE_TACHE_OBJECTIF);
        let alertes = crate::routes::farm_alerts(&state.pool).await.unwrap().to_string();
        assert!(alertes.contains("Objectif de caméra à nettoyer"), "{alertes}");
        sqlx::query("UPDATE tache SET fait=1").execute(&state.pool).await.unwrap();
        demander_nettoyage(&state.pool, &camera).await.unwrap();
        let ouvertes: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tache WHERE fait=0").fetch_one(&state.pool).await.unwrap();
        assert_eq!(ouvertes, 1, "une fois faite, une nouvelle toile refait une tâche");
    }

    #[tokio::test]
    async fn la_page_des_passages_montre_les_personnes_trouvees() {
        let state = crate::routes::documents::tests::state().await;
        sqlx::raw_sql(include_str!("../../migrations/0023_camera.sql")).execute(&state.pool).await.unwrap();
        crate::db::colonnes_detection_camera(&state.pool).await.unwrap();
        sqlx::raw_sql(include_str!("../../migrations/0035_camera_passage.sql")).execute(&state.pool).await.unwrap();
        sqlx::raw_sql(include_str!("../../migrations/0037_vehicule_vu.sql")).execute(&state.pool).await.unwrap();
        sqlx::raw_sql("ALTER TABLE camera_passage ADD COLUMN importee INTEGER NOT NULL DEFAULT 0").execute(&state.pool).await.unwrap();
        crate::db::colonne_genres_passage(&state.pool).await.unwrap();
        sqlx::query("INSERT INTO camera(id, nom, url, detection) VALUES (4, 'Ext Nord', 'rtsp://192.168.1.104/x', 1)").execute(&state.pool).await.unwrap();
        sqlx::query("INSERT INTO camera_passage(camera_id, quand, fichier, personnes, score, boites) VALUES (4, '2026-12-01 14:32:05', '2026-12-01/143205-4.jpg', 1, 0.87, '[{\"x\":0.25,\"y\":0.1,\"l\":0.1,\"h\":0.4,\"score\":0.87}]')")
            .execute(&state.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO camera_passage(camera_id, quand, fichier, personnes, score, boites, genres) VALUES (4, '2026-12-01 15:10:00', '2026-12-01/151000-4.jpg', 0, 0.9, '[{\"x\":0.5,\"y\":0.4,\"l\":0.3,\"h\":0.3,\"score\":0.9,\"genre\":\"vehicule\",\"nom\":\"camion\"},{\"x\":0.1,\"y\":0.6,\"l\":0.1,\"h\":0.1,\"score\":0.7,\"genre\":\"animal\",\"nom\":\"chien\"}]', 'animal,vehicule')")
            .execute(&state.pool)
            .await
            .unwrap();
        let session = SessionData {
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
            module_equipements: true,
        };
        let Html(html) = passages(State(state.clone()), Extension(session.clone()), Query(HashMap::new())).await.unwrap();
        assert!(html.contains("jour=2026-12-01"), "{html}");
        assert!(html.contains("/equipements/cameras/passage/1/photo"));
        assert!(html.contains("14:32"));
        assert!(html.contains("Ext Nord"));
        assert!(html.contains("left:25"), "boîte placée sur la photo");
        assert!(html.contains("1 camion · 1 chien"), "{html}");
        assert!(html.contains("cp-boite vehicule"));
        let filtre: HashMap<String, String> = [("genre".to_string(), "vehicule".to_string())].into_iter().collect();
        let Html(html) = passages(State(state.clone()), Extension(session.clone()), Query(filtre)).await.unwrap();
        assert!(html.contains("1 camion"));
        assert!(!html.contains("14:32"), "le passage de personne est filtré");
        let Html(html) = page(State(state.clone()), Extension(session.clone()), Query(HashMap::new())).await.unwrap();
        assert!(html.contains("⏸ Couper les détections"));
        assert!(html.contains("Détecter les personnes"));
        assert!(html.contains("Détecter les véhicules"));
        assert!(html.contains("cam-tuile"), "mur d'images");
        assert!(html.contains("Derniers passages"));
        // Plage de coupure enregistrée avec la caméra, puis coupure générale.
        let formulaire = |paires: &[(&str, &str)]| -> HashMap<String, String> { paires.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect() };
        enregistrer(State(state.clone()), Extension(session.clone()), Form(formulaire(&[("csrf_token", "test"), ("id", "4"), ("nom", "Ext Nord"), ("url", "rtsp://192.168.1.104/x"), ("actif", "on"), ("detection", "on"),
            ("coupure_0_debut", "22:00"), ("coupure_0_fin", "06:00"), ("coupure_0_jour_1", "on"), ("coupure_0_jour_2", "on"), ("coupure_0_jour_3", "on"), ("coupure_0_jour_4", "on"), ("coupure_0_jour_5", "on"),
            ("coupure_1_debut", "08:00"), ("coupure_1_fin", "12:00"), ("coupure_1_jour_6", "on"),
            ("coupure_2_debut", "10:00"), ("coupure_2_fin", "11:00"), ("sms_debut", "21:00"), ("sms_fin", "06:00"), ("masque", "0.1,0.2,0.3,0.4;n'importe quoi;2,0,1,1")])))
            .await
            .unwrap();
        let plages: Option<String> = sqlx::query_scalar("SELECT coupure_plages FROM camera WHERE id=4").fetch_one(&state.pool).await.unwrap();
        assert_eq!(plages.as_deref(), Some("12345 22:00-06:00;6 08:00-12:00"), "la plage sans jour cochée est ignorée");
        assert_eq!(cameras_surveillees(&state.pool).await[0].coupures, plages_de(plages.as_deref()));
        assert_eq!(cameras_surveillees(&state.pool).await[0].sms_heures, heure_valide(Some("21:00")).zip(heure_valide(Some("06:00"))));
        assert_eq!(cameras_surveillees(&state.pool).await[0].masque, vec![[0.1, 0.2, 0.3, 0.4]], "rectangles illisibles écartés");
        let Html(html) = page(State(state.clone()), Extension(session.clone()), Query(HashMap::new())).await.unwrap();
        assert!(html.contains(r#"name="sms_debut" value="21:00""#), "heures des SMS reprises sur la page");
        assert!(html.contains(r#"name="masque" value="0.100,0.200,0.300,0.400""#), "masque repris sur la page");
        pause(State(state.clone()), Extension(session.clone()), Form(formulaire(&[("csrf_token", "test"), ("couper", "1")]))).await.unwrap();
        assert!(pause_generale(&state.pool).await);
        let Html(html) = page(State(state.clone()), Extension(session.clone()), Query(HashMap::new())).await.unwrap();
        assert!(html.contains("Détections coupées"), "{html}");
        assert!(html.contains("▶ Reprendre les détections"));
        assert!(html.contains("lun. à ven. 22:00–06:00"), "{html}");
        assert!(html.contains("sam. 08:00–12:00"));
        pause(State(state.clone()), Extension(session), Form(formulaire(&[("csrf_token", "test"), ("couper", "0")]))).await.unwrap();
        assert!(!pause_generale(&state.pool).await);
        assert_eq!(quand_court("2026-12-01 14:32:05", "2026-12-01"), "aujourd’hui 14:32");
        assert_eq!(quand_court("2026-11-30 08:05:00", "2026-12-01"), "hier 08:05");
        assert_eq!(quand_court("2026-11-27 08:05:00", "2026-12-01"), "ven. 27/11 08:05");
        // 2026-12-04 est un vendredi, 2026-12-05 un samedi, 2026-12-07 un lundi.
        let q = |t: &str| chrono::NaiveDateTime::parse_from_str(t, "%Y-%m-%d %H:%M").unwrap();
        let coupe = |plages: &[Plage], t: &str| coupure_en_cours(plages, q(t)).is_some();
        let semaine = plages_de(Some("12345 07:00-19:00"));
        assert!(coupe(&semaine, "2026-12-04 07:00") && coupe(&semaine, "2026-12-04 12:30"));
        assert!(!coupe(&semaine, "2026-12-04 19:00") && !coupe(&semaine, "2026-12-04 03:00"));
        assert!(!coupe(&semaine, "2026-12-05 12:30"), "le samedi la détection reste active");
        let nuits = plages_de(Some("5 22:00-06:00"));
        assert!(coupe(&nuits, "2026-12-04 23:15") && coupe(&nuits, "2026-12-05 05:59"), "la nuit du vendredi au samedi");
        assert!(!coupe(&nuits, "2026-12-05 06:00") && !coupe(&nuits, "2026-12-04 05:00") && !coupe(&nuits, "2026-12-05 23:00"));
        assert!(plages_de(Some("1234567 08:00-08:00")).is_empty() && plages_de(Some(" 08:00-12:00")).is_empty() && plages_de(None).is_empty());
        let deux = plages_de(Some("12345 08:30-20:00;67 10:00-12:00"));
        assert!(coupe(&deux, "2026-12-07 09:00") && !coupe(&deux, "2026-12-05 09:00") && coupe(&deux, "2026-12-05 11:00"));
        assert_eq!(plages_texte(&deux).as_deref(), Some("12345 08:30-20:00;67 10:00-12:00"));
        assert_eq!(jours_texte(&[true; 7]), "tous les jours");
        assert_eq!(jours_texte(&[false, false, false, false, false, true, true]), "sam., dim.");
        assert_eq!(jours_texte(&[true, false, true, false, false, false, false]), "lun., mer.");
        assert_eq!(jour_et_heure("2026-12-02 11:41:47"), ("mer. 02/12/2026".to_string(), "11:41:47".to_string()));
    }

    #[test]
    fn l_adresse_complete_encode_les_caracteres_speciaux() {
        assert_eq!(
            url_complete("rtsp://192.168.1.2:554/x", Some("admin"), Some("p@ss:1")),
            "rtsp://admin:p%40ss%3A1@192.168.1.2:554/x"
        );
        assert_eq!(url_complete("rtsp://h/x", None, Some("p")), "rtsp://h/x");
    }
}
