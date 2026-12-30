use chrono::NaiveDate;
use minijinja::{Environment, Value};

/// Équipements masqués par l'éleveur (page /equipements/modules) : codes
/// lus au démarrage et à chaque enregistrement, consultés par le menu.
static EQUIP_MASQUES: std::sync::RwLock<Vec<String>> = std::sync::RwLock::new(Vec::new());

pub fn definir_equip_masques(codes: Vec<String>) {
    if let Ok(mut l) = EQUIP_MASQUES.write() {
        *l = codes;
    }
}

pub fn equip_actif(code: &str) -> bool {
    if crate::offre::equipement_exclu(code) {
        return false;
    }
    EQUIP_MASQUES.read().map(|l| !l.iter().any(|c| c == code)).unwrap_or(true)
}

pub fn build() -> anyhow::Result<Environment<'static>> {
    let mut env = Environment::new();
    env.add_template(
        "surface_case.html",
        include_str!("../templates/surface_case.html"),
    )?;
    env.add_template(
        "comparatif.html",
        include_str!("../templates/comparatif.html"),
    )?;
    env.add_template(
        "surface_references.html",
        include_str!("../templates/surface_references.html"),
    )?;
    env.add_filter("truncate", |value: String, length: usize| {
        let mut chars = value.chars();
        let text: String = chars.by_ref().take(length).collect();
        if chars.next().is_some() {
            format!("{text}…")
        } else {
            text
        }
    });
    env.add_template(
        "workflow_ui.html",
        include_str!("../templates/workflow_ui.html"),
    )?;
    env.add_template(
        "feuille_mise_bas.html",
        include_str!("../templates/feuille_mise_bas.html"),
    )?;
    env.add_template(
        "fiches_suivi_mise_bas.html",
        include_str!("../templates/fiches_suivi_mise_bas.html"),
    )?;
    env.add_global("demo_portal", crate::demo_portal::enabled());
    env.add_global("demo_public", crate::demo_portal::public());
    env.add_template(
        "demo_acces.html",
        include_str!("../templates/demo_acces.html"),
    )?;
    env.add_template(
        "demo_feedback.html",
        include_str!("../templates/demo_feedback.html"),
    )?;
    env.add_template(
        "solutions_terrain.html",
        include_str!("../templates/solutions_terrain.html"),
    )?;
    env.add_template(
        "documents_obligatoires.html",
        include_str!("../templates/documents_obligatoires.html"),
    )?;
    env.add_global("app_version", env!("CARGO_PKG_VERSION"));
    env.add_template("base.html", include_str!("../templates/base.html"))?;
    env.add_template("login.html", include_str!("../templates/login.html"))?;
    env.add_template("proxmox.html", include_str!("../templates/proxmox.html"))?;
    env.add_template("assistant.html", include_str!("../templates/assistant.html"))?;
    env.add_template("electricite.html", include_str!("../templates/electricite.html"))?;
    env.add_template("automatique_onglets.html", include_str!("../templates/automatique_onglets.html"))?;
    env.add_template("automatique.html", include_str!("../templates/automatique.html"))?;
    env.add_template("automatique_regle.html", include_str!("../templates/automatique_regle.html"))?;
    env.add_template("automatique_simple.html", include_str!("../templates/automatique_simple.html"))?;
    env.add_template("plan_elevage.html", include_str!("../templates/plan_elevage.html"))?;
    env.add_template("automatique_modeles.html", include_str!("../templates/automatique_modeles.html"))?;
    env.add_template("decouvrir.html", include_str!("../templates/decouvrir.html"))?;
    env.add_template("formule_encart.html", include_str!("../templates/formule_encart.html"))?;
    env.add_template("formule_en_ligne.html", include_str!("../templates/formule_en_ligne.html"))?;
    env.add_template(
        "dashboard.html",
        include_str!("../templates/dashboard.html"),
    )?;
    env.add_template("accueil_cockpit.html", include_str!("../templates/accueil_cockpit.html"))?;
    env.add_template("accueil_tournee.html", include_str!("../templates/accueil_tournee.html"))?;
    env.add_template("accueil_flux.html", include_str!("../templates/accueil_flux.html"))?;
    env.add_template("accueil_style.html", include_str!("../templates/accueil_style.html"))?;
    env.add_template("accueil_script.html", include_str!("../templates/accueil_script.html"))?;
    env.add_template("accueil_kpis.html", include_str!("../templates/accueil_kpis.html"))?;
    env.add_template("accueil_periode.html", include_str!("../templates/accueil_periode.html"))?;
    env.add_template("accueil_salle.html", include_str!("../templates/accueil_salle.html"))?;
    env.add_template("accueil_frise.html", include_str!("../templates/accueil_frise.html"))?;
    env.add_template("soins_pop.html", include_str!("../templates/soins_pop.html"))?;
    env.add_template("etape_pop.html", include_str!("../templates/etape_pop.html"))?;
    env.add_template("saisie_groupee.html", include_str!("../templates/saisie_groupee.html"))?;
    env.add_template("dates_cles.html", include_str!("../templates/dates_cles.html"))?;
    env.add_template("accueil_interventions.html", include_str!("../templates/accueil_interventions.html"))?;
    env.add_template("accueil_soupe.html", include_str!("../templates/accueil_soupe.html"))?;
    env.add_template("accueil_saisie.html", include_str!("../templates/accueil_saisie.html"))?;
    env.add_template("etat_donnees_cases.html", include_str!("../templates/etat_donnees_cases.html"))?;
    env.add_template("truies_improductives.html", include_str!("../templates/truies_improductives.html"))?;
    env.add_template("tableau_bandes.html", include_str!("../templates/tableau_bandes.html"))?;
    env.add_template("imprimer.html", include_str!("../templates/imprimer.html"))?;
    env.add_template("imprimer_liste.html", include_str!("../templates/imprimer_liste.html"))?;
    env.add_template("soupe_pilotage.html", include_str!("../templates/soupe_pilotage.html"))?;
    env.add_template("soupe_vanne.html", include_str!("../templates/soupe_vanne.html"))?;
    env.add_template("bandes.html", include_str!("../templates/bandes.html"))?;
    env.add_template("bande.html", include_str!("../templates/bande.html"))?;
    env.add_template("truies.html", include_str!("../templates/truies.html"))?;
    env.add_template("truie.html", include_str!("../templates/truie.html"))?;
    env.add_template("rfid.html", include_str!("../templates/rfid.html"))?;
    env.add_template("energie.html", include_str!("../templates/energie.html"))?;
    env.add_template("ambiance.html", include_str!("../templates/ambiance.html"))?;
    env.add_template("acces_distance.html", include_str!("../templates/acces_distance.html"))?;
    env.add_template("cameras.html", include_str!("../templates/cameras.html"))?;
    env.add_template("camera_passages.html", include_str!("../templates/camera_passages.html"))?;
    env.add_template("camera_exemples.html", include_str!("../templates/camera_exemples.html"))?;
    env.add_template("installations.html", include_str!("../templates/installations.html"))?;
    env.add_template("machine_soupe.html", include_str!("../templates/machine_soupe.html"))?;
    env.add_template(
        "sms_free.html",
        include_str!("../templates/sms_free.html"),
    )?;
    env.add_template(
        "equipements.html",
        include_str!("../templates/equipements.html"),
    )?;
    env.add_template(
        "equipement_detail.html",
        include_str!("../templates/equipement_detail.html"),
    )?;
    env.add_template(
        "comportement.html",
        include_str!("../templates/comportement.html"),
    )?;
    env.add_template(
        "capteurs_analogiques.html",
        include_str!("../templates/capteurs_analogiques.html"),
    )?;
    env.add_template(
        "ambiance_historique.html",
        include_str!("../templates/ambiance_historique.html"),
    )?;
    env.add_template(
        "pharmacie_scan.html",
        include_str!("../templates/pharmacie_scan.html"),
    )?;
    env.add_template(
        "ambiance_ipx.html",
        include_str!("../templates/ambiance_ipx.html"),
    )?;
    env.add_template("salles.html", include_str!("../templates/salles.html"))?;
    env.add_template("departs.html", include_str!("../templates/departs.html"))?;
    env.add_template("planning_departs.html", include_str!("../templates/planning_departs.html"))?;
    env.add_template("comparateur.html", include_str!("../templates/comparateur.html"))?;
    env.add_template("diagramme_resultat.html", include_str!("../templates/diagramme_resultat.html"))?;
    env.add_template("inventaire.html", include_str!("../templates/inventaire.html"))?;
    env.add_template("inventaire_feuille.html", include_str!("../templates/inventaire_feuille.html"))?;
    env.add_template("inventaire_jour.html", include_str!("../templates/inventaire_jour.html"))?;
    env.add_template("verrats.html", include_str!("../templates/verrats.html"))?;
    env.add_template("verrat.html", include_str!("../templates/verrat.html"))?;
    env.add_template("sanitaire_plan.html", include_str!("../templates/sanitaire_plan.html"))?;
    env.add_template("accueil_presentation.html", include_str!("../templates/accueil_presentation.html"))?;
    env.add_template("equipements_modules.html", include_str!("../templates/equipements_modules.html"))?;
    env.add_template(
        "zigbee_electricite.html",
        include_str!("../templates/zigbee_electricite.html"),
    )?;
    env.add_template(
        "ambiance_zigbee.html",
        include_str!("../templates/ambiance_zigbee.html"),
    )?;
    env.add_template(
        "salle_fiche.html",
        include_str!("../templates/salle_fiche.html"),
    )?;
    env.add_template(
        "salles_style.html",
        include_str!("../templates/salles_style.html"),
    )?;
    env.add_template(
        "ambiance_automate_onglets.html",
        include_str!("../templates/ambiance_automate_onglets.html"),
    )?;
    env.add_template(
        "ambiance_automate.html",
        include_str!("../templates/ambiance_automate.html"),
    )?;
    env.add_template(
        "ambiance_eclairage_style.html",
        include_str!("../templates/ambiance_eclairage_style.html"),
    )?;
    env.add_template(
        "ambiance_eclairage.html",
        include_str!("../templates/ambiance_eclairage.html"),
    )?;
    env.add_template(
        "ambiance_eclairage_lampe.html",
        include_str!("../templates/ambiance_eclairage_lampe.html"),
    )?;
    env.add_template(
        "ambiance_eclairage_form.html",
        include_str!("../templates/ambiance_eclairage_form.html"),
    )?;
    env.add_template(
        "ambiance_carte.html",
        include_str!("../templates/ambiance_carte.html"),
    )?;
    env.add_template(
        "economique.html",
        include_str!("../templates/economique.html"),
    )?;
    env.add_template(
        "economique_import_apercu.html",
        include_str!("../templates/economique_import_apercu.html"),
    )?;
    env.add_template(
        "genetique_import_apercu.html",
        include_str!("../templates/genetique_import_apercu.html"),
    )?;
    env.add_template(
        "vente_directe.html",
        include_str!("../templates/vente_directe.html"),
    )?;
    env.add_template(
        "vente_directe_commandes.html",
        include_str!("../templates/vente_directe_commandes.html"),
    )?;
    env.add_template(
        "vente_commande_modifier.html",
        include_str!("../templates/vente_commande_modifier.html"),
    )?;
    env.add_template(
        "vente_commande_impression.html",
        include_str!("../templates/vente_commande_impression.html"),
    )?;
    env.add_template(
        "vente_preparation.html",
        include_str!("../templates/vente_preparation.html"),
    )?;
    env.add_template("commande.html", include_str!("../templates/commande.html"))?;
    env.add_template(
        "commande_confirmation.html",
        include_str!("../templates/commande_confirmation.html"),
    )?;
    env.add_template(
        "commande_client_modifier.html",
        include_str!("../templates/commande_client_modifier.html"),
    )?;
    env.add_template(
        "sauvegarde.html",
        include_str!("../templates/sauvegarde.html"),
    )?;
    env.add_template(
        "utilisateurs.html",
        include_str!("../templates/utilisateurs.html"),
    )?;
    env.add_template(
        "mot_de_passe.html",
        include_str!("../templates/mot_de_passe.html"),
    )?;
    env.add_template("liste.html", include_str!("../templates/liste.html"))?;
    env.add_template("archives.html", include_str!("../templates/archives.html"))?;
    env.add_template(
        "entretien.html",
        include_str!("../templates/entretien.html"),
    )?;
    env.add_template("abattoir.html", include_str!("../templates/abattoir.html"))?;
    env.add_template(
        "quotidien.html",
        include_str!("../templates/quotidien.html"),
    )?;
    env.add_template(
        "inseminations.html",
        include_str!("../templates/inseminations.html"),
    )?;
    env.add_template("gttt.html", include_str!("../templates/gttt.html"))?;
    env.add_template(
        "import_apercu.html",
        include_str!("../templates/import_apercu.html"),
    )?;
    env.add_template(
        "import_historique_apercu.html",
        include_str!("../templates/import_historique_apercu.html"),
    )?;
    env.add_template(
        "prestataire.html",
        include_str!("../templates/prestataire.html"),
    )?;
    env.add_template(
        "reception.html",
        include_str!("../templates/reception.html"),
    )?;
    env.add_template("gte.html", include_str!("../templates/gte.html"))?;
    env.add_template(
        "genetique.html",
        include_str!("../templates/genetique.html"),
    )?;
    env.add_template(
        "aliment_previsions.html",
        include_str!("../templates/aliment_previsions.html"),
    )?;
    env.add_template(
        "fiche_mise_bas.html",
        include_str!("../templates/fiche_mise_bas.html"),
    )?;
    env.add_template(
        "maternite.html",
        include_str!("../templates/maternite.html"),
    )?;
    env.add_template(
        "structure.html",
        include_str!("../templates/structure.html"),
    )?;
    env.add_template("soins.html", include_str!("../templates/soins.html"))?;
    env.add_template(
        "sanitaire.html",
        include_str!("../templates/sanitaire.html"),
    )?;
    env.add_template(
        "pharmacie.html",
        include_str!("../templates/pharmacie.html"),
    )?;
    env.add_template(
        "charcutiers.html",
        include_str!("../templates/charcutiers.html"),
    )?;
    env.add_template(
        "charcutier.html",
        include_str!("../templates/charcutier.html"),
    )?;
    env.add_template("ifip.html", include_str!("../templates/ifip.html"))?;
    env.add_template(
        "productivite.html",
        include_str!("../templates/productivite.html"),
    )?;
    env.add_template("reformes.html", include_str!("../templates/reformes.html"))?;
    env.add_template(
        "cochettes.html",
        include_str!("../templates/cochettes.html"),
    )?;
    env.add_template(
        "correctifs.html",
        include_str!("../templates/correctifs.html"),
    )?;
    env.add_template("apropos.html", include_str!("../templates/apropos.html"))?;
    env.add_template("contact.html", include_str!("../templates/contact.html"))?;
    env.add_template(
        "transferts.html",
        include_str!("../templates/transferts.html"),
    )?;
    env.add_template(
        "vente_sessions.html",
        include_str!("../templates/vente_sessions.html"),
    )?;
    env.add_template(
        "vente_directe_bilan.html",
        include_str!("../templates/vente_directe_bilan.html"),
    )?;
    env.add_template(
        "impression.html",
        include_str!("../templates/impression.html"),
    )?;
    env.add_template("attente.html", include_str!("../templates/attente.html"))?;
    env.add_template("planning.html", include_str!("../templates/planning.html"))?;
    env.add_template("rapport.html", include_str!("../templates/rapport.html"))?;
    env.add_template(
        "conduite_style.html",
        include_str!("../templates/conduite_style.html"),
    )?;
    env.add_template("conduite.html", include_str!("../templates/conduite.html"))?;
    env.add_template(
        "conduite_semaine.html",
        include_str!("../templates/conduite_semaine.html"),
    )?;
    env.add_template("flux.html", include_str!("../templates/flux.html"))?;
    env.add_template(
        "sevrage_bande.html",
        include_str!("../templates/sevrage_bande.html"),
    )?;
    env.add_template(
        "analyse_bandes.html",
        include_str!("../templates/analyse_bandes.html"),
    )?;
    env.add_template("stock.html", include_str!("../templates/stock.html"))?;
    env.add_template("journal.html", include_str!("../templates/journal.html"))?;
    env.add_template("imports.html", include_str!("../templates/imports.html"))?;
    env.add_template(
        "resolution_problemes.html",
        include_str!("../templates/resolution_problemes.html"),
    )?;
    env.add_template("maj.html", include_str!("../templates/maj.html"))?;
    env.add_template(
        "parametres.html",
        include_str!("../templates/parametres.html"),
    )?;
    env.add_template(
        "vente_directe_communications.html",
        include_str!("../templates/vente_directe_communications.html"),
    )?;
    env.add_template(
        "vente_directe_annonce.html",
        include_str!("../templates/vente_directe_annonce.html"),
    )?;
    env.add_template(
        "vente_directe_visites.html",
        include_str!("../templates/vente_directe_visites.html"),
    )?;
    env.add_template(
        "vente_session_detail.html",
        include_str!("../templates/vente_session_detail.html"),
    )?;
    env.add_filter("date_fr", date_fr);
    env.add_filter("euro", euro);
    env.add_filter("euro0", euro0);
    env.add_filter("decimal1", decimal1);
    env.add_filter("decimal2", decimal2);
    env.add_filter("decimal3", decimal3);
    env.add_filter("id_in_csv", id_in_csv);
    env.add_function("equip_actif", |code: String| equip_actif(&code));
    env.add_function("formule_en_ligne", crate::offre::en_ligne);
    env.add_global("formule_message", crate::offre::MESSAGE);
    env.add_global("formule_lien", crate::offre::LIEN);
    Ok(env)
}

