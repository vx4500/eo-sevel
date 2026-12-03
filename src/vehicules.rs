//! Reconnaître les véhicules vus par les caméras (équarrissage, aliment,
//! ramassage des porcs…), entièrement sur place.
//!
//! Le détecteur (voir `detection`) dit seulement « camion » ou « voiture ».
//! Pour chaque véhicule trouvé, on calcule une empreinte : répartition des
//! couleurs, couleurs par zone, forme et place dans l'image. L'éleveur nomme
//! quelques véhicules sur la page Passages ; ils deviennent des exemples, et
//! chaque nouveau véhicule reçoit le type de l'exemple le plus proche s'il
//! est assez proche. La caméra ne bouge pas et ce sont toujours les mêmes
//! camions qui viennent : quelques exemples suffisent. Rien ne sort de
//! l'élevage.

use serde_json::Value;
use sqlx::SqlitePool;

/// Types proposés : code enregistré, nom affiché.
pub const TYPES: &[(&str, &str)] = &[
    ("equarrissage", "Équarrissage"),
    ("aliment", "Livraison d’aliment"),
    ("porcs", "Ramassage des porcs"),
    ("lisier", "Lisier"),
    ("tracteur", "Tracteur"),
    ("chargeuse", "Chargeuse"),
    ("voiture", "Voiture ou fourgon"),
    ("autre", "Autre"),
    ("ignorer", "À ignorer (toujours là)"),
];

pub fn nom_type(code: &str) -> Option<&'static str> {
    TYPES.iter().find(|(c, _)| *c == code).map(|(_, n)| *n)
}

/// Côté de l'imagette du véhicule.
const COTE: usize = 32;
const BACS_TEINTE: usize = 12;
const BACS_GRIS: usize = 4;
const GRILLE: usize = 4;
/// Longueur d'une empreinte : couleurs, couleurs par zone, forme et place.
pub const TAILLE: usize = BACS_TEINTE + BACS_GRIS + GRILLE * GRILLE * 3 + 4;
/// Au-delà, le véhicule ne ressemble à aucun exemple : type inconnu.
pub const SEUIL: f32 = 0.6;
/// Pénalité quand l'exemple vient d'une autre caméra (autre angle).
const AUTRE_CAMERA: f32 = 0.5;

/// Boîte d'un véhicule, en fractions de l'image (coin haut gauche).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cadre {
    pub x: f32,
    pub y: f32,
    pub l: f32,
    pub h: f32,
}

/// Véhicules d'une liste de boîtes (camera_passage.boites) : (indice, cadre).
pub fn vehicules_des_boites(boites: &str) -> Vec<(usize, Cadre)> {
    let liste: Vec<Value> = serde_json::from_str(boites).unwrap_or_default();
    liste
        .iter()
        .enumerate()
        .filter(|(_, b)| b.get("genre").and_then(Value::as_str) == Some("vehicule"))
        .filter_map(|(i, b)| {
            let v = |k: &str| b.get(k).and_then(Value::as_f64).map(|v| v as f32);
            Some((i, Cadre { x: v("x")?, y: v("y")?, l: v("l")?, h: v("h")? }))
        })
        .collect()
}

/// Empreinte d'une imagette RGB COTE × COTE et de son cadre.
pub fn empreinte_rgb(rgb: &[u8], cadre: Cadre) -> Vec<f32> {
    let mut teintes = [0f32; BACS_TEINTE];
    let mut gris = [0f32; BACS_GRIS];
    let mut zones = [[0f32; 3]; GRILLE * GRILLE];
    let mut comptes = [0f32; GRILLE * GRILLE];
    for y in 0..COTE {
        for x in 0..COTE {
            let i = (y * COTE + x) * 3;
            let (r, g, b) = (rgb[i] as f32 / 255.0, rgb[i + 1] as f32 / 255.0, rgb[i + 2] as f32 / 255.0);
            let max = r.max(g).max(b);
            let min = r.min(g).min(b);
            let s = if max > 0.0 { (max - min) / max } else { 0.0 };
            if s > 0.25 && max > 0.2 {
                let d = max - min;
                let h = if max == r {
                    ((g - b) / d).rem_euclid(6.0)
                } else if max == g {
                    (b - r) / d + 2.0
                } else {
                    (r - g) / d + 4.0
                } / 6.0;
                // Décalé d'un demi-bac : le rouge (autour de 0°) tombe dans
                // un seul bac au lieu de se partager entre le premier et le dernier.
                let h = (h + 0.5 / BACS_TEINTE as f32).rem_euclid(1.0);
                teintes[((h * BACS_TEINTE as f32) as usize).min(BACS_TEINTE - 1)] += 1.0;
            } else {
                gris[((max * BACS_GRIS as f32) as usize).min(BACS_GRIS - 1)] += 1.0;
            }
            let z = (y * GRILLE / COTE) * GRILLE + x * GRILLE / COTE;
            zones[z][0] += r;
            zones[z][1] += g;
            zones[z][2] += b;
            comptes[z] += 1.0;
        }
    }
    let total = (COTE * COTE) as f32;
    let mut e: Vec<f32> = teintes.iter().chain(gris.iter()).map(|v| v / total).collect();
    for (z, c) in zones.iter().zip(comptes) {
        let k = 1.0 / c.max(1.0);
        e.extend([z[0] * k, z[1] * k, z[2] * k]);
    }
    e.extend([cadre.x + cadre.l / 2.0, cadre.y + cadre.h / 2.0, cadre.l, cadre.h]);
    e
}

