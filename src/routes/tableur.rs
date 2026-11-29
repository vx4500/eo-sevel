//! Lecture simple d'un tableur déposé : Excel (.xlsx), LibreOffice (.ods),
//! CSV ou texte collé depuis un tableur (colonnes séparées par des
//! tabulations). Le résultat est une grille de cellules en texte, ligne par
//! ligne ; les formules sont lues par leur dernière valeur calculée.

use std::io::Read;

pub(super) type Grille = Vec<Vec<String>>;

const TAILLE_MAX: usize = 30 * 1024 * 1024;

/// Lit un fichier déposé. `nom` sert seulement à reconnaître le format quand
/// le contenu ne suffit pas.
pub(super) fn lire(octets: &[u8], nom: &str) -> Result<Grille, String> {
    if octets.starts_with(b"PK\x03\x04") {
        let fichiers = zip_noms(octets)?;
        if fichiers.iter().any(|n| n == "xl/workbook.xml") {
            return lire_xlsx(octets, &fichiers);
        }
        if fichiers.iter().any(|n| n == "content.xml") {
            return lire_ods(octets);
        }
        return Err("Fichier compressé non reconnu : déposez un .xlsx, un .ods ou un .csv.".into());
    }
    if octets.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        return Err("Ancien format Excel (.xls) : enregistrez le fichier en .xlsx ou .csv puis déposez-le à nouveau.".into());
    }
    if octets.starts_with(b"%PDF") {
        return Err("C'est un PDF : déposez plutôt le tableur (.xlsx, .ods, .csv) ou copiez-collez les cellules.".into());
    }
    let _ = nom;
    Ok(lire_texte(&texte(octets)))
}

/// Texte collé ou CSV : séparateur deviné (tabulation, point-virgule ou
/// virgule).
pub(super) fn lire_texte(texte: &str) -> Grille {
    let texte = texte.trim_start_matches('\u{feff}');
    let echantillon: String = texte.lines().take(20).collect::<Vec<_>>().join("\n");
    // Tabulation d'abord (cellules collées), puis point-virgule ; la virgule
    // seulement s'il n'y a rien d'autre, car c'est aussi la virgule décimale.
    let separateur = [b'\t', b';', b',']
        .into_iter()
        .find(|s| echantillon.bytes().any(|b| b == *s))
        .unwrap_or(b';');
    let mut lecteur = csv::ReaderBuilder::new()
        .delimiter(separateur)
        .has_headers(false)
        .flexible(true)
        .from_reader(texte.as_bytes());
    lecteur
        .records()
        .filter_map(Result::ok)
        .map(|r| r.iter().map(|c| c.trim().to_string()).collect())
        .collect()
}

/// UTF-8, ou à défaut Windows-1252 (CSV enregistré par Excel en français).
fn texte(octets: &[u8]) -> String {
    match std::str::from_utf8(octets) {
        Ok(t) => t.to_string(),
        Err(_) => octets
            .iter()
            .map(|&b| match b {
                0x80 => '€',
                0x92 => '’',
                0x9C => 'œ',
                0xA0 => ' ',
                _ => b as char,
            })
            .collect(),
    }
}

fn u16_le(o: &[u8], i: usize) -> Option<usize> {
    o.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize)
}
fn u32_le(o: &[u8], i: usize) -> Option<usize> {
    o.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
}

struct Entree {
    nom: String,
    methode: usize,
    taille: usize,
    taille_brute: usize,
    position: usize,
}

fn zip_entrees(o: &[u8]) -> Result<Vec<Entree>, String> {
    let invalide = || "Fichier tableur abîmé ou incomplet.".to_string();
    let debut_fin = o.len().saturating_sub(22 + 65_535);
    let fin = (debut_fin..=o.len().saturating_sub(22))
        .rev()
        .find(|&i| o.get(i..i + 4) == Some(b"PK\x05\x06"))
        .ok_or_else(invalide)?;
    let nombre = u16_le(o, fin + 10).ok_or_else(invalide)?;
    let mut i = u32_le(o, fin + 16).ok_or_else(invalide)?;
    let mut entrees = Vec::new();
    for _ in 0..nombre {
        if o.get(i..i + 4) != Some(b"PK\x01\x02") {
            return Err(invalide());
        }
        let methode = u16_le(o, i + 10).ok_or_else(invalide)?;
        let taille = u32_le(o, i + 20).ok_or_else(invalide)?;
        let taille_brute = u32_le(o, i + 24).ok_or_else(invalide)?;
        let n = u16_le(o, i + 28).ok_or_else(invalide)?;
        let extra = u16_le(o, i + 30).ok_or_else(invalide)?;
        let commentaire = u16_le(o, i + 32).ok_or_else(invalide)?;
        let position = u32_le(o, i + 42).ok_or_else(invalide)?;
        let nom = String::from_utf8_lossy(o.get(i + 46..i + 46 + n).ok_or_else(invalide)?).to_string();
        entrees.push(Entree { nom, methode, taille, taille_brute, position });
        i += 46 + n + extra + commentaire;
    }
    Ok(entrees)
}

