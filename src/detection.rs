//! Détection de personnes, de véhicules et d'animaux sur une photo de caméra.
//!
//! Modèle YOLOX-Nano (Megvii, licence Apache-2.0, version 0.1.1rc0, voir
//! resources/modeles/LISEZMOI.md), inclus dans le binaire et exécuté par
//! tract, en Rust pur : rien à installer sur le serveur. Une image de
//! 416 × 416 prend environ 40 ms sur un cœur ; le modèle n'est chargé
//! (0,4 s) qu'à la première analyse.
//!
//! L'image est mise au format du modèle par ffmpeg (déjà utilisé pour les
//! caméras) : réduite sans déformation, calée en haut à gauche, bords gris
//! 114, couleurs BGR de 0 à 255, sans normalisation (format des modèles
//! YOLOX publiés depuis la 0.1.1).

use std::sync::{Arc, OnceLock};
use tract_onnx::prelude::*;

const MODELE: &[u8] = include_bytes!("../resources/modeles/yolox_nano.onnx");
/// Côté de l'image d'entrée du modèle.
pub const COTE: usize = 416;
/// Score (objet × classe) à partir duquel on retient un objet.
pub const SEUIL: f32 = 0.5;
/// Nombre de valeurs par case de sortie : 4 coordonnées, objet, 80 classes.
const LARGEUR_SORTIE: usize = 85;

/// Famille d'objet suivie par les caméras.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Genre {
    Personne,
    Vehicule,
    Animal,
}

impl Genre {
    /// Nom enregistré en base et utilisé dans les pages.
    pub fn code(self) -> &'static str {
        match self {
            Genre::Personne => "personne",
            Genre::Vehicule => "vehicule",
            Genre::Animal => "animal",
        }
    }
}

/// Classes COCO retenues, avec leur nom. Les autres (train, bateau, avion,
/// objets…) sont ignorées : un container vert passe parfois pour un train.
/// Le modèle ne connaît ni les porcs, ni le renard, le chevreuil ou le
/// sanglier.
const CLASSES: &[(usize, Genre, &str)] = &[
    (0, Genre::Personne, "personne"),
    (1, Genre::Vehicule, "vélo"),
    (2, Genre::Vehicule, "voiture"),
    (3, Genre::Vehicule, "moto"),
    (5, Genre::Vehicule, "bus"),
    (7, Genre::Vehicule, "camion"),
    (14, Genre::Animal, "oiseau"),
    (15, Genre::Animal, "chat"),
    (16, Genre::Animal, "chien"),
    (17, Genre::Animal, "cheval"),
    (18, Genre::Animal, "mouton"),
    (19, Genre::Animal, "vache"),
];

/// Un objet trouvé, en fractions de l'image d'origine (0 à 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Boite {
    pub x: f32,
    pub y: f32,
    pub l: f32,
    pub h: f32,
    pub score: f32,
    pub genre: Genre,
    pub nom: &'static str,
}

/// Part de la surface commune entre deux boîtes (0 : disjointes, 1 : identiques).
pub fn recouvrement(a: &Boite, b: &Boite) -> f32 {
    let l = ((a.x + a.l).min(b.x + b.l) - a.x.max(b.x)).max(0.0);
    let h = ((a.y + a.h).min(b.y + b.h) - a.y.max(b.y)).max(0.0);
    let commun = l * h;
    let total = a.l * a.h + b.l * b.h - commun;
    if total > 0.0 { commun / total } else { 0.0 }
}

type Modele = Arc<TypedRunnableModel>;
static CHARGE: OnceLock<Result<Modele, String>> = OnceLock::new();

fn modele() -> Result<Modele, String> {
    CHARGE
        .get_or_init(|| {
            tract_onnx::onnx()
                .model_for_read(&mut std::io::Cursor::new(MODELE))
                .and_then(|m| m.into_optimized())
                .and_then(|m| m.into_runnable())
                .map_err(|e| format!("modèle de détection illisible : {e}"))
        })
        .clone()
}