fn date_fr(value: Value) -> String {
    let raw = value.as_str().unwrap_or_default();
    if raw.is_empty() {
        return "—".to_string();
    }
    let prefix = raw.get(..10).unwrap_or(raw);
    NaiveDate::parse_from_str(prefix, "%Y-%m-%d")
        .map(|date| date.format("%d/%m/%Y").to_string())
        .unwrap_or_else(|_| "—".to_string())
}

/// Sépare les milliers par une espace fine insécable : « 7 694 738 ».
fn milliers(entier: &str) -> String {
    let (signe, chiffres) = entier.strip_prefix('-').map_or(("", entier), |c| ("-", c));
    let mut sortie = String::new();
    for (i, c) in chiffres.chars().enumerate() {
        if i > 0 && (chiffres.len() - i) % 3 == 0 {
            sortie.push('\u{202f}');
        }
        sortie.push(c);
    }
    format!("{signe}{sortie}")
}

/// Montant en euros, centimes compris : « 7 694 738,05 € ».
fn euro(value: Value) -> String {
    let number = f64::try_from(value).unwrap_or(0.0);
    let texte = format!("{number:.2}");
    let (entier, centimes) = texte.split_once('.').unwrap_or((&texte, "00"));
    format!("{},{centimes} €", milliers(entier))
}

