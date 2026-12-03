//! Retrouver une truie à partir de ce qu'on a tapé : son numéro (en entier
//! ou un bout), son n° national, son RFID ou le n° de vanne de sa case.

use sqlx::SqliteConnection;

/// Texte tapé, sans espaces ni points, en minuscules.
fn propre(saisie: &str) -> String {
    saisie.chars().filter(|c| !c.is_whitespace() && *c != '.').collect::<String>().to_lowercase()
}

fn plusieurs(saisie: &str, lignes: &[(i64, String, i64)]) -> String {
    let noms: Vec<&str> = lignes.iter().take(5).map(|l| l.1.as_str()).collect();
    format!(
        "Plusieurs truies correspondent à « {} » : {}{}. Laquelle ?",
        saisie.trim(),
        noms.join(", "),
        if lignes.len() > 5 { "…" } else { "" }
    )
}

/// Ordre de recherche : numéro, n° national ou RFID en entier ; puis le n° de
/// vanne de la case ; puis un bout du numéro, du n° national ou du RFID, s'il
/// ne désigne qu'une truie. Les truies réformées ne comptent que si
/// `avec_reformees`, et seulement après les truies présentes.
pub(crate) async fn truie_par_saisie(
    conn: &mut SqliteConnection,
    saisie: &str,
    avec_reformees: bool,
) -> Result<(i64, String), String> {
    let q = propre(saisie);
    if q.is_empty() {
        return Err("Quel numéro de truie ?".into());
    }
    let reformees = i64::from(avec_reformees);
    let erreur = |e: sqlx::Error| e.to_string();
    let exacte: Option<(i64, String)> = sqlx::query_as(
        "SELECT id,num_travail FROM truie WHERE (?2=1 OR reformee=0) AND ( \
           lower(replace(replace(num_travail,' ',''),'.',''))=?1 \
           OR lower(replace(replace(COALESCE(num_national,''),' ',''),'.',''))=?1 \
           OR lower(replace(COALESCE(rfid,''),' ',''))=?1) \
         ORDER BY reformee,id DESC LIMIT 1",
    )
    .bind(&q)
    .bind(reformees)
    .fetch_optional(&mut *conn)
    .await
    .map_err(erreur)?;
    if let Some(truie) = exacte {
        return Ok(truie);
    }
    // « v22 » ou « 22 » : la vanne 22.
    let vanne = q.strip_prefix('v').filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_digit())).unwrap_or(&q);
    let vannes: Vec<(i64, String, i64)> = sqlx::query_as(
        "SELECT t.id,t.num_travail,t.reformee FROM truie t JOIN casesalle c ON c.id=t.case_id \
         WHERE t.reformee=0 AND lower(CAST(c.num_vanne AS TEXT))=?1 ORDER BY t.num_travail LIMIT 6",
    )
    .bind(vanne)
    .fetch_all(&mut *conn)
    .await
    .map_err(erreur)?;
    match vannes.as_slice() {
        [une] => return Ok((une.0, une.1.clone())),
        [_, _, ..] => return Err(plusieurs(saisie, &vannes)),
        [] => {}
    }
    let mut bouts: Vec<(i64, String, i64)> = sqlx::query_as(
        "SELECT id,num_travail,reformee FROM truie WHERE (?2=1 OR reformee=0) AND ( \
           instr(lower(replace(replace(num_travail,' ',''),'.','')),?1)>0 \
           OR instr(lower(replace(replace(COALESCE(num_national,''),' ',''),'.','')),?1)>0 \
           OR instr(lower(replace(COALESCE(rfid,''),' ','')),?1)>0) \
         ORDER BY reformee,num_travail LIMIT 20",
    )
    .bind(&q)
    .bind(reformees)
    .fetch_all(&mut *conn)
    .await
    .map_err(erreur)?;
    if bouts.iter().any(|b| b.2 == 0) {
        bouts.retain(|b| b.2 == 0);
    }
    match bouts.as_slice() {
        [une] => Ok((une.0, une.1.clone())),
        [] => Err(format!(
            "Aucune truie{} ne correspond à « {} » (numéro, RFID ou n° de vanne).",
            if avec_reformees { "" } else { " présente" },
            saisie.trim()
        )),
        _ => Err(plusieurs(saisie, &bouts)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn numero_bout_vanne_et_rfid() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::raw_sql(
            "CREATE TABLE casesalle(id INTEGER PRIMARY KEY, num_vanne INTEGER); \
             CREATE TABLE truie(id INTEGER PRIMARY KEY, num_travail TEXT NOT NULL, num_national TEXT, rfid TEXT, case_id INTEGER, reformee INTEGER NOT NULL DEFAULT 0); \
             INSERT INTO casesalle VALUES(1,22),(2,122),(3,7),(4,7); \
             INSERT INTO truie VALUES(1,'500220','FR 35 123 500220','250268500012345',1,0),(2,'6017',NULL,'250268500099999',2,0), \
               (3,'7101',NULL,NULL,3,0),(4,'7102',NULL,NULL,4,0),(5,'9001',NULL,NULL,NULL,1),(6,'9002',NULL,NULL,NULL,0);",
        )
        .execute(&pool)
        .await
        .unwrap();
        let mut c = pool.acquire().await.unwrap();
        let id = |r: Result<(i64, String), String>| r.map(|t| t.0);
        assert_eq!(id(truie_par_saisie(&mut c, "500220", false).await), Ok(1), "numéro entier");
        assert_eq!(id(truie_par_saisie(&mut c, " 50 0220 ", false).await), Ok(1), "espaces ignorés");
        assert_eq!(id(truie_par_saisie(&mut c, "22", false).await), Ok(1), "vanne 22 avant les bouts de numéro");
        assert_eq!(id(truie_par_saisie(&mut c, "V122", false).await), Ok(2), "vanne 122");
        assert_eq!(id(truie_par_saisie(&mut c, "017", false).await), Ok(2), "bout du numéro");
        assert_eq!(id(truie_par_saisie(&mut c, "99999", false).await), Ok(2), "bout du RFID");
        assert_eq!(id(truie_par_saisie(&mut c, "250268500012345", false).await), Ok(1), "RFID entier");
        assert!(truie_par_saisie(&mut c, "7", false).await.unwrap_err().contains("7101, 7102"), "deux truies sur la vanne 7");
        assert!(truie_par_saisie(&mut c, "710", false).await.unwrap_err().starts_with("Plusieurs truies"));
        assert!(truie_par_saisie(&mut c, "9001", false).await.unwrap_err().contains("présente"), "réformée");
        assert_eq!(id(truie_par_saisie(&mut c, "9001", true).await), Ok(5));
        assert_eq!(id(truie_par_saisie(&mut c, "900", true).await), Ok(6), "la truie présente passe avant la réformée");
        assert!(truie_par_saisie(&mut c, "", false).await.is_err());
    }
}