fn zip_noms(o: &[u8]) -> Result<Vec<String>, String> {
    Ok(zip_entrees(o)?.into_iter().map(|e| e.nom).collect())
}

fn zip_lire(o: &[u8], nom: &str) -> Result<Option<String>, String> {
    let invalide = || "Fichier tableur abîmé ou incomplet.".to_string();
    let Some(e) = zip_entrees(o)?.into_iter().find(|e| e.nom == nom) else {
        return Ok(None);
    };
    if e.taille_brute > TAILLE_MAX {
        return Err("Tableur trop volumineux.".into());
    }
    if o.get(e.position..e.position + 4) != Some(b"PK\x03\x04") {
        return Err(invalide());
    }
    let n = u16_le(o, e.position + 26).ok_or_else(invalide)?;
    let extra = u16_le(o, e.position + 28).ok_or_else(invalide)?;
    let debut = e.position + 30 + n + extra;
    let brut = o.get(debut..debut + e.taille).ok_or_else(invalide)?;
    let octets = match e.methode {
        0 => brut.to_vec(),
        8 => {
            let mut sortie = Vec::with_capacity(e.taille_brute);
            flate2::read::DeflateDecoder::new(brut)
                .take(TAILLE_MAX as u64 + 1)
                .read_to_end(&mut sortie)
                .map_err(|_| invalide())?;
            if sortie.len() > TAILLE_MAX {
                return Err("Tableur trop volumineux.".into());
            }
            sortie
        }
        _ => return Err("Compression du tableur non prise en charge : enregistrez-le en .csv.".into()),
    };
    Ok(Some(String::from_utf8_lossy(&octets).to_string()))
}

