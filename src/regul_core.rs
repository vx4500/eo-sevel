//! Noyau de calcul de la régulation de ventilation.
//!
//! Ce fichier ne dépend de rien : ni base de données, ni réseau, ni async. Il
//! est compilé à la fois dans l'application et dans le démon `eo-regul`, ce qui
//! garantit que les deux affichent et appliquent exactement le même calcul.
//!
//! Règle de conception à ne pas transgresser : le calcul qui décide du
//! pourcentage envoyé au variateur reste une fonction pure, bornée, lisible et
//! testable. Toute « intelligence » (apprentissage, comparaison entre salles,
//! corrélations avec les performances) se place *autour* de cette fonction,
//! pour produire des consignes ou lever des alertes — jamais à l'intérieur.

// Ce fichier est compilé dans deux binaires qui n'en utilisent pas les mêmes
// parties : l'application n'a besoin que de l'interpolation de consigne, le
// démon se sert de tout. Sans cette autorisation, le code inutilisé côté
// application ferait échouer `cargo clippy -- -D warnings`.
#![allow(dead_code)]

/// Un point de courbe : à `jour` jours de présence de la bande dans la salle,
/// la consigne vaut `t_cible`, avec éventuellement des bornes de ventilation
/// propres à ce stade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointCourbe {
    pub jour: i64,
    pub t_cible: f64,
    pub ventil_min: Option<f64>,
    pub ventil_max: Option<f64>,
}

/// Consigne issue d'une courbe, éventuellement assortie de bornes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Consigne {
    pub t_cible: f64,
    pub ventil_min: Option<f64>,
    pub ventil_max: Option<f64>,
}

/// Réglages de régulation d'une salle, tels que stockés dans `ambiance_salle`.
#[derive(Clone, Debug)]
pub struct Reglages {
    pub plage: f64,
    pub ventil_min: f64,
    pub ventil_max: f64,
    pub hygro_cible: Option<f64>,
    pub hygro_influence: f64,
    pub anticipation: f64,
    pub t_plausible_min: f64,
    pub t_plausible_max: f64,
    pub h_plausible_min: f64,
    pub h_plausible_max: f64,
    pub fraicheur_max_s: i64,
    pub ventil_securite: f64,
}

impl Default for Reglages {
    fn default() -> Self {
        Self {
            plage: 3.0,
            ventil_min: 20.0,
            ventil_max: 100.0,
            hygro_cible: None,
            hygro_influence: 0.0,
            anticipation: 0.0,
            t_plausible_min: 2.0,
            t_plausible_max: 45.0,
            h_plausible_min: 5.0,
            h_plausible_max: 99.0,
            fraicheur_max_s: 1800,
            ventil_securite: 60.0,
        }
    }
}

/// Une valeur lue sur une sonde, avec son âge en secondes. Une sonde qui
/// répond toujours la même chose n'est pas une sonde qui va bien : l'âge
/// compte autant que la valeur.
#[derive(Clone, Copy, Debug, Default)]
pub struct Lecture {
    pub valeur: Option<f64>,
    pub age_s: i64,
}

impl Lecture {
    pub fn neuve(valeur: f64) -> Self {
        Self {
            valeur: Some(valeur),
            age_s: 0,
        }
    }