/// Écart entre deux empreintes (0 : identiques). Couleurs (0 à 2), couleurs
/// par zone (0 à 2) et forme et place (en fractions de l'image).
pub fn distance(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != TAILLE || b.len() != TAILLE {
        return f32::INFINITY;
    }
    let couleurs = BACS_TEINTE + BACS_GRIS;
    let zones = couleurs + GRILLE * GRILLE * 3;
    let l1 = |r: std::ops::Range<usize>| r.map(|i| (a[i] - b[i]).abs()).sum::<f32>();
    let histogramme = l1(0..couleurs);
    let disposition = l1(couleurs..zones) / (GRILLE * GRILLE * 3) as f32 * 2.0;
    let place = l1(zones..TAILLE);
    histogramme + disposition + place
}

/// Un exemple nommé par l'éleveur.
#[derive(Debug, Clone)]
pub struct Exemple {
    pub camera_id: i64,
    pub empreinte: Vec<f32>,
    pub type_code: String,
}

/// Type proposé pour une empreinte : celui de l'exemple le plus proche, s'il
/// est assez proche, avec l'écart.
pub fn proposer(exemples: &[Exemple], camera_id: i64, empreinte: &[f32]) -> Option<(String, f32)> {
    exemples
        .iter()
        .map(|x| {
            let d = distance(&x.empreinte, empreinte) + if x.camera_id == camera_id { 0.0 } else { AUTRE_CAMERA };
            (x, d)
        })
        .filter(|(_, d)| *d < SEUIL)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(x, d)| (x.type_code.clone(), d))
}

/// Découpe le véhicule dans la photo et le réduit en imagette RGB.
pub async fn imagette(jpeg: &[u8], cadre: Cadre) -> Result<Vec<u8>, String> {
    let borne = |v: f32| v.clamp(0.0, 1.0);
    let (x, y) = (borne(cadre.x), borne(cadre.y));
    let (l, h) = (borne(cadre.l).min(1.0 - x).max(0.01), borne(cadre.h).min(1.0 - y).max(0.01));
    let filtre = format!("crop=iw*{l:.4}:ih*{h:.4}:iw*{x:.4}:ih*{y:.4},scale={COTE}:{COTE}");
    let rgb = crate::detection::ffmpeg(
        &["-f", "image2pipe", "-c:v", "mjpeg", "-i", "pipe:0", "-vf", &filtre, "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgb24", "pipe:1"],
        jpeg.to_vec(),
    )
    .await?;
    if rgb.len() != COTE * COTE * 3 {
        return Err(format!("imagette mal convertie ({} octets)", rgb.len()));
    }
    Ok(rgb)
}

/// Calcule et enregistre les empreintes des véhicules d'un passage qui n'en
/// ont pas encore.
pub async fn completer_passage(
    pool: &SqlitePool,
    passage_id: i64,
    camera_id: i64,
    jpeg: &[u8],
    boites: &str,
) -> Result<usize, String> {
    let mut faits = 0;
    for (indice, cadre) in vehicules_des_boites(boites) {
        let deja: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM vehicule_vu WHERE passage_id=? AND indice=?")
            .bind(passage_id)
            .bind(indice as i64)
            .fetch_one(pool)
            .await
            .map_err(|e| e.to_string())?;
        if deja > 0 {
            continue;
        }
        let rgb = imagette(jpeg, cadre).await?;
        let e = empreinte_rgb(&rgb, cadre);
        sqlx::query("INSERT OR IGNORE INTO vehicule_vu(passage_id, indice, camera_id, empreinte) VALUES (?,?,?,?)")
            .bind(passage_id)
            .bind(indice as i64)
            .bind(camera_id)
            .bind(serde_json::to_string(&e).unwrap_or_default())
            .execute(pool)
            .await
            .map_err(|e| e.to_string())?;
        faits += 1;
    }
    Ok(faits)
}