/// Montant arrondi à l'euro, pour les grands chiffres : « 7 694 738 € ».
fn euro0(value: Value) -> String {
    let number = f64::try_from(value).unwrap_or(0.0);
    format!("{} €", milliers(&format!("{number:.0}")))
}

fn decimal1(value: Value) -> String {
    format!("{:.1}", f64::try_from(value).unwrap_or(0.0)).replace('.', ",")
}

fn decimal2(value: Value) -> String {
    format!("{:.2}", f64::try_from(value).unwrap_or(0.0)).replace('.', ",")
}

fn decimal3(value: Value) -> String {
    format!("{:.3}", f64::try_from(value).unwrap_or(0.0)).replace('.', ",")
}

fn id_in_csv(value: Value, id: i64) -> bool {
    value
        .as_str()
        .unwrap_or_default()
        .split(',')
        .filter_map(|part| part.trim().parse::<i64>().ok())
        .any(|candidate| candidate == id)
}

#[cfg(test)]
mod tests {
    use minijinja::Value;
    use std::fs;

    #[test]
    fn montants_en_euros_avec_les_milliers_separes() {
        assert_eq!(super::euro(Value::from(7_694_738.05)), "7\u{202f}694\u{202f}738,05 €");
        assert_eq!(super::euro(Value::from(300.0)), "300,00 €");
        assert_eq!(super::euro(Value::from(-1482.5)), "-1\u{202f}482,50 €");
        assert_eq!(super::euro(Value::from(-0.004)), "-0,00 €");
        assert_eq!(super::euro0(Value::from(7_694_738.05)), "7\u{202f}694\u{202f}738 €");
        assert_eq!(super::euro0(Value::from(999.6)), "1\u{202f}000 €");
    }