    pub fn absente() -> Self {
        Self {
            valeur: None,
            age_s: i64::MAX,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Régulation normale à partir d'une mesure jugée valide.
    Auto,
    /// Mesure inutilisable : repli sur le pourcentage de sécurité.
    Securite,
    /// Salle non pilotée (configuration inactive).
    Arret,
    /// Salle sans animaux : ventilation tenue au réglage « salle vide ».
    Vide,
    /// Forçage minuté demandé par l'éleveur (voir `forcage`).
    Force,
}

impl Mode {
    pub fn code(self) -> &'static str {
        match self {
            Mode::Auto => "auto",
            Mode::Securite => "securite",
            Mode::Arret => "arret",
            Mode::Vide => "vide",
            Mode::Force => "force",
        }
    }
}

/// Résultat d'un cycle de régulation.
#[derive(Clone, Debug)]
pub struct Decision {
    pub ventil: f64,
    pub mode: Mode,
    pub sonde_ok: bool,
    pub message: Option<String>,
}

/// Écarts choisis par l'éleveur, ajoutés à ce que dit la courbe (consigne en
/// °C, ventilation mini et maxi en points). Rend (consigne, mini, maxi) ; le
/// maxi ne passe jamais sous le mini.
pub fn appliquer_ecarts(t: f64, mini: f64, maxi: f64, ecart_t: f64, ecart_mini: f64, ecart_maxi: f64) -> (f64, f64, f64) {
    let t = if ecart_t == 0.0 { t } else { (t + ecart_t).clamp(5.0, 40.0) };
    if ecart_mini == 0.0 && ecart_maxi == 0.0 {
        return (t, mini, maxi);
    }
    let mini = (mini + ecart_mini).clamp(0.0, 100.0);
    (t, mini, (maxi + ecart_maxi).clamp(0.0, 100.0).max(mini))
}

/// Consigne interpolée pour un jour de présence donné.
///
/// Avant le premier point et après le dernier, la valeur extrême est tenue :
/// on n'extrapole jamais une courbe de température. Une bande gardée plus
/// longtemps que prévu doit rester sur la dernière consigne connue, pas
/// dériver vers une valeur que personne n'a écrite.
pub fn consigne_courbe(points: &[PointCourbe], jour: i64) -> Option<Consigne> {
    if points.is_empty() {
        return None;
    }
    let mut tries: Vec<PointCourbe> = points.to_vec();
    tries.sort_by_key(|point| point.jour);

    let premier = tries[0];
    if jour <= premier.jour {
        return Some(Consigne {
            t_cible: premier.t_cible,
            ventil_min: premier.ventil_min,
            ventil_max: premier.ventil_max,
        });
    }
    let dernier = tries[tries.len() - 1];
    if jour >= dernier.jour {
        return Some(Consigne {
            t_cible: dernier.t_cible,
            ventil_min: dernier.ventil_min,
            ventil_max: dernier.ventil_max,
        });
    }
    for paire in tries.windows(2) {
        let (bas, haut) = (paire[0], paire[1]);
        if jour >= bas.jour && jour <= haut.jour {
            let ecart_jours = (haut.jour - bas.jour) as f64;
            if ecart_jours <= 0.0 {
                return Some(Consigne {
                    t_cible: bas.t_cible,
                    ventil_min: bas.ventil_min,
                    ventil_max: bas.ventil_max,
                });
            }
            let part = (jour - bas.jour) as f64 / ecart_jours;
            return Some(Consigne {
                t_cible: bas.t_cible + (haut.t_cible - bas.t_cible) * part,
                // Les bornes ne s'interpolent pas : elles décrivent un palier
                // de conduite, pas une rampe. On garde celles du point courant.
                ventil_min: bas.ventil_min.or(haut.ventil_min),
                ventil_max: bas.ventil_max.or(haut.ventil_max),
            });
        }
    }
    None
}

/// Vrai si la mesure est exploitable pour réguler.
fn mesure_valide(lecture: Lecture, mini: f64, maxi: f64, fraicheur_max_s: i64) -> bool {
    match lecture.valeur {
        None => false,
        Some(valeur) => {
            valeur.is_finite()
                && valeur >= mini
                && valeur <= maxi
                && lecture.age_s >= 0
                && lecture.age_s <= fraicheur_max_s
        }
    }
}

fn borner(valeur: f64, mini: f64, maxi: f64) -> f64 {
    if maxi < mini {
        return mini;
    }
    valeur.max(mini).min(maxi)
}

fn arrondi_dixieme(valeur: f64) -> f64 {
    (valeur * 10.0).round() / 10.0
}

/// Calcule le pourcentage de ventilation à appliquer.
///
/// `gradient` est la pente de température observée en °C/h : positive quand la
/// salle se réchauffe. Multipliée par `anticipation`, elle avance la réaction
/// pour éviter de ne réagir qu'une fois la consigne dépassée.
///
/// Le repli de sécurité n'est jamais une valeur calculée : si la mesure est
/// absente, figée ou aberrante, la salle passe à `ventil_securite`. Une sonde
/// qui renvoie 0 °C ne doit pas pouvoir faire couper la ventilation d'une
/// maternité pleine.
pub fn calculer(
    reglages: &Reglages,
    consigne: f64,
    temperature: Lecture,
    humidite: Lecture,
    gradient: f64,
) -> Decision {
    if !mesure_valide(
        temperature,
        reglages.t_plausible_min,
        reglages.t_plausible_max,
        reglages.fraicheur_max_s,
    ) {
        let motif = match temperature.valeur {
            None => "aucune mesure de température".to_string(),
            Some(valeur)
                if valeur < reglages.t_plausible_min || valeur > reglages.t_plausible_max =>
            {
                format!("température hors plage plausible ({valeur:.1} °C)")
            }
            Some(_) => format!(
                "mesure de température figée depuis {} min",
                temperature.age_s / 60
            ),
        };
        return Decision {
            ventil: borner(reglages.ventil_securite, 0.0, 100.0),
            mode: Mode::Securite,
            sonde_ok: false,
            message: Some(format!("Repli de sécurité : {motif}")),
        };
    }

    let mesure = temperature.valeur.unwrap_or(consigne);
    let plage = if reglages.plage > 0.0 {
        reglages.plage
    } else {
        1.0
    };

    // Écart réel, avancé de la part d'anticipation retenue. Un bâtiment a
    // plusieurs heures d'inertie : attendre le dépassement, c'est toujours
    // rattraper avec un cran de retard.
    let ecart = (mesure - consigne) + reglages.anticipation * gradient;
    let ratio = borner(ecart / plage, 0.0, 1.0);

    let ventil_min = borner(reglages.ventil_min, 0.0, 100.0);
    let ventil_max = borner(reglages.ventil_max, ventil_min, 100.0);
    let mut ventil = ventil_min + ratio * (ventil_max - ventil_min);

    // Correction d'humidité : elle ne peut que *renforcer* la ventilation, et
    // seulement au-dessus de la cible. Un air sec ne justifie pas de fermer en
    // dessous du minimum d'hygiène, qui existe pour évacuer l'ammoniac.
    // Une salle qui a froid ne doit pas être refroidie pour sécher l'air : le
    // supplément est entier à la consigne et s'efface à 1 °C en dessous (la
    // pente évite les à-coups quand la température tourne autour).
    let mut note = None;
    if let (Some(cible), true) = (reglages.hygro_cible, reglages.hygro_influence > 0.0) {
        if mesure_valide(
            humidite,
            reglages.h_plausible_min,
            reglages.h_plausible_max,
            reglages.fraicheur_max_s,
        ) {
            let humide = humidite.valeur.unwrap_or(cible);
            if humide > cible {
                let chaleur = borner(mesure - consigne + 1.0, 0.0, 1.0);
                let bonus = borner((humide - cible) * reglages.hygro_influence, 0.0, 20.0) * chaleur;
                if chaleur == 0.0 {
                    note = Some("hygrométrie sans effet : salle sous la consigne".to_string());
                } else if bonus >= 0.5 {
                    ventil += bonus;
                    note = Some(format!("+{bonus:.0} % hygrométrie"));
                }
            }
        } else if humidite.valeur.is_some() {
            note = Some("hygrométrie ignorée (mesure douteuse)".to_string());
        }
    }

    Decision {
        ventil: arrondi_dixieme(borner(ventil, ventil_min, ventil_max)),
        mode: Mode::Auto,
        sonde_ok: true,
        message: note,
    }
}

/// Salle vide : pas d'animaux à protéger, la ventilation est tenue au
/// pourcentage « salle vide » pour économiser l'énergie, quelle que soit la
/// température.
pub fn salle_vide(ventil_vide: f64) -> Decision {
    Decision {
        ventil: arrondi_dixieme(borner(ventil_vide, 0.0, 100.0)),
        mode: Mode::Vide,
        sonde_ok: true,
        message: Some("salle vide : ventilation réduite".to_string()),
    }
}

/// Forçage minuté : l'éleveur impose un pourcentage pendant un temps donné
/// (« Engr2 à 100 % pendant 2 h »), quelles que soient la mesure et la
/// consigne. La sécurité reste à l'éleveur : il a choisi la valeur.
pub fn forcage(pct: f64) -> Decision {
    let pct = arrondi_dixieme(borner(pct, 0.0, 100.0));
    Decision {
        ventil: pct,
        mode: Mode::Force,
        sonde_ok: true,
        message: Some(format!("forcé à {pct:.0} % par l'éleveur")),
    }
}

/// Durée maximale d'un forçage : au-delà d'une journée, c'est un réglage,
/// pas un forçage.
pub const FORCAGE_MAX_MIN: i64 = 24 * 60;

/// Instant UTC au format rangé en base (« AAAA-MM-JJ HH:MM:SS », comme
/// `datetime('now')` de SQLite), comparable comme du texte.
pub fn instant_utc(ts: i64) -> String {
    chrono::DateTime::from_timestamp(ts, 0)
        .map(|d| d.format("%Y-%m-%d %H:%M:%S").to_string())
        .unwrap_or_default()
}

/// Pourcentage forcé encore valable à l'instant `maintenant_utc` (même
/// format que `instant_utc`), sinon rien : un forçage sans fin, ou dont la
/// fin est passée, ne compte pas.
pub fn forcage_en_cours(pct: Option<f64>, fin: Option<&str>, maintenant_utc: &str) -> Option<f64> {
    let fin = fin?.trim();
    (fin.len() >= 16 && fin > maintenant_utc).then_some(pct?)
}

/// Âge retenu pour une mesure : le plus ancien entre « la valeur n'a pas bougé
/// depuis » (mémoire du démon, perdue à chaque redémarrage) et l'âge réel donné
/// par la source. Sans cela, une sonde Zigbee muette depuis des semaines
/// repassait pour neuve après chaque redémarrage du démon.
pub fn age_le_plus_ancien(calculee: Lecture, source: Lecture) -> Lecture {
    Lecture {
        age_s: calculee.age_s.max(source.age_s),
        ..calculee
    }
}

/// Pourcentage de régulation → échelle d'un variateur Zigbee (0 à 254).
pub fn pourcent_vers_variateur(pourcent: f64) -> f64 {
    borner(pourcent, 0.0, 100.0) * 254.0 / 100.0
}

/// Échelle d'un variateur Zigbee (0 à 254) → pourcentage.
pub fn variateur_vers_pourcent(valeur: f64) -> f64 {
    (borner(valeur, 0.0, 254.0) / 254.0 * 100.0).round()
}

/// Écart toléré entre la commande et la sortie relue : l'automate n'affiche que
/// des entiers, et les arrondis ne doivent pas lever d'alerte.
pub const TOLERANCE_SORTIE_PCT: f64 = 3.0;

/// La sortie relue n'est pas celle commandée : quelque chose d'autre écrit
/// dessus, ou le variateur n'a pas obéi.
pub fn sortie_divergente(commande: f64, reelle: f64) -> bool {
    (commande - reelle).abs() > TOLERANCE_SORTIE_PCT
}

/// Adresse du niveau réel d'une consigne de module 0-10 V : sur l'IPX800 V5, il
/// suit immédiatement la consigne. La consigne dit ce qui a été demandé, le
/// niveau ce que le module applique.
pub fn chemin_niveau_ipx(sortie: &str) -> Option<String> {
    let (base, id) = sortie.trim().rsplit_once('/')?;
    let id: u64 = id.parse().ok()?;
    Some(format!("{base}/{}", id + 1))
}

/// Source d'un point. Un chemin d'entrée ou de sortie peut porter son propre
/// hôte en préfixe, « hote:chemin » (ex. `192.168.1.250:api/core/ana/262197`
/// ou `zigbee:0x94ec…/brightness`) : une salle dont la sonde est sur
/// l'automate et le variateur en Zigbee se raccorde sans rien tordre. Sans
/// préfixe, l'hôte de la salle s'applique, comme avant. Le préfixe est cherché
/// avant le premier `/` du chemin, pour qu'un hôte avec port
/// (`192.168.1.250:8080:api/…`) reste entier ; un schéma (`http://…`) n'est
/// pas un hôte.
pub fn hote_et_chemin<'a>(hote_salle: &'a str, point: &'a str) -> (&'a str, &'a str) {
    let point = point.trim();
    let tete = &point[..point.find('/').unwrap_or(point.len())];
    if let Some(position) = tete.rfind(':') {
        let hote = point[..position].trim();
        let chemin = point[position + 1..].trim();
        if !hote.is_empty()
            && !chemin.is_empty()
            && !hote.contains(char::is_whitespace)
            && !chemin.starts_with("//")
        {
            return (hote, chemin);
        }
    }
    (hote_salle.trim(), point)
}