/// Exemples nommés par l'éleveur.
pub async fn exemples(pool: &SqlitePool) -> Vec<Exemple> {
    let lignes: Vec<(i64, String, String)> =
        sqlx::query_as("SELECT camera_id, empreinte, type FROM vehicule_vu WHERE type IS NOT NULL")
            .fetch_all(pool)
            .await
            .unwrap_or_default();
    lignes
        .into_iter()
        .filter_map(|(camera_id, e, type_code)| {
            let empreinte: Vec<f32> = serde_json::from_str(&e).ok()?;
            Some(Exemple { camera_id, empreinte, type_code })
        })
        .collect()
}

/// Une visite : véhicules du même type vus à moins de `ECART_VISITE_MIN`
/// minutes d'écart.
pub const ECART_VISITE_MIN: i64 = 20;

#[derive(Debug, Clone, PartialEq)]
pub struct Visite {
    pub type_code: Option<String>,
    pub debut: String,
    pub fin: String,
    pub photos: usize,
    pub confirmee: bool,
}

/// Regroupe des véhicules (heure « AAAA-MM-JJ HH:MM:SS », type, confirmé),
/// triés par heure, en visites. Les véhicules « à ignorer » n'en forment pas.
pub fn visites(vus: &[(String, Option<String>, bool)]) -> Vec<Visite> {
    let minutes = |q: &str| {
        chrono::NaiveDateTime::parse_from_str(q, "%Y-%m-%d %H:%M:%S").map(|t| t.and_utc().timestamp() / 60).unwrap_or(0)
    };
    let mut liste: Vec<Visite> = Vec::new();
    let mut derniere_photo: Vec<String> = Vec::new();
    for (quand, type_code, confirme) in vus {
        if type_code.as_deref() == Some("ignorer") {
            continue;
        }
        let suite = liste.iter().rposition(|v| v.type_code == *type_code && minutes(quand) - minutes(&v.fin) <= ECART_VISITE_MIN);
        match suite {
            Some(i) => {
                let v = &mut liste[i];
                if derniere_photo[i] != *quand {
                    v.photos += 1;
                    derniere_photo[i] = quand.clone();
                }
                v.fin = quand.clone();
                v.confirmee |= *confirme;
            }
            None => {
                liste.push(Visite { type_code: type_code.clone(), debut: quand.clone(), fin: quand.clone(), photos: 1, confirmee: *confirme });
                derniere_photo.push(quand.clone());
            }
        }
    }
    liste
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unie(r: u8, g: u8, b: u8) -> Vec<u8> {
        [r, g, b].repeat(COTE * COTE)
    }
    const CADRE: Cadre = Cadre { x: 0.1, y: 0.2, l: 0.2, h: 0.15 };

    #[test]
    fn empreinte_de_la_bonne_taille_et_proche_d_elle_meme() {
        let e = empreinte_rgb(&unie(200, 30, 30), CADRE);
        assert_eq!(e.len(), TAILLE);
        assert!(distance(&e, &e) < 1e-6);
        // Toute la surface est rouge vif : un seul bac de teinte plein.
        assert!((e[0] - 1.0).abs() < 1e-6, "{:?}", &e[..12]);
    }

    #[test]
    fn un_camion_rouge_ressemble_a_l_exemple_rouge_pas_au_gris() {
        let rouge = Exemple { camera_id: 5, empreinte: empreinte_rgb(&unie(190, 40, 35), CADRE), type_code: "equarrissage".into() };
        let gris = Exemple { camera_id: 5, empreinte: empreinte_rgb(&unie(150, 150, 155), CADRE), type_code: "aliment".into() };
        let exemples = vec![rouge, gris];
        let un_peu_ailleurs = Cadre { x: 0.13, ..CADRE };
        let (type_code, _) = proposer(&exemples, 5, &empreinte_rgb(&unie(200, 35, 40), un_peu_ailleurs)).expect("proche");
        assert_eq!(type_code, "equarrissage");
        let (type_code, _) = proposer(&exemples, 5, &empreinte_rgb(&unie(140, 140, 140), un_peu_ailleurs)).expect("proche");
        assert_eq!(type_code, "aliment");
        // Vert vif, grand et ailleurs : rien de connu.
        let inconnu = empreinte_rgb(&unie(20, 200, 40), Cadre { x: 0.7, y: 0.6, l: 0.3, h: 0.4 });
        assert_eq!(proposer(&exemples, 5, &inconnu), None);
        assert_eq!(proposer(&[], 5, &inconnu), None);
    }

    #[test]
    fn seuls_les_vehicules_des_boites_sont_gardes() {
        let boites = r#"[{"genre":"personne","x":0.1,"y":0.1,"l":0.1,"h":0.3},{"genre":"vehicule","nom":"camion","x":0.14,"y":0.17,"l":0.1,"h":0.15}]"#;
        let v = vehicules_des_boites(boites);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].0, 1);
        assert!(vehicules_des_boites("pas du json").is_empty());
    }

    /// Essai sur les vraies photos (copie de la base) : chaque véhicule
    /// reçoit le type de l'exemple le plus proche pris hors de sa visite.
    /// EO_VEHICULES_BASE=copie.db EO_VEHICULES_PHOTOS=/var/lib/eo-sevel/cameras
    #[tokio::test]
    #[ignore]
    async fn essai_sur_les_vraies_photos() {
        let (Ok(base), Ok(photos)) = (std::env::var("EO_VEHICULES_BASE"), std::env::var("EO_VEHICULES_PHOTOS")) else { return };
        let pool = SqlitePool::connect(&format!("sqlite:{base}?mode=ro")).await.unwrap();
        let lignes: Vec<(i64, i64, String, String, String)> = sqlx::query_as(
            "SELECT id, camera_id, quand, fichier, boites FROM camera_passage WHERE genres LIKE '%vehicule%' ORDER BY quand",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        // (id, caméra, minute, cadre, nom du détecteur, empreinte)
        let mut vus = Vec::new();
        for (id, camera, quand, fichier, boites) in lignes {
            let jpeg = std::fs::read(format!("{photos}/{fichier}")).unwrap();
            let noms: Vec<Value> = serde_json::from_str(&boites).unwrap();
            for (i, cadre) in vehicules_des_boites(&boites) {
                let e = empreinte_rgb(&imagette(&jpeg, cadre).await.unwrap(), cadre);
                let minute = chrono::NaiveDateTime::parse_from_str(&quand, "%Y-%m-%d %H:%M:%S").unwrap().and_utc().timestamp() / 60;
                vus.push((id, camera, minute, cadre, noms[i]["nom"].as_str().unwrap_or("").to_string(), e));
            }
        }
        for (id, camera, minute, cadre, nom, e) in &vus {
            let autres: Vec<Exemple> = vus
                .iter()
                .filter(|v| v.1 != *camera || (v.2 - minute).abs() > ECART_VISITE_MIN)
                .map(|v| Exemple { camera_id: v.1, empreinte: v.5.clone(), type_code: format!("#{} {} ({:.2},{:.2})", v.0, v.4, v.3.x, v.3.y) })
                .collect();
            let proche = proposer(&autres, *camera, e);
            println!("#{id} cam{camera} {nom} ({:.2},{:.2},{:.2},{:.2}) → {proche:?}", cadre.x, cadre.y, cadre.l, cadre.h);
        }
    }

    #[test]
    fn les_photos_proches_du_meme_type_font_une_visite() {
        let p = |q: &str, t: Option<&str>, c: bool| (format!("2026-12-03 {q}"), t.map(str::to_string), c);
        let vus = vec![
            p("08:40:00", Some("ignorer"), true),
            p("12:59:48", Some("equarrissage"), true),
            p("13:01:48", Some("equarrissage"), false),
            p("13:01:48", None, false),
            p("13:04:48", Some("equarrissage"), false),
            p("15:30:00", Some("equarrissage"), false),
        ];
        let v = visites(&vus);
        assert_eq!(v.len(), 3, "{v:?}");
        assert_eq!(v[0].type_code.as_deref(), Some("equarrissage"));
        assert_eq!((v[0].debut.as_str(), v[0].fin.as_str(), v[0].photos, v[0].confirmee), ("2026-12-03 12:59:48", "2026-12-03 13:04:48", 3, true));
        assert_eq!(v[1].type_code, None);
        assert_eq!(v[2].debut, "2026-12-03 15:30:00");
        assert!(!v[2].confirmee);
    }
}