    #[test]
    fn tous_les_modeles_html_sont_valides() {
        assert!(
            super::build().is_ok(),
            "les modèles MiniJinja doivent être valides"
        );
    }

    #[test]
    fn tous_les_fichiers_html_sont_enregistres() {
        let templates_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("templates");
        let registry = include_str!("templates.rs");

        for entry in fs::read_dir(templates_dir).expect("dossier templates lisible") {
            let path = entry.expect("entrée de template lisible").path();
            if path.extension().and_then(|extension| extension.to_str()) != Some("html") {
                continue;
            }
            let filename = path
                .file_name()
                .and_then(|name| name.to_str())
                .expect("nom de template UTF-8");
            let include = format!("include_str!(\"../templates/{filename}\")");
            assert!(
                registry.contains(&include),
                "template non enregistré dans build() : {filename}"
            );
        }
    }

    #[test]
    fn livraison_aliment_modifiable() {
        let html=super::build().unwrap().get_template("economique.html").unwrap().render(minijinja::context! {
            secteur=>"aliment", session=>serde_json::json!({"role":"admin","peut_modifier":true,"csrf":"test"}),
            aliments=>serde_json::json!([{"id":137,"date":"2026-12-09","fournisseur":"Fournisseur","produit":"FINITION GR","silo":"01","tonnage":7.84,"montant_ht":2500.5,"num_facture":"F1","bandes_affectees":"B4","bandes_ids":"4"}])
        }).unwrap();
        assert!(html.contains("action=\"/economique/aliment/137/modifier\""));
        assert!(html.contains("value=\"7.84\""));
        assert!(html.contains("value=\"2026-12-09\""));
        let lecture=super::build().unwrap().get_template("economique.html").unwrap().render(minijinja::context! {
            secteur=>"aliment", session=>serde_json::json!({"role":"lecture","peut_modifier":false,"csrf":"test"}),
            aliments=>serde_json::json!([{"id":137,"date":"2026-12-09","montant_ht":1.0,"bandes_affectees":"B4"}])
        }).unwrap();
        assert!(!lecture.contains("Modifier la saisie"));
    }