/// Valeur proche de `cible`, à envoyer d'abord pour renvoyer une commande : le
/// module ne réagit qu'à un changement, réécrire la même valeur ne ferait rien.
pub fn valeur_voisine(cible: f64) -> f64 {
    if cible >= 99.0 {
        cible - 1.0
    } else {
        cible + 1.0
    }
}

/// Durée d'écart entre commande et sortie avant l'alerte : laisse le temps à un
/// variateur Zigbee de répondre, et à l'automate d'appliquer la rampe.
pub const DIVERGENCE_ALERTE_S: i64 = 180;

/// Durée d'accord sans le moindre écart avant de fermer l'alerte. Plus longue
/// que la relance de la sortie (5 min) : quand un autre régulateur écrit
/// dessus, chaque relance remet la sortie d'accord pendant quelques instants,
/// et ce répit ne doit pas fermer l'alerte pour la rouvrir ensuite.
pub const ACCORD_FERMETURE_S: i64 = 900;

/// Suivi de l'écart entre commande et sortie, d'un cycle à l'autre.
#[derive(Debug, Default, Clone, Copy)]
pub struct SuiviSortie {
    debut_ecart: Option<i64>,
    dernier_ecart: Option<i64>,
    pub alerte: bool,
}

impl SuiviSortie {
    /// Prend en compte la relecture du cycle.
    pub fn observer(&mut self, ecart: bool, ts: i64) {
        if ecart {
            let debut = *self.debut_ecart.get_or_insert(ts);
            self.dernier_ecart = Some(ts);
            if ts - debut >= DIVERGENCE_ALERTE_S {
                self.alerte = true;
            }
        } else {
            self.debut_ecart = None;
            if self.dernier_ecart.is_none_or(|dernier| ts - dernier >= ACCORD_FERMETURE_S) {
                self.alerte = false;
            }
        }
    }
}