/// Largeur et hauteur d'un JPEG, lues dans son en-tête (segment SOF).
pub fn taille_jpeg(jpeg: &[u8]) -> Option<(u32, u32)> {
    if jpeg.get(..2)? != [0xFF, 0xD8] {
        return None;
    }
    let mut i = 2;
    while i + 4 <= jpeg.len() {
        if jpeg[i] != 0xFF {
            return None;
        }
        let marqueur = jpeg[i + 1];
        if marqueur == 0xFF {
            i += 1;
            continue;
        }
        let longueur = u16::from_be_bytes([jpeg[i + 2], jpeg[i + 3]]) as usize;
        // SOF0 à SOF15, sauf DHT (C4), JPG (C8) et DAC (CC).
        if (0xC0..=0xCF).contains(&marqueur) && ![0xC4, 0xC8, 0xCC].contains(&marqueur) {
            let h = u16::from_be_bytes([*jpeg.get(i + 5)?, *jpeg.get(i + 6)?]) as u32;
            let l = u16::from_be_bytes([*jpeg.get(i + 7)?, *jpeg.get(i + 8)?]) as u32;
            return (l > 0 && h > 0).then_some((l, h));
        }
        i += 2 + longueur;
    }
    None
}

/// Lance ffmpeg sur `entree` (envoyée sur son entrée standard) et renvoie
/// sa sortie standard.
pub async fn ffmpeg(arguments: &[&str], entree: Vec<u8>) -> Result<Vec<u8>, String> {
    use tokio::io::AsyncWriteExt;
    let mut enfant = tokio::process::Command::new("ffmpeg")
        .args(["-loglevel", "error", "-nostdin"])
        .args(arguments)
        .kill_on_drop(true)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("ffmpeg ne démarre pas : {e}"))?;
    let mut stdin = enfant.stdin.take().ok_or("ffmpeg sans entrée")?;
    // Écrire pendant que ffmpeg lit, sinon les deux tuyaux se bloquent.
    let ecriture = tokio::spawn(async move {
        let _ = stdin.write_all(&entree).await;
    });
    let sortie = tokio::time::timeout(std::time::Duration::from_secs(20), enfant.wait_with_output())
        .await
        .map_err(|_| "ffmpeg trop long".to_string())?
        .map_err(|e| format!("ffmpeg : {e}"))?;
    let _ = ecriture.await;
    if !sortie.status.success() || sortie.stdout.is_empty() {
        return Err(String::from_utf8_lossy(&sortie.stderr).lines().last().unwrap_or("ffmpeg sans sortie").to_string());
    }
    Ok(sortie.stdout)
}

/// Personnes, véhicules et animaux visibles sur une photo JPEG, du plus sûr
/// au moins sûr.
pub async fn objets(jpeg: &[u8]) -> Result<Vec<Boite>, String> {
    Ok(objets_et_nuit(jpeg).await?.0)
}

