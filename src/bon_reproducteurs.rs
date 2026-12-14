//! Bon de livraison de jeunes reproducteurs (cochettes) lu depuis un PDF ou
//! un scan.
//!
//! Le texte lu (couche texte ou reconnaissance de caractères) est transformé
//! en liste de truies au format de l'import « liste de truies » : l'éleveur
//! relit l'aperçu avant que quoi que ce soit soit créé.

use chrono::NaiveDate;
use regex::Regex;

/// Une cochette lue sur le bon.
#[derive(Debug, Clone, PartialEq)]
pub struct Cochette {
    pub num_travail: String,
    pub num_national: String,
    pub num_specifique: Option<String>,
    pub race: Option<String>,
    pub date_naissance: Option<NaiveDate>,
    pub pere_national: Option<String>,
    pub mere_national: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bon {
    pub numero: Option<String>,
    pub vendeur: Option<String>,
    pub date_livraison: Option<NaiveDate>,
    pub cochettes: Vec<Cochette>,
    /// Lignes de mâles (verrats) présentes sur le bon : non reprises.
    pub males: usize,
}

fn est_tatouage(mot: &str) -> bool {
    let re = Regex::new(r"^[A-Z]{2}\d{2}[A-Z]{1,4}[A-Z0-9]*\d{5,}$").expect("regex");
    re.is_match(mot) && mot.len() >= 11
}

fn date_fr(mot: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(mot, "%d/%m/%Y").ok()
}

/// N° de travail : les 6 derniers chiffres du n° national.
pub fn numero_travail(national: &str) -> String {
    let chiffres: String = national.chars().filter(char::is_ascii_digit).collect();
    chiffres[chiffres.len().saturating_sub(6)..].to_string()
}

/// Reconnaît un bon de livraison de jeunes reproducteurs et en lit les lignes.
/// `None` si le texte n'est pas un tel bon ou s'il n'a aucune ligne lisible.
pub fn lire(texte: &str) -> Option<Bon> {
    let bas = texte.to_lowercase();
    if !(bas.contains("reproducteur") && bas.contains("tatouage")) {
        return None;
    }
    let mut cochettes = Vec::new();
    let mut males = 0;
    for ligne in texte.lines() {
        let mots: Vec<&str> = ligne.split_whitespace().collect();
        let Some(i) = mots.iter().position(|m| est_tatouage(m)) else { continue };
        let Some(j) = mots.iter().skip(i + 1).position(|m| date_fr(m).is_some()).map(|p| p + i + 1) else { continue };
        let entre = &mots[i + 1..j];
        let num_specifique = entre
            .iter()
            .find(|m| m.len() >= 8 && m.chars().all(|c| c.is_ascii_digit()))
            .map(|m| m.to_string());
        let race = entre
            .iter()
            .rev()
            .find(|m| Some(m.to_string()) != num_specifique && m.chars().any(|c| c.is_ascii_alphabetic()))
            .map(|m| m.to_string());
        let reste = &mots[j + 1..];
        let mut parents = reste
            .iter()
            .map(|m| m.trim_matches(|c: char| !c.is_ascii_alphanumeric()))
            .filter(|m| m.len() >= 8 && m.chars().all(|c| c.is_ascii_alphanumeric()));
        let pere_national = parents.next().map(str::to_string);
        let mere_national = parents.next().map(str::to_string);
        let sexe = reste.iter().rev().find(|m| {
            let m = m.to_lowercase();
            m.starts_with("femelle") || m.starts_with("mâle") || m.starts_with("male") || m.starts_with("verrat")
        });
        if sexe.map(|s| !s.to_lowercase().starts_with("femelle")).unwrap_or(false) {
            males += 1;
            continue;
        }
        let num_national = mots[i].to_string();
        cochettes.push(Cochette {
            num_travail: numero_travail(&num_national),
            num_national,
            num_specifique,
            race,
            date_naissance: date_fr(mots[j]),
            pere_national,
            mere_national,
        });
    }
    if cochettes.is_empty() {
        return None;
    }
    let numero = Regex::new(r"(?i)N°\s*(\d{4,})").expect("regex").captures(texte).map(|c| c[1].to_string());
    let vendeur = texte
        .lines()
        .find_map(|l| l.split("Nom :").nth(1).or_else(|| l.split("Nom:").nth(1)))
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());
    let date_livraison = Regex::new(r"Date\s*:\s*(\d{2}/\d{2}/\d{4})")
        .expect("regex")
        .captures(texte)
        .and_then(|c| date_fr(&c[1]));
    Some(Bon { numero, vendeur, date_livraison, cochettes, males })
}