/// Faut-il réécrire la sortie sur l'automate ?
///
/// Écrire à chaque cycle sur treize salles, c'est saturer l'IPX pour rien et
/// user la liaison. On n'écrit que si la consigne a bougé d'au moins
/// `deadband`, ou si la dernière écriture date de plus de `relance_s` — cette
/// relance périodique sert de rafraîchissement après un redémarrage de
/// l'automate, qui aurait pu perdre sa valeur.
pub fn doit_ecrire(
    derniere: Option<f64>,
    voulue: f64,
    deadband: f64,
    age_ecriture_s: i64,
    relance_s: i64,
) -> bool {
    match derniere {
        None => true,
        Some(precedente) => {
            (voulue - precedente).abs() >= deadband.max(0.0) || age_ecriture_s >= relance_s.max(1)
        }
    }
}

/// Faut-il enregistrer cette mesure ?
///
/// Même principe appliqué au stockage : une température de maternité ne change
/// pas toutes les minutes. On écrit sur variation, avec une écriture forcée de
/// temps en temps pour que les courbes ne présentent pas de trou.
pub fn doit_enregistrer(
    derniere: Option<f64>,
    valeur: f64,
    deadband: f64,
    age_s: i64,
    intervalle_max_s: i64,
) -> bool {
    match derniere {
        None => true,
        Some(precedente) => {
            (valeur - precedente).abs() >= deadband.max(0.0) || age_s >= intervalle_max_s.max(1)
        }
    }
}