    #[test]
    fn verrat_toutes_bandes_reste_lisible() {
        let html=super::build().unwrap().get_template("economique.html").unwrap().render(minijinja::context! {
            secteur=>"genetique", session=>serde_json::json!({"role":"admin","peut_modifier":true,"csrf":"test"}),
            genetiques=>serde_json::json!([{"id":1,"toutes_bandes":1,"montant_ht":697.44,"bandes_affectees":"B1, B2, B3","bandes_ids":"1,2,3"}])
        }).unwrap();
        assert!(html.contains("Toutes les bandes · verrat"));
        assert!(html.contains("Supprimer la facture"));
        assert!(!html.contains("<b>B1, B2, B3</b>"));
    }

    #[test]
    fn documents_pdf_complets_et_rendus_sans_erreur() {
        let groups: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../resources/documents-elevage.json")).unwrap();
        assert_eq!(groups.len(), 10);
        assert_eq!(
            groups
                .iter()
                .map(|g| g["items"].as_array().unwrap().len())
                .sum::<usize>(),
            64
        );
        let html = super::build()
            .unwrap()
            .get_template("documents_obligatoires.html")
            .unwrap()
            .render(minijinja::context! { document_groups => groups })
            .unwrap();
        assert_eq!(html.matches("class=\"doc-label\"").count(), 64);
        assert!(html.contains("Justificatif de dérogation TATOUPA"));
        assert!(html.contains("Bordereau de pesée du groupement"));
        assert!(!html.contains("Ce que cette liste couvre"));
        assert!(!html.contains("Registre de visites"));
    }