/// Liste au format de l'import « liste de truies » (CSV séparé par `;`).
pub fn en_liste(bon: &Bon, aujourd_hui: NaiveDate) -> String {
    let mut sortie = csv::WriterBuilder::new().delimiter(b';').from_writer(Vec::new());
    let _ = sortie.write_record([
        "num_travail", "num_national", "race", "date_entree", "date_naissance",
        "pere_national", "mere_national", "note",
    ]);
    let entree = bon.date_livraison.unwrap_or(aujourd_hui).format("%Y-%m-%d").to_string();
    for c in &bon.cochettes {
        let mut note = String::from("Cochette — bon de livraison");
        if let Some(n) = &bon.numero {
            note.push_str(&format!(" n° {n}"));
        }
        if let Some(d) = bon.date_livraison {
            note.push_str(&format!(" du {}", d.format("%d/%m/%Y")));
        }
        if let Some(v) = &bon.vendeur {
            note.push_str(&format!(", {v}"));
        }
        if let Some(s) = &c.num_specifique {
            note.push_str(&format!(", n° spécifique {s}"));
        }
        let _ = sortie.write_record([
            c.num_travail.as_str(),
            c.num_national.as_str(),
            c.race.as_deref().unwrap_or(""),
            entree.as_str(),
            &c.date_naissance.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default(),
            c.pere_national.as_deref().unwrap_or(""),
            c.mere_national.as_deref().unwrap_or(""),
            note.as_str(),
        ]);
    }
    String::from_utf8(sortie.into_inner().unwrap_or_default()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LU: &str = "BON DE LIVRAISON JEUNES REPRODUCTEURS N°2026113 1/1\n\
Exemplaire Acheteur\nVendeur Acheteur\nNom : ELEVAGE VENDEUR Nom : ACHETEUR\n\
N° Tatouage N° Spécifique Race atouag re N° Tatouage Mère\n\
FR85JG2625875 02441025875 DBYL1 12/06/2026 06421053753 FR85JG2415622 26 Femelle\n\
FR85JG2625883 02441025883 DBYL1 13/06/2026 05221101565 , FR85JG2521251 26 Femelle\n\
FR85JG2625921 02441025921 DBYL1 14/06/2026 5 09111071735 FR85JG2417838 26 Femelle\n\
FR85JG2625999 02441025999 DBYL1 14/06/2026 09111071735 FR85JG2417838 26 Mâle\n\
Nombre total reproducteurs : 6 Cochettes : 6  Verrats: 0 Poids total: Kg\n\
Nom : ELEVAGE VENDEUR Date: 14/12/2026 Nom : ACHETEUR Date: 41 4721.26.\n";

    #[test]
    fn lit_un_bon_scanne() {
        let bon = lire(LU).expect("bon reconnu");
        assert_eq!(bon.numero.as_deref(), Some("2026113"));
        assert_eq!(bon.vendeur.as_deref(), Some("ELEVAGE VENDEUR"));
        assert_eq!(bon.date_livraison, NaiveDate::from_ymd_opt(2026, 12, 14));
        assert_eq!(bon.males, 1);
        assert_eq!(bon.cochettes.len(), 3);
        assert_eq!(bon.cochettes[1], Cochette {
            num_travail: "625883".into(),
            num_national: "FR85JG2625883".into(),
            num_specifique: Some("02441025883".into()),
            race: Some("DBYL1".into()),
            date_naissance: NaiveDate::from_ymd_opt(2026, 6, 13),
            pere_national: Some("05221101565".into()),
            mere_national: Some("FR85JG2521251".into()),
        });
        assert_eq!(bon.cochettes[2].pere_national.as_deref(), Some("09111071735"), "le « 5 » parasite est ignoré");
        let liste = en_liste(&bon, NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
        assert!(liste.starts_with("num_travail;num_national;race;date_entree;date_naissance;pere_national;mere_national;note\n"));
        assert!(liste.contains("625875;FR85JG2625875;DBYL1;2026-12-14;2026-06-12;06421053753;FR85JG2415622;"));
    }

    /// Contrôle sur un vrai texte lu : `EO_TEST_BON=/var/tmp/texte.txt cargo test -- --ignored bon_reel`.
    #[test]
    #[ignore]
    fn bon_reel() {
        let texte = std::fs::read_to_string(std::env::var("EO_TEST_BON").expect("EO_TEST_BON")).expect("texte");
        let bon = lire(&texte).expect("bon reconnu");
        println!("{bon:#?}");
        println!("{}", en_liste(&bon, NaiveDate::from_ymd_opt(2026, 1, 1).unwrap()));
    }

    #[test]
    fn une_facture_n_est_pas_un_bon() {
        assert!(lire("FACTURE n° 12\nAliment FINITION 7,84 t").is_none());
        assert_eq!(numero_travail("FR35GW2202500187"), "500187");
    }
}