/// Conversion vers le format de stockage : dixièmes d'unité dans un entier.
pub fn en_dixiemes(valeur: f64) -> i64 {
    (valeur * 10.0).round() as i64
}

/// Conversion inverse.
pub fn depuis_dixiemes(valeur: i64) -> f64 {
    valeur as f64 / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points() -> Vec<PointCourbe> {
        vec![
            PointCourbe {
                jour: 0,
                t_cible: 28.0,
                ventil_min: Some(25.0),
                ventil_max: Some(100.0),
            },
            PointCourbe {
                jour: 10,
                t_cible: 26.0,
                ventil_min: Some(25.0),
                ventil_max: Some(100.0),
            },
            PointCourbe {
                jour: 20,
                t_cible: 24.0,
                ventil_min: Some(25.0),
                ventil_max: Some(100.0),
            },
        ]
    }

    #[test]
    fn les_ecarts_sajoutent_a_la_courbe() {
        assert_eq!(appliquer_ecarts(22.0, 20.0, 100.0, 0.0, 0.0, 0.0), (22.0, 20.0, 100.0));
        assert_eq!(appliquer_ecarts(22.0, 20.0, 100.0, 0.0, 0.0, -40.0), (22.0, 20.0, 60.0));
        assert_eq!(appliquer_ecarts(22.0, 20.0, 100.0, -0.5, 5.0, 0.0), (21.5, 25.0, 100.0));
        // Une ventilation fixe monte d'un bloc : le maxi suit le mini.
        assert_eq!(appliquer_ecarts(22.0, 35.0, 35.0, 0.0, 5.0, 0.0), (22.0, 40.0, 40.0));
    }

    #[test]
    fn la_courbe_interpole_entre_deux_points() {
        let consigne = consigne_courbe(&points(), 5).unwrap();
        assert!((consigne.t_cible - 27.0).abs() < 1e-9);
    }

    #[test]
    fn la_courbe_tient_les_extremes_sans_extrapoler() {
        assert!((consigne_courbe(&points(), -3).unwrap().t_cible - 28.0).abs() < 1e-9);
        assert!((consigne_courbe(&points(), 400).unwrap().t_cible - 24.0).abs() < 1e-9);
    }

    #[test]
    fn une_salle_vide_tient_la_ventilation_reduite() {
        let d = salle_vide(8.0);
        assert_eq!((d.ventil, d.mode, d.mode.code()), (8.0, Mode::Vide, "vide"));
        assert_eq!(salle_vide(150.0).ventil, 100.0);
    }

    #[test]
    fn un_forcage_prime_tant_que_sa_fin_nest_pas_passee() {
        let now = "2026-11-11 15:00:00";
        assert_eq!(forcage_en_cours(Some(100.0), Some("2026-11-11 17:00:00"), now), Some(100.0));
        assert_eq!(forcage_en_cours(Some(100.0), Some("2026-11-11 14:59:59"), now), None);
        assert_eq!(forcage_en_cours(Some(100.0), None, now), None);
        assert_eq!(forcage_en_cours(None, Some("2026-11-11 17:00:00"), now), None);
        let d = forcage(130.0);
        assert_eq!(d.mode, Mode::Force);
        assert!((d.ventil - 100.0).abs() < 1e-9);
        assert_eq!(instant_utc(0), "1970-01-01 00:00:00");
    }

    #[test]
    fn une_sonde_muette_garde_son_age_reel_apres_un_redemarrage() {
        let source = Lecture {
            valeur: Some(21.0),
            age_s: 90_000,
        };
        let memoire = Lecture::neuve(21.0);
        let lecture = age_le_plus_ancien(memoire, source);
        assert_eq!(lecture.age_s, 90_000);
        let decision = calculer(&Reglages::default(), 22.0, lecture, Lecture::absente(), 0.0);
        assert_eq!(decision.mode, Mode::Securite);
    }

    #[test]
    fn le_variateur_zigbee_se_convertit_dans_les_deux_sens() {
        assert_eq!(pourcent_vers_variateur(20.0), 50.8);
        assert_eq!(pourcent_vers_variateur(150.0), 254.0);
        assert_eq!(variateur_vers_pourcent(51.0), 20.0);
        assert_eq!(variateur_vers_pourcent(180.0), 71.0);
    }

    #[test]
    fn seule_une_vraie_difference_de_sortie_compte() {
        assert!(!sortie_divergente(35.8, 36.0));
        assert!(!sortie_divergente(40.0, 37.0));
        assert!(sortie_divergente(36.0, 49.0));
        assert!(sortie_divergente(50.0, 41.0));
    }

    #[test]
    fn le_niveau_suit_la_consigne_sur_le_module() {
        assert_eq!(chemin_niveau_ipx("api/core/ana/196620").as_deref(), Some("api/core/ana/196621"));
        assert_eq!(chemin_niveau_ipx("0xa4c138a52b72cf69/brightness"), None);
    }

    #[test]
    fn la_valeur_voisine_reste_dans_la_plage() {
        assert_eq!(valeur_voisine(35.0), 36.0);
        assert_eq!(valeur_voisine(100.0), 99.0);
    }

    #[test]
    fn un_ecart_bref_ne_declenche_pas_d_alerte() {
        let mut suivi = SuiviSortie::default();
        suivi.observer(true, 0);
        suivi.observer(true, 150);
        suivi.observer(false, 180);
        suivi.observer(true, 210);
        suivi.observer(true, 240);
        assert!(!suivi.alerte);
    }

    #[test]
    fn l_alerte_reste_ouverte_quand_la_sortie_fait_le_yoyo() {
        let mut suivi = SuiviSortie::default();
        // Un autre régulateur reprend la sortie 30 s après chaque relance.
        for relance in 0..6 {
            let debut = relance * 300;
            suivi.observer(false, debut);
            if relance > 0 {
                assert!(suivi.alerte, "fermée à la relance {relance}");
            }
            for ts in (debut + 30..debut + 300).step_by(30) {
                suivi.observer(true, ts);
            }
        }
        assert!(suivi.alerte);
    }

    #[test]
    fn l_alerte_se_ferme_apres_un_accord_durable() {
        let mut suivi = SuiviSortie::default();
        suivi.observer(true, 0);
        suivi.observer(true, 180);
        assert!(suivi.alerte);
        suivi.observer(false, 210);
        suivi.observer(false, 1050);
        assert!(suivi.alerte);
        suivi.observer(false, 1080);
        assert!(!suivi.alerte);
    }

    #[test]
    fn la_courbe_vide_ne_donne_pas_de_consigne() {
        assert!(consigne_courbe(&[], 4).is_none());
    }

    #[test]
    fn a_la_consigne_on_reste_au_minimum() {
        let reglages = Reglages::default();
        let decision = calculer(
            &reglages,
            24.0,
            Lecture::neuve(24.0),
            Lecture::absente(),
            0.0,
        );
        assert_eq!(decision.mode, Mode::Auto);
        assert!((decision.ventil - reglages.ventil_min).abs() < 1e-9);
    }

    #[test]
    fn au_dela_de_la_plage_on_plafonne_au_maximum() {
        let reglages = Reglages::default();
        let decision = calculer(
            &reglages,
            24.0,
            Lecture::neuve(40.0),
            Lecture::absente(),
            0.0,
        );
        assert!((decision.ventil - reglages.ventil_max).abs() < 1e-9);
    }

    #[test]
    fn au_milieu_de_la_plage_on_est_a_mi_course() {
        let reglages = Reglages::default();
        let decision = calculer(
            &reglages,
            24.0,
            Lecture::neuve(25.5),
            Lecture::absente(),
            0.0,
        );
        assert!((decision.ventil - 60.0).abs() < 1e-6);
    }

    /// Le cas qui justifie tout le reste : une sonde qui renvoie 0 °C ne doit
    /// jamais faire couper la ventilation d'une salle pleine.
    #[test]
    fn une_sonde_a_zero_declenche_le_repli_et_non_larret() {
        let reglages = Reglages::default();
        let decision = calculer(
            &reglages,
            24.0,
            Lecture::neuve(0.0),
            Lecture::absente(),
            0.0,
        );
        assert_eq!(decision.mode, Mode::Securite);
        assert!(!decision.sonde_ok);
        assert!((decision.ventil - reglages.ventil_securite).abs() < 1e-9);
    }

    #[test]
    fn une_mesure_figee_declenche_le_repli() {
        let reglages = Reglages::default();
        let temperature = Lecture {
            valeur: Some(24.0),
            age_s: 5_000,
        };
        let decision = calculer(&reglages, 24.0, temperature, Lecture::absente(), 0.0);
        assert_eq!(decision.mode, Mode::Securite);
    }

    #[test]
    fn une_sonde_absente_declenche_le_repli() {
        let reglages = Reglages::default();
        let decision = calculer(&reglages, 24.0, Lecture::absente(), Lecture::absente(), 0.0);
        assert_eq!(decision.mode, Mode::Securite);
    }

    #[test]
    fn lhygrometrie_ne_fait_que_renforcer_la_ventilation() {
        let reglages = Reglages {
            hygro_cible: Some(70.0),
            hygro_influence: 1.0,
            ..Reglages::default()
        };
        let sec = calculer(
            &reglages,
            24.0,
            Lecture::neuve(24.0),
            Lecture::neuve(40.0),
            0.0,
        );
        let humide = calculer(
            &reglages,
            24.0,
            Lecture::neuve(24.0),
            Lecture::neuve(85.0),
            0.0,
        );
        assert!((sec.ventil - reglages.ventil_min).abs() < 1e-9);
        assert!(humide.ventil > sec.ventil);
    }

    #[test]
    fn une_salle_froide_n_est_pas_ventilee_pour_l_humidite() {
        let reglages = Reglages {
            hygro_cible: Some(40.0),
            hygro_influence: 1.0,
            ventil_min: 40.0,
            ventil_max: 60.0,
            ..Reglages::default()
        };
        let a = |t: f64| calculer(&reglages, 21.0, Lecture::neuve(t), Lecture::neuve(82.0), 0.0).ventil;
        assert_eq!(a(17.0), 40.0, "4 °C sous la consigne : ventilation mini");
        assert_eq!(a(20.0), 40.0);
        assert_eq!(a(20.5), 50.0, "à mi-pente : la moitié du supplément");
        assert_eq!(a(21.0), 60.0);
    }

    #[test]
    fn lhygrometrie_aberrante_est_ignoree_sans_couper_la_regulation() {
        let reglages = Reglages {
            hygro_cible: Some(70.0),
            hygro_influence: 1.0,
            ..Reglages::default()
        };
        let decision = calculer(
            &reglages,
            24.0,
            Lecture::neuve(25.5),
            Lecture::neuve(99.99),
            0.0,
        );
        assert_eq!(decision.mode, Mode::Auto);
        assert!((decision.ventil - 60.0).abs() < 1e-6);
    }

    #[test]
    fn lanticipation_avance_la_reaction_sans_depasser_les_bornes() {
        let reglages = Reglages {
            anticipation: 1.0,
            ..Reglages::default()
        };
        let stable = calculer(
            &reglages,
            24.0,
            Lecture::neuve(24.0),
            Lecture::absente(),
            0.0,
        );
        let monte = calculer(
            &reglages,
            24.0,
            Lecture::neuve(24.0),
            Lecture::absente(),
            1.5,
        );
        assert!(monte.ventil > stable.ventil);
        assert!(monte.ventil <= reglages.ventil_max);
    }

    #[test]
    fn la_ventilation_reste_toujours_dans_les_bornes() {
        let reglages = Reglages {
            ventil_min: 30.0,
            ventil_max: 80.0,
            hygro_cible: Some(60.0),
            hygro_influence: 5.0,
            ..Reglages::default()
        };
        for temperature in [-50.0, 0.0, 10.0, 24.0, 30.0, 44.0] {
            for humidite in [10.0, 50.0, 95.0] {
                let decision = calculer(
                    &reglages,
                    24.0,
                    Lecture::neuve(temperature),
                    Lecture::neuve(humidite),
                    0.0,
                );
                assert!(decision.ventil >= 0.0 && decision.ventil <= 100.0);
                if decision.mode == Mode::Auto {
                    assert!(decision.ventil >= reglages.ventil_min - 1e-9);
                    assert!(decision.ventil <= reglages.ventil_max + 1e-9);
                }
            }
        }
    }

    #[test]
    fn une_plage_nulle_ne_fait_pas_exploser_le_calcul() {
        let reglages = Reglages {
            plage: 0.0,
            ..Reglages::default()
        };
        let decision = calculer(
            &reglages,
            24.0,
            Lecture::neuve(26.0),
            Lecture::absente(),
            0.0,
        );
        assert!(decision.ventil.is_finite());
        assert!(decision.ventil <= reglages.ventil_max);
    }

    #[test]
    fn on_ecrit_sur_variation_ou_sur_relance() {
        assert!(doit_ecrire(None, 40.0, 2.0, 0, 300));
        assert!(!doit_ecrire(Some(40.0), 41.0, 2.0, 10, 300));
        assert!(doit_ecrire(Some(40.0), 43.0, 2.0, 10, 300));
        assert!(doit_ecrire(Some(40.0), 40.0, 2.0, 400, 300));
    }

    #[test]
    fn on_enregistre_sur_variation_ou_sur_intervalle() {
        assert!(doit_enregistrer(None, 24.0, 0.1, 0, 600));
        assert!(!doit_enregistrer(Some(24.0), 24.05, 0.1, 30, 600));
        assert!(doit_enregistrer(Some(24.0), 24.2, 0.1, 30, 600));
        assert!(doit_enregistrer(Some(24.0), 24.0, 0.1, 900, 600));
    }

    #[test]
    fn un_chemin_sans_prefixe_garde_l_hote_de_la_salle() {
        assert_eq!(
            hote_et_chemin("192.168.1.250", "api/core/ana/262202"),
            ("192.168.1.250", "api/core/ana/262202")
        );
        assert_eq!(
            hote_et_chemin("zigbee", " 0xa4c1389ff9c2bb0c/temperature "),
            ("zigbee", "0xa4c1389ff9c2bb0c/temperature")
        );
        assert_eq!(hote_et_chemin(" zigbee ", "api/core/io/65536"), ("zigbee", "api/core/io/65536"));
        assert_eq!(hote_et_chemin("", "api/core/ana/1"), ("", "api/core/ana/1"));
        assert_eq!(hote_et_chemin("192.168.1.250", ""), ("192.168.1.250", ""));
    }

    #[test]
    fn un_prefixe_hote_designe_sa_propre_source() {
        assert_eq!(
            hote_et_chemin("zigbee", "192.168.1.250:api/core/ana/262197"),
            ("192.168.1.250", "api/core/ana/262197")
        );
        assert_eq!(
            hote_et_chemin("192.168.1.250", "zigbee:0x94ec32fffea23a23/brightness"),
            ("zigbee", "0x94ec32fffea23a23/brightness")
        );
        assert_eq!(
            hote_et_chemin("zigbee", " 192.168.1.250 : api/core/ana/262198 "),
            ("192.168.1.250", "api/core/ana/262198")
        );
        // Un hôte avec port reste entier : le préfixe s'arrête au dernier
        // deux-points avant le premier `/`.
        assert_eq!(
            hote_et_chemin("zigbee", "192.168.1.250:8080:api/core/ana/1"),
            ("192.168.1.250:8080", "api/core/ana/1")
        );
    }

    #[test]
    fn un_prefixe_douteux_n_est_pas_un_hote() {
        // Schéma complet : pas un hôte, le chemin reste tel quel.
        assert_eq!(
            hote_et_chemin("192.168.1.250", "http://pirate/api"),
            ("192.168.1.250", "http://pirate/api")
        );
        assert_eq!(hote_et_chemin("zigbee", ":api/core/ana/1"), ("zigbee", ":api/core/ana/1"));
        assert_eq!(hote_et_chemin("zigbee", "192.168.1.250:"), ("zigbee", "192.168.1.250:"));
        assert_eq!(
            hote_et_chemin("zigbee", "mon hote:api/core/ana/1"),
            ("zigbee", "mon hote:api/core/ana/1")
        );
        // Un deux-points après le premier `/` appartient au chemin.
        assert_eq!(
            hote_et_chemin("zigbee", "0xa4c1/etat:brut"),
            ("zigbee", "0xa4c1/etat:brut")
        );
    }

    #[test]
    fn les_dixiemes_font_un_aller_retour_exact() {
        for valeur in [-12.3_f64, 0.0, 24.7, 99.9, 100.0] {
            assert!((depuis_dixiemes(en_dixiemes(valeur)) - valeur).abs() < 1e-9);
        }
    }
}