/// Comme `objets`, et dit en plus si la photo est une image de nuit
/// (infrarouge, en noir et blanc).
pub async fn objets_et_nuit(jpeg: &[u8]) -> Result<(Vec<Boite>, bool), String> {
    let (largeur, hauteur) = taille_jpeg(jpeg).ok_or("photo illisible (pas un JPEG)")?;
    let filtre = format!(
        "scale={COTE}:{COTE}:force_original_aspect_ratio=decrease,pad={COTE}:{COTE}:0:0:color=0x727272"
    );
    let bgr = ffmpeg(
        &["-f", "image2pipe", "-c:v", "mjpeg", "-i", "pipe:0", "-vf", &filtre, "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "bgr24", "pipe:1"],
        jpeg.to_vec(),
    )
    .await?;
    if bgr.len() != COTE * COTE * 3 {
        return Err(format!("image mal convertie ({} octets)", bgr.len()));
    }
    tokio::task::spawn_blocking(move || Ok((analyser(&bgr, largeur, hauteur)?, image_de_nuit(&bgr))))
        .await
        .map_err(|e| format!("analyse interrompue : {e}"))?
}

/// Image infrarouge de nuit : en noir et blanc, les trois couleurs de chaque
/// pixel sont presque égales (écart moyen sous 6 sur 255).
pub fn image_de_nuit(bgr: &[u8]) -> bool {
    let pixels = bgr.len() / 3;
    if pixels == 0 {
        return false;
    }
    let ecart: u64 = bgr
        .chunks_exact(3)
        .map(|p| (p.iter().max().unwrap_or(&0) - p.iter().min().unwrap_or(&0)) as u64)
        .sum();
    ecart < 6 * pixels as u64
}

/// La nuit, l'infrarouge éclaire tout ce qui est collé à l'objectif (toile
/// d'araignée, insecte, goutte d'eau) : une tache floue qui part du haut de
/// l'image passe pour une personne ou une voiture. Sur une caméra
/// extérieure, on ignore donc la nuit tout objet qui touche le bord haut.
pub fn sans_reflets_de_nuit(objets: &mut Vec<Boite>, nuit: bool) {
    if nuit {
        objets.retain(|o| o.y >= BORD_HAUT);
    }
}

/// Un objet dont le haut est à moins de 2 % du haut de l'image « touche le
/// bord haut ».
const BORD_HAUT: f32 = 0.02;

/// Passe l'image BGR 416 × 416 dans le modèle.
pub fn analyser(bgr: &[u8], largeur: u32, hauteur: u32) -> Result<Vec<Boite>, String> {
    let modele = modele()?;
    let entree: Tensor =
        tract_ndarray::Array4::from_shape_fn((1, 3, COTE, COTE), |(_, c, y, x)| bgr[(y * COTE + x) * 3 + c] as f32).into();
    let sortie = modele.run(tvec!(entree.into())).map_err(|e| format!("analyse impossible : {e}"))?;
    let vue = sortie[0].to_plain_array_view::<f32>().map_err(|e| format!("sortie du modèle : {e}"))?;
    let valeurs = vue.as_slice().ok_or("sortie du modèle non contiguë")?;
    Ok(decoder(valeurs, largeur, hauteur))
}

/// Décode la sortie brute de YOLOX (cases de 8, 16 et 32 pixels) : chaque
/// case garde sa classe la plus probable, retenue seulement si elle est dans
/// `CLASSES` ; puis les doublons qui se recouvrent sont retirés.
pub fn decoder(valeurs: &[f32], largeur: u32, hauteur: u32) -> Vec<Boite> {
    let echelle = (COTE as f32 / largeur as f32).min(COTE as f32 / hauteur as f32);
    let (lo, ho) = (largeur as f32 * echelle, hauteur as f32 * echelle);
    let mut trouvees = Vec::new();
    let mut i = 0;
    for pas in [8usize, 16, 32] {
        let n = COTE / pas;
        for gy in 0..n {
            for gx in 0..n {
                let Some(r) = valeurs.get(i * LARGEUR_SORTIE..(i + 1) * LARGEUR_SORTIE) else {
                    return nms(trouvees);
                };
                i += 1;
                let (classe, probabilite) =
                    r[5..].iter().enumerate().fold((0, f32::MIN), |m, (k, v)| if *v > m.1 { (k, *v) } else { m });
                let score = r[4] * probabilite;
                if score < SEUIL {
                    continue;
                }
                let Some(&(_, genre, nom)) = CLASSES.iter().find(|(c, _, _)| *c == classe) else {
                    continue;
                };
                let p = pas as f32;
                let (cx, cy) = ((r[0] + gx as f32) * p, (r[1] + gy as f32) * p);
                let (l, h) = (r[2].exp() * p, r[3].exp() * p);
                let x0 = ((cx - l / 2.0).max(0.0) / lo).min(1.0);
                let y0 = ((cy - h / 2.0).max(0.0) / ho).min(1.0);
                let x1 = ((cx + l / 2.0) / lo).clamp(0.0, 1.0);
                let y1 = ((cy + h / 2.0) / ho).clamp(0.0, 1.0);
                if x1 > x0 && y1 > y0 {
                    trouvees.push(Boite { x: x0, y: y0, l: x1 - x0, h: y1 - y0, score, genre, nom });
                }
            }
        }
    }
    nms(trouvees)
}

/// Garde la boîte la plus sûre de chaque groupe de même famille qui se
/// recouvre à plus de 45 %.
fn nms(mut boites: Vec<Boite>) -> Vec<Boite> {
    boites.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut gardees: Vec<Boite> = Vec::new();
    for b in boites {
        if gardees.iter().all(|g| g.genre != b.genre || recouvrement(g, &b) < 0.45) {
            gardees.push(b);
        }
    }
    gardees
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_nuit_une_tache_en_haut_de_l_image_est_ignoree() {
        let gris = vec![80u8; 30];
        let couleur: Vec<u8> = [10u8, 90, 160].repeat(10);
        assert!(image_de_nuit(&gris));
        assert!(!image_de_nuit(&couleur));
        let tache = Boite { x: 0.0, y: 0.005, l: 0.3, h: 0.96, score: 0.55, genre: Genre::Personne, nom: "personne" };
        let vraie = Boite { x: 0.3, y: 0.33, l: 0.05, h: 0.19, score: 0.6, genre: Genre::Personne, nom: "personne" };
        let mut objets = vec![tache, vraie];
        sans_reflets_de_nuit(&mut objets, false);
        assert_eq!(objets.len(), 2, "le jour, rien n'est retiré");
        sans_reflets_de_nuit(&mut objets, true);
        assert_eq!(objets, vec![vraie], "la nuit, la tache collée en haut est retirée");
    }

    #[test]
    fn taille_lue_dans_l_entete_jpeg() {
        // SOI, APP0 de 16 octets, SOF0 : 1920 de haut, 2560 de large.
        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
        jpeg.extend([0u8; 14]);
        jpeg.extend([0xFF, 0xC0, 0x00, 0x11, 0x08, 0x07, 0x80, 0x0A, 0x00]);
        assert_eq!(taille_jpeg(&jpeg), Some((2560, 1920)));
        assert_eq!(taille_jpeg(b"pas une image"), None);
    }

    #[test]
    fn sortie_decodee_en_fractions_de_l_image_d_origine() {
        let cases = (52 * 52 + 26 * 26 + 13 * 13) * LARGEUR_SORTIE;
        let mut sortie = vec![0f32; cases];
        // Case de 8 px n° (10, 20) : centre (84, 164), 32 × 64 px, sûre à 81 %.
        let i = (20 * 52 + 10) * LARGEUR_SORTIE;
        sortie[i..i + 6].copy_from_slice(&[0.5, 0.5, 4f32.ln(), 8f32.ln(), 0.9, 0.9]);
        // Doublon un peu décalé, moins sûr : retiré.
        let j = (20 * 52 + 11) * LARGEUR_SORTIE;
        sortie[j..j + 6].copy_from_slice(&[-0.4, 0.5, 4f32.ln(), 8f32.ln(), 0.8, 0.8]);
        // Chien bien visible au même endroit : gardé, à part (autre famille).
        let k = (20 * 52 + 12) * LARGEUR_SORTIE;
        sortie[k..k + 4].copy_from_slice(&[0.5, 0.5, 4f32.ln(), 8f32.ln()]);
        sortie[k + 4] = 0.8;
        sortie[k + 5 + 16] = 0.8;
        // Container pris pour un train : classe ignorée, et pas repris comme
        // camion même si « camion » arrive en deuxième.
        let m = (30 * 52 + 30) * LARGEUR_SORTIE;
        sortie[m..m + 4].copy_from_slice(&[0.5, 0.5, 1.0, 1.0]);
        sortie[m + 4] = 0.95;
        sortie[m + 5 + 6] = 0.9;
        sortie[m + 5 + 7] = 0.7;
        // Image d'origine 640 × 480 : réduite à 416 × 312.
        let boites = decoder(&sortie, 640, 480);
        assert_eq!(boites.len(), 2, "{boites:?}");
        assert_eq!((boites[1].genre, boites[1].nom), (Genre::Animal, "chien"));
        let b = boites[0];
        assert_eq!((b.genre, b.nom), (Genre::Personne, "personne"));
        assert!((b.score - 0.81).abs() < 1e-4);
        assert!((b.x - 68.0 / 416.0).abs() < 1e-4, "{b:?}");
        assert!((b.y - 132.0 / 312.0).abs() < 1e-4, "{b:?}");
        assert!((b.l - 32.0 / 416.0).abs() < 1e-4, "{b:?}");
        assert!((b.h - 64.0 / 312.0).abs() < 1e-4, "{b:?}");
    }

    #[test]
    fn le_modele_se_charge_et_ne_voit_personne_sur_une_image_grise() {
        let gris = vec![114u8; COTE * COTE * 3];
        assert_eq!(analyser(&gris, 640, 480).unwrap(), vec![]);
    }
}