fn sans_entites(t: &str) -> String {
    if !t.contains('&') {
        return t.to_string();
    }
    let mut sortie = String::with_capacity(t.len());
    let mut reste = t;
    while let Some(i) = reste.find('&') {
        sortie.push_str(&reste[..i]);
        reste = &reste[i..];
        let Some(j) = reste[..reste.len().min(12)].find(';') else {
            sortie.push('&');
            reste = &reste[1..];
            continue;
        };
        let entite = &reste[1..j];
        let c = match entite {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if entite.starts_with("#x") => u32::from_str_radix(&entite[2..], 16).ok().and_then(char::from_u32),
            _ if entite.starts_with('#') => entite[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match c {
            Some(c) => {
                sortie.push(c);
                reste = &reste[j + 1..];
            }
            None => {
                sortie.push('&');
                reste = &reste[1..];
            }
        }
    }
    sortie.push_str(reste);
    sortie
}

/// Texte des balises `<t>` (Excel) ou `<text:p>` / `<text:span>` (ODS).
fn textes(xml: &str, balise: &regex::Regex) -> String {
    balise.captures_iter(xml).map(|c| sans_entites(&c[1])).collect::<Vec<_>>().join("")
}

fn colonne(reference: &str) -> usize {
    reference
        .chars()
        .take_while(char::is_ascii_alphabetic)
        .fold(0, |n, c| n * 26 + (c.to_ascii_uppercase() as usize - 'A' as usize + 1))
        .saturating_sub(1)
}

fn lire_xlsx(o: &[u8], fichiers: &[String]) -> Result<Grille, String> {
    let t = regex::Regex::new(r"(?s)<t(?:\s[^>]*)?>(.*?)</t>").unwrap();
    let partages: Vec<String> = match zip_lire(o, "xl/sharedStrings.xml")? {
        Some(xml) => regex::Regex::new(r"(?s)<si>(.*?)</si>")
            .unwrap()
            .captures_iter(&xml)
            .map(|c| textes(&c[1], &t))
            .collect(),
        None => Vec::new(),
    };
    let mut feuilles: Vec<&String> =
        fichiers.iter().filter(|n| n.starts_with("xl/worksheets/sheet") && n.ends_with(".xml")).collect();
    feuilles.sort_by_key(|n| n.trim_start_matches("xl/worksheets/sheet").trim_end_matches(".xml").parse::<u32>().unwrap_or(0));
    let ligne_re = regex::Regex::new(r"(?s)<row(?:\s[^>]*?)?(?:/>|>(.*?)</row>)").unwrap();
    let cellule_re = regex::Regex::new(r#"(?s)<c((?:\s[^>]*?)?)(?:/>|>(.*?)</c>)"#).unwrap();
    let attribut = |attrs: &str, nom: &str| -> Option<String> {
        let motif = format!(r#"\b{nom}="([^"]*)""#);
        regex::Regex::new(&motif).unwrap().captures(attrs).map(|c| c[1].to_string())
    };
    let v_re = regex::Regex::new(r"(?s)<v>(.*?)</v>").unwrap();
    let mut grille = Grille::new();
    for feuille in feuilles {
        let Some(xml) = zip_lire(o, feuille)? else { continue };
        for ligne in ligne_re.captures_iter(&xml) {
            let mut cellules: Vec<String> = Vec::new();
            for c in cellule_re.captures_iter(ligne.get(1).map(|m| m.as_str()).unwrap_or("")) {
                let attrs = &c[1];
                let contenu = c.get(2).map(|m| m.as_str()).unwrap_or("");
                let n = attribut(attrs, "r").map(|r| colonne(&r)).unwrap_or(cellules.len());
                let valeur = v_re.captures(contenu).map(|v| sans_entites(&v[1]));
                let texte = match attribut(attrs, "t").as_deref() {
                    Some("s") => valeur.and_then(|i| i.trim().parse::<usize>().ok()).and_then(|i| partages.get(i).cloned()),
                    Some("inlineStr") => Some(textes(contenu, &t)),
                    _ => valeur,
                }
                .unwrap_or_default();
                if n > 500 {
                    continue;
                }
                if cellules.len() <= n {
                    cellules.resize(n + 1, String::new());
                }
                cellules[n] = texte.trim().to_string();
            }
            grille.push(cellules);
        }
    }
    Ok(grille)
}

fn lire_ods(o: &[u8]) -> Result<Grille, String> {
    let xml = zip_lire(o, "content.xml")?.unwrap_or_default();
    let ligne_re = regex::Regex::new(r"(?s)<table:table-row(?:\s[^>]*?)?(?:/>|>(.*?)</table:table-row>)").unwrap();
    let cellule_re = regex::Regex::new(
        r"(?s)<table:(?:covered-)?table-cell((?:\s[^>]*?)?)(?:/>|>(.*?)</table:(?:covered-)?table-cell>)",
    )
    .unwrap();
    let p_re = regex::Regex::new(r"(?s)<text:p\b[^>]*>(.*?)</text:p>").unwrap();
    let balise_re = regex::Regex::new(r"<[^>]+>").unwrap();
    let repete_re = regex::Regex::new(r#"table:number-columns-repeated="(\d+)""#).unwrap();
    let valeur_re = regex::Regex::new(r#"office:value="([^"]*)""#).unwrap();
    let mut grille = Grille::new();
    for ligne in ligne_re.captures_iter(&xml) {
        let mut cellules: Vec<String> = Vec::new();
        for c in cellule_re.captures_iter(ligne.get(1).map(|m| m.as_str()).unwrap_or("")) {
            let attrs = &c[1];
            let contenu = c.get(2).map(|m| m.as_str()).unwrap_or("");
            let texte = match valeur_re.captures(attrs) {
                Some(v) => sans_entites(&v[1]),
                None => p_re
                    .captures_iter(contenu)
                    .map(|p| sans_entites(&balise_re.replace_all(&p[1], "")))
                    .collect::<Vec<_>>()
                    .join(" "),
            };
            let repete = repete_re.captures(attrs).and_then(|r| r[1].parse::<usize>().ok()).unwrap_or(1).min(50);
            for _ in 0..repete {
                if cellules.len() < 500 {
                    cellules.push(texte.trim().to_string());
                }
            }
        }
        while cellules.last().is_some_and(String::is_empty) {
            cellules.pop();
        }
        grille.push(cellules);
    }
    Ok(grille)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip(fichiers: &[(&str, &str)]) -> Vec<u8> {
        let mut o = Vec::new();
        let mut central = Vec::new();
        for (nom, contenu) in fichiers {
            let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
            e.write_all(contenu.as_bytes()).unwrap();
            let comp = e.finish().unwrap();
            let position = o.len() as u32;
            o.extend_from_slice(b"PK\x03\x04");
            o.extend_from_slice(&[20, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            o.extend_from_slice(&(comp.len() as u32).to_le_bytes());
            o.extend_from_slice(&(contenu.len() as u32).to_le_bytes());
            o.extend_from_slice(&(nom.len() as u16).to_le_bytes());
            o.extend_from_slice(&[0, 0]);
            o.extend_from_slice(nom.as_bytes());
            o.extend_from_slice(&comp);
            central.extend_from_slice(b"PK\x01\x02");
            central.extend_from_slice(&[20, 0, 20, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            central.extend_from_slice(&(comp.len() as u32).to_le_bytes());
            central.extend_from_slice(&(contenu.len() as u32).to_le_bytes());
            central.extend_from_slice(&(nom.len() as u16).to_le_bytes());
            central.extend_from_slice(&[0; 12]);
            central.extend_from_slice(&position.to_le_bytes());
            central.extend_from_slice(nom.as_bytes());
        }
        let debut_central = o.len() as u32;
        o.extend_from_slice(&central);
        o.extend_from_slice(b"PK\x05\x06\0\0\0\0");
        let n = (fichiers.len() as u16).to_le_bytes();
        o.extend_from_slice(&n);
        o.extend_from_slice(&n);
        o.extend_from_slice(&(central.len() as u32).to_le_bytes());
        o.extend_from_slice(&debut_central.to_le_bytes());
        o.extend_from_slice(&[0, 0]);
        o
    }

    #[test]
    fn lit_un_classeur_excel() {
        let x = zip(&[
            ("xl/workbook.xml", "<workbook/>"),
            ("xl/sharedStrings.xml", "<sst><si><t>Prix aliment</t></si><si><r><t>Marge &amp; </t></r><r><t xml:space=\"preserve\">co\u{fb}t</t></r></si></sst>"),
            (
                "xl/worksheets/sheet1.xml",
                "<worksheet><sheetData><row r=\"1\"><c r=\"A1\" t=\"s\"><v>0</v></c><c r=\"C1\"><v>301.5</v></c></row>\
                 <row r=\"9\"/><row r=\"2\"><c r=\"A2\" t=\"s\"><v>1</v></c><c r=\"B2\" t=\"inlineStr\"><is><t>x</t></is></c><c r=\"C2\"><f>B1*2</f><v>2684</v></c></row></sheetData></worksheet>",
            ),
        ]);
        let g = lire(&x, "ref.xlsx").unwrap();
        assert_eq!(g, vec![vec!["Prix aliment", "", "301.5"], vec![], vec!["Marge & coût", "x", "2684"]]);
    }

    #[test]
    fn lit_un_classeur_libreoffice() {
        let x = zip(&[(
            "content.xml",
            "<office:document-content><table:table><table:table-row><table:table-cell office:value-type=\"string\"><text:p>Kg vif / truie</text:p></table:table-cell>\
             <table:table-cell table:number-columns-repeated=\"2\"/><table:table-cell office:value-type=\"float\" office:value=\"2950\"><text:p>2 950</text:p></table:table-cell></table:table-row></table:table></office:document-content>",
        )]);
        assert_eq!(lire(&x, "ref.ods").unwrap(), vec![vec!["Kg vif / truie", "", "", "2950"]]);
    }

    #[test]
    fn lit_csv_et_collage() {
        assert_eq!(lire(b"TMP;60,9\nPrix aliment;301", "a.csv").unwrap()[0], vec!["TMP", "60,9"]);
        assert_eq!(lire_texte("TMP\t60,9\t61\n")[0], vec!["TMP", "60,9", "61"]);
        // CSV Excel en Windows-1252.
        assert_eq!(lire(b"Co\xfbt IA;12 \x80", "a.csv").unwrap()[0], vec!["Coût IA", "12 €"]);
        assert!(lire(&[0xD0, 0xCF, 0x11, 0xE0, 0, 0], "a.xls").unwrap_err().contains(".xls"));
    }
}
