//! Formule « EO_Sevel en ligne » (`EO_FORMULE=en-ligne`) : instance hébergée
//! pour un client, qui ne comprend que la gestion des animaux. Un serveur
//! hébergé ne peut pas piloter la ventilation, les sondes, la machine à soupe
//! ou les caméras d'une ferme : ces menus sont masqués, leurs pages
//! expliquent la limite, et les boucles de fond liées au matériel ne
//! démarrent pas. Sans la variable, rien ne change.

/// Phrase affichée partout où une fonction matérielle est refusée.
pub const MESSAGE: &str = "Votre formule EO_Sevel en ligne comprend la gestion des animaux. La ventilation, les capteurs, la machine à soupe et les caméras demandent EO_Sevel installé à la ferme.";

/// Page publique qui présente les deux formules.
pub const LIEN: &str = "https://eo-elevage.fr/eo-sevel/services.html";

/// Vrai pour une instance lancée avec `EO_FORMULE=en-ligne`.
pub fn en_ligne() -> bool {
    #[cfg(test)]
    if let Some(force) = FORCE.with(std::cell::Cell::get) {
        return force;
    }
    valeur_en_ligne(std::env::var("EO_FORMULE").ok().as_deref())
}

fn valeur_en_ligne(valeur: Option<&str>) -> bool {
    valeur.is_some_and(|v| v.trim().eq_ignore_ascii_case("en-ligne"))
}

// Les tests simulent la variable sur leur propre fil, sans toucher à
// l'environnement partagé par les autres tests lancés en parallèle.
#[cfg(test)]
thread_local! {
    pub static FORCE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
pub fn simuler(en_ligne: Option<bool>) {
    FORCE.with(|f| f.set(en_ligne));
}

/// Modules de « Mes équipements » qui supposent du matériel à la ferme.
const EQUIPEMENTS_MATERIELS: &[&str] = &[
    "awel", "ipx", "zigbee", "proxmox", "acces", "cameras", "soupe", "automatique", "laezh", "treizh", "kren",
];

/// Vrai si ce module d'équipement est hors de la formule en ligne.
pub fn equipement_exclu(code: &str) -> bool {
    en_ligne() && EQUIPEMENTS_MATERIELS.contains(&code)
}

fn sous(chemin: &str, prefixe: &str) -> bool {
    chemin == prefixe || chemin.strip_prefix(prefixe).is_some_and(|reste| reste.starts_with('/'))
}

/// Pages liées au matériel de la ferme (ambiance, régulation, plan avec
/// sondes, Zigbee, IPX800, éclairage, caméras, soupe, compteurs reliés à des
/// capteurs, accès à distance). L'assistant et les SMS restent accessibles.
pub fn chemin_materiel(chemin: &str) -> bool {
    if sous(chemin, "/equipements/assistant") || sous(chemin, "/equipements/sms") {
        return false;
    }
    [
        "/ambiance", "/automatique", "/equipements", "/electricite", "/eau",
        "/salles/camera", "/api/soupe", "/machine-soupe",
    ]
    .iter()
    .any(|p| sous(chemin, p))
}

/// Vrai si, dans la formule en ligne, cette adresse doit afficher
/// l'explication au lieu de la page.
pub fn refuse(chemin: &str) -> bool {
    en_ligne() && chemin_materiel(chemin)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seule_la_valeur_en_ligne_active_la_formule() {
        assert!(valeur_en_ligne(Some("en-ligne")));
        assert!(valeur_en_ligne(Some(" EN-LIGNE ")));
        assert!(!valeur_en_ligne(None));
        assert!(!valeur_en_ligne(Some("")));
        assert!(!valeur_en_ligne(Some("ferme")));
    }

    #[test]
    fn les_pages_materielles_sont_reconnues() {
        for c in ["/ambiance", "/ambiance/plan", "/ambiance/zigbee", "/ambiance/eclairage", "/ambiance/ipx/v5/relais",
                  "/equipements", "/equipements/cameras", "/equipements/soupe", "/equipements/acces-distance",
                  "/automatique", "/electricite", "/eau", "/salles/camera/3/image", "/api/soupe/trames"] {
            assert!(chemin_materiel(c), "{c}");
        }
        for c in ["/", "/bandes", "/truies", "/salles", "/energie", "/equipements/assistant",
                  "/equipements/assistant/connecteur", "/equipements/sms", "/eaux", "/ambiances"] {
            assert!(!chemin_materiel(c), "{c}");
        }
    }

    #[test]
    fn sans_la_variable_rien_n_est_refuse() {
        simuler(Some(false));
        assert!(!refuse("/ambiance") && !equipement_exclu("cameras"));
        simuler(Some(true));
        assert!(refuse("/ambiance") && equipement_exclu("cameras") && !equipement_exclu("assistant"));
        simuler(None);
    }
}