    #[test]
    fn maternite_affiche_une_seule_rubrique_et_preserve_la_saisie() {
        let env = super::build().unwrap();
        for vue in ["mises-bas", "adoptions", "nourrices", "sevrage", "bilan"] {
            for editable in [true, false] {
                let html = env.get_template("maternite.html").unwrap().render(minijinja::context! {
                    vue => vue,
                    truies_sevrage => serde_json::json!([]),
                    session => serde_json::json!({"peut_modifier":editable,"csrf":"test"}),
                    bande => serde_json::json!({"id":1,"code":"B1"}),
                    totaux => serde_json::json!({"truies":1,"mises_bas":1,"restantes":0,"en_cours":1,"presents":12,"nourrice":0}),
                    truies => serde_json::json!([{"id":7,"num_travail":"123","mise_bas_id":8,"statut_code":"en_cours","statut_libelle":"En cours","porcelets_presents":12,"delivrance_ok":0,"soins_attendus":1}])
                }).unwrap();
                assert!(html.contains(&format!("name=\"vue\" value=\"{vue}\"")));
                assert_eq!(
                    html.split("aria-label=\"Rubriques maternité\"")
                        .nth(1)
                        .unwrap()
                        .split("</nav>")
                        .next()
                        .unwrap()
                        .matches("aria-current=\"page\"")
                        .count(),
                    1
                );
                assert_eq!(html.contains("id=\"mat-search\""), vue == "mises-bas");
                for panel in ["adoptions", "nourrices", "sevrage"] {
                    assert_eq!(html.contains(&format!("id=\"{panel}\"")), vue == panel);
                }
                assert_eq!(
                    html.contains("action=\"/truie/7/misebas\""),
                    vue == "mises-bas" && editable
                );
                if vue == "mises-bas" {
                    assert!(html.contains("<tr class=\"mb-ligne mat-sow\" id=\"truie-7\""));
                    assert!(html.contains("id=\"fiche-7\""));
                    assert!(html.contains("Délivrance NOK"));
                    assert!(html.contains("1 soin(s) attendu(s)"));
                    assert!(html.contains("hashchange"));
                }
            }
        }
    }

    #[test]
    fn une_date_absente_ou_invalide_ne_casse_pas_le_rendu() {
        assert_eq!(super::date_fr(Value::UNDEFINED), "—");
        assert_eq!(super::date_fr(Value::from("31/12/2026")), "—");
        assert_eq!(super::date_fr(Value::from("2026-12-31")), "31/12/2026");
    }
}
